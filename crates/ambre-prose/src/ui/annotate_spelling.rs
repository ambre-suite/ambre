//! The misspelled word the page menu acts on: the press, the menu key and
//! `F7` that name it (`PROSE-UI-449`, `PROSE-UI-452`, `PROSE-UI-453`).

use ambre_core::index::Span;
use ambre_core::{Point, Px, View};

use super::annotate::{Offered, SpellingMenu, SpellingStep};
use crate::logic::outcome::tree_id;
use crate::message::{BlockId, DocChar, ProseCommand, SpellingCommand};
use crate::ui::state::ProseUiState;

impl ProseUiState {
    /// A primary press places the caret alone: it opens nothing and asks
    /// for no suggestion, and it ends the word a menu named
    /// (`PROSE-UI-248`).
    pub fn primary_press_spelling(&mut self) {
        self.spelling = None;
    }

    /// A secondary press at a canvas point. On a misspelled word it names
    /// that word for the page menu. The answer is the command that asks for
    /// its suggestions. Anywhere else the menu names no word
    /// (`PROSE-UI-464`).
    pub fn secondary_press_spelling(&mut self, at: Point<Px<View>>) -> Option<ProseCommand> {
        let Some((block_id, range, _)) = self.misspelling_at(at) else {
            self.spelling = None;
            return None;
        };
        Some(self.name_misspelling(block_id, range))
    }

    /// A long press at a canvas point, on a phone. On a misspelled word it
    /// names that word and asks for the page menu where the finger held. A
    /// phone raises that menu as a sheet (`PROSE-UI-470`, `CHROME-359`). The
    /// answer asks for its suggestions. Anywhere else it changes nothing.
    pub fn long_press_spelling(&mut self, at: Point<Px<View>>) -> Option<ProseCommand> {
        let (block_id, range, _) = self.misspelling_at(at)?;
        self.menu_at = Some(at);
        Some(self.name_misspelling(block_id, range))
    }

    /// The menu names the word at `range` of `block_id`, its suggestions
    /// waiting, and the command that asks for them.
    fn name_misspelling(&mut self, block_id: BlockId, range: Span<DocChar>) -> ProseCommand {
        self.spelling = Some(SpellingMenu {
            block_id,
            range,
            suggestions: Offered::Waiting,
        });
        ProseCommand::Spelling(SpellingCommand::SuggestSpelling { block_id, range })
    }

    /// The misspelled word the caret sits in. A caret alone sits in it inside
    /// or at one of its ends, and a selection when it holds the word whole and
    /// nothing else.
    #[must_use]
    pub fn misspelling_at_caret(&self) -> Option<(BlockId, Span<DocChar>)> {
        let cursor = self.cursor.as_ref()?;
        let ranges = self.misspelled.get(&cursor.block_id)?;
        let range = ranges
            .iter()
            .find(|range| range.start <= cursor.offset && cursor.offset <= range.end)?;
        match cursor.anchor {
            None => Some((cursor.block_id, *range)),
            Some((block, anchor))
                if block == cursor.block_id
                    && anchor.min(cursor.offset) == range.start
                    && anchor.max(cursor.offset) == range.end =>
            {
                Some((cursor.block_id, *range))
            }
            Some(_) => None,
        }
    }

    /// The menu key with the caret in a misspelled word names that word for
    /// the page menu. The answer is the command that asks for its
    /// suggestions. Elsewhere the menu names no word (`PROSE-UI-467`).
    pub fn spelling_at_caret(&mut self) -> Option<ProseCommand> {
        let Some((block_id, range)) = self.misspelling_at_caret() else {
            self.spelling = None;
            return None;
        };
        Some(self.name_misspelling(block_id, range))
    }

    /// `F7` and `Shift+F7`: select the next or the previous misspelled word
    /// of the layout in force, and open the page menu beside it. The answer
    /// is the command that asks for its suggestions. With none that way,
    /// nothing moves (`PROSE-UI-468`).
    pub fn step_misspelling(&mut self, step: SpellingStep) -> Option<ProseCommand> {
        let here = self.cursor.as_ref().and_then(|cursor| {
            let flow = self.flow_index(&tree_id(cursor.block_id))?;
            let other = cursor
                .anchor
                .filter(|(block, _)| *block == cursor.block_id)
                .map_or(cursor.offset, |(_, anchor)| anchor);
            Some((flow, cursor.offset.min(other), cursor.offset.max(other)))
        });
        let mut found: Vec<_> = self
            .misspelled
            .iter()
            .filter_map(|(block, ranges)| {
                let flow = self.flow_index(&tree_id(*block))?;
                Some(ranges.iter().map(move |range| (flow, *block, *range)))
            })
            .flatten()
            .collect();
        found.sort_by_key(|(flow, _, range)| (*flow, range.start));
        let (_, block_id, range) = match (step, here) {
            (SpellingStep::Next, Some((flow, _, end))) => found
                .into_iter()
                .find(|(at, _, range)| (*at, range.start) >= (flow, end)),
            (SpellingStep::Previous, Some((flow, start, _))) => found
                .into_iter()
                .rev()
                .find(|(at, _, range)| (*at, range.start) < (flow, start)),
            (SpellingStep::Next, None) => found.into_iter().next(),
            (SpellingStep::Previous, None) => found.into_iter().last(),
        }?;
        self.cursor = Some(crate::message::CursorPosition {
            block_id,
            offset: range.end,
            anchor: Some((block_id, range.start)),
        });
        self.x_goal = None;
        self.reveal_caret();
        self.menu_at = Some(self.keyboard_menu_anchor());
        Some(self.name_misspelling(block_id, range))
    }
}
