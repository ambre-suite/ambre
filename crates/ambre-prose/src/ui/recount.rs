//! When the view asks the Logic thread to count: the document once its text
//! stays still, and the selection once it rests
//! (`features/ambre-spec-prose-word-count.md section 2`).
//!
//! The view holds the text of the pages around the screen alone, so it
//! counts nothing itself.

use ambre_core::index::Pos;
use ambre_core::{Count, FracMs, Instant, PageLoad, TimeSpan};

use crate::logic::layout::run::LayoutVersion;
use crate::message::{BlockId, DocChar, ProseCommand, SelectionCount, Words};
use crate::ui::state::{Changed, ProseUiState, RECOUNT_DELAY};

/// The two ends of a selection of text, the first one first.
type Ends = ((BlockId, Pos<DocChar>), (BlockId, Pos<DocChar>));

/// How long a selection must rest before the view asks for its count
/// (`PROSE-FEAT-516`). A key held down with Shift repeats faster than this.
pub const SELECTION_REST: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(150.0);

/// The count of the selected text: the one asked, and the last one answered.
#[derive(Clone, Debug, Default)]
pub(crate) struct SelectedText {
    /// The selection and the layout the clock runs for, and since when.
    resting: Option<(Asked, Instant<PageLoad>)>,
    asked: Option<Asked>,
    told: Option<(Ends, SelectionCount)>,
}

/// A selection, in the layout it was read in. An edit of a peer inside it
/// moves the layout and not always the ends.
type Asked = (Ends, ambre_core::Seq<LayoutVersion>);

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

    /// The count of the selected text to ask for on this frame, once the
    /// selection rests (`PROSE-FEAT-516`).
    ///
    /// A drag in flight rests on nothing. A selection of cells is counted by
    /// its cells, which the head of the panel shows (`PROSE-UI-475`).
    pub fn selection_query(&mut self, now: Instant<PageLoad>) -> Option<ProseCommand> {
        let held = self
            .selection()
            .filter(|_| self.dragging.is_none() && self.cell_range().is_none())
            .map(|ends| (ends, self.layout_version));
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
        let ((anchor, focus), _) = held;
        (now - since >= SELECTION_REST).then_some(ProseCommand::CountSelection { anchor, focus })
    }

    /// The question [`selection_query`](Self::selection_query) answered
    /// reached the channel. One that did not is asked again next frame.
    pub fn selection_asked(&mut self) {
        let clock = &mut self.selected_text;
        clock.asked = clock.resting.take().map(|(held, _)| held);
    }

    /// Take the count of the selection it names.
    pub(crate) fn take_selection_count(&mut self, ends: Ends, count: SelectionCount) {
        self.selected_text.told = Some((ends, count));
    }

    /// The words of the selected text, which the subtitle of the context
    /// panel shows (`CHROME-241`). `None` with no selection, and until the
    /// count of this very selection arrives (`PROSE-FEAT-517`).
    #[must_use]
    pub fn selected_words(&self) -> Option<Count<Words>> {
        let ends = self.selection()?;
        let (told, count) = self.selected_text.told?;
        (told == ends).then_some(count.words)
    }
}

/// The unit tests of the `recount` module.
#[cfg(test)]
#[path = "recount_tests.rs"]
mod tests;
