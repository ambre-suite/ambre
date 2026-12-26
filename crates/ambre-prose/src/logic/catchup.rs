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

use ambre_core::index::{Delta, Pos, Span};
use std::collections::VecDeque;

use crate::message::DocChar;

use crate::logic::document::rebase;
use crate::logic::outcome::ProseOutcome;
use crate::message::{ProseCommand, ProseEvent, TextEdit};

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
}

impl Prediction {
    /// What a view would have drawn for `command`, for a caller that holds
    /// no view and keeps no count.
    pub(super) fn drawn_by(command: &ProseCommand) -> Self {
        match command {
            ProseCommand::InsertText { .. }
            | ProseCommand::DeleteText { .. }
            | ProseCommand::Typeset(_)
            | ProseCommand::SplitBlock { .. }
            | ProseCommand::DeleteRange { .. }
            | ProseCommand::InsertBlock { .. } => Self::Barrier,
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
    queue: VecDeque<(ambre_core::Seq<crate::message::TextChangeSeq>, TextEdit)>,
    /// What the view drew for the command in dispatch.
    pub(super) predicting: Prediction,
}

impl CatchUp {
    /// `edit` rewritten to apply after every change the view had not seen,
    /// and those rewritten to apply after it. `None` when nothing is left.
    fn rebase(&mut self, edit: TextEdit) -> Option<TextEdit> {
        let seen = self.seen;
        let mut edit = Some(edit);
        let mut queue = VecDeque::with_capacity(self.queue.len());
        for (seq, other) in self.queue.drain(..) {
            match edit {
                Some(held) if seq > seen => {
                    let (after, parts) = rebase::transform(&held, &other);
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
    fn unseen(&self) -> Vec<TextEdit> {
        self.queue
            .iter()
            .filter(|(seq, _)| *seq > self.seen)
            .map(|(_, edit)| *edit)
            .collect()
    }

    /// A position the view sent, moved through what it had not seen.
    fn position(&self, pos: Pos<DocChar>, block: crate::message::BlockId) -> Pos<DocChar> {
        rebase::through_all(pos, block, &self.unseen())
    }

    /// The end of a range the view sent: an insertion at it stays outside.
    fn end(&self, pos: Pos<DocChar>, block: crate::message::BlockId) -> Pos<DocChar> {
        rebase::end_through_all(pos, block, &self.unseen())
    }

    /// A range the view sent, both ends moved through what it had not seen.
    fn range(&self, block: crate::message::BlockId, range: Span<DocChar>) -> Span<DocChar> {
        let (start, end) = (range.start.min(range.end), range.start.max(range.end));
        Span::<DocChar>::new(self.position(start, block), self.end(end, block))
    }

    /// A selection the view sent, both ends moved through what it had not
    /// seen. The view sends the head first, so the tail is an end: text
    /// typed there stays outside.
    fn selection(
        &self,
        anchor: (crate::message::BlockId, Pos<DocChar>),
        focus: (crate::message::BlockId, Pos<DocChar>),
    ) -> (
        (crate::message::BlockId, Pos<DocChar>),
        (crate::message::BlockId, Pos<DocChar>),
    ) {
        if anchor.0 == focus.0 {
            let span = self.range(anchor.0, Span::<DocChar>::new(anchor.1, focus.1));
            ((anchor.0, span.start), (focus.0, span.end))
        } else {
            (
                (anchor.0, self.position(anchor.1, anchor.0)),
                (focus.0, self.end(focus.1, focus.0)),
            )
        }
    }

    /// Stamp a change of the text: whether the view drew it, its number, and
    /// the runs the view applies. A change the view did not draw is queued.
    pub(super) fn stamp(
        &mut self,
        source: ChangeSource,
        edits: Vec<TextEdit>,
    ) -> (
        crate::message::ChangeOrigin,
        ambre_core::Seq<crate::message::TextChangeSeq>,
        ambre_core::Seq<crate::message::TextAck>,
        Vec<TextEdit>,
    ) {
        let prediction = match source {
            ChangeSource::Command => std::mem::take(&mut self.predicting),
            ChangeSource::Import => Prediction::None,
        };
        use crate::message::ChangeOrigin;
        let edits = rebase::joined(edits);
        let (origin, edits) = match prediction {
            Prediction::None => (ChangeOrigin::Remote, edits),
            Prediction::Barrier => (ChangeOrigin::Local, edits),
            Prediction::Text(drawn) if rebase::joined(drawn.clone()) == edits => {
                (ChangeOrigin::Local, edits)
            }
            // The document did not do what the view drew: take the drawing
            // back, then show what it did.
            Prediction::Text(drawn) => {
                let mut runs = rebase::inverse(&drawn);
                runs.extend(edits);
                (ChangeOrigin::Remote, runs)
            }
        };
        if origin == ChangeOrigin::Remote && !edits.is_empty() {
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
            ProseCommand::ApplyMark {
                block_id, range, ..
            }
            | ProseCommand::RemoveMark {
                block_id, range, ..
            }
            | ProseCommand::AddComment {
                block_id, range, ..
            }
            | ProseCommand::CorrectSpelling {
                block_id, range, ..
            }
            | ProseCommand::IgnoreSpelling { block_id, range }
            | ProseCommand::AddToDictionary { block_id, range } => {
                *range = sync.range(*block_id, *range);
            }
            ProseCommand::InsertFootnote { block_id, pos, .. }
            | ProseCommand::InsertCrossRef { block_id, pos, .. }
            | ProseCommand::FollowCrossRef { block_id, pos } => {
                *pos = sync.position(*pos, *block_id);
            }
            ProseCommand::InsertHeaderField { target, pos, .. } => {
                let bands = self.bands();
                let block = match target {
                    crate::message::HfTarget::Regular => bands.header,
                    crate::message::HfTarget::FirstPage => bands.header_first,
                };
                *pos = block.map_or(*pos, |block| sync.position(*pos, block));
            }
            ProseCommand::InsertFooterField { target, pos, .. } => {
                let bands = self.bands();
                let block = match target {
                    crate::message::HfTarget::Regular => bands.footer,
                    crate::message::HfTarget::FirstPage => bands.footer_first,
                };
                *pos = block.map_or(*pos, |block| sync.position(*pos, block));
            }
            ProseCommand::ClearSelectionMarks { anchor, focus }
            | ProseCommand::ClearSourceProperty { anchor, focus, .. }
            | ProseCommand::CopyRange { anchor, focus, .. }
            | ProseCommand::FormatSelection { anchor, focus, .. }
            | ProseCommand::MarkSelection { anchor, focus, .. }
            | ProseCommand::SetSelectionParagraph { anchor, focus, .. }
            | ProseCommand::SetSelectionDropCap { anchor, focus, .. }
            | ProseCommand::SetSelectionKind { anchor, focus, .. }
            | ProseCommand::SetSelectionList { anchor, focus, .. }
            | ProseCommand::SetSelectionStyle { anchor, focus, .. }
            | ProseCommand::CreateStyleFromSelection { anchor, focus, .. }
            | ProseCommand::CopyFormat { anchor, focus, .. }
            | ProseCommand::UpdateStyleToMatch { anchor, focus }
            | ProseCommand::IndentSelection { anchor, focus, .. }
            // A paste over a selection takes the place of the deletion of it.
            | ProseCommand::Paste {
                at: anchor,
                over: Some(focus),
                ..
            } => {
                (*anchor, *focus) = sync.selection(*anchor, *focus);
            }
            ProseCommand::Paste { at, over: None, .. } => {
                at.1 = sync.position(at.1, at.0);
            }
            ProseCommand::UpdateCursor { pos } => {
                pos.offset = sync.position(pos.offset, pos.block_id);
                if let Some((block, offset)) = &mut pos.anchor {
                    *offset = sync.position(*offset, *block);
                }
            }
            // `catch_up` answers for the place these name.
            ProseCommand::Sync { .. }
            | ProseCommand::InsertText { .. }
            | ProseCommand::DeleteText { .. }
            | ProseCommand::DeleteRange { .. }
            | ProseCommand::SplitBlock { .. }
            | ProseCommand::Typeset(..)
            | ProseCommand::ReadMarks { .. }
            | ProseCommand::SuggestSpelling { .. } => {}
            // These name no place in a text.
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
            | ProseCommand::InsertTableRow { .. }
            | ProseCommand::DeleteTableRow { .. }
            | ProseCommand::InsertTableCol { .. }
            | ProseCommand::DeleteTableCol { .. }
            | ProseCommand::ResizeTableCol { .. }
            | ProseCommand::MergeTableCells { .. }
            | ProseCommand::UnmergeTableCell { .. }
            | ProseCommand::SetCellStyle { .. }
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
            | ProseCommand::InsertImage { .. }
            | ProseCommand::InsertImageFile { .. }
            | ProseCommand::ResizeImage { .. }
            | ProseCommand::SetImageAlign { .. }
            | ProseCommand::SetImageAlt { .. }
            | ProseCommand::SetImageCaption { .. }
            | ProseCommand::RetryImageLoad { .. }
            | ProseCommand::ShowPages { .. }
            | ProseCommand::ShowBlock { .. }
            | ProseCommand::FlowWidth { .. }
            | ProseCommand::CountWords
            | ProseCommand::ListStyles
            | ProseCommand::ReadBlockKind { .. }
            | ProseCommand::CopyPicture(..)
            | ProseCommand::SetHeaderEnabled { .. }
            | ProseCommand::SetFooterEnabled { .. }
            | ProseCommand::SetDifferentFirstPage { .. }
            | ProseCommand::SetBandAlign { .. }
            | ProseCommand::StampModified { .. }
            | ProseCommand::SetDocumentLocale { .. }
            | ProseCommand::SetPageFormat { .. }
            | ProseCommand::EditStyle { .. }
            | ProseCommand::RenameStyle { .. }
            | ProseCommand::DeleteStyle { .. }
            | ProseCommand::StopReadingStyle
            | ProseCommand::RestoreStyle { .. }
            | ProseCommand::ReadStyle { .. }
            | ProseCommand::SetDefaultFont { .. }
            | ProseCommand::SeedNewDocument
            | ProseCommand::FindStart { .. }
            | ProseCommand::FindNext
            | ProseCommand::FindPrev
            | ProseCommand::FindClose
            | ProseCommand::ReplaceOne { .. }
            | ProseCommand::ReplaceAll { .. }
            | ProseCommand::EditFootnote { .. }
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
                sync.acked = sync.acked.next();
                let n = ambre_core::char_len(&text).as_axis::<DocChar>();
                let drawn = TextEdit {
                    block_id,
                    at: pos,
                    delta: Delta::<DocChar>::from_len(n),
                };
                let Some(edit) = sync.rebase(drawn) else {
                    return Err(self.nothing_left());
                };
                sync.predicting =
                    Prediction::Text(if n.is_zero() { Vec::new() } else { vec![edit] });
                ProseCommand::InsertText {
                    block_id,
                    pos: edit.at,
                    text,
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
                    block_id,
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
                            && put.at == taken.at + taken.delta.magnitude() =>
                    {
                        typeset.at = taken.at;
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
                ProseCommand::SplitBlock {
                    block_id,
                    pos: sync.position(pos, block_id),
                }
            }
            ProseCommand::DeleteRange { anchor, focus } => {
                sync.predicting = Prediction::Barrier;
                // The view sends the start first. Within one block the order
                // is read off the offsets.
                let (start, end) = if anchor.0 == focus.0 && focus.1 < anchor.1 {
                    (focus, anchor)
                } else {
                    (anchor, focus)
                };
                ProseCommand::DeleteRange {
                    anchor: (start.0, sync.position(start.1, start.0)),
                    focus: (end.0, sync.end(end.1, end.0)),
                }
            }
            ProseCommand::InsertBlock { .. } => {
                sync.predicting = Prediction::Barrier;
                command
            }
            ProseCommand::SuggestSpelling { block_id, range } => {
                // The answer names the range as the view sent it, so the view
                // knows its question.
                let moved = sync.range(block_id, range);
                return Err(self.suggest_spelling(block_id, moved, range));
            }
            ProseCommand::ReadMarks { anchor, focus } => {
                // The answer names the selection as the view sent it, so the
                // view can tell it from a later one (`PROSE-UI-057`).
                let moved = (
                    (anchor.0, sync.position(anchor.1, anchor.0)),
                    (focus.0, sync.position(focus.1, focus.0)),
                );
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
        if matches!(self.catchup.predicting, Prediction::Text(_)) {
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
