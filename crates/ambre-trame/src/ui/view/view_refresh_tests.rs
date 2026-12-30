//! The property of `TRAME-UI-251`: after any write of the workbook, the view
//! shows what it shows after a full refresh.
//!
//! Three members share one workbook, each with a view wired to a real Logic
//! state. One runs a command, an undo and a redo. A second one looks at the
//! same cells and a third one at another sheet, and both receive each delta.
//! After each step the three views are compared with themselves after a full
//! refresh. A view that differs kept a value the answer did not carry.
//!
//! **What is compared.** The two layers of the canvas, and what the formula
//! bar, the toolbar, the panels, the tabs and the status bar read.
//!
//! **What is left out, by name.**
//! * The marks and the counter of the find. A user steps the search again to
//!   refresh them, and the view keeps no query to ask with.
//! * The dropdown of a list cell, the filter popover and the sort dialog. Each
//!   one holds the answer it opened on, and closes at the pick.
//! * The notices: a toast tells an event, so a refresh owes none.

use super::*;
use crate::logic::gestures;
use crate::logic::test_support::name;
use crate::message::{
    BorderEdit, CellThread, CondFormatKind, CondStyle, CsvImport, FillMode, FilterKind, FilterOp,
    FindOptions, FloatingPlace, FloatingWrite, FreezeIntent, HeaderRow, LineSize, MergeLines,
    PageOrientation, PageSetupPatch, PartOver, PivotArea, PivotPlace, PivotSource, PivotTotals,
    PivotWrite, RuleSide, Separator, SheetName, SheetTab, SheetVisibility, SortKey, SortOrder,
    SourceGrows, SplitPart, SplitView, StylePatch, TabStrip, TidyAsk, TidyView, TrameImport,
    ValidationForm, ValidationKind, ValidationOnInvalid, ViewCriterion, WorkbookImport,
};
use crate::ui::data_forms::ViewList;
use crate::ui::data_tools::SelectionRules;
use crate::{Col, TrameOutcome, TrameState};
use ambre_bus::app::find::{FindQuery, FindText};
use ambre_core::id::{CondFormat, FilterView, Pivot, Sheet, Thread, User};
use ambre_core::{Authored, ConverterFamily, DeltaBytes, Doc, Payload, Point, Px, Size};
use std::cell::RefCell;

/// What the shell mirrors off the answers, as `chrome::relay` does.
#[derive(Default)]
struct Chrome {
    rules: SelectionRules,
    views: ViewList,
    threads: Vec<CellThread>,
    tabs: Vec<SheetTab>,
    hidden: Vec<SheetTab>,
    setup: String,
    toolbar: String,
    band: String,
    history: String,
    locale: String,
    /// The selection and the sheet the panel last asked its rules and its
    /// views for.
    asked: (String, Option<Id<Sheet>>),
}

/// The two layers of the canvas, as the last paint of each left them. The host
/// paints a layer again only when the plan of the frame says so. A change the
/// view never marked dirty therefore stays off the screen.
#[derive(Default)]
struct Screen {
    cells: String,
    overlay: String,
    host: Host,
}

/// Whether the host paints what a plan names.
#[derive(Default, PartialEq)]
enum Host {
    #[default]
    Paints,
    /// A refresh paints once, at its end, so the frames before it would only
    /// cost time.
    Waits,
}

/// One member: a view, its Logic state, and the chrome around the canvas.
struct Member {
    rig: Rig,
    state: TrameState,
    chrome: Chrome,
    /// The host keeps one text cache for the life of the view, so a stale
    /// entry shows here as it does on screen.
    cache: TextCache,
    fonts: Rc<RefCell<FontContext>>,
    screen: Screen,
    /// The writes this member ran, as [`kind_of`] names them.
    ran: Vec<Case>,
}

/// The ids of the shared workbook a command names.
#[derive(Clone)]
struct Ids {
    /// Who wrote the workbook.
    user: Id<User>,
    data: Id<Sheet>,
    /// The sheet whose cells read `data`.
    other: Id<Sheet>,
    thread: Id<Thread>,
    /// The first reply of the thread, which `user` wrote.
    reply: crate::message::ReplyId,
    format: Id<CondFormat>,
    /// A format that draws after `format`, over the same cells.
    later_format: Id<CondFormat>,
    view: Id<FilterView>,
    /// A table under the cells of `data`, which it reads.
    pivot: Id<Pivot>,
}

/// What a surface shows, by the name a failure prints.
type Shown = Vec<(&'static str, String)>;

/// What the member has selected when the write lands.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Focus {
    /// B2, which holds the comment.
    Cell,
    /// A1:C3, whose totals the status bar shows.
    Range,
    /// The whole column B.
    Column,
}

const NOW: Instant<Authored> = Instant::<Authored>::new(0);

fn put(row: u32, col: u32, text: &str) -> (CellPos, String) {
    (at(row, col), text.to_owned())
}

fn values(kept: &[&str]) -> FilterKind {
    FilterKind::Values(kept.iter().map(|&v| v.to_owned()).collect())
}

fn red() -> CondStyle {
    CondStyle {
        bg: Some(ambre_core::Rgb::from_bits(0x00ff_0000)),
        fg: None,
        bold: ambre_core::Weight::Regular,
    }
}

fn activate(state: &mut TrameState, sheet: &Id<Sheet>) {
    state.handle_command(TrameCommand::ActivateSheet {
        sheet_id: sheet.clone(),
    });
}

/// The tabs of the workbook, as the strip reads them.
fn tabs(state: &TrameState) -> Vec<Id<Sheet>> {
    state
        .whole_state()
        .into_iter()
        .find_map(|e| match e {
            TrameEvent::SheetList { sheets, .. } => {
                Some(sheets.into_iter().map(|tab| tab.id).collect())
            }
            _ => None,
        })
        .expect("the whole state lists the sheets")
}

/// A workbook with one of each thing a command can name.
fn workbook() -> (TrameState, Ids) {
    let mut st = TrameState::new();
    let user = Id::<User>::mint();
    st.set_user_id(user);
    let mut cells = Vec::new();
    for row in 0..5u32 {
        for col in 0..3u32 {
            cells.push(put(row, col, &format!("{}", 120 - row * 3 - col)));
        }
        cells.push(put(row, 3, &format!("=A{0}+B{0}", row + 1)));
    }
    cells.push(put(6, 0, "word"));
    cells.push(put(6, 1, "=SUM(A1:A5)"));
    cells.push(put(6, 2, "=SUM(Total)"));
    // A value far off grows the sheet, so a write inside it creates no line.
    // The commit that creates one stays out of the history by design.
    cells.push(put(19, 9, "end"));
    st.handle_command(TrameCommand::SetCellsBatch { cells });
    let data = tabs(&st).remove(0);
    // A row sized by hand, for the write that gives it back to its text.
    st.handle_command(TrameCommand::ResizeRow {
        version: ambre_core::Seq::ZERO,
        sheet_id: data.clone(),
        row: ROW_4,
        height: Px::<Doc>::new(44.0),
    });
    for name in ["Other", "Third"] {
        st.handle_command(TrameCommand::CreateSheet {
            name: SheetName::new(name).expect("a sheet name"),
        });
    }
    st.handle_command(TrameCommand::RenameSheet {
        sheet_id: data.clone(),
        name: SheetName::new("Data").expect("a sheet name"),
    });
    let order = tabs(&st);
    st.handle_command(TrameCommand::SetSheetVisibility {
        sheet_id: order[2].clone(),
        visibility: SheetVisibility::Hidden,
    });
    let other = order[1].clone();
    activate(&mut st, &other);
    st.handle_command(TrameCommand::SetCellsBatch {
        cells: vec![
            put(0, 0, "=Data!A1"),
            put(0, 1, "=SUM(Data!A1:C5)"),
            put(1, 1, "own"),
        ],
    });
    activate(&mut st, &data);
    st.merge_rect(rect(0, 5, 1, 6));
    st.validate(
        rect(0, 0, 2, 1),
        ValidationKind::List(vec!["1".to_owned(), "2".to_owned()]),
        ValidationOnInvalid::Warn,
        "pick".to_owned(),
    );
    let pivot = pivot_under(&mut st, &data);
    st.handle_command(gestures::select(rect(1, 1, 1, 1)));
    let mut out = Vec::new();
    for cmd in [
        TrameCommand::AddCondFormat {
            sheet_id: data.clone(),
            range: rect(0, 0, 4, 2),
            rule: CondFormatKind::GreaterThan("115".to_owned()),
            style: red(),
        },
        TrameCommand::AddCondFormat {
            sheet_id: data.clone(),
            range: rect(0, 0, 4, 2),
            rule: CondFormatKind::GreaterThan("115".to_owned()),
            style: CondStyle {
                bg: Some(ambre_core::Rgb::from_bits(0x00_00_ff)),
                ..red()
            },
        },
        TrameCommand::SaveFilterView {
            name: "Mine".to_owned(),
            sheet_id: data.clone(),
            criterion: Some(ViewCriterion {
                col: COL_1,
                kind: values(&["119", "116"]),
            }),
        },
        TrameCommand::AddComment {
            text: "why".to_owned(),
            now: NOW,
        },
        TrameCommand::RequestDataRules {
            scope: Default::default(),
        },
        // It hides the row 4, below what a focus selects.
        gestures::select(rect(0, 2, 0, 2)),
        TrameCommand::ApplyFilterToActiveColumn {
            kind: FilterKind::Condition {
                op: FilterOp::Ne,
                value: "109".to_owned(),
            },
        },
        // The first undo of a case that writes no history takes this back.
        gestures::write(ROW_1, COL_0, "33"),
    ] {
        out.extend(st.handle_command(cmd).display);
    }
    let thread = out.iter().find_map(|e| match e {
        TrameEvent::SheetComments(threads) => {
            threads.first().map(|t| (t.id.clone(), t.replies[0].id))
        }
        _ => None,
    });
    let formats = out.iter().rev().find_map(|e| match e {
        TrameEvent::DataRules { cond_formats, .. } => match cond_formats.as_slice() {
            [first, later] => Some([first.id.clone(), later.id.clone()]),
            _ => None,
        },
        _ => None,
    });
    let [format, later_format] = formats.expect("the formats are stored");
    let view = out.iter().find_map(|e| match e {
        TrameEvent::FilterViewSaved { view_id } => Some(view_id.clone()),
        _ => None,
    });
    let (thread, reply) = thread.expect("the thread is open");
    let ids = Ids {
        user,
        data,
        other,
        thread,
        reply,
        format,
        later_format,
        view: view.expect("the view is saved"),
        pivot,
    };
    (st, ids)
}

/// A table of the first cells of `data`, which groups their first column and
/// sums their second one.
fn pivot_under(state: &mut TrameState, data: &Id<Sheet>) -> Id<Pivot> {
    let made = state.handle_command(TrameCommand::Pivot {
        write: PivotWrite::Make {
            source: PivotSource {
                sheet: data.clone(),
                range: rect(0, 0, 4, 2),
                grows: SourceGrows::No,
            },
            place: PivotPlace::At(data.clone(), at(8, 5)),
        },
    });
    let table = made.display.into_iter().find_map(|event| match event {
        TrameEvent::Pivots(sheet) => sheet.tables.into_iter().next(),
        _ => None,
    });
    let table = table.expect("the table is made");
    for write in [
        PivotWrite::AddField {
            id: table.id.clone(),
            column: table.columns[0].id.clone(),
            area: PivotArea::Rows,
        },
        PivotWrite::AddValue {
            id: table.id.clone(),
            column: table.columns[1].id.clone(),
        },
    ] {
        state.handle_command(TrameCommand::Pivot { write });
    }
    table.id
}

/// The workbook as another member opens it. The Logic thread admits the
/// signer of each delta it accepts, and a reply shows under a known author
/// alone (`AUTHOR-039`).
fn opened_from(state: &TrameState, ids: &Ids) -> TrameState {
    let mut far = TrameState::new();
    far.set_user_id(Id::<User>::mint());
    far.admit_signer(
        ambre_core::PeerId::new(state.crdt().peer_id()),
        Some(ids.user),
        ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]),
    );
    far.import_snapshot(&state.export_snapshot())
        .expect("the other member opens the workbook");
    far
}

impl Member {
    /// A member on `sheet`, settled on `state`.
    fn opening(
        state: TrameState,
        sheet: &Id<Sheet>,
        focus: Focus,
        fonts: &Rc<RefCell<FontContext>>,
    ) -> Self {
        let mut member = Self {
            rig: Rig::new(),
            state,
            chrome: Chrome::default(),
            cache: TextCache::new(),
            fonts: Rc::clone(fonts),
            screen: Screen::default(),
            ran: Vec::new(),
        };
        // Room for the eight rows and columns the workbook fills. The work of
        // a frame grows with the window, and nothing is shown past them.
        member.rig.view.resize(ambre_core::Size::new(
            Px::<ambre_core::CanvasCss>::new(800),
            Px::<ambre_core::CanvasCss>::new(240),
        ));
        let out = member.state.handle_command(TrameCommand::ActivateSheet {
            sheet_id: sheet.clone(),
        });
        member.absorb(out);
        let view = &mut member.rig.view;
        match focus {
            Focus::Cell => view.state.select_rect(rect(1, 1, 1, 1)),
            Focus::Range => view.state.select_rect(rect(0, 0, 2, 2)),
            Focus::Column => {
                use crate::ui::grid::{AxisPos, Selection};
                view.state.selection = Selection::axis(AxisPos::Col(COL_1), AxisPos::Col(COL_1));
            }
        }
        let selected = view.set_active_cmd();
        let _ = view.send_command_lossless(selected);
        member.settle();
        member.refresh();
        member
    }

    /// Hand one outcome to the view and the chrome. Answers its delta.
    fn absorb(&mut self, out: TrameOutcome) -> Option<Payload<DeltaBytes>> {
        for ev in out.display {
            self.hear(ev);
        }
        self.frame();
        out.update
    }

    fn hear(&mut self, ev: TrameEvent) {
        let chrome = &mut self.chrome;
        chrome.rules.absorb(&ev);
        chrome.views.absorb(&ev);
        match &ev {
            TrameEvent::SheetComments(threads) => chrome.threads.clone_from(threads),
            TrameEvent::SheetList {
                sheets,
                hidden,
                page,
                frozen,
                ..
            } => {
                chrome.tabs.clone_from(sheets);
                chrome.hidden.clone_from(hidden);
                chrome.setup = format!("{page:?} {frozen:?}");
            }
            // The arrow of a list is the grid's, and its overlay draws it.
            TrameEvent::StyleApplied {
                style,
                bold,
                italic,
                merged,
                numeric,
                link,
                list: _,
            } => {
                let link = link.as_ref().map(|l| l.as_str().to_owned());
                chrome.toolbar =
                    format!("{style:?} {bold:?} {italic:?} {merged:?} {numeric:?} {link:?}");
            }
            TrameEvent::SelectionStats { count, numbers } => {
                chrome.band = format!("{count:?} {numbers:?}");
            }
            TrameEvent::UndoState { undo, redo } => {
                chrome.history = format!("undo {undo:?}, redo {redo:?}");
            }
            TrameEvent::LocaleState { document, reader } => {
                chrome.locale = format!("{document:?} {reader:?}");
            }
            _ => {}
        }
        let sent = self.rig.from_logic.try_send(UiEvent::Viewport {
            document_id: Id::<Document>::mint(),
            event: ev,
        });
        assert!(sent.is_ok(), "the view's inbound channel is open");
    }

    /// Run one frame as the host does: drain, plan, then paint the layers the
    /// plan names.
    fn frame(&mut self) {
        let view = &mut self.rig.view;
        view.update();
        let plan = view.plan_repaint(self.rig.clock.now(), ambre_canvas::HudTick::Idle);
        if self.screen.host == Host::Waits {
            return;
        }
        let fonts = &mut *self.fonts.borrow_mut();
        if !matches!(plan.content, ambre_canvas::ContentRepaint::Reuse) {
            let mut ops = RecordingSurface::keeping_paths();
            view.paint_content(&mut ops, fonts, &mut self.cache, None);
            self.screen.cells = format!("{:?} {:?}", ops.ops(), ops.filled_paths());
        }
        if plan.overlay == ambre_canvas::LayerRepaint::Redraw {
            let mut ops = RecordingSurface::keeping_paths();
            view.paint_overlay(&mut ops, fonts, &mut self.cache, &FrameStats::default());
            self.screen.overlay = format!("{:?} {:?}", ops.ops(), ops.filled_paths());
        }
    }

    /// What the effects of the panel ask: the rules of a new selection, and
    /// the views of a new sheet (`TRAME-UI-233`).
    fn panel_asks(&mut self) -> Vec<TrameCommand> {
        let view = &self.rig.view;
        let selection = format!("{:?}", view.selection_ref());
        let sheet = view.state.active_sheet.clone();
        let mut asks = Vec::new();
        if self.chrome.asked.0 != selection {
            self.chrome.asked.0 = selection;
            asks.push(TrameCommand::RequestDataRules {
                scope: self.chrome.rules.scope,
            });
        }
        if self.chrome.asked.1.as_ref() != Some(&sheet) {
            self.chrome.asked.1 = Some(sheet.clone());
            asks.push(TrameCommand::RequestFilterViews { sheet_id: sheet });
        }
        asks
    }

    /// Run the frames of the host until nothing more is asked. The deltas come
    /// back in order, for the other members.
    fn settle(&mut self) -> Vec<Payload<DeltaBytes>> {
        let mut deltas = Vec::new();
        for _ in 0..12 {
            self.frame();
            let mut sent = self.rig.sent();
            sent.extend(self.panel_asks());
            if sent.is_empty() && !self.state.has_pending_work() {
                return deltas;
            }
            for cmd in sent {
                deltas.extend(self.run(cmd));
            }
            while self.state.has_pending_work() {
                let out = self.state.resume();
                deltas.extend(self.absorb(out));
            }
        }
        panic!("the view never settles");
    }

    /// Run one command in the Logic state, and hand its answer over.
    fn run(&mut self, cmd: TrameCommand) -> Option<Payload<DeltaBytes>> {
        let named = format!("{cmd:?}");
        let writes = cmd.is_mutating();
        let kind = kind_of(&cmd);
        assert_eq!(
            writes,
            !matches!(kind, Kind::Reads),
            "{named} is classed as the role gate reads it"
        );
        if let Kind::Writes(write) = kind {
            self.ran.push(write);
        }
        let out = match cmd.converter_family() {
            Some(family) => self.state.convert_in_place(cmd, &converter(family)),
            None => self.state.handle_command(cmd),
        };
        assert!(
            writes || out.update.is_none(),
            "{named} is classed as a read, and it wrote"
        );
        self.absorb(out)
    }

    /// Ask for everything again. The workbook comes whole, as a view that lost
    /// an event takes it (`BUS-042`). Each panel sends its request again.
    fn refresh(&mut self) {
        self.screen.host = Host::Waits;
        for ev in self.state.whole_state() {
            self.hear(ev);
        }
        self.chrome.asked = Default::default();
        self.chrome.band.clear();
        self.rig.view.refresh_selection_stats();
        let same_reader = TrameCommand::SetReaderLocale {
            reader: Default::default(),
        };
        assert!(self.run(same_reader).is_none(), "a reader's half is local");
        self.cache = TextCache::new();
        assert!(self.settle().is_empty(), "a refresh writes nothing");
        self.screen.host = Host::Paints;
        self.rig.view.needs_full = true;
        self.rig.view.edit_dirty = true;
        self.frame();
    }

    /// Every surface, in plain text. `Debug` hides what a user typed, so the
    /// texts are written beside it.
    fn shown(&self) -> Shown {
        let view = &self.rig.view;
        let grid = &view.state;
        let mut cells: Vec<_> = grid
            .cell_cache
            .iter()
            // A blank cell off the screen is asked for as it scrolls in.
            .filter(|(_, c)| !c.text.is_empty() || !c.raw.is_empty())
            .map(|(at, c)| (at.row, at.col, &c.text, c.raw.as_str()))
            .collect();
        cells.sort_unstable();
        let names = |tabs: &[SheetTab]| {
            tabs.iter()
                .map(|t| (t.id.clone(), t.name.as_str().to_owned()))
                .collect::<Vec<_>>()
        };
        let chrome = &self.chrome;
        let replies: Vec<_> = chrome
            .threads
            .iter()
            .flat_map(|t| t.replies.iter().map(|r| &r.text))
            .collect();
        let views: Vec<_> = chrome.views.views.iter().map(|v| &v.name).collect();
        // The view clears the band on a single cell.
        let band = if grid.selection.is_multi() {
            chrome.band.as_str()
        } else {
            ""
        };
        vec![
            ("grid", self.screen.cells.clone()),
            ("grid overlay", self.screen.overlay.clone()),
            ("cell texts", format!("{cells:?}")),
            (
                "formula bar",
                format!("{} {}", view.formula.reference, view.formula.text),
            ),
            ("selection", format!("{:?}", view.selection_ref())),
            ("toolbar", chrome.toolbar.clone()),
            ("status bar", band.to_owned()),
            (
                "tabs",
                format!(
                    "{:?} {:?} {:?}",
                    grid.active_sheet,
                    names(&chrome.tabs),
                    names(&chrome.hidden)
                ),
            ),
            ("sheet section", chrome.setup.clone()),
            ("data rules", format!("{:?}", chrome.rules)),
            ("filter views", format!("{:?} {views:?}", chrome.views)),
            ("filter mark", format!("{:?}", grid.filtered_col)),
            ("comments", format!("{:?} {replies:?}", chrome.threads)),
            ("locale", chrome.locale.clone()),
            ("undo and redo", chrome.history.clone()),
        ]
    }

    /// Compare the view with itself after a full refresh, and answer what the
    /// refreshed one shows. `stale` collects what differs.
    fn check(&mut self, at: &str, stale: &mut Vec<String>) -> Shown {
        let answered = self.shown();
        self.refresh();
        let refreshed = self.shown();
        for ((name, was), (_, now)) in answered.iter().zip(&refreshed) {
            if was != now {
                stale.push(format!("{at}: {name} is stale\n    {}", parted(was, now)));
            }
        }
        refreshed
    }

    /// Do what the user does.
    fn act(&mut self, act: Act) -> Vec<Payload<DeltaBytes>> {
        let mut deltas: Vec<_> = match act {
            Act::Send(cmd) => self.run(cmd).into_iter().collect(),
            Act::Type(text) => {
                assert!(self.rig.type_text(text), "the cell takes the text");
                assert!(self.rig.key(Key::Enter), "Enter commits it");
                Vec::new()
            }
            Act::Fill(text) => {
                assert!(self.rig.type_text(text), "the cell takes the text");
                self.rig.chord(Key::Enter, ModifierKeys::PRIMARY);
                Vec::new()
            }
        };
        deltas.extend(self.settle());
        deltas
    }

    /// Take the deltas of a member.
    fn receive(&mut self, deltas: &[Payload<DeltaBytes>]) {
        for delta in deltas {
            for ev in self.state.apply_remote(delta) {
                self.hear(ev);
            }
            assert!(self.settle().is_empty(), "a peer's delta is not sent back");
        }
    }
}

fn converter(family: ConverterFamily) -> ambre_convert::Converter {
    ambre_convert::Converter::load(family, &Payload::new(Vec::new()))
        .expect("the host links the engine")
}

/// Where two texts part, with a little of each.
fn parted(was: &str, now: &str) -> String {
    let at = was
        .chars()
        .zip(now.chars())
        .take_while(|(a, b)| a == b)
        .count();
    let cut = |s: &str| {
        s.chars()
            .skip(at.saturating_sub(60))
            .take(160)
            .collect::<String>()
    };
    format!("shows    {}\n    refresh  {}", cut(was), cut(now))
}

/// How the user does a write: a command a surface sends, or keys on the grid.
enum Act {
    Send(TrameCommand),
    Type(&'static str),
    /// Types into the cell, and fills the selection with it.
    Fill(&'static str),
}

/// Whether a command writes the workbook, and which case covers it.
enum Kind {
    Writes(Case),
    /// The role gate counts the command as a write, and it changes nothing.
    /// The reason stands beside its arm in [`kind_of`].
    Idle,
    /// The command writes nothing, so no answer can leave the view behind.
    Reads,
}

/// Declares the write commands, each with the case that covers it. A name
/// cannot exist without its case, nor a case without its place in `ALL`.
macro_rules! writes {
    ($ids:ident; $($name:ident => $case:expr,)+) => {
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Case { $($name,)+ }
        impl Case {
            const ALL: &'static [Self] = &[$(Self::$name,)+];
            /// What the user does, over the shared workbook.
            fn case($ids: &Ids, write: Self) -> Act {
                match write { $(Self::$name => Act::from($case),)+ }
            }
        }
    };
}

impl From<TrameCommand> for Act {
    fn from(cmd: TrameCommand) -> Self {
        Self::Send(cmd)
    }
}

fn query(text: &str) -> Option<FindQuery<FindOptions>> {
    Some(FindQuery::new(
        FindText::new(text.to_owned()).expect("a query"),
        FindOptions::default(),
    ))
}

fn key(col: u32) -> SortKey {
    SortKey {
        col: Len::<Col>::new(col),
        order: SortOrder::Ascending,
    }
}

/// What a copy of C1:D2 puts in the clipboard.
fn copied() -> crate::ClipboardPayload {
    let (mut st, _) = workbook();
    st.handle_command(TrameCommand::SetActiveCell {
        row: ROW_0,
        col: COL_2,
        corner_row: ROW_1,
        corner_col: Pos::<Col>::new(3),
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
    st.handle_command(TrameCommand::CopyRange(ambre_bus::CopyTicket::FIRST))
        .display
        .into_iter()
        .find_map(|e| match e {
            TrameEvent::Clipboard(_, payload) => Some(payload),
            _ => None,
        })
        .expect("a copy answers its payload")
}

/// The workbook as an Excel file.
fn excel_file() -> Payload<ambre_client_core::FileBytes> {
    let (mut st, _) = workbook();
    st.convert_in_place(
        TrameCommand::Interop(ambre_bus::interop::InteropRequest::Export(
            crate::message::TrameExport::Xlsx,
        )),
        &converter(ConverterFamily::Office),
    )
    .display
    .into_iter()
    .find_map(|e| match e {
        TrameEvent::Interop(ambre_bus::interop::InteropAnswer::ExportReady { file, .. }) => {
            Some(file.data.clone())
        }
        _ => None,
    })
    .expect("the export answers its file")
}

writes! { ids;
    CommitCellEdit => Act::Type("72"),
    FillCellEdit => Act::Fill("74"),
    SetCellsBatch => TrameCommand::SetCellsBatch {
        cells: vec![put(0, 0, "73"), put(1, 1, "=A1*2")],
    },
    SetCellStyle => TrameCommand::SetCellStyle {
        patch: StylePatch {
            bold: Some(ambre_core::Weight::Bold),
            border: Some(BorderEdit {
                preset: crate::message::BorderPreset::All,
                ..BorderEdit::default()
            }),
            ..StylePatch::default()
        },
    },
    ToggleCellStyle => TrameCommand::ToggleCellStyle {
        toggle: crate::message::StyleToggle::Bold,
    },
    SetCellLink => TrameCommand::SetCellLink {
        link: Some(ambre_core::LinkUrl::new("https://example.com".to_owned())),
    },
    ClearSelection => TrameCommand::ClearSelection,
    MoveRow => TrameCommand::MoveRow { from: ROW_1, to: ROW_4 },
    MoveColumn => TrameCommand::MoveColumn { from: COL_1, to: COL_0 },
    ResizeCol => TrameCommand::ResizeCol {
        version: ambre_core::Seq::ZERO,
        sheet_id: ids.data.clone(),
        col: COL_1,
        width: Px::<Doc>::new(180.0),
    },
    ResizeRow => TrameCommand::ResizeRow {
        version: ambre_core::Seq::ZERO,
        sheet_id: ids.data.clone(),
        row: ROW_1,
        height: Px::<Doc>::new(60.0),
    },
    FitRow => TrameCommand::FitRow { sheet_id: ids.data.clone(), row: ROW_4 },
    InsertRowAbove => TrameCommand::InsertRowAbove,
    InsertRowBelow => TrameCommand::InsertRowBelow,
    InsertColLeft => TrameCommand::InsertColLeft,
    InsertColRight => TrameCommand::InsertColRight,
    DeleteSelectedRows => TrameCommand::DeleteSelectedRows,
    DeleteSelectedCols => TrameCommand::DeleteSelectedCols,
    MergeSelection => TrameCommand::MergeSelection,
    MergeSelectionLines => TrameCommand::MergeSelectionLines { lines: MergeLines::Rows },
    SizeSelection => TrameCommand::SizeSelection {
        size: LineSize::RowHeight(Px::<Doc>::new(48.0)),
    },
    UnmergeActive => TrameCommand::UnmergeActive,
    SortSelectionAsc => TrameCommand::SortSelectionAsc,
    SortSelectionDesc => TrameCommand::SortSelectionDesc,
    SortSheetAsc => TrameCommand::SortSheetAsc,
    SortSheetDesc => TrameCommand::SortSheetDesc,
    SortSelectionMulti => TrameCommand::SortSelectionMulti {
        sort_keys: vec![key(0)],
        header: HeaderRow::Absent,
    },
    ApplyFilterToActiveColumn => TrameCommand::ApplyFilterToActiveColumn {
        kind: values(&["116", "113", "110"]),
    },
    ClearActiveFilter => TrameCommand::ClearActiveFilter,
    PasteRange => TrameCommand::PasteRange {
        target_row: ROW_1,
        target_col: COL_1,
        payload: copied(),
    },
    PastePart => TrameCommand::PastePart {
        part: ambre_core::CellsPart::Turned,
        target: CellPos::new(ROW_1, COL_1),
        payload: copied(),
    },
    PasteCut => TrameCommand::PasteCut {
        ticket: ambre_bus::CopyTicket::FIRST,
        target: CellPos::new(ROW_1, COL_1),
        payload: copied(),
    },
    FillRange => TrameCommand::FillRange {
        sheet_id: ids.data.clone(),
        src: rect(0, 0, 0, 1),
        dest: rect(0, 0, 2, 1),
        mode: FillMode::Auto,
    },
    ReplaceAll => TrameCommand::ReplaceAll {
        query: query("11"),
        replacement: "61".to_owned(),
    },
    ReplaceOne => TrameCommand::ReplaceOne {
        query: query("1"),
        replacement: "61".to_owned(),
    },
    Undo => TrameCommand::Undo,
    Redo => TrameCommand::Redo,
    DefineName => TrameCommand::DefineName {
        name: name("Total"),
        reference: "Data!A1:A5".to_owned(),
    },
    RenameName => TrameCommand::RenameName {
        from: name("Total"),
        to: name("Sum"),
    },
    DeleteName => TrameCommand::DeleteName { name: name("Total") },
    AddChart => TrameCommand::Floating {
        sheet_id: ids.data.clone(),
        write: FloatingWrite::AddChart {
            range: CellRect::spanning(at(0, 0), at(2, 2)),
            place: FloatingPlace {
                cell: at(1, 1),
                inset: Point::new(Px::<Doc>::ZERO, Px::<Doc>::ZERO),
                size: Size::new(Px::<Doc>::new(300.0), Px::<Doc>::new(200.0)),
            },
        },
    },
    SetPivot => TrameCommand::Pivot {
        write: PivotWrite::Totals {
            id: ids.pivot.clone(),
            totals: PivotTotals::Hidden,
        },
    },
    Tidy => TrameCommand::Tidy { seen: Box::new(TidyView::Split(split_of(&ids.data))) },
    CreateSheet => TrameCommand::CreateSheet {
        name: SheetName::new("New").expect("a sheet name"),
    },
    RenameSheet => TrameCommand::RenameSheet {
        sheet_id: ids.data.clone(),
        name: SheetName::new("Renamed").expect("a sheet name"),
    },
    SetDocumentLocale => TrameCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::from_register(Some("fr-FR")),
    },
    SetPageSetup => TrameCommand::SetPageSetup {
        sheet_id: None,
        patch: PageSetupPatch {
            orientation: Some(PageOrientation::Landscape),
            ..PageSetupPatch::default()
        },
    },
    Freeze => TrameCommand::Freeze(FreezeIntent::RowsThroughActive),
    MoveSheet => TrameCommand::MoveSheet {
        sheet_id: ids.data.clone(),
        to_index: Pos::<TabStrip>::new(1),
    },
    DeleteSheet => TrameCommand::DeleteSheet { sheet_id: ids.data.clone() },
    SetSheetVisibility => TrameCommand::SetSheetVisibility {
        sheet_id: ids.other.clone(),
        visibility: SheetVisibility::Hidden,
    },
    ImportCsv => TrameCommand::import_csv(CsvImport {
        data: b"91,92\n93,94\n".to_vec().into(),
        delimiter: None,
        header: HeaderRow::Absent,
        target_sheet_id: Some(ids.data.clone()),
        start_row: ROW_0,
        start_col: COL_0,
    }),
    ImportWorkbook => TrameCommand::Interop(ambre_bus::interop::InteropRequest::Import(
        TrameImport::Xlsx(WorkbookImport { data: excel_file() }),
    )),
    SaveFilterView => TrameCommand::SaveFilterView {
        name: "Second".to_owned(),
        sheet_id: ids.data.clone(),
        criterion: None,
    },
    RenameFilterView => TrameCommand::RenameFilterView {
        view_id: ids.view.clone(),
        name: "Yours".to_owned(),
    },
    DeleteFilterView => TrameCommand::DeleteFilterView { view_id: ids.view.clone() },
    AddCondFormat => TrameCommand::AddCondFormat {
        sheet_id: ids.data.clone(),
        range: rect(0, 1, 4, 1),
        rule: CondFormatKind::LessThan("117".to_owned()),
        style: red(),
    },
    UpdateCondFormat => TrameCommand::UpdateCondFormat {
        sheet_id: ids.data.clone(),
        id: ids.format.clone(),
        range: rect(0, 0, 4, 2),
        rule: CondFormatKind::LessThan("117".to_owned()),
        style: red(),
    },
    MoveCondFormat => TrameCommand::MoveCondFormat {
        sheet_id: ids.data.clone(),
        id: ids.format.clone(),
        side: RuleSide::After,
        other: ids.later_format.clone(),
    },
    RemoveCondFormat => TrameCommand::RemoveCondFormat {
        sheet_id: ids.data.clone(),
        id: ids.format.clone(),
    },
    WriteValidation => TrameCommand::WriteValidation {
        form: ValidationForm {
            kind: crate::message::RuleKind::Number,
            first: "1".to_owned(),
            second: "9".to_owned(),
            on_invalid: ValidationOnInvalid::Warn,
            message: String::new(),
        },
    },
    RemoveValidation => TrameCommand::RemoveValidation {
        sheet_id: ids.data.clone(),
        range: rect(0, 0, 2, 1),
    },
    AddComment => TrameCommand::AddComment { text: "here".to_owned(), now: NOW },
    ReplyComment => TrameCommand::ReplyComment {
        thread: ids.thread.clone(),
        text: "because".to_owned(),
        now: NOW,
    },
    EditReply => TrameCommand::EditReply {
        thread: ids.thread.clone(),
        reply: ids.reply,
        text: "corrected".to_owned(),
        now: NOW,
    },
    SetCommentState => TrameCommand::SetCommentState {
        thread: ids.thread.clone(),
        state: ambre_core::ThreadState::Resolved,
    },
    DeleteComment => TrameCommand::DeleteComment { thread: ids.thread.clone() },
}

/// What the workbook needs before `write` can land.
fn ground(write: Case) -> Vec<TrameCommand> {
    // A merge refuses to cover a value, so one alone is left in A1:C5.
    let room = TrameCommand::SetCellsBatch {
        cells: (0..15)
            .map(|n| put(n / 3, n % 3, if n == 0 { "120" } else { "" }))
            .chain([put(6, 1, "")])
            .collect(),
    };
    match write {
        Case::MergeSelection | Case::MergeSelectionLines => vec![room],
        Case::UnmergeActive => std::iter::once(room)
            .chain(gestures::merge(rect(0, 0, 2, 2)))
            .collect(),
        Case::RenameName | Case::DeleteName => vec![TrameCommand::DefineName {
            name: name("Total"),
            reference: "Data!A1:A5".to_owned(),
        }],
        Case::Tidy => vec![
            TrameCommand::SetCellsBatch {
                cells: vec![put(8, 0, "a,b")],
            },
            TrameCommand::TryTidy(TidyAsk::Split {
                range: Some(rect(8, 0, 8, 0)),
                separator: Some(Separator::Comma),
            }),
        ],
        _ => Vec::new(),
    }
}

/// The split of `a,b`, which stands in A9 of `data`.
fn split_of(data: &Id<Sheet>) -> SplitView {
    let part = |col, text: &str| SplitPart {
        at: at(8, col),
        text: text.to_owned(),
        over: PartOver::Free,
    };
    SplitView {
        sheet: data.clone(),
        range: rect(8, 0, 8, 0),
        separator: Separator::Comma,
        parts: vec![part(0, "a"), part(1, "b")],
    }
}

/// The class of a command. No wildcard: a new variant does not build until it
/// names its case, or stands among the commands that write nothing.
fn kind_of(cmd: &TrameCommand) -> Kind {
    use TrameCommand as C;
    use ambre_bus::interop::InteropRequest::{Export, Import};
    Kind::Writes(match cmd {
        C::CommitCellEdit { .. } => Case::CommitCellEdit,
        C::FillCellEdit { .. } => Case::FillCellEdit,
        C::SetCellsBatch { .. } => Case::SetCellsBatch,
        C::ClearSelection => Case::ClearSelection,
        C::SetCellStyle { .. } => Case::SetCellStyle,
        C::ToggleCellStyle { .. } => Case::ToggleCellStyle,
        C::SetCellLink { .. } => Case::SetCellLink,
        C::MoveRow { .. } => Case::MoveRow,
        C::MoveColumn { .. } => Case::MoveColumn,
        C::ResizeCol { .. } => Case::ResizeCol,
        C::ResizeRow { .. } => Case::ResizeRow,
        C::FitRow { .. } => Case::FitRow,
        C::InsertRowAbove => Case::InsertRowAbove,
        C::InsertRowBelow => Case::InsertRowBelow,
        C::InsertColLeft => Case::InsertColLeft,
        C::InsertColRight => Case::InsertColRight,
        C::DeleteSelectedRows => Case::DeleteSelectedRows,
        C::DeleteSelectedCols => Case::DeleteSelectedCols,
        C::MergeSelection => Case::MergeSelection,
        C::MergeSelectionLines { .. } => Case::MergeSelectionLines,
        C::SizeSelection { .. } => Case::SizeSelection,
        C::UnmergeActive => Case::UnmergeActive,
        C::SortSelectionAsc => Case::SortSelectionAsc,
        C::SortSelectionDesc => Case::SortSelectionDesc,
        C::SortSheetAsc => Case::SortSheetAsc,
        C::SortSheetDesc => Case::SortSheetDesc,
        C::SortSelectionMulti { .. } => Case::SortSelectionMulti,
        C::ApplyFilterToActiveColumn { .. } => Case::ApplyFilterToActiveColumn,
        C::ClearActiveFilter => Case::ClearActiveFilter,
        C::PasteRange { .. } => Case::PasteRange,
        C::PastePart { .. } => Case::PastePart,
        C::PasteCut { .. } => Case::PasteCut,
        C::FillRange { .. } => Case::FillRange,
        C::ReplaceAll { .. } => Case::ReplaceAll,
        C::ReplaceOne { .. } => Case::ReplaceOne,
        C::Undo => Case::Undo,
        C::Redo => Case::Redo,
        C::DefineName { .. } => Case::DefineName,
        C::RenameName { .. } => Case::RenameName,
        C::DeleteName { .. } => Case::DeleteName,
        C::CreateSheet { .. } => Case::CreateSheet,
        C::RenameSheet { .. } => Case::RenameSheet,
        // The seed of a new document writes the same register.
        C::SetDocumentLocale { .. } | C::SeedDocumentLocale { .. } => Case::SetDocumentLocale,
        C::SetPageSetup { .. } => Case::SetPageSetup,
        C::Freeze(_) => Case::Freeze,
        C::MoveSheet { .. } => Case::MoveSheet,
        C::DeleteSheet { .. } => Case::DeleteSheet,
        C::SetSheetVisibility { .. } => Case::SetSheetVisibility,
        C::Interop(Import(TrameImport::Csv(_))) => Case::ImportCsv,
        // An OpenDocument file lands as the same workbook would.
        C::Interop(Import(TrameImport::Xlsx(_) | TrameImport::Ods(_))) => Case::ImportWorkbook,
        C::SaveFilterView { .. } => Case::SaveFilterView,
        C::RenameFilterView { .. } => Case::RenameFilterView,
        C::DeleteFilterView { .. } => Case::DeleteFilterView,
        C::AddCondFormat { .. } => Case::AddCondFormat,
        C::UpdateCondFormat { .. } => Case::UpdateCondFormat,
        C::MoveCondFormat { .. } => Case::MoveCondFormat,
        C::RemoveCondFormat { .. } => Case::RemoveCondFormat,
        C::WriteValidation { .. } => Case::WriteValidation,
        C::RemoveValidation { .. } => Case::RemoveValidation,
        C::AddComment { .. } => Case::AddComment,
        C::ReplyComment { .. } => Case::ReplyComment,
        C::EditReply { .. } => Case::EditReply,
        C::SetCommentState { .. } => Case::SetCommentState,
        C::DeleteComment { .. } => Case::DeleteComment,
        // The two ends of a session and the seal of its undo step: the text
        // itself is the write of `CommitCellEdit`.
        C::BeginCellEdit { .. }
        | C::EndCellEdit { .. }
        | C::CommitEdit
        // No build stores a protection yet.
        | C::Protection(_) => return Kind::Idle,
        C::Floating { .. } | C::InsertPictures(_) => Case::AddChart,
        C::Pivot { .. } => Case::SetPivot,
        C::Tidy { .. } => Case::Tidy,
        C::Interop(Export(_))
        | C::ScrollViewport { .. }
        | C::Shows { .. } | C::SetActiveCell { .. }
        | C::RequestActiveColumnValues
        | C::RequestSelectionStats
        | C::RequestSortRange
        | C::TryTidy(_)
        | C::RequestPivotSource
        | C::RequestPivotLabels { .. }
        | C::RequestUsedRange
        | C::RequestContentEnd { .. }
        | C::RequestColumnContent { .. }
        | C::WantPictures(_)
        | C::CopyRange(_)
        | C::CopyChart(..)
        | C::CutRange(_)
        | C::FindNext { .. }
        | C::ActivateSheet { .. }
        | C::SetReaderLocale { .. }
        | C::SetLanguage { .. }
        | C::ActivateFilterView { .. }
        | C::OpenTemporaryView { .. }
        | C::LeaveFilterView { .. }
        | C::RequestDataRules { .. }
        | C::RequestCellList
        | C::RequestFilterViews { .. }
        | C::CountNameUses { .. }
        | C::TryPattern { .. }
        | C::GoTo(_) => return Kind::Reads,
    })
}

/// Run `write` under `focus` in the three members, and collect what is stale.
fn run(write: Case, focus: Focus, fonts: &Rc<RefCell<FontContext>>, stale: &mut Vec<String>) {
    let (mut state, ids) = workbook();
    for cmd in ground(write) {
        state.handle_command(cmd);
    }
    let beside = opened_from(&state, &ids);
    let elsewhere = opened_from(&state, &ids);
    let mut near = Member::opening(state, &ids.data, focus, fonts);
    let mut far = [
        (
            "a peer on the sheet",
            Member::opening(beside, &ids.data, focus, fonts),
        ),
        (
            "a peer on another sheet",
            Member::opening(elsewhere, &ids.other, focus, fonts),
        ),
    ];
    let before = near.shown();
    let steps = [
        ("the command", Case::case(&ids, write)),
        ("its undo", Act::Send(TrameCommand::Undo)),
        ("its redo", Act::Send(TrameCommand::Redo)),
    ];
    for (n, (step, act)) in steps.into_iter().enumerate() {
        let deltas = near.act(act);
        if n == 0 {
            assert!(near.ran.contains(&write), "{write:?} runs its own command");
        }
        let at = format!("{write:?}, {focus:?} selected, {step}");
        let after = near.check(&at, stale);
        if n == 0 && unseen(write, focus).is_none() {
            if deltas.is_empty() {
                stale.push(format!("{at}: the case writes nothing"));
            } else if after == before {
                stale.push(format!("{at}: the case changes nothing on screen"));
            }
        }
        for (who, member) in &mut far {
            member.receive(&deltas);
            member.check(&format!("{at}, seen by {who}"), stale);
        }
    }
}

/// Why `write` does nothing under `focus`, when it does nothing.
fn unseen(write: Case, focus: Focus) -> Option<&'static str> {
    match (write, focus) {
        (Case::Redo, _) => Some("the redo of each other case covers it"),
        (
            Case::SortSelectionAsc
            | Case::SortSelectionDesc
            | Case::SortSelectionMulti
            | Case::MergeSelection
            | Case::MergeSelectionLines,
            Focus::Cell,
        ) => Some("one cell is nothing to sort, nor to merge"),
        (Case::MergeSelectionLines, Focus::Column) => Some("each line holds one cell"),
        (Case::MergeSelection, Focus::Column) => Some("a merge holds a bounded number of cells"),
        _ => None,
    }
}

/// Run every write under `focus`, and fail with each surface that is stale.
fn holds(focus: Focus) {
    let fonts = Rc::new(RefCell::new(FontContext::new()));
    let mut stale = Vec::new();
    for &write in Case::ALL {
        run(write, focus, &fonts, &mut stale);
    }
    assert!(
        stale.is_empty(),
        "{} surfaces are stale:\n{}",
        stale.len(),
        stale.join("\n")
    );
}

/// `TRAME-UI-251`: after any write, its undo, its redo and a peer's update,
/// the view shows what it shows after a full refresh. One cell is selected.
#[test]
fn every_write_shows_with_a_cell_selected() {
    holds(Focus::Cell);
}

/// `TRAME-UI-251`, with a range, whose totals the status bar shows.
#[test]
fn every_write_shows_with_a_range_selected() {
    holds(Focus::Range);
}

/// `TRAME-UI-251`, with a whole column.
#[test]
fn every_write_shows_with_a_column_selected() {
    holds(Focus::Column);
}
