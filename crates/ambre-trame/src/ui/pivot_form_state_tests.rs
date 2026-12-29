use super::*;
use crate::message::PivotBlocker;

fn id<K: ambre_core::id::Entity<Repr = String>>(text: &str) -> Id<K> {
    Id::from_text(text.to_owned())
}

fn cells(text: &str) -> CellRect {
    typed_range(text).expect("cells")
}

fn cell(text: &str) -> CellPos {
    cells(text).top_left
}

fn columns() -> Vec<PivotColumnView> {
    [
        ("date", "Date", ColumnHolds::Dates),
        ("region", "Region", ColumnHolds::Texts),
        ("amount", "Amount", ColumnHolds::Numbers),
    ]
    .map(|(key, title, holds)| PivotColumnView {
        id: id(key),
        title: title.to_owned(),
        holds,
    })
    .into()
}

fn source() -> PivotSource {
    PivotSource {
        sheet: id("orders"),
        range: cells("A1:C13"),
        grows: SourceGrows::Under,
    }
}

/// An empty table over `A3:C9` of the sheet on screen.
fn table(key: &str) -> PivotView {
    PivotView {
        id: id(key),
        corner: cell("A3"),
        standing: PivotStanding::Over(cells("A3:C9")),
        source: Some(source()),
        columns: columns(),
        rows: Vec::new(),
        across: Vec::new(),
        values: Vec::new(),
        filtered: Vec::new(),
        totals: PivotTotals::Shown,
        unread: None,
    }
}

fn tab(key: &str, name: &str) -> SheetTab {
    SheetTab {
        id: id(key),
        name: SheetName::new(name).expect("a name"),
    }
}

fn sheets() -> [SheetTab; 2] {
    [tab("orders", "Orders"), tab("summary", "Summary 2026")]
}

impl State {
    fn tell(&mut self, msg: Msg) -> Vec<TrameCommand> {
        self.update(msg, &sheets())
    }
}

fn select(state: &mut State, at: &str) -> Vec<TrameCommand> {
    state.tell(Msg::Selected(id("summary"), cell(at)))
}

fn list(state: &mut State, tables: Vec<PivotView>) -> Vec<TrameCommand> {
    state.tell(Msg::Listed(PivotSheet { tables, made: None }))
}

/// The section over `table`.
fn over(table: PivotView) -> State {
    let mut state = State::default();
    select(&mut state, "B4");
    list(&mut state, vec![table]);
    state
}

/// The one write `asked` holds.
fn write(asked: Vec<TrameCommand>) -> PivotWrite {
    match <[TrameCommand; 1]>::try_from(asked) {
        Ok([TrameCommand::Pivot { write }]) => write,
        other => panic!("one write, not {other:?}"),
    }
}

fn field(key: &str, part: PivotPart) -> PivotField {
    PivotField {
        column: id(key),
        part,
    }
}

fn held(key: &str) -> PivotFieldView {
    PivotFieldView {
        field: field(key, PivotPart::Whole),
        order: SortOrder::Ascending,
    }
}

#[test]
fn the_section_shows_over_the_table_of_the_active_cell() {
    let mut state = over(table("p"));
    assert!(state.shows());
    select(&mut state, "D4");
    assert!(!state.shows());
    // A table that is stopped answers from the cells it asks for.
    let mut stopped = table("p");
    stopped.standing = PivotStanding::Blocked {
        at: cell("D5"),
        by: PivotBlocker::FilledCell,
        needs: cells("A3:D9"),
    };
    list(&mut state, vec![stopped]);
    assert!(state.shows());
    // One that shows nothing yet answers from its corner.
    let mut empty = table("p");
    empty.standing = PivotStanding::Nowhere;
    list(&mut state, vec![empty]);
    assert!(!state.shows());
    select(&mut state, "A3");
    assert!(state.shows());
}

#[test]
fn insert_proposes_the_filled_cells_and_a_new_sheet() {
    let mut state = over(table("p"));
    select(&mut state, "H20");
    let asked = state.tell(Msg::InsertPressed);
    assert!(matches!(asked[..], [TrameCommand::RequestPivotSource]));
    state.tell(Msg::Proposed(Some(source())));
    let draft = state.draft().expect("a draft");
    assert_eq!(draft.source, "Orders!A1:C13");
    assert_eq!(draft.cell, "Orders!E1");
    assert_eq!(draft.place, Place::NewSheet);
    assert_eq!(state.grows(&sheets()), SourceGrows::Under);
    match write(state.tell(Msg::CreatePressed)) {
        PivotWrite::Make {
            source: made,
            place: PivotPlace::NewSheet(_),
        } => assert_eq!(made, source()),
        other => panic!("a table on a new sheet, not {other:?}"),
    }
    // The table comes, the draft goes, and the table is shown.
    let made = PivotSheet {
        tables: vec![table("q")],
        made: Some(id("q")),
    };
    let asked = state.tell(Msg::Listed(made));
    let corner = CellRect::cell(cell("A3"));
    assert!(matches!(asked[..], [TrameCommand::GoTo(GoTo::Cells(at))] if at == corner));
    assert!(state.draft().is_none());
}

#[test]
fn a_written_source_is_the_range_alone_and_a_wrong_one_says_so() {
    let mut state = over(table("p"));
    state.tell(Msg::InsertPressed);
    state.tell(Msg::Proposed(Some(source())));
    state.tell(Msg::SourceTyped("Nowhere!A1:B4".to_owned()));
    assert!(state.tell(Msg::CreatePressed).is_empty());
    assert_eq!(state.draft().expect("a draft").refused, Refused::Source);
    state.tell(Msg::SourceTyped("'summary 2026'!a1:b4".to_owned()));
    assert_eq!(state.draft().expect("a draft").refused, Refused::No);
    state.tell(Msg::PlacePicked(Place::Cell));
    state.tell(Msg::CellTyped("B".to_owned()));
    assert!(state.tell(Msg::CreatePressed).is_empty());
    assert_eq!(state.draft().expect("a draft").refused, Refused::Cell);
    state.tell(Msg::CellTyped("H1".to_owned()));
    match write(state.tell(Msg::CreatePressed)) {
        PivotWrite::Make {
            source,
            place: PivotPlace::At(sheet, at),
        } => {
            assert_eq!(source.sheet, id("summary"));
            assert_eq!(source.range, cells("A1:B4"));
            assert_eq!(source.grows, SourceGrows::No);
            assert_eq!((sheet, at), (id("summary"), cell("H1")));
        }
        other => panic!("a table at a cell, not {other:?}"),
    }
}

#[test]
fn the_source_of_the_open_table_changes_when_the_user_leaves_the_field() {
    let mut state = over(table("p"));
    assert_eq!(state.source(&sheets()).text, "Orders!A1:C13");
    assert!(state.tell(Msg::SourceLeft).is_empty());
    state.tell(Msg::SourceTyped("a1:c5".to_owned()));
    match write(state.tell(Msg::SourceLeft)) {
        PivotWrite::Source { source, .. } => {
            // With no sheet, the range is on the one the table reads.
            assert_eq!(source.sheet, id("orders"));
            assert_eq!(source.range, cells("A1:C5"));
        }
        other => panic!("a source, not {other:?}"),
    }
    let mut moved = table("p");
    moved.source = Some(PivotSource {
        range: cells("A1:C5"),
        ..source()
    });
    list(&mut state, vec![moved]);
    assert_eq!(state.source(&sheets()).text, "Orders!A1:C5");
    state.tell(Msg::SourceTyped("there".to_owned()));
    assert!(state.tell(Msg::SourceLeft).is_empty());
    assert_eq!(state.source(&sheets()).refused, Refused::Source);
    // Another table takes nothing of what was typed.
    list(&mut state, vec![table("q")]);
    assert_eq!(state.source(&sheets()).text, "Orders!A1:C13");
}

#[test]
fn a_field_moves_one_place_and_stops_at_the_ends() {
    let mut open = table("p");
    open.rows = vec![held("date"), held("region"), held("amount")];
    let mut state = over(open);
    let mut moved = |key: &str, way| {
        let asked = state.tell(Msg::FieldMoved(field(key, PivotPart::Whole), way));
        (!asked.is_empty()).then(|| match write(asked) {
            PivotWrite::MoveField { before, .. } => before.map(|field| field.column),
            other => panic!("a move, not {other:?}"),
        })
    };
    assert_eq!(moved("date", Way::Up), None);
    assert_eq!(moved("region", Way::Up), Some(Some(id("date"))));
    assert_eq!(moved("date", Way::Down), Some(Some(id("amount"))));
    assert_eq!(moved("region", Way::Down), Some(None));
    assert_eq!(moved("amount", Way::Down), None);
}

#[test]
fn a_figure_keeps_its_other_setting() {
    let mut open = table("p");
    open.values = vec![PivotValueView {
        id: id("v"),
        column: id("amount"),
        figure: PivotFigure::Average,
        share: PivotShare::Off,
    }];
    let mut state = over(open);
    match write(state.tell(Msg::ShareToggled(id("v")))) {
        PivotWrite::SetValue { figure, share, .. } => {
            assert_eq!((figure, share), (PivotFigure::Average, PivotShare::OfTotal));
        }
        other => panic!("a figure, not {other:?}"),
    }
}

#[test]
fn a_column_is_offered_once_and_a_date_once_for_each_part() {
    let mut open = table("p");
    open.rows = vec![held("region")];
    open.across = [PivotPart::Month, PivotPart::Quarter, PivotPart::Year]
        .map(|part| PivotFieldView {
            field: field("date", part),
            order: SortOrder::Ascending,
        })
        .into();
    let mut state = over(open.clone());
    let free = |state: &State| -> Vec<String> {
        let free = state.free_columns();
        free.into_iter().map(|column| column.title).collect()
    };
    assert_eq!(free(&state), ["Date", "Amount"]);
    let month = field("date", PivotPart::Month);
    assert_eq!(state.parts(&month), [PivotPart::Month, PivotPart::Day]);
    assert!(state.parts(&field("region", PivotPart::Whole)).is_empty());
    open.across.push(PivotFieldView {
        field: field("date", PivotPart::Day),
        order: SortOrder::Ascending,
    });
    list(&mut state, vec![open]);
    assert_eq!(free(&state), ["Amount"]);
}

#[test]
fn a_filter_asks_its_labels_and_goes_with_them() {
    let mut state = over(table("p"));
    let asks = |asked: &[TrameCommand]| match asked {
        [TrameCommand::RequestPivotLabels { id: of, column }] => {
            *of == id("p") && *column == id("region")
        }
        _ => false,
    };
    assert!(asks(&state.tell(Msg::FilterAdded(id("region")))));
    assert_eq!(state.filters(), [id("region")]);
    assert_eq!(state.unfiltered().len(), 2);
    let north = PivotLabel::Text("North".to_owned());
    state.tell(Msg::Labels(PivotLabels {
        pivot: id("p"),
        column: id("region"),
        labels: vec![PivotLabelView {
            label: north.clone(),
            text: "North".to_owned(),
            kept: LabelKept::Kept,
        }],
    }));
    match write(state.tell(Msg::LabelToggled(id("region"), north))) {
        PivotWrite::Keep { kept, .. } => assert_eq!(kept, LabelKept::LeftOut),
        other => panic!("a label, not {other:?}"),
    }
    // The labels are read again after each change of the table or its cells.
    let mut filtered = table("p");
    filtered.filtered = vec![id("region")];
    assert!(asks(&list(&mut state, vec![filtered])));
    assert!(asks(&state.tell(Msg::CellsMoved)));
    match write(state.tell(Msg::FilterRemoved(id("region")))) {
        PivotWrite::KeepAll { column, .. } => assert_eq!(column, id("region")),
        other => panic!("every label back, not {other:?}"),
    }
}

#[test]
fn another_table_takes_none_of_the_open_filters() {
    let mut state = over(table("p"));
    state.tell(Msg::FilterAdded(id("region")));
    list(&mut state, vec![table("q")]);
    assert!(state.filters().is_empty());
}

#[test]
fn a_press_with_no_table_open_writes_nothing() {
    let mut state = over(table("p"));
    select(&mut state, "Z99");
    for msg in [
        Msg::DeletePressed,
        Msg::TotalsToggled,
        Msg::EmptyPressed,
        Msg::SourceLeft,
        Msg::ValueAdded(id("amount")),
    ] {
        assert!(state.tell(msg).is_empty());
    }
}
