//! The open tool: its range, its last answer, and the press.

use ambre_core::id::{Id, Sheet};
use ambre_core::index::Len;

use crate::logic::following::FollowingRange;
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{
    CellRect, Col, HeaderRow, Separator, TidyAsk, TidyTool, TidyView, TrameEvent, TrameRefusal,
};

/// The tool whose section shows.
pub(in crate::logic) struct OpenTool {
    sheet: Id<Sheet>,
    /// Bound to its lines, so it follows the edit of a colleague.
    range: FollowingRange,
    asks: Asks,
    /// What the view holds.
    told: Option<TidyView>,
}

/// What the tool was asked.
#[derive(Clone)]
enum Asks {
    Duplicates {
        header: HeaderRow,
        left_out: Vec<Len<Col>>,
    },
    Split(Separator),
}

impl TrameState {
    /// Open a tool, change what it is asked, or close it. Nothing is written.
    pub(in crate::logic) fn try_tidy(&mut self, ask: TidyAsk) -> TrameOutcome {
        self.compute_for_tidy();
        let (range, asks) = match ask {
            TidyAsk::Leave(tool) => {
                let open = self.tool.as_ref().map(|open| open.asks.tool());
                if open == Some(tool) {
                    self.tool = None;
                    return TrameOutcome::display_only(vec![TrameEvent::Tidy(None)]);
                }
                return TrameOutcome::display_only(Vec::new());
            }
            TidyAsk::Duplicates {
                range,
                header,
                left_out,
            } => (
                range.unwrap_or_else(|| self.rows_to_compare()),
                Asks::Duplicates { header, left_out },
            ),
            TidyAsk::Split { range, separator } => {
                let range = range.unwrap_or_else(|| self.texts_to_split());
                let separator = separator.unwrap_or_else(|| self.likely_separator(range));
                (range, Asks::Split(separator))
            }
        };
        self.tool = Some(OpenTool {
            sheet: self.active_sheet.clone(),
            range: FollowingRange::over(range, &self.index),
            asks,
            told: None,
        });
        let answer = self.answer_again();
        TrameOutcome::display_only(vec![answer])
    }

    /// Write what the open tool shows, when `seen` is its answer still
    /// (`TRAME-462`).
    pub(in crate::logic) fn tidy(&mut self, seen: TidyView) -> TrameOutcome {
        self.compute_for_tidy();
        if self.tool_answer().as_ref() != Some(&seen) {
            let refusal = TrameRefusal::TidyChanged;
            return TrameOutcome::display_only(vec![
                self.answer_again(),
                TrameEvent::Error { refusal },
            ]);
        }
        match seen {
            TidyView::Duplicates(view) => self.remove_duplicates(&view),
            TidyView::Split(view) => self.split_texts(view),
        }
    }

    /// Add to `display` the answer of the open tool, when an event of
    /// `display` changed it.
    pub(in crate::logic) fn tell_tidy(&mut self, display: &mut Vec<TrameEvent>) {
        if self.tool.is_none() {
            return;
        }
        let changed = display.iter().any(|event| {
            matches!(
                event,
                TrameEvent::DataReset
                    | TrameEvent::CellsChanged { .. }
                    | TrameEvent::SheetList { .. }
                    | TrameEvent::FilterApplied { .. }
                    | TrameEvent::FilterCleared
            )
        });
        if !changed {
            return;
        }
        self.compute_for_tidy();
        let answer = self.tool_answer();
        if self.tool.as_ref().is_some_and(|open| open.told != answer) {
            display.push(self.answer_again());
        }
    }

    /// What the view holds of the open tool, for one that lost an answer.
    pub(in crate::logic) fn told_tidy(&self) -> TrameEvent {
        let told = self.tool.as_ref().and_then(|open| open.told.clone());
        TrameEvent::Tidy(told.map(Box::new))
    }

    /// The answer of the open tool, kept as the one the view holds. A tool
    /// with no range left closes.
    fn answer_again(&mut self) -> TrameEvent {
        let answer = self.tool_answer();
        match (&mut self.tool, &answer) {
            (Some(open), Some(_)) => open.told.clone_from(&answer),
            _ => self.tool = None,
        }
        TrameEvent::Tidy(answer.map(Box::new))
    }

    /// What the open tool would do now. `None` once its sheet left the
    /// screen, or once its cells are gone.
    fn tool_answer(&self) -> Option<TidyView> {
        let open = self.tool.as_ref()?;
        if open.sheet != self.active_sheet {
            return None;
        }
        let range = open.range.place(&self.index)?;
        Some(match &open.asks {
            Asks::Duplicates { header, left_out } => {
                TidyView::Duplicates(self.duplicates_of(range, *header, left_out))
            }
            Asks::Split(separator) => TidyView::Split(self.split_of(range, *separator)),
        })
    }

    /// The selection on the lines in use.
    pub(super) fn tidy_selection(&self) -> CellRect {
        let selected = self.selected_in_use();
        if selected.contains(self.active) {
            selected
        } else {
            CellRect::cell(self.active)
        }
    }

    /// The tools read what the cells show, so the formulas are worked out.
    fn compute_for_tidy(&mut self) {
        let indices = self.engine_indices();
        self.engine.compute_all_dirty(&indices);
    }
}

impl Asks {
    const fn tool(&self) -> TidyTool {
        match self {
            Self::Duplicates { .. } => TidyTool::Duplicates,
            Self::Split(_) => TidyTool::Split,
        }
    }
}
