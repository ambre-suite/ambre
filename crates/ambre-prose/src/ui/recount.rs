//! When the view asks the Logic thread to count: the document once its text
//! stays still, and the selection once it rests
//! (`features/ambre-spec-prose-word-count.md section 2`).
//!
//! The view holds the text of the pages around the screen alone, so it
//! counts nothing itself.

use ambre_core::{FracMs, Instant, PageLoad, TimeSpan};

use crate::logic::layout::run::LayoutVersion;
use crate::message::{CountedSelection, ProseCommand, SelectionCount};
use crate::ui::state::{Changed, ProseUiState, RECOUNT_DELAY};

/// How long a selection must rest before the view asks for its count
/// (`PROSE-FEAT-516`). A key held down with Shift repeats faster than this.
pub const SELECTION_REST: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(150.0);

/// The count of the selection: the one asked, and the last one answered.
#[derive(Clone, Debug, Default)]
pub(crate) struct SelectedText {
    /// The selection and the layout the clock runs for, and since when.
    resting: Option<(Asked, Instant<PageLoad>)>,
    asked: Option<Asked>,
    told: Option<(CountedSelection, SelectionCount)>,
}

/// A selection, in the layout it was read in. An edit of a peer inside it
/// moves the layout and not always the ends.
type Asked = (CountedSelection, ambre_core::Seq<LayoutVersion>);

impl ProseUiState {
    /// Advance the recount clock by one frame, and answer the recount when
    /// one is due (`PROSE-FEAT-124`).
    ///
    /// A frame that saw a change restarts the wait, so a run of changes costs
    /// one recount, [`RECOUNT_DELAY`] after the last of them. The caller
    /// sends the command it gets back.
    pub fn tick(&mut self, now: Instant<PageLoad>) -> Option<ProseCommand> {
        if std::mem::take(&mut self.changed) == Changed::Changed {
            self.quiet_since = Some(now);
            return None;
        }
        let since = self.quiet_since?;
        if now - since < RECOUNT_DELAY {
            return None;
        }
        self.quiet_since = None;
        Some(ProseCommand::CountWords)
    }

    /// The view shows another document, or a version of this one, and has not
    /// heard its count. No change of the text may ever come to ask for it.
    pub fn owe_recount(&mut self) {
        self.changed = Changed::Changed;
    }

    /// What the selection holds to count: its cells, or the text between its
    /// ends. `None` for a caret.
    fn counted_selection(&self) -> Option<CountedSelection> {
        if let Some(range) = self.cell_range() {
            return Some(CountedSelection::Cells {
                table: range.table,
                rect: range.rect,
            });
        }
        let (anchor, focus) = self.selection()?;
        Some(CountedSelection::Text { anchor, focus })
    }

    /// The count of the selection to ask for on this frame, once it rests
    /// (`PROSE-FEAT-516`). A drag in flight rests on nothing.
    pub fn selection_query(&mut self, now: Instant<PageLoad>) -> Option<ProseCommand> {
        let held = self
            .counted_selection()
            .filter(|_| self.dragging.is_none())
            .map(|selection| (selection, self.layout_version));
        let clock = &mut self.selected_text;
        let Some(held) = held else {
            clock.resting = None;
            return None;
        };
        if clock.asked == Some(held) {
            return None;
        }
        let since = match clock.resting {
            Some((watched, since)) if watched == held => since,
            _ => {
                clock.resting = Some((held, now));
                return None;
            }
        };
        let (selection, _) = held;
        (now - since >= SELECTION_REST).then_some(ProseCommand::CountSelection { selection })
    }

    /// The question [`selection_query`](Self::selection_query) answered
    /// reached the channel. One that did not is asked again next frame.
    pub fn selection_asked(&mut self) {
        let clock = &mut self.selected_text;
        clock.asked = clock.resting.take().map(|(held, _)| held);
    }

    /// Take the count of the selection it names.
    pub(crate) fn take_selection_count(
        &mut self,
        selection: CountedSelection,
        count: SelectionCount,
    ) {
        self.selected_text.told = Some((selection, count));
    }

    /// The selection and its count, which the status bar and the head of the
    /// panel show (`PROSE-FEAT-518`, `CHROME-241`). `None` with no selection,
    /// and until the count of this very selection arrives (`PROSE-FEAT-517`).
    #[must_use]
    pub fn selection_count(&self) -> Option<(CountedSelection, SelectionCount)> {
        let held = self.counted_selection()?;
        self.selected_text.told.filter(|(told, _)| *told == held)
    }
}

/// The unit tests of the `recount` module.
#[cfg(test)]
#[path = "recount_tests.rs"]
mod tests;
