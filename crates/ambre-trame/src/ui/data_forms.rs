// ambre-trame/src/ui/data_forms.rs
// ============================================================================
// What the data sections of the context panel send, and how they name a
// rule. Pure, so the host tier reads it.
//
// The panel keeps the last `DataRules` and `FilterViews` answers of the
// Logic thread. Each control turns into one `TrameCommand` here, so the
// chrome builds no command of its own (`TRAME-UI-239`).
// ============================================================================

use ambre_bus::{CellRect, Row};
use ambre_core::id::{FilterView, Id, Sheet};

use super::data_tools::{CONDITIONS, SelectionRules, ViewOpen};
use crate::logic::document::columns::col_to_alpha;
use crate::message::{
    CondFormatEntry, CondFormatKind, FilterViewEntry, Selected, SelectionKind, TrameCommand,
    TrameEvent, ValidationKind, ViewCriterion,
};

/// The reference of `rect` as a person reads it: `B2`, or `B2:D5`.
pub fn a1(rect: CellRect) -> String {
    let row = |row: ambre_core::index::Pos<Row>| row.get() + 1;
    let cell = |at: ambre_bus::CellPos| format!("{}{}", col_to_alpha(at.col), row(at.row));
    let (from, to) = (rect.top_left, rect.bottom_right);
    match Selected::new(rect, SelectionKind::Cells) {
        Selected::Cells(_) if from == to => cell(from),
        Selected::Cells(_) => format!("{}:{}", cell(from), cell(to)),
        Selected::Cols(_) | Selected::Sheet => {
            format!("{}:{}", col_to_alpha(from.col), col_to_alpha(to.col))
        }
        Selected::Rows(_) => format!("{}:{}", row(from.row), row(to.row)),
    }
}

impl SelectionRules {
    /// Keep what `event` answers of the data rules. True when it was such
    /// an answer.
    pub fn absorb(&mut self, event: &TrameEvent) -> bool {
        let TrameEvent::DataRules {
            sheet_id,
            selection,
            validation,
            cond_formats,
            protections,
            list_arrow,
        } = event
        else {
            return false;
        };
        self.sheet_id = Some(sheet_id.clone());
        self.selection = Some(*selection);
        self.validation.clone_from(validation);
        self.cond_formats.clone_from(cond_formats);
        self.protections.clone_from(protections.as_ref());
        self.list_arrow = *list_arrow;
        true
    }

    /// The command that removes the validation the section shows.
    pub fn remove_validation(&self) -> Option<TrameCommand> {
        Some(TrameCommand::RemoveValidation {
            sheet_id: self.sheet_id.clone()?,
            range: self.validation.as_ref()?.range,
        })
    }
}

/// The two texts the form shows for a stored rule. The Logic thread reads
/// them back: a list joined by commas, a number in the canonical form, a
/// date in the ISO form.
pub fn form_texts(kind: &ValidationKind) -> [String; 2] {
    let date = |day: Option<ambre_core::Instant<ambre_core::SheetDateTime>>| {
        day.map(|d| {
            let Some(p) = crate::message::DateParts::at(d) else {
                return d.get().to_string();
            };
            format!(
                "{:04}-{:02}-{:02}",
                p.year.get(),
                p.month.get(),
                p.day.get()
            )
        })
        .unwrap_or_default()
    };
    match kind {
        ValidationKind::List(values) => [values.join(", "), String::new()],
        ValidationKind::NumberRange { limits, .. }
        | ValidationKind::NumberInteger { limits, .. } => [
            limits.min().get().to_string(),
            limits.max().get().to_string(),
        ],
        ValidationKind::TextLength { min, max } => [
            min.map(|n| n.get().to_string()).unwrap_or_default(),
            max.map(|n| n.get().to_string()).unwrap_or_default(),
        ],
        ValidationKind::DateRange { min, max } => [date(*min), date(*max)],
        ValidationKind::ListRange { range, .. } => [a1(*range), String::new()],
        ValidationKind::Regex(_) | ValidationKind::Formula(_) => [String::new(), String::new()],
    }
}

/// The one line a conditional format shows: its condition, its values and
/// its range, such as `Greater than 100 \u{b7} C2:E6` (`TRAME-UI-240`).
pub fn format_line(entry: &CondFormatEntry, language: &ambre_commands::Locale) -> String {
    let values = match &entry.rule {
        CondFormatKind::GreaterThan(v)
        | CondFormatKind::LessThan(v)
        | CondFormatKind::Equal(v)
        | CondFormatKind::Contains(v)
        | CondFormatKind::StartsWith(v) => v.clone(),
        CondFormatKind::Between { low, high } => format!("{low} \u{2013} {high}"),
        CondFormatKind::Formula(text) => text.as_str().to_owned(),
        CondFormatKind::TopN(count) | CondFormatKind::BottomN(count) => count.get().to_string(),
        CondFormatKind::TopNPercent(share) | CondFormatKind::BottomNPercent(share) => {
            format!("{} %", share.get())
        }
        CondFormatKind::IsEmpty
        | CondFormatKind::IsNotEmpty
        | CondFormatKind::IsError
        | CondFormatKind::ColorScale2 { .. }
        | CondFormatKind::ColorScale3 { .. }
        | CondFormatKind::DataBar { .. } => String::new(),
    };
    let shown = super::data_tools::condition(&entry.rule);
    let label = CONDITIONS
        .iter()
        .find(|(k, _)| *k == shown)
        .map_or_else(String::new, |(_, words)| words.pick(language).into_string());
    let head = [label, values]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    format!("{head} \u{b7} {}", a1(entry.range))
}

/// The background of the swatch of a format: its scale from the lowest colour
/// to the highest one, its bar, or its fill (`TRAME-UI-240`).
pub fn swatch(entry: &CondFormatEntry) -> String {
    let css = |colour: ambre_core::Rgb| format!("#{:06x}", colour.bits());
    match &entry.rule {
        CondFormatKind::ColorScale2 {
            min_color,
            max_color,
        } => format!(
            "linear-gradient(to right, {}, {})",
            css(*min_color),
            css(*max_color)
        ),
        CondFormatKind::ColorScale3 {
            min_color,
            mid_color,
            max_color,
        } => format!(
            "linear-gradient(to right, {}, {}, {})",
            css(*min_color),
            css(*mid_color),
            css(*max_color)
        ),
        CondFormatKind::DataBar { color } => css(*color),
        _ => entry.style.bg.map_or_else(|| "transparent".to_owned(), css),
    }
}

/// The filter views of the active sheet, as the Logic thread last listed
/// them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ViewList {
    /// The sheet the list is of.
    pub sheet_id: Option<Id<Sheet>>,
    /// The saved views, in the order of their ids.
    pub views: Vec<FilterViewEntry>,
    /// The saved view this user has open.
    pub active: Option<Id<FilterView>>,
    /// The view open and never saved.
    pub temporary: Option<ViewCriterion>,
}

impl ViewList {
    /// Keep what `event` lists of the views. True when it was such a list.
    pub fn absorb(&mut self, event: &TrameEvent) -> bool {
        let TrameEvent::FilterViews {
            sheet_id,
            views,
            active,
            temporary,
        } = event
        else {
            return false;
        };
        self.sheet_id = Some(sheet_id.clone());
        self.views.clone_from(views);
        self.active.clone_from(active);
        self.temporary.clone_from(temporary);
        true
    }

    /// Whether this user has a view open on the sheet.
    pub fn open(&self) -> ViewOpen {
        if self.active.is_some() || self.temporary.is_some() {
            ViewOpen::Open
        } else {
            ViewOpen::Closed
        }
    }

    /// The command that saves what the sheet shows as a view named `name`.
    /// `None` for a blank name or before the first list.
    pub fn save(&self, name: &str) -> Option<TrameCommand> {
        let name = name.trim();
        (!name.is_empty()).then_some(())?;
        Some(TrameCommand::SaveFilterView {
            name: name.to_owned(),
            sheet_id: self.sheet_id.clone()?,
            criterion: None,
        })
    }

    /// The command that opens `id`, or leaves it when it is the one open.
    pub fn toggle(&self, id: &Id<FilterView>) -> Option<TrameCommand> {
        if self.active.as_ref() == Some(id) {
            Some(TrameCommand::LeaveFilterView {
                sheet_id: self.sheet_id.clone()?,
            })
        } else {
            Some(TrameCommand::ActivateFilterView {
                view_id: id.clone(),
            })
        }
    }
}

/// The view this reader has open on the sheet, as the bar above the grid
/// names it (`TRAME-UI-244`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenView {
    /// A view saved in the workbook, with the name the user gave it.
    Saved { id: Id<FilterView>, name: String },
    /// A view opened and never saved (`TRAME-FEAT-098`).
    Temporary,
}

/// The one entry of the menu of the bar: delete a saved view, or save a
/// temporary one under a fresh name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarAction {
    /// Delete the saved view from the workbook.
    Delete,
    /// Save what the temporary view shows.
    Save,
}

impl ViewList {
    /// The view the bar names, or `None` when this reader has none open.
    pub fn open_view(&self) -> Option<OpenView> {
        if let Some(id) = &self.active {
            let name = self
                .views
                .iter()
                .find(|v| &v.id == id)
                .map(|v| v.name.clone())
                .unwrap_or_default();
            return Some(OpenView::Saved {
                id: id.clone(),
                name,
            });
        }
        self.temporary.as_ref().map(|_| OpenView::Temporary)
    }

    /// The command of Leave: the sheet shows the shared filter again.
    pub fn leave(&self) -> Option<TrameCommand> {
        (self.open() == ViewOpen::Open).then_some(())?;
        Some(TrameCommand::LeaveFilterView {
            sheet_id: self.sheet_id.clone()?,
        })
    }

    /// What the menu of the bar offers over the open view.
    pub fn bar_action(&self) -> Option<BarAction> {
        Some(match self.open_view()? {
            OpenView::Saved { .. } => BarAction::Delete,
            OpenView::Temporary => BarAction::Save,
        })
    }

    /// The command the menu entry sends.
    pub fn bar_command(&self, action: BarAction) -> Option<TrameCommand> {
        match (action, self.open_view()?) {
            (BarAction::Delete, OpenView::Saved { id, .. }) => {
                Some(TrameCommand::DeleteFilterView { view_id: id })
            }
            (BarAction::Save, OpenView::Temporary) => self.save(&next_view_name(&self.views)),
            _ => None,
        }
    }
}

/// The first name `View N` no view of `views` holds, which a save from the
/// palette takes, as Google Sheets names a new view `Filter N`.
pub fn next_view_name(views: &[FilterViewEntry]) -> String {
    (1..)
        .map(|n| format!("{} {n}", ambre_commands::tr!("View")))
        .find(|name| !views.iter().any(|v| &v.name == name))
        .unwrap_or_default()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "data_forms_tests.rs"]
mod tests;
