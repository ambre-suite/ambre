// ambre-trame/src/ui/tidy_form_state.rs
// ============================================================================
// The form state of the two tools of `features/ambre-spec-trame-tidy.md`
// (section 4, `CHROME-693`): the duplicate rows and the split of a text.
//
// The Logic thread works each answer out, and the sheet shows it. The section
// asks again on each choice, and a press names the answer it shows. The view
// is `chrome::tidy_panel`.
// ============================================================================

use ambre_core::index::Len;
use ambre_core::{Cells, Count};

use super::data_forms::a1;
use crate::message::{
    Col, Compared, DuplicatesView, HeaderRow, Separator, SplitView, Tidied, TidyAsk, TidyTool,
    TidyView, TrameCommand,
};

/// What the section decides from.
#[derive(Clone, Default, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct State {
    /// What the sheet shows.
    shown: Option<TidyView>,
    /// What the last press did, until the user changes a choice.
    done: Option<Tidied>,
}

/// What happened to the section.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum Msg {
    /// The Logic thread answered.
    Told(Option<TidyView>),
    /// It wrote what the user pressed for.
    Done(Tidied),
    TitleToggled,
    /// The column this far from the first one is compared, or no longer is.
    ColumnToggled(Len<Col>),
    SeparatorPicked(Separator),
    Pressed,
    /// The section of this tool went.
    Left(TidyTool),
}

/// The line under the choices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// The cells are being read.
    Waits,
    /// So many rows go.
    Goes(Len<crate::Row>),
    NoneRepeats,
    NoColumn,
    /// The sheet shows the split, over so many filled cells.
    Splits(Count<Cells>),
    NothingToCut,
    Done(Tidied),
}

/// What the section asks of the sheet.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum Ask {
    Try(TidyAsk),
    /// Write this answer, which the user saw.
    Write(Box<TidyView>),
}

impl From<Ask> for TrameCommand {
    fn from(ask: Ask) -> Self {
        match ask {
            Ask::Try(ask) => Self::TryTidy(ask),
            Ask::Write(seen) => Self::Tidy { seen },
        }
    }
}

/// The first ask of the tool `tool` opens on.
#[must_use]
pub const fn first_ask(tool: TidyTool) -> TrameCommand {
    TrameCommand::TryTidy(match tool {
        TidyTool::Duplicates => TidyAsk::Duplicates {
            range: None,
            header: HeaderRow::Present,
            left_out: Vec::new(),
        },
        TidyTool::Split => TidyAsk::Split {
            range: None,
            separator: None,
        },
    })
}

impl State {
    /// Take `msg` in, and answer what it asks for.
    pub fn update(&mut self, msg: Msg) -> Option<Ask> {
        match msg {
            Msg::Told(view) => {
                if view.as_ref().map(TidyView::tool) != self.shown.as_ref().map(TidyView::tool) {
                    self.done = None;
                }
                self.shown = view;
                None
            }
            Msg::Done(done) => {
                self.done = Some(done);
                None
            }
            Msg::TitleToggled => {
                let view = self.duplicates()?;
                let header = match view.header {
                    HeaderRow::Present => HeaderRow::Absent,
                    HeaderRow::Absent => HeaderRow::Present,
                };
                let left_out = left_out(view);
                self.ask_duplicates(header, left_out)
            }
            Msg::ColumnToggled(column) => {
                let view = self.duplicates()?;
                let header = view.header;
                let mut left_out = left_out(view);
                match left_out.iter().position(|held| *held == column) {
                    Some(at) => drop(left_out.remove(at)),
                    None => left_out.push(column),
                }
                self.ask_duplicates(header, left_out)
            }
            Msg::SeparatorPicked(separator) => {
                let range = Some(self.split()?.range);
                self.done = None;
                Some(Ask::Try(TidyAsk::Split {
                    range,
                    separator: Some(separator),
                }))
            }
            Msg::Pressed => {
                let writes = matches!(self.status(), Status::Goes(_) | Status::Splits(_));
                let seen = Box::new(self.shown.clone().filter(|_| writes)?);
                Some(Ask::Write(seen))
            }
            Msg::Left(tool) => {
                self.done = None;
                Some(Ask::Try(TidyAsk::Leave(tool)))
            }
        }
    }

    fn ask_duplicates(&mut self, header: HeaderRow, left_out: Vec<Len<Col>>) -> Option<Ask> {
        let range = Some(self.duplicates()?.range);
        self.done = None;
        Some(Ask::Try(TidyAsk::Duplicates {
            range,
            header,
            left_out,
        }))
    }

    /// The rows the sheet shows as gone, while that tool is open.
    #[must_use]
    pub const fn duplicates(&self) -> Option<&DuplicatesView> {
        match &self.shown {
            Some(TidyView::Duplicates(view)) => Some(view),
            _ => None,
        }
    }

    /// The parts the sheet shows, while that tool is open.
    #[must_use]
    pub const fn split(&self) -> Option<&SplitView> {
        match &self.shown {
            Some(TidyView::Split(view)) => Some(view),
            _ => None,
        }
    }

    /// The cells the open tool reads, as the user writes them.
    #[must_use]
    pub fn cells(&self) -> String {
        match &self.shown {
            Some(TidyView::Duplicates(view)) => a1(view.range),
            Some(TidyView::Split(view)) => a1(view.range),
            None => String::new(),
        }
    }

    #[must_use]
    pub fn status(&self) -> Status {
        let idle = |words| self.done.map_or(words, Status::Done);
        match &self.shown {
            None => Status::Waits,
            Some(TidyView::Duplicates(view)) => {
                if !view.gone.is_empty() {
                    Status::Goes(Len::of(view.gone.len()))
                } else if view.columns.iter().all(|c| c.compared == Compared::No) {
                    Status::NoColumn
                } else {
                    idle(Status::NoneRepeats)
                }
            }
            Some(TidyView::Split(view)) if view.parts.is_empty() => idle(Status::NothingToCut),
            Some(TidyView::Split(view)) => Status::Splits(view.in_the_way()),
        }
    }
}

/// The columns `view` does not compare, from the first one of its range.
fn left_out(view: &DuplicatesView) -> Vec<Len<Col>> {
    let columns = view.columns.iter().enumerate();
    columns
        .filter(|(_, column)| column.compared == Compared::No)
        .map(|(n, _)| Len::of(n))
        .collect()
}

/// The words of the line under the choices.
#[must_use]
pub fn status_words(status: &Status) -> String {
    match status {
        Status::Waits => String::new(),
        Status::Goes(rows) => ambre_commands::trn!(
            "{count} row will go. The first of each group stays.",
            "{count} rows will go. The first of each group stays.",
            rows.get()
        ),
        Status::NoneRepeats => ambre_commands::tr!("No row repeats.").to_owned(),
        Status::NoColumn => ambre_commands::tr!("Pick one column at least.").to_owned(),
        Status::Splits(cells) if *cells == Count::ZERO => {
            ambre_commands::tr!("The sheet shows the result. Nothing is written yet.").to_owned()
        }
        Status::Splits(cells) => ambre_commands::trn!(
            "The sheet shows the result. {count} filled cell stands in the way, in orange.",
            "The sheet shows the result. {count} filled cells stand in the way, in orange.",
            cells.get()
        ),
        Status::NothingToCut => ambre_commands::tr!("No text holds this separator.").to_owned(),
        Status::Done(Tidied::Duplicates { gone, left }) => ambre_commands::trn!(
            "{count} row removed, {left} left.",
            "{count} rows removed, {left} left.",
            gone.get(),
            left = left.get()
        ),
        Status::Done(Tidied::Split) => {
            ambre_commands::tr!("The texts stand in their columns.").to_owned()
        }
    }
}

/// The words of the button, which say what a press does.
#[must_use]
pub fn press_words(tool: TidyTool, status: &Status) -> String {
    match (tool, status) {
        (TidyTool::Duplicates, Status::Goes(rows)) => {
            ambre_commands::trn!("Remove {count} row", "Remove {count} rows", rows.get())
        }
        (TidyTool::Duplicates, _) => ambre_commands::tr!("Remove the rows").to_owned(),
        (TidyTool::Split, Status::Splits(cells)) if *cells > Count::ZERO => {
            ambre_commands::trn!("Replace {count} cell", "Replace {count} cells", cells.get())
        }
        (TidyTool::Split, _) => ambre_commands::tr!("Split").to_owned(),
    }
}

/// The unit tests of the form.
#[cfg(test)]
#[path = "tidy_form_state_tests.rs"]
mod tests;
