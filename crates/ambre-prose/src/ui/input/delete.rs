//! Backspace and Delete, by grapheme or by word, and the places beside the
//! caret they read
//! (`features/ambre-spec-prose-text-editing.md section 3`).

use ambre_commands::{ModifierKeys, TextChord, TextReach};
use ambre_core::index::{Pos, Span};
use ambre_core::{Char, Flags, StepDirection};

use super::keys::ProseKey;
use crate::logic::layout::run::LineEdge;
use crate::logic::layout::word_stop;
use crate::message::{DocChar, ProseCommand};
use crate::ui::caret::{Direction, Spot, StepUnit};
use crate::ui::state::{ProseUiState, SendResult};
use ambre_draw::Consumed;

/// How much Backspace or Delete takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Erased {
    Grapheme,
    Word,
    /// Back to the start of the line drawn.
    Line,
}

/// How much `key` takes under `mods` (`PROSE-UI-740`). A word goes with
/// `Ctrl`, or with Option on a Mac. The line goes with Command on a Mac.
pub(super) fn erased_by(key: ProseKey, mods: Flags<ModifierKeys>) -> Erased {
    match key.chord(mods) {
        Some(TextChord::Erase(_, TextReach::Word)) => Erased::Word,
        Some(TextChord::Erase(..)) => Erased::Line,
        _ => Erased::Grapheme,
    }
}

impl ProseUiState {
    /// Backspace, or Delete forward: the selection, else the grapheme or the
    /// word beside the caret, else the join with the paragraph beside it.
    pub(super) fn delete(
        &mut self,
        direction: StepDirection,
        unit: Erased,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let forward = direction == StepDirection::Forward;
        if let Some(command) = self.delete_over_cells() {
            let _ = send(command);
            return Consumed::Yes;
        }
        if self.taken().is_some() {
            self.take_selection(send);
            return Consumed::Yes;
        }
        let Some(cursor) = self.cursor else {
            return Consumed::No;
        };
        let here: Spot = (cursor.block_id, cursor.offset);
        let beside = match unit {
            Erased::Grapheme => self.grapheme_beside(here, direction),
            Erased::Word => self.word_beside(here, direction),
            Erased::Line => self
                .line_start_before(here)
                .or_else(|| self.grapheme_beside(here, direction)),
        };
        let (command, caret) = match beside {
            Some(other) if forward => (
                ProseCommand::DeleteText {
                    block_id: here.0,
                    range: Span::<DocChar>::new(here.1, other),
                },
                here,
            ),
            Some(other) => (
                ProseCommand::DeleteText {
                    block_id: here.0,
                    range: Span::<DocChar>::new(other, here.1),
                },
                (here.0, other),
            ),
            // The Logic thread finds the block beside it, and joins the two
            // or neither (`PROSE-190`). A text the view does not hold has no
            // edge here (`PROSE-UI-696`).
            None if self.run_of(here.0).is_none() => return Consumed::Yes,
            None if self.delete_beside(here.0, direction, send).is_yes() => {
                return Consumed::Yes;
            }
            None => {
                let caret = match self.beside(here.0, direction) {
                    Some(before) if !forward => (before, self.block_len(before).as_end()),
                    _ => here,
                };
                (
                    ProseCommand::JoinBlock {
                        block_id: here.0,
                        pos: here.1,
                        side: direction,
                    },
                    caret,
                )
            }
        };
        if send(command).accepted() {
            self.set_caret(caret);
            self.reveal_caret();
        }
        Consumed::Yes
    }

    /// The start of the line drawn around a place, `None` when the place is
    /// already there.
    fn line_start_before(&self, spot: Spot) -> Option<Pos<DocChar>> {
        let laid = self.to_laid(spot.0, spot.1);
        let run = self.run_of(spot.0)?;
        let (start, _) = run.line_edge(laid, self.caret_affinity, LineEdge::Start);
        Some(self.to_doc(spot.0, start)).filter(|start| *start < spot.1)
    }

    /// The grapheme boundary beside a place, in document offsets, reading the
    /// text the view shows. `None` at the edge of the block.
    fn grapheme_beside(&self, spot: Spot, direction: StepDirection) -> Option<Pos<DocChar>> {
        use unicode_segmentation::UnicodeSegmentation;
        let text = self.shown_text(spot.0)?;
        let boundaries = text
            .grapheme_indices(true)
            .map(|(byte, _)| {
                ambre_core::char_len(text.get(..byte).unwrap_or(""))
                    .as_axis::<DocChar>()
                    .as_end()
            })
            .chain(std::iter::once(
                ambre_core::char_len(&text).as_axis::<DocChar>().as_end(),
            ));
        match direction {
            StepDirection::Forward => boundaries.into_iter().find(|b| *b > spot.1),
            StepDirection::Backward => boundaries.into_iter().rfind(|b| *b < spot.1),
        }
    }

    /// The stop of a step by word from a place, in document offsets, reading
    /// the text the view shows. `None` at the edge of the block.
    fn word_beside(&self, spot: Spot, direction: StepDirection) -> Option<Pos<DocChar>> {
        let mut text = self.shown_text(spot.0)?;
        // The arrow reads the value a field shows, and stops at it as at a
        // word (`PROSE-UI-618`). Here the field is one character.
        if self.page_run(spot.0).is_some() {
            text = text.replace(crate::logic::document::CARRIER, "0");
        }
        let at = ambre_core::char_to_byte(&text, spot.1.as_axis::<Char>());
        let to = word_stop(&text, at, direction)?;
        let before = ambre_core::char_len(text.get(..to.to_usize())?);
        Some(before.as_axis::<DocChar>().as_end())
    }

    /// Where a step by one grapheme or one word goes in a block whose typed
    /// letters no run holds yet. It reads the text the view shows, as a
    /// deletion does (`PROSE-UI-771`). `None` when a run holds them, or for a
    /// move by lines.
    pub(in crate::ui) fn step_in_draft(&self, from: Spot, direction: Direction) -> Option<Spot> {
        let block = from.0;
        if !self.draft.touches(block) || self.provisional_run(block).is_some() {
            return None;
        }
        let (way, unit) = match direction {
            Direction::Left => (StepDirection::Backward, StepUnit::Grapheme),
            Direction::Right => (StepDirection::Forward, StepUnit::Grapheme),
            Direction::WordLeft => (StepDirection::Backward, StepUnit::Word),
            Direction::WordRight => (StepDirection::Forward, StepUnit::Word),
            _ => return None,
        };
        let inside = match unit {
            StepUnit::Grapheme => self.grapheme_beside(from, way),
            StepUnit::Word => self.word_beside(from, way),
        };
        if let Some(offset) = inside {
            return Some((block, offset));
        }
        Some(match (self.reading_neighbour(block, way), way) {
            (Some(next), StepDirection::Forward) => (next, Pos::<DocChar>::ZERO),
            (Some(next), StepDirection::Backward) => (next, self.block_len(next).as_end()),
            (None, _) => from,
        })
    }
}
