//! The view's commands caught up with the changes it had not seen when it sent
//! them (`features/ambre-spec-prose-text-editing.md section 3`).
//!
//! The view draws its own edits before the Logic thread takes them, so its
//! positions count a text that lags behind the document. The Logic thread
//! keeps every change the view did not draw, numbered, until the view says it
//! has seen it. A text command is transformed through the ones it had not
//! seen, and each of those through it, so both sides land on one text. A
//! structural command moves its positions through them and draws nothing
//! ahead: the view waits for [`ProseEvent::Synced`] before it edits again.

use ambre_core::index::Pos;
use ambre_core::index::{Delta, Span};
use std::collections::VecDeque;

use crate::message::{CountedSelection, DocChar};

use crate::logic::bands;
use crate::logic::document::rebase;
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::message::{
    BlockId, ProseCommand, ProseEvent, SpellingCommand, StyleCommand, TextEdit, TextStep,
};

use super::ProseState;

/// Where a change of the text came from. Only a command's change may be one
/// the view drew already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ChangeSource {
    /// An import or a remote update: the view never drew it.
    Import,
    /// A command of this view.
    Command,
}

/// What the view drew for the command being dispatched.
#[derive(Debug, Default)]
pub(super) enum Prediction {
    /// Nothing: the change is new to the view.
    #[default]
    None,
    /// A structural change the view took in whole.
    Barrier,
    /// The runs the view drew, in the text the Logic thread holds.
    Text(Vec<TextEdit>),
    /// The runs the view drew for a deletion that marks text rather than take
    /// it out.
    Marking(Vec<TextEdit>),
}

impl Prediction {
    /// What a view would have drawn for `command`, for a caller that holds
    /// no view and keeps no count.
    pub(super) fn drawn_by(command: &ProseCommand) -> Self {
        match command {
            ProseCommand::InsertText { .. }
            | ProseCommand::InsertHeld { .. }
            | ProseCommand::DeleteText { .. }
            | ProseCommand::Typeset(_)
            | ProseCommand::SplitBlock { .. }
            | ProseCommand::JoinBlock { .. }
            | ProseCommand::DeleteRange { .. }
            | ProseCommand::InsertBlock { .. }
            | ProseCommand::InsertBreak { .. } => Self::Barrier,
            _ => Self::None,
        }
    }
}

/// The Logic thread's side of the exchange.
#[derive(Debug, Default)]
pub(super) struct CatchUp {
    /// How many changes the view did not draw so far.
    seq: ambre_core::Seq<crate::message::TextChangeSeq>,
    /// The last of them the view said it applied.
    seen: ambre_core::Seq<crate::message::TextChangeSeq>,
    /// How many text commands the view sent so far.
    acked: ambre_core::Seq<crate::message::TextAck>,
    /// The runs of the changes the view has not said it applied, each with
    /// its number. Each counts positions after every text command taken.
    queue: VecDeque<(ambre_core::Seq<crate::message::TextChangeSeq>, TextStep)>,
    /// What the view drew for the command in dispatch.
    pub(super) predicting: Prediction,
}

impl CatchUp {
    /// Where the text of an insertion drawn at `at` goes now. `None` when its
    /// block is gone.
    fn insertion(
        &mut self,
        at: (BlockId, Pos<DocChar>),
        text: &str,
    ) -> Option<(BlockId, Pos<DocChar>)> {
        self.acked = self.acked.next();
        let n = ambre_core::char_len(text).as_axis::<DocChar>();
        let edit = self.rebase(TextEdit {
            block_id: at.0,
            at: at.1,
            delta: Delta::<DocChar>::from_len(n),
        })?;
        self.predicting = Prediction::Text(if n.is_zero() { Vec::new() } else { vec![edit] });
        Some((edit.block_id, edit.at))
    }

    /// `edit` rewritten to apply after every change the view had not seen,
    /// and those rewritten to apply after it. `None` when nothing is left.
    fn rebase(&mut self, edit: TextEdit) -> Option<TextEdit> {
        let seen = self.seen;
        let mut edit = Some(edit);
        let mut queue = VecDeque::with_capacity(self.queue.len());
        for (seq, other) in self.queue.drain(..) {
            match edit {
                Some(held) if seq > seen => {
                    let (after, parts) = rebase::transform_step(&held, &other);
                    edit = after;
                    queue.extend(parts.into_iter().map(|part| (seq, part)));
                }
                _ => queue.push_back((seq, other)),
            }
        }
        self.queue = queue;
        edit
    }

    /// The changes the view had not seen, in the order they applied.
    fn unseen(&self) -> Vec<TextStep> {
        self.queue
            .iter()
            .filter(|(seq, _)| *seq > self.seen)
            .map(|(_, edit)| *edit)
            .collect()
    }

    /// A place the view sent, moved through what it had not seen.
    fn position(&self, place: rebase::Place) -> rebase::Place {
        rebase::through_all(place, &self.unseen())
    }

    /// A range the view sent, both ends moved through what it had not seen.
    fn range(&self, block: BlockId, range: Span<DocChar>) -> (BlockId, Span<DocChar>) {
        let (start, end) = (range.start.min(range.end), range.start.max(range.end));
        rebase::range_through_all(block, Span::<DocChar>::new(start, end), &self.unseen())
    }

    /// A selection the view sent, both ends moved through what it had not
    /// seen. The view sends the head first, so the tail is an end: text
    /// typed there stays outside. A caret is one place, and stays one.
    fn selection(
        &self,
        anchor: rebase::Place,
        focus: rebase::Place,
    ) -> (rebase::Place, rebase::Place) {
        let (head, tail) = if anchor.0 == focus.0 && focus.1 < anchor.1 {
            (focus, anchor)
        } else {
            (anchor, focus)
        };
        rebase::ends_through_all(head, tail, &self.unseen())
    }

    /// The deletion in dispatch marks the text that is not the user's own
    /// suggestion, so the view learns why that text is back.
    pub(super) fn marks_what_it_deletes(&mut self) {
        if let Prediction::Text(drawn) = &mut self.predicting {
            self.predicting = Prediction::Marking(std::mem::take(drawn));
        }
    }

    /// Stamp a change of the text: whether the view drew it, its number, and
    /// the runs the view applies. A change the view did not draw is queued.
    pub(super) fn stamp(
        &mut self,
        source: ChangeSource,
        edits: Vec<TextStep>,
    ) -> (
        crate::message::ChangeOrigin,
        ambre_core::Seq<crate::message::TextChangeSeq>,
        ambre_core::Seq<crate::message::TextAck>,
        Vec<TextStep>,
    ) {
        let prediction = match source {
            ChangeSource::Command => std::mem::take(&mut self.predicting),
            ChangeSource::Import => Prediction::None,
        };
        use crate::message::ChangeOrigin;
        let steps = |edits: Vec<TextEdit>| -> Vec<TextStep> {
            edits.into_iter().map(TextStep::Edit).collect()
        };
        let taken_back = |drawn: &[TextEdit], edits: Vec<TextStep>| {
            let mut runs = steps(rebase::inverse(drawn));
            runs.extend(edits);
            runs
        };
        let (origin, edits) = match prediction {
            Prediction::None => (ChangeOrigin::Remote, edits),
            Prediction::Barrier => (ChangeOrigin::Local, edits),
            Prediction::Text(drawn) | Prediction::Marking(drawn)
                if steps(rebase::joined(drawn.clone())) == edits =>
            {
                (ChangeOrigin::Local, edits)
            }
            // The document did not do what the view drew: take the drawing
            // back, then show what it did.
            Prediction::Text(drawn) => (ChangeOrigin::Remote, taken_back(&drawn, edits)),
            Prediction::Marking(drawn) => (ChangeOrigin::Marked, taken_back(&drawn, edits)),
        };
        if origin != ChangeOrigin::Local && !edits.is_empty() {
            self.seq = self.seq.next();
            let seq = self.seq;
            self.queue.extend(edits.iter().map(|edit| (seq, *edit)));
        }
        (origin, self.seq, self.acked, edits)
    }
}

impl ProseState {
    /// Move the places of a command the view draws nothing for, through what
    /// it had not seen (`PROSE-UI-185`). Text typed at the end of a range
    /// stays outside it.
    ///
    /// The match is exhaustive, so a new command does not build until it is
    /// classed. One that names a place in a text moves it here or in
    /// [`Self::catch_up`].
    fn move_places(&self, command: &mut ProseCommand) {
        let sync = &self.catchup;
        match command {
            ProseCommand::AddComment {
                block_id, range, ..
            }
            | ProseCommand::Spelling(SpellingCommand::CorrectSpelling {
                block_id, range, ..
            })
            | ProseCommand::Spelling(SpellingCommand::IgnoreSpelling { block_id, range })
            | ProseCommand::Spelling(SpellingCommand::AddToDictionary { block_id, range }) => {
                (*block_id, *range) = sync.range(*block_id, *range);
            }
            ProseCommand::InsertFootnote { block_id, pos, .. }
            | ProseCommand::InsertCrossRef { block_id, pos, .. }
            | ProseCommand::FollowCrossRef { block_id, pos } => {
                (*block_id, *pos) = sync.position((*block_id, *pos));
            }
            ProseCommand::InsertHeaderField {
                part, target, pos, ..
            } => {
                let block = self.band_text(bands::Side::Header, *part, *target);
                *pos = block.map_or(*pos, |block| sync.position((block, *pos)).1);
            }
            ProseCommand::InsertFooterField {
                part, target, pos, ..
            } => {
                let block = self.band_text(bands::Side::Footer, *part, *target);
                *pos = block.map_or(*pos, |block| sync.position((block, *pos)).1);
            }
            ProseCommand::ClearSelectionMarks { anchor, focus }
            | ProseCommand::Style(StyleCommand::ClearSourceProperty { anchor, focus, .. })
            | ProseCommand::CopyRange { anchor, focus, .. }
            | ProseCommand::ToggleSelectionMark { anchor, focus, .. }
            | ProseCommand::MarkSelection { anchor, focus, .. }
            | ProseCommand::SetSelectionParagraph { anchor, focus, .. }
            | ProseCommand::SetSelectionDropCap { anchor, focus, .. }
            | ProseCommand::SetSelectionCase { anchor, focus, .. }
            | ProseCommand::SetSelectionKind { anchor, focus, .. }
            | ProseCommand::ToggleSelectionHeading { anchor, focus, .. }
            | ProseCommand::SetSelectionList { anchor, focus, .. }
            | ProseCommand::SetSelectionStyle { anchor, focus, .. }
            | ProseCommand::Style(StyleCommand::CreateStyleFromSelection { anchor, focus, .. })
            | ProseCommand::CopyFormat { anchor, focus, .. }
            | ProseCommand::Style(StyleCommand::UpdateStyleToMatch { anchor, focus })
            | ProseCommand::IndentSelection { anchor, focus, .. }
            | ProseCommand::MoveSelection { anchor, focus, .. }
            | ProseCommand::DeleteBlocks { anchor, focus }
            // A paste over a selection takes the place of the deletion of it.
            | ProseCommand::Paste {
                at: anchor,
                over: Some(focus),
                ..
            } => {
                (*anchor, *focus) = sync.selection(*anchor, *focus);
            }
            ProseCommand::Paste { at, over: None, .. } => {
                *at = sync.position(*at);
            }
            ProseCommand::UpdateCursor { pos, .. } => {
                (pos.block_id, pos.offset) = sync.position((pos.block_id, pos.offset));
                pos.anchor = pos.anchor.map(|anchor| sync.position(anchor));
            }
            // `catch_up` answers for the place these name.
            ProseCommand::Sync { .. }
            | ProseCommand::InsertText { .. }
            | ProseCommand::InsertHeld { .. }
            | ProseCommand::DeleteText { .. }
            | ProseCommand::DeleteRange { .. }
            | ProseCommand::SplitBlock { .. }
            | ProseCommand::InsertBreak { .. }
            | ProseCommand::JoinBlock { .. }
            | ProseCommand::Typeset(..)
            | ProseCommand::ReadMarks { .. }
            | ProseCommand::CountSelection { .. }
            | ProseCommand::Spelling(SpellingCommand::SuggestSpelling { .. }) => {}
            // These name no place in a text.
            ProseCommand::ListRefTargets => {}
            ProseCommand::InsertBlock { .. }
            | ProseCommand::DeleteBlock { .. }
            | ProseCommand::MoveBlock { .. }
            | ProseCommand::SetHeadingLevel { .. }
            | ProseCommand::SetCodeLang { .. }
            | ProseCommand::SetListStyle { .. }
            | ProseCommand::StartTypedList { .. }
            | ProseCommand::IndentList { .. }
            | ProseCommand::UnindentList { .. }
            | ProseCommand::SetParagraphStyle { .. }
            | ProseCommand::SetTabStop { .. }
            | ProseCommand::InsertTable { .. }
            | ProseCommand::ResizeTableCol { .. }
            | ProseCommand::MergeTableCells { .. }
            | ProseCommand::UnmergeTableCell { .. }
            | ProseCommand::DrawTableBorders(..)
            | ProseCommand::FormatTableCells { .. }
            | ProseCommand::InsertTableLines { .. }
            | ProseCommand::DeleteTableLines { .. }
            | ProseCommand::PickTable { .. }
            | ProseCommand::DeleteTable { .. }
            | ProseCommand::ClearTableCells { .. }
            | ProseCommand::SizeTableCols { .. }
            | ProseCommand::ResizeTableRows { .. }
            | ProseCommand::SetTableWidth { .. }
            | ProseCommand::SetTablePlace { .. }
            | ProseCommand::RepeatHeaderRows { .. }
            | ProseCommand::StepTableCell { .. }
            | ProseCommand::InsertToc { .. }
            | ProseCommand::UpdateTocConfig { .. }
            | ProseCommand::InsertImageFile { .. }
            | ProseCommand::InsertPictures { .. }
            | ProseCommand::ResizeImage { .. }
            | ProseCommand::SetImageAlign { .. }
            | ProseCommand::SetImageWrap { .. }
            | ProseCommand::SetImageDistance { .. }
            | ProseCommand::SetSection { .. }
            | ProseCommand::SetImageAlt { .. }
            | ProseCommand::SetImageCaption { .. }
            | ProseCommand::RetryImageLoad { .. }
            | ProseCommand::ShowPages { .. }
            | ProseCommand::ShowBlock { .. }
            | ProseCommand::FlowWidth { .. }
            | ProseCommand::CountWords
            | ProseCommand::Style(StyleCommand::EditStyle { .. } | StyleCommand::RenameStyle { .. } | StyleCommand::DeleteStyle { .. } | StyleCommand::StopReadingStyle | StyleCommand::RestoreStyle { .. } | StyleCommand::ReadStyle { .. } | StyleCommand::ListStyles)
            | ProseCommand::ReadBlockKind { .. }
            | ProseCommand::CopyPicture(..)
            | ProseCommand::SetHeaderEnabled { .. }
            | ProseCommand::SetFooterEnabled { .. }
            | ProseCommand::SetDifferentFirstPage { .. }
            | ProseCommand::SetBandAlign { .. }
            | ProseCommand::InsertPageNumber { .. }
            | ProseCommand::SetDocumentName { .. }
            | ProseCommand::StampModified { .. }
            | ProseCommand::SetDocumentLocale { .. }
            | ProseCommand::SeedDocumentLocale { .. }
            | ProseCommand::SetPageFormat { .. }
            | ProseCommand::SetEveryPage { .. }
            | ProseCommand::SetDefaultFont { .. }
            | ProseCommand::SeedNewDocument
            | ProseCommand::Find(_)
            | ProseCommand::DeleteFootnote { .. }
            | ProseCommand::ReplyToComment { .. }
            | ProseCommand::ResolveComment { .. }
            | ProseCommand::ReopenComment { .. }
            | ProseCommand::DeleteComment { .. }
            | ProseCommand::DeleteReply { .. }
            | ProseCommand::EditCommentReply { .. }
            | ProseCommand::EnableTrackChanges { .. }
            | ProseCommand::Suggestion(..)
            | ProseCommand::Undo
            | ProseCommand::Redo
            | ProseCommand::Interop(..) => {}
        }
    }

    /// The end of a moved selection, or its start when the end now stands
    /// before it. A peer took the text between them, so nothing is left to
    /// delete there.
    fn end_past(&self, start: rebase::Place, end: rebase::Place) -> rebase::Place {
        let first = if start.0 == end.0 {
            start.1 <= end.1
        } else {
            let mut order = self.document_order().into_iter();
            let ends = [start.0, end.0];
            order
                .find_map(|id| ends.into_iter().find(|block| tree_id(*block) == id))
                .is_none_or(|block| block == start.0)
        };
        if first { end } else { start }
    }

    /// Bring a command up to the text the Logic thread holds. `Err` carries
    /// the whole answer when there is nothing left to dispatch.
    pub(super) fn catch_up(
        &mut self,
        mut command: ProseCommand,
    ) -> Result<ProseCommand, ProseOutcome> {
        self.move_places(&mut command);
        let sync = &mut self.catchup;
        sync.predicting = Prediction::None;
        Ok(match command {
            ProseCommand::Sync { seen } => {
                sync.seen = sync.seen.max(seen);
                let seen = sync.seen;
                sync.queue.retain(|(seq, _)| *seq > seen);
                let mut outcome = ProseOutcome::nothing();
                outcome
                    .display
                    .push(ProseEvent::Synced { acked: sync.acked });
                return Err(outcome);
            }
            ProseCommand::InsertText {
                block_id,
                pos,
                text,
            } => {
                let Some((block_id, pos)) = sync.insertion((block_id, pos), &text) else {
                    return Err(self.nothing_left());
                };
                ProseCommand::InsertText {
                    block_id,
                    pos,
                    text,
                }
            }
            ProseCommand::InsertHeld {
                block_id,
                pos,
                text,
                held,
            } => {
                let Some((block_id, pos)) = sync.insertion((block_id, pos), &text) else {
                    return Err(self.nothing_left());
                };
                ProseCommand::InsertHeld {
                    block_id,
                    pos,
                    text,
                    held,
                }
            }
            ProseCommand::DeleteText { block_id, range } => {
                sync.acked = sync.acked.next();
                let (start, end) = (range.start.min(range.end), range.start.max(range.end));
                if start == end {
                    sync.predicting = Prediction::Text(Vec::new());
                    return Ok(ProseCommand::DeleteText { block_id, range });
                }
                let drawn = TextEdit {
                    block_id,
                    at: start,
                    delta: Delta::<DocChar>::from_len(end.len_from(start)).reversed(),
                };
                // Everything it was to delete is gone already.
                let Some(edit) = sync.rebase(drawn) else {
                    return Err(self.nothing_left());
                };
                sync.predicting = Prediction::Text(vec![edit]);
                ProseCommand::DeleteText {
                    block_id: edit.block_id,
                    range: Span::<DocChar>::from_len(edit.at, edit.delta.magnitude()),
                }
            }
            ProseCommand::Typeset(mut typeset) => {
                // The view counts two edits, and hears of both at once.
                sync.acked = sync.acked.next().next();
                let [form, typed] = typeset.edits();
                let (put, taken) = (sync.rebase(form), sync.rebase(typed));
                let predicted = match (put, taken) {
                    (Some(put), Some(taken))
                        if taken.delta == typed.delta
                            && taken.block_id == put.block_id
                            && put.at == taken.at + taken.delta.magnitude() =>
                    {
                        (typeset.block_id, typeset.at) = (taken.block_id, taken.at);
                        // As the document reports it: one run gone, and the
                        // other in its place.
                        vec![
                            taken,
                            TextEdit {
                                at: taken.at,
                                ..put
                            },
                        ]
                    }
                    // Another edit reached the typed characters. Nothing is
                    // written, and the view takes its drawing back.
                    (put, taken) => {
                        typeset.typed.clear();
                        [put, taken].into_iter().flatten().collect()
                    }
                };
                sync.predicting = Prediction::Text(predicted);
                ProseCommand::Typeset(typeset)
            }
            ProseCommand::SplitBlock { block_id, pos } => {
                sync.predicting = Prediction::Barrier;
                let (block_id, pos) = sync.position((block_id, pos));
                ProseCommand::SplitBlock { block_id, pos }
            }
            ProseCommand::InsertBreak {
                block_id,
                pos,
                kind,
            } => {
                sync.predicting = Prediction::Barrier;
                let (block_id, pos) = sync.position((block_id, pos));
                ProseCommand::InsertBreak {
                    block_id,
                    pos,
                    kind,
                }
            }
            ProseCommand::JoinBlock {
                block_id,
                pos,
                side,
            } => {
                sync.predicting = Prediction::Barrier;
                let (block_id, pos) = sync.position((block_id, pos));
                ProseCommand::JoinBlock {
                    block_id,
                    pos,
                    side,
                }
            }
            ProseCommand::DeleteRange { anchor, focus } => {
                sync.predicting = Prediction::Barrier;
                let asked = (anchor, focus);
                let (anchor, focus) = sync.selection(anchor, focus);
                let focus = if (anchor, focus) == asked {
                    focus
                } else {
                    self.end_past(anchor, focus)
                };
                ProseCommand::DeleteRange { anchor, focus }
            }
            ProseCommand::InsertBlock { .. } => {
                sync.predicting = Prediction::Barrier;
                command
            }
            ProseCommand::Spelling(SpellingCommand::SuggestSpelling { block_id, range }) => {
                // The answer names the range as the view sent it, so the view
                // knows its question.
                let moved = sync.range(block_id, range);
                return Err(self.suggest_spelling(moved, (block_id, range)));
            }
            ProseCommand::CountSelection { selection } => {
                let moved = match selection {
                    CountedSelection::Text { anchor, focus } => CountedSelection::Text {
                        anchor: sync.position(anchor),
                        focus: sync.position(focus),
                    },
                    CountedSelection::Cells { .. } => selection,
                };
                return Err(self.selection_counted(moved, selection));
            }
            ProseCommand::ReadMarks { anchor, focus } => {
                // The answer names the selection as the view sent it, so the
                // view can tell it from a later one (`PROSE-UI-057`).
                let moved = (sync.position(anchor), sync.position(focus));
                let mut outcome = self.read_marks(moved.0, moved.1);
                for event in &mut outcome.display {
                    if let ProseEvent::SelectionMarks {
                        anchor: a,
                        focus: f,
                        ..
                    } = event
                    {
                        (*a, *f) = (anchor, focus);
                    }
                }
                return Err(outcome);
            }
            other => other,
        })
    }

    /// What is left of a text command that wrote nothing: the view drew it,
    /// so it takes the drawing back. One it drew nothing for is
    /// acknowledged all the same, since the view counts the answers.
    pub(super) fn settle(&mut self, outcome: &mut ProseOutcome) {
        if matches!(
            self.catchup.predicting,
            Prediction::Text(_) | Prediction::Marking(_)
        ) {
            let (origin, seq, acked, edits) = self.catchup.stamp(ChangeSource::Command, Vec::new());
            outcome.display.push(ProseEvent::TextChanged {
                origin,
                seq,
                acked,
                edits,
                removed: Vec::new(),
            });
        }
    }

    /// The answer to a text command a concurrent change left nothing of.
    fn nothing_left(&mut self) -> ProseOutcome {
        self.catchup.predicting = Prediction::Text(Vec::new());
        let mut outcome = ProseOutcome::nothing();
        self.settle(&mut outcome);
        outcome
    }
}

/// The unit tests of the `catchup` module.
#[cfg(test)]
#[path = "catchup_tests.rs"]
mod tests;
