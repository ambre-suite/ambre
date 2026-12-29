// ambre-trame/src/ui/pivot_form_state.rs
// ============================================================================
// The form state of the pivot table section of the context panel
// (`features/ambre-spec-trame-pivot-tables.md` section 4, `CHROME-693`).
//
// The section makes a table, then sets the one under the active cell. The
// Logic thread answers each change with the tables of the sheet, so the
// section keeps none of its own. The view is `chrome::pivot_panel`.
// ============================================================================

use ambre_core::id::{Pivot, PivotColumn, PivotValue, Sheet};
use ambre_core::index::Len;
use ambre_core::{Cells, Count, Id};

use super::data_forms::a1;
use super::typed_range::typed_range;
use crate::message::{
    CellPos, CellRect, ColumnHolds, GoTo, LabelKept, PivotArea, PivotColumnView, PivotField,
    PivotFieldView, PivotFigure, PivotLabel, PivotLabelView, PivotLabels, PivotPart, PivotPlace,
    PivotShare, PivotSheet, PivotSource, PivotStanding, PivotTotals, PivotValueView, PivotView,
    PivotWrite, SheetName, SheetTab, SortOrder, SourceGrows, TrameCommand,
};

/// What the section decides from.
#[derive(Clone, Default, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct State {
    /// The sheet on screen and its active cell.
    at: Option<(Id<Sheet>, CellPos)>,
    tables: Vec<PivotView>,
    draft: Option<Draft>,
    /// The source of the open table, while the user writes another one.
    typed: Option<TypedSource>,
    /// The columns the user opened a filter on and left whole so far.
    opened: Vec<Id<PivotColumn>>,
    labels: Vec<PivotLabels>,
}

/// The table being made.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Draft {
    pub source: String,
    pub place: Place,
    /// The cell the text names when `place` asks for one.
    pub cell: String,
    pub refused: Refused,
    /// The source Trame took from the filled cells.
    proposed: Option<PivotSource>,
}

/// Where the user wants the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    NewSheet,
    Cell,
}

/// A source as the user writes it, and whether it names one.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct TypedSource {
    pub text: String,
    pub refused: Refused,
}

/// Why the last press made nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Refused {
    #[default]
    No,
    /// The text of the source names no cells.
    Source,
    /// The text of the place names no cell.
    Cell,
}

/// The way a field or a figure moves in its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Up,
    Down,
}

/// What happened to the section.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum Msg {
    /// Another cell is active, or another sheet is on screen.
    Selected(Id<Sheet>, CellPos),
    /// The Logic thread told the tables of the sheet on screen.
    Listed(PivotSheet),
    /// The Logic thread told the labels of one column.
    Labels(PivotLabels),
    /// Cells changed, and the labels of a filter may be among them.
    CellsMoved,
    InsertPressed,
    /// The source the Logic thread takes from the filled cells.
    Proposed(Option<PivotSource>),
    SourceTyped(String),
    /// The user left the field of the source, or pressed Enter in it.
    SourceLeft,
    PlacePicked(Place),
    CellTyped(String),
    CreatePressed,
    CancelPressed,
    /// Empty the cell that stops the table.
    EmptyPressed,
    FieldAdded(PivotArea, Id<PivotColumn>),
    FieldMoved(PivotField, Way),
    PartPicked(PivotField, PivotPart),
    OrderPicked(PivotField, SortOrder),
    FieldRemoved(PivotField),
    ValueAdded(Id<PivotColumn>),
    ValueMoved(Id<PivotValue>, Way),
    FigurePicked(Id<PivotValue>, PivotFigure),
    ShareToggled(Id<PivotValue>),
    ValueRemoved(Id<PivotValue>),
    FilterAdded(Id<PivotColumn>),
    LabelToggled(Id<PivotColumn>, PivotLabel),
    FilterRemoved(Id<PivotColumn>),
    TotalsToggled,
    DeletePressed,
}

impl State {
    /// Take `msg` in, and answer the commands it asks for, in order. `sheets`
    /// are those of the workbook, hidden ones with them.
    pub fn update(&mut self, msg: Msg, sheets: &[SheetTab]) -> Vec<TrameCommand> {
        match msg {
            Msg::Selected(sheet, cell) => {
                let before = self.table().map(|table| table.id.clone());
                self.at = Some((sheet, cell));
                return self.turn_to(before.as_ref());
            }
            Msg::Listed(listed) => return self.take(listed),
            Msg::Labels(labels) => {
                self.labels.retain(|held| held.column != labels.column);
                self.labels.push(labels);
            }
            Msg::CellsMoved => return self.ask_labels(),
            Msg::InsertPressed => {
                self.draft = Some(Draft {
                    source: String::new(),
                    place: Place::NewSheet,
                    cell: String::new(),
                    refused: Refused::No,
                    proposed: None,
                });
                return vec![TrameCommand::RequestPivotSource];
            }
            Msg::Proposed(source) => self.propose(source, sheets),
            Msg::SourceTyped(text) => match &mut self.draft {
                Some(draft) => {
                    draft.source = text;
                    draft.refused = Refused::No;
                }
                None => {
                    self.typed = Some(TypedSource {
                        text,
                        refused: Refused::No,
                    });
                }
            },
            Msg::SourceLeft => return self.set_source(sheets).into_iter().collect(),
            Msg::PlacePicked(place) => {
                if let Some(draft) = &mut self.draft {
                    draft.place = place;
                    draft.refused = Refused::No;
                }
            }
            Msg::CellTyped(text) => {
                if let Some(draft) = &mut self.draft {
                    draft.cell = text;
                    draft.refused = Refused::No;
                }
            }
            Msg::CreatePressed => return self.create(sheets).into_iter().collect(),
            Msg::CancelPressed => self.draft = None,
            Msg::EmptyPressed => return self.write(|id| PivotWrite::MakeRoom { id }),
            Msg::FieldAdded(area, column) => {
                return self.write(|id| PivotWrite::AddField { id, column, area });
            }
            Msg::FieldMoved(field, way) => return self.move_field(field, way),
            Msg::PartPicked(field, part) => {
                return self.write(|id| PivotWrite::PartOf { id, field, part });
            }
            Msg::OrderPicked(field, order) => {
                return self.write(|id| PivotWrite::OrderField { id, field, order });
            }
            Msg::FieldRemoved(field) => {
                return self.write(|id| PivotWrite::RemoveField { id, field });
            }
            Msg::ValueAdded(column) => {
                return self.write(|id| PivotWrite::AddValue { id, column });
            }
            Msg::ValueMoved(value, way) => return self.move_value(value, way),
            Msg::FigurePicked(value, figure) => {
                return self.set_value(&value, |held| PivotValueView { figure, ..held });
            }
            Msg::ShareToggled(value) => {
                return self.set_value(&value, |held| PivotValueView {
                    share: match held.share {
                        PivotShare::Off => PivotShare::OfTotal,
                        PivotShare::OfTotal => PivotShare::Off,
                    },
                    ..held
                });
            }
            Msg::ValueRemoved(value) => {
                return self.write(|id| PivotWrite::RemoveValue { id, value });
            }
            Msg::FilterAdded(column) => {
                if !self.opened.contains(&column) {
                    self.opened.push(column.clone());
                }
                return self
                    .table()
                    .map(|table| ask(&table.id, column))
                    .into_iter()
                    .collect();
            }
            Msg::LabelToggled(column, label) => return self.toggle(column, label),
            Msg::FilterRemoved(column) => {
                self.opened.retain(|held| *held != column);
                return self.write(|id| PivotWrite::KeepAll { id, column });
            }
            Msg::TotalsToggled => {
                let Some(table) = self.table() else {
                    return Vec::new();
                };
                let totals = match table.totals {
                    PivotTotals::Shown => PivotTotals::Hidden,
                    PivotTotals::Hidden => PivotTotals::Shown,
                };
                return self.write(|id| PivotWrite::Totals { id, totals });
            }
            Msg::DeletePressed => return self.write(|id| PivotWrite::Remove { id }),
        }
        Vec::new()
    }

    /// The write `of` the open table, if one is open.
    fn write(&self, of: impl FnOnce(Id<Pivot>) -> PivotWrite) -> Vec<TrameCommand> {
        self.table()
            .map(|table| TrameCommand::Pivot {
                write: of(table.id.clone()),
            })
            .into_iter()
            .collect()
    }

    /// Take the tables of now. The one the draft made closes the draft and
    /// becomes the open one.
    fn take(&mut self, listed: PivotSheet) -> Vec<TrameCommand> {
        let before = self.table().cloned();
        self.tables = listed.tables;
        let made = listed
            .made
            .and_then(|made| self.tables.iter().find(|table| table.id == made));
        if let Some(made) = made {
            let corner = CellRect::cell(made.corner);
            self.draft = None;
            return vec![TrameCommand::GoTo(GoTo::Cells(corner))];
        }
        let now = self.table();
        if now.map(|table| &table.id) != before.as_ref().map(|table| &table.id) {
            return self.turn_to(before.as_ref().map(|table| &table.id));
        }
        if now == before.as_ref() {
            return Vec::new();
        }
        // The source the user was changing is written.
        if now.and_then(|t| t.source.as_ref()) != before.as_ref().and_then(|t| t.source.as_ref()) {
            self.typed = None;
        }
        self.ask_labels()
    }

    /// Forget what the user opened on the table `before`, when another one is
    /// open now.
    fn turn_to(&mut self, before: Option<&Id<Pivot>>) -> Vec<TrameCommand> {
        if self.table().map(|table| &table.id) == before {
            return Vec::new();
        }
        self.typed = None;
        self.opened.clear();
        self.labels.clear();
        self.ask_labels()
    }

    /// Ask for the labels of each filter the section shows.
    fn ask_labels(&self) -> Vec<TrameCommand> {
        let Some(table) = self.table() else {
            return Vec::new();
        };
        self.filters()
            .into_iter()
            .map(|column| ask(&table.id, column))
            .collect()
    }

    fn propose(&mut self, source: Option<PivotSource>, sheets: &[SheetTab]) {
        let text = source.as_ref().map(|source| reference(source, sheets));
        // Beside the source, with one free column between them.
        let beside = source.as_ref().map(|source| {
            let (first, last) = (source.range.top_left, source.range.bottom_right);
            let cell = CellRect::cell(CellPos::new(first.row, last.col + Len::new(2)));
            named(&source.sheet, cell, sheets)
        });
        let Some(draft) = &mut self.draft else {
            return;
        };
        draft.source = text.unwrap_or_default();
        draft.cell = beside.unwrap_or_default();
        draft.proposed = source;
    }

    /// The command that makes the table of the draft. A text that names no
    /// cells says so, and makes nothing.
    fn create(&mut self, sheets: &[SheetTab]) -> Option<TrameCommand> {
        let draft = self.draft.as_ref()?;
        let (sheet, _) = self.at.as_ref()?;
        let written = |source: &PivotSource| reference(source, sheets) == draft.source.trim();
        let source = match &draft.proposed {
            Some(source) if written(source) => Some(source.clone()),
            _ => read_source(&draft.source, sheet, sheets),
        };
        let place = match draft.place {
            Place::NewSheet => SheetName::new(ambre_commands::tr!("Pivot table"))
                .ok()
                .map(PivotPlace::NewSheet),
            Place::Cell => read_cells(&draft.cell, sheet, sheets)
                .filter(|(_, range)| range.top_left == range.bottom_right)
                .map(|(sheet, range)| PivotPlace::At(sheet, range.top_left)),
        };
        let refused = match (&source, &place) {
            (None, _) => Refused::Source,
            (_, None) => Refused::Cell,
            _ => Refused::No,
        };
        self.draft.as_mut()?.refused = refused;
        Some(TrameCommand::Pivot {
            write: PivotWrite::Make {
                source: source?,
                place: place?,
            },
        })
    }

    /// The command that gives the open table the source the user wrote.
    fn set_source(&mut self, sheets: &[SheetTab]) -> Option<TrameCommand> {
        let typed = self.typed.as_ref()?;
        let table = self.table()?;
        let held = table.source.as_ref();
        if held.is_some_and(|held| reference(held, sheets) == typed.text.trim()) {
            self.typed = None;
            return None;
        }
        let (on_screen, _) = self.at.as_ref()?;
        let sheet = held.map_or(on_screen, |held| &held.sheet);
        let source = read_source(&typed.text, sheet, sheets);
        let id = table.id.clone();
        self.typed.as_mut()?.refused = match source {
            Some(_) => Refused::No,
            None => Refused::Source,
        };
        Some(TrameCommand::Pivot {
            write: PivotWrite::Source {
                id,
                source: source?,
            },
        })
    }

    fn move_field(&self, field: PivotField, way: Way) -> Vec<TrameCommand> {
        let Some(table) = self.table() else {
            return Vec::new();
        };
        let lists = [
            (PivotArea::Rows, &table.rows),
            (PivotArea::Columns, &table.across),
        ];
        let moved = lists.into_iter().find_map(|(area, list)| {
            let list: Vec<PivotField> = list.iter().map(|held| held.field.clone()).collect();
            Some((area, next_to(&list, &field, way)?))
        });
        let Some((area, before)) = moved else {
            return Vec::new();
        };
        self.write(|id| PivotWrite::MoveField {
            id,
            field,
            area,
            before,
        })
    }

    fn move_value(&self, value: Id<PivotValue>, way: Way) -> Vec<TrameCommand> {
        let list: Vec<Id<PivotValue>> = self
            .table()
            .map(|table| table.values.iter().map(|held| held.id.clone()).collect())
            .unwrap_or_default();
        let Some(before) = next_to(&list, &value, way) else {
            return Vec::new();
        };
        self.write(|id| PivotWrite::MoveValue { id, value, before })
    }

    fn set_value(
        &self,
        value: &Id<PivotValue>,
        change: impl FnOnce(PivotValueView) -> PivotValueView,
    ) -> Vec<TrameCommand> {
        let held = self
            .table()
            .and_then(|table| table.values.iter().find(|held| held.id == *value));
        let Some(PivotValueView {
            id: value,
            figure,
            share,
            ..
        }) = held.cloned().map(change)
        else {
            return Vec::new();
        };
        self.write(|id| PivotWrite::SetValue {
            id,
            value,
            figure,
            share,
        })
    }

    fn toggle(&self, column: Id<PivotColumn>, label: PivotLabel) -> Vec<TrameCommand> {
        let held = self.labels_of(&column).iter().find(|l| l.label == label);
        let Some(kept) = held.map(|held| match held.kept {
            LabelKept::Kept => LabelKept::LeftOut,
            LabelKept::LeftOut => LabelKept::Kept,
        }) else {
            return Vec::new();
        };
        self.write(|id| PivotWrite::Keep {
            id,
            column,
            labels: vec![label],
            kept,
        })
    }
}

/// The source `text` names. A range the user writes is that range alone.
fn read_source(text: &str, sheet: &Id<Sheet>, sheets: &[SheetTab]) -> Option<PivotSource> {
    let (sheet, range) = read_cells(text, sheet, sheets)?;
    Some(PivotSource {
        sheet,
        range,
        grows: SourceGrows::No,
    })
}

/// The cells `text` names, on `sheet` when it names none of `sheets`.
fn read_cells(text: &str, sheet: &Id<Sheet>, sheets: &[SheetTab]) -> Option<(Id<Sheet>, CellRect)> {
    let Some((name, cells)) = text.trim().rsplit_once('!') else {
        return Some((sheet.clone(), typed_range(text)?));
    };
    let name = name.trim().trim_matches('\'').to_lowercase();
    let tab = sheets
        .iter()
        .find(|tab| tab.name.as_str().to_lowercase() == name)?;
    Some((tab.id.clone(), typed_range(cells)?))
}

/// `source` as a person writes it: `Orders!A1:F13`.
fn reference(source: &PivotSource, sheets: &[SheetTab]) -> String {
    named(&source.sheet, source.range, sheets)
}

/// `range` of `sheet` as a person writes it.
fn named(sheet: &Id<Sheet>, range: CellRect, sheets: &[SheetTab]) -> String {
    match sheets.iter().find(|tab| tab.id == *sheet) {
        Some(tab) => format!("{}!{}", tab.name.as_str(), a1(range)),
        None => a1(range),
    }
}

/// Where `moved` goes in `list`: before which one, or last. `None` when it
/// cannot go that way.
fn next_to<T: Clone + PartialEq>(list: &[T], moved: &T, way: Way) -> Option<Option<T>> {
    let at = list.iter().position(|held| held == moved)?;
    match way {
        Way::Up => list.get(at.checked_sub(1)?).cloned().map(Some),
        Way::Down => {
            list.get(at + 1)?;
            Some(list.get(at + 2).cloned())
        }
    }
}

fn ask(id: &Id<Pivot>, column: Id<PivotColumn>) -> TrameCommand {
    TrameCommand::RequestPivotLabels {
        id: id.clone(),
        column,
    }
}

/// What the section shows.
impl State {
    /// The table being made, if any.
    #[must_use]
    pub const fn draft(&self) -> Option<&Draft> {
        self.draft.as_ref()
    }

    /// The table under the active cell: the one that covers it, or the one
    /// that cannot stand and asks for it.
    #[must_use]
    pub fn table(&self) -> Option<&PivotView> {
        let (_, cell) = self.at.as_ref()?;
        let wants = |table: &&PivotView| match table.standing {
            PivotStanding::Over(rect) => rect.contains(*cell),
            PivotStanding::Blocked { needs, .. } => needs.contains(*cell),
            _ => false,
        };
        let covering = self.tables.iter().find(wants);
        covering.or_else(|| self.tables.iter().find(|table| table.corner == *cell))
    }

    /// Whether the panel shows the section.
    #[must_use]
    pub fn shows(&self) -> bool {
        self.draft.is_some() || self.table().is_some()
    }

    /// The text of the source of the open table, and whether it names one.
    #[must_use]
    pub fn source(&self, sheets: &[SheetTab]) -> TypedSource {
        self.typed.clone().unwrap_or_else(|| TypedSource {
            text: self
                .table()
                .and_then(|table| table.source.as_ref())
                .map(|source| reference(source, sheets))
                .unwrap_or_default(),
            refused: Refused::No,
        })
    }

    /// Whether the rows typed under the source count. A range the user writes
    /// stops where they said.
    #[must_use]
    pub fn grows(&self, sheets: &[SheetTab]) -> SourceGrows {
        let source = match &self.draft {
            Some(draft) => draft
                .proposed
                .as_ref()
                .filter(|source| reference(source, sheets) == draft.source.trim()),
            None => self.table().and_then(|table| table.source.as_ref()),
        };
        source.map_or(SourceGrows::No, |source| source.grows)
    }

    /// The cell of the source no figure could count, and how many come after.
    #[must_use]
    pub fn unread(&self, sheets: &[SheetTab]) -> Option<(String, Count<Cells>)> {
        let table = self.table()?;
        let (unread, source) = (table.unread?, table.source.as_ref()?);
        let cell = named(&source.sheet, CellRect::cell(unread.at), sheets);
        Some((cell, unread.more))
    }

    /// The column `id` of the source of the open table.
    #[must_use]
    pub fn column(&self, id: &Id<PivotColumn>) -> Option<&PivotColumnView> {
        self.table()?.columns.iter().find(|column| column.id == *id)
    }

    /// The parts `field` may read of its dates, none for a column of another
    /// kind. A part another field of the column reads is not one.
    #[must_use]
    pub fn parts(&self, field: &PivotField) -> Vec<PivotPart> {
        let dates = self
            .column(&field.column)
            .is_some_and(|column| column.holds == ColumnHolds::Dates);
        if !dates {
            return Vec::new();
        }
        let taken = self.taken_parts(&field.column);
        DATE_PARTS
            .into_iter()
            .filter(|part| *part == field.part || !taken.contains(part))
            .collect()
    }

    fn taken_parts(&self, column: &Id<PivotColumn>) -> Vec<PivotPart> {
        let fields = self
            .table()
            .into_iter()
            .flat_map(|table| table.rows.iter().chain(&table.across));
        fields
            .filter(|held| held.field.column == *column)
            .map(|held| held.field.part)
            .collect()
    }

    /// The columns a new field may group by. A column of dates may give one
    /// field for each part.
    #[must_use]
    pub fn free_columns(&self) -> Vec<PivotColumnView> {
        let free = |column: &&PivotColumnView| {
            let taken = self.taken_parts(&column.id);
            match column.holds {
                ColumnHolds::Dates => DATE_PARTS.iter().any(|part| !taken.contains(part)),
                ColumnHolds::Texts | ColumnHolds::Numbers => taken.is_empty(),
            }
        };
        self.columns().iter().filter(free).cloned().collect()
    }

    /// Every column of the source.
    #[must_use]
    pub fn columns(&self) -> &[PivotColumnView] {
        self.table().map_or(&[], |table| &table.columns)
    }

    /// The columns with a filter: those with a label left out, then those the
    /// user just opened.
    #[must_use]
    pub fn filters(&self) -> Vec<Id<PivotColumn>> {
        let left_out = self.table().map_or(&[][..], |table| &table.filtered);
        let opened = self.opened.iter().filter(|held| !left_out.contains(held));
        left_out.iter().chain(opened).cloned().collect()
    }

    /// The columns a new filter may take.
    #[must_use]
    pub fn unfiltered(&self) -> Vec<PivotColumnView> {
        let held = self.filters();
        self.columns()
            .iter()
            .filter(|column| !held.contains(&column.id))
            .cloned()
            .collect()
    }

    /// The labels of `column`, once the Logic thread told them.
    #[must_use]
    pub fn labels_of(&self, column: &Id<PivotColumn>) -> &[PivotLabelView] {
        self.labels
            .iter()
            .find(|held| held.column == *column)
            .map_or(&[], |held| &held.labels)
    }

    /// The fields of `area`, the outer group first.
    #[must_use]
    pub fn fields(&self, area: PivotArea) -> &[PivotFieldView] {
        self.table().map_or(&[], |table| match area {
            PivotArea::Rows => &table.rows,
            PivotArea::Columns => &table.across,
        })
    }
}

/// The parts of a date a field may read, in the order of its list.
pub const DATE_PARTS: [PivotPart; 4] = [
    PivotPart::Month,
    PivotPart::Quarter,
    PivotPart::Year,
    PivotPart::Day,
];

#[cfg(test)]
#[path = "pivot_form_state_tests.rs"]
pub(super) mod tests;
