//! The marker typed at the start of a paragraph, which starts a list
//! (`features/ambre-spec-prose-lists.md section 3`).
//!
//! The view asks on the text it shows, and the Logic thread decides on the
//! text it holds.

use super::ProseInput;
use crate::message::{ProseCommand, TypedMarker};
use crate::ui::state::{ProseUiState, SendResult};
use ambre_core::index::Pos;
use ambre_draw::Consumed;

impl ProseUiState {
    /// Type a run a key, a dictation or a composition committed, and start a
    /// list when it completes a marker (`PROSE-FEAT-450`).
    ///
    /// A paste and a drop never pass here, so their text stays text
    /// (`PROSE-FEAT-455`). The marker is typed first: it is then in the
    /// history, and an undo of the list gives it back (`PROSE-FEAT-453`).
    /// What follows it in the run waits behind the list, as the next key does
    /// (`PROSE-UI-504`).
    pub(super) fn type_run(
        &mut self,
        text: &str,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let Some((marker, typed, rest)) = self.completed_marker(text) else {
            return self.type_into_menu(text, send);
        };
        let consumed = self.type_into_menu(typed, send);
        let started = self.cursor.is_some_and(|cursor| {
            send(ProseCommand::StartTypedList {
                block_id: cursor.block_id,
                marker,
            })
            .accepted()
        });
        if rest.is_empty() {
            return consumed;
        }
        if started {
            self.queued.push_front(ProseInput::Text(rest.to_owned()));
            return consumed;
        }
        self.type_into_menu(rest, send)
    }

    /// The marker `text` completes at the start of its block, the part of
    /// `text` that completes it, and what follows.
    fn completed_marker<'t>(&self, text: &'t str) -> Option<(TypedMarker, &'t str, &'t str)> {
        let caret = self.cursor?;
        // Typing takes the place of the selection, so it starts there.
        let (block, at) = self
            .selection()
            .map_or((caret.block_id, caret.offset), |(start, _)| start);
        let longest = TypedMarker::ALL.map(|marker| marker.text().len());
        if longest.into_iter().all(|len| at.to_usize() >= len) {
            return None;
        }
        let before: String = if at == Pos::ZERO {
            String::new()
        } else {
            // A block a split just opened is in no layout: the draft holds
            // all that was typed into it.
            self.shown_text(block)
                .unwrap_or_else(|| self.draft.text_of(block, ""))
                .chars()
                .take(at.to_usize())
                .collect()
        };
        TypedMarker::ALL.into_iter().find_map(|marker| {
            let missing = marker.text().strip_prefix(before.as_str())?;
            let rest = text.strip_prefix(missing)?;
            (!missing.is_empty()).then_some((marker, missing, rest))
        })
    }
}
