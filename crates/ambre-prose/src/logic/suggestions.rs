//! Track changes: the interception of typing and deleting, and the accept and
//! reject commands (`features/ambre-spec-prose-track-changes.md`).
//!
//! A suggestion is the real text plus a mark of its own key, and an entry in
//! `annots` naming its author. An intercepted edit is one commit, so an undo
//! takes back the text, the mark and the entry together.

use crate::message::DocChar;
use crate::message::HeldMarks;
use ambre_core::id::{Id, Suggestion};
use ambre_core::index::{Len, Pos, Span};
use loro::{LoroMap, TreeID};

use crate::logic::document;
use crate::logic::document::suggest;
use crate::logic::outcome::ProseOutcome;
use crate::message::{
    EditMode, FindCommand, ProseCommand, ProseEvent, ProseRefusal, SuggestionKind,
    SuggestionVerdict,
};

use super::ProseState;
use ambre_core::crdt::CrdtName as _;

/// What resolving a suggestion does with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Reject,
    Accept,
}

/// The suggestion this session is extending, and the span it covers in one
/// block. The next edit joins it when it touches that span
/// (`PROSE-FEAT-085`), and starts another when it does not (`PROSE-FEAT-086`).
#[derive(Clone, Copy, Debug)]
pub(super) struct Burst {
    id: Id<Suggestion>,
    kind: SuggestionKind,
    block: TreeID,
    start: Pos<DocChar>,
    end: Pos<DocChar>,
}

/// What an intercepted delete does to one segment (`PROSE-FEAT-267`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Treatment {
    /// The caller's own pending insertion: the text goes (`PROSE-FEAT-087`).
    Remove,
    /// Already proposed for deletion: left as it is (`PROSE-FEAT-268`).
    Keep,
    /// Anything else: marked as a suggested deletion (`PROSE-FEAT-088`).
    Mark,
}

/// Whether suggestion mode lets a command through. Typing and deleting are
/// intercepted; reading, moving, commenting, the suggestion commands and the
/// history pass as they are. Every structure and format command is refused.
pub(super) fn passes_while_suggesting(command: &ProseCommand) -> bool {
    !command.is_mutating()
        || matches!(
            command,
            ProseCommand::InsertText { .. }
                | ProseCommand::InsertHeld { .. }
                | ProseCommand::DeleteText { .. }
                | ProseCommand::DeleteRange { .. }
                | ProseCommand::JoinBlock { .. }
                | ProseCommand::Find(
                    FindCommand::ReplaceOne { .. } | FindCommand::ReplaceAll { .. }
                )
                | ProseCommand::Typeset(_)
                | ProseCommand::SetSelectionCase { .. }
                | ProseCommand::StepTableCell { .. }
                | ProseCommand::StampModified { .. }
                | ProseCommand::AddComment { .. }
                | ProseCommand::ReplyToComment { .. }
                | ProseCommand::ResolveComment { .. }
                | ProseCommand::ReopenComment { .. }
                | ProseCommand::DeleteComment { .. }
                | ProseCommand::DeleteReply { .. }
                | ProseCommand::EditCommentReply { .. }
                | ProseCommand::EnableTrackChanges { .. }
                | ProseCommand::Suggestion(_)
                | ProseCommand::Undo
                | ProseCommand::Redo
        )
}

/// What resolving one suggestion did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Settled {
    /// The suggestion was no longer in the document: nothing was written.
    Gone,
    /// Its spans and its entry were acted on.
    Written,
}

impl ProseState {
    /// Turn suggestion mode on or off. Nothing pending is touched
    /// (`PROSE-FEAT-089`), and the burst closes: the next edit starts a
    /// suggestion of its own.
    pub(super) fn enable_track_changes(&mut self, mode: EditMode) -> ProseOutcome {
        if mode == EditMode::Suggesting && self.my_user_id.is_none() {
            return ProseOutcome::refused(ProseRefusal::NoIdentity);
        }
        self.edit_mode = mode;
        self.burst = None;
        ProseOutcome {
            display: vec![self.suggestions_event()],
            update: None,
            ephemeral: None,
        }
    }

    /// Whether this session is suggesting.
    #[must_use]
    pub fn is_suggesting(&self) -> bool {
        self.edit_mode == EditMode::Suggesting
    }

    /// Every pending suggestion, as the view lists it.
    #[must_use]
    pub fn suggestions(&self) -> Vec<crate::message::Suggestion> {
        suggest::pending(&self.doc, &self.roots, &self.binder())
    }

    pub(super) fn suggestions_event(&self) -> ProseEvent {
        ProseEvent::SuggestionsUpdated {
            mode: self.edit_mode,
            suggestions: self.suggestions(),
        }
    }

    /// Typing while suggesting: the text goes in, marked as a suggested
    /// insertion (`PROSE-FEAT-265`), stamped with the session's identity
    /// (`PROSE-FEAT-262`).
    pub(super) fn suggest_insert(
        &mut self,
        block: &TreeID,
        pos: Pos<DocChar>,
        text: &str,
        held: HeldMarks,
    ) -> ProseOutcome {
        let typed = Span::<DocChar>::from_len(pos, ambre_core::char_len(text).as_axis::<DocChar>());
        let proposed = self
            .propose_insert(block, pos, text)
            .and_then(|()| self.write_held(block, typed, held));
        match proposed {
            Ok(()) => self.commit_with(Vec::new()),
            Err(outcome) => outcome,
        }
    }

    /// The writes of [`Self::suggest_insert`], for the caller to commit.
    pub(super) fn propose_insert(
        &mut self,
        block: &TreeID,
        pos: Pos<DocChar>,
        text: &str,
    ) -> Result<(), ProseOutcome> {
        if let Some(refused) = self.refuse_suggesting_in(block) {
            return Err(refused);
        }
        let Some(body) = self.body_of(block) else {
            return Err(Self::err_no_block(block));
        };
        if pos.to_usize() > body.len_unicode() {
            return Err(Self::err_bad_range());
        }
        let length = ambre_core::char_len(text).as_axis::<DocChar>();
        if length.is_zero() {
            return Err(ProseOutcome::nothing());
        }
        let id = match self.joining(SuggestionKind::Insertion, block, pos, pos) {
            Some(id) => id,
            None => match self.write_entry() {
                Ok(id) => id,
                Err(e) => return Err(Self::err_write(e)),
            },
        };
        let end = pos + length;
        let inserted = Span::<DocChar>::new(pos, end);
        if let Err(e) = body.insert(pos.to_usize(), text) {
            return Err(Self::err_write(e));
        }
        if let Err(e) = suggest::strip_inherited(&body, inserted) {
            return Err(Self::err_write(e));
        }
        let key = suggest::mark_key(SuggestionKind::Insertion, &id);
        if let Err(e) = body.mark(inserted.to_usize_range(), key.as_str(), id.to_hyphenated()) {
            return Err(Self::err_write(e));
        }
        self.extend_burst(id, SuggestionKind::Insertion, block, pos, end);
        Ok(())
    }

    /// Deleting while suggesting, over one block or across several. The range
    /// is cut into segments by what covers each one before any text is
    /// touched (`PROSE-FEAT-267`). No block is joined or removed: the text
    /// stays until someone accepts.
    pub(super) fn suggest_delete(
        &mut self,
        anchor: (TreeID, Pos<DocChar>),
        focus: (TreeID, Pos<DocChar>),
    ) -> ProseOutcome {
        match self.propose_delete(anchor, focus) {
            Ok(()) => {
                self.catchup.marks_what_it_deletes();
                self.commit_with(Vec::new())
            }
            Err(outcome) => outcome,
        }
    }

    /// The writes of [`Self::suggest_delete`], for the caller to commit.
    pub(super) fn propose_delete(
        &mut self,
        anchor: (TreeID, Pos<DocChar>),
        focus: (TreeID, Pos<DocChar>),
    ) -> Result<(), ProseOutcome> {
        let pieces = self.pieces(anchor, focus)?;
        if pieces.iter().all(|(_, start, end)| start == end) {
            return Err(ProseOutcome::nothing());
        }
        let me = self.my_user_id;
        let mut plan: Vec<(TreeID, Pos<DocChar>, Pos<DocChar>, Treatment)> = Vec::new();
        for (block, start, end) in &pieces {
            for run in suggest::runs(&self.doc, block, *start, *end) {
                let treatment = self.treatment(&run, me);
                plan.push((*block, run.start, run.end, treatment));
            }
        }
        let marked: Vec<&(TreeID, Pos<DocChar>, Pos<DocChar>, Treatment)> = plan
            .iter()
            .filter(|(.., treatment)| *treatment == Treatment::Mark)
            .collect();
        let id = match marked.first() {
            None => None,
            Some((block, start, end, _)) => {
                match self.joining(SuggestionKind::Deletion, block, *start, *end) {
                    Some(id) => Some(id),
                    None => match self.write_entry() {
                        Ok(id) => Some(id),
                        Err(e) => return Err(Self::err_write(e)),
                    },
                }
            }
        };
        // Back to front, so a removal never moves an offset still to come.
        for (block, start, end, treatment) in plan.iter().rev() {
            let body = document::get_block_text(&self.doc, block);
            let range = Span::<DocChar>::new(*start, *end).to_usize_range();
            let written = match (treatment, id) {
                (Treatment::Remove, _) => body.delete(range.start, range.len()),
                (Treatment::Mark, Some(id)) => body.mark(
                    range,
                    suggest::mark_key(SuggestionKind::Deletion, &id).as_str(),
                    id.to_hyphenated(),
                ),
                _ => Ok(()),
            };
            if let Err(e) = written {
                return Err(Self::err_write(e));
            }
        }
        self.after_delete(&plan, id);
        Ok(())
    }

    /// Propose `text` in the place of `range` of one block, uncommitted, and
    /// answer where the new text ends. One suggestion holds both halves, so
    /// one verdict settles them (`PROSE-FEAT-492`).
    ///
    /// The new text goes after the old one, formatted as its first character.
    /// What this user had suggested inside the range goes at once, as a
    /// deletion takes it.
    pub(super) fn propose_replace(
        &mut self,
        block: &TreeID,
        range: Span<DocChar>,
        text: &str,
    ) -> Result<Pos<DocChar>, ProseOutcome> {
        let plan: Vec<(Span<DocChar>, Treatment)> = self
            .pieces((*block, range.start), (*block, range.end))?
            .iter()
            .flat_map(|(block, start, end)| suggest::runs(&self.doc, block, *start, *end))
            .map(|run| {
                let treatment = self.treatment(&run, self.my_user_id);
                (Span::<DocChar>::new(run.start, run.end), treatment)
            })
            .collect();
        let body = document::get_block_text(&self.doc, block);
        let length = ambre_core::char_len(text).as_axis::<DocChar>();
        let marks = plan.iter().any(|(_, t)| *t == Treatment::Mark);
        if marks || !length.is_zero() {
            let id = self.write_entry().map_err(Self::err_write)?;
            let key = |kind| suggest::mark_key(kind, &id);
            if !length.is_zero() {
                let written = Span::<DocChar>::from_len(range.end, length);
                body.insert(range.end.to_usize(), text)
                    .map_err(Self::err_write)?;
                suggest::strip_inherited(&body, written).map_err(Self::err_write)?;
                suggest::format_like(&body, written, range.start).map_err(Self::err_write)?;
                body.mark(
                    written.to_usize_range(),
                    key(SuggestionKind::Insertion).as_str(),
                    id.to_hyphenated(),
                )
                .map_err(Self::err_write)?;
            }
            for (span, _) in plan.iter().filter(|(_, t)| *t == Treatment::Mark) {
                body.mark(
                    span.to_usize_range(),
                    key(SuggestionKind::Deletion).as_str(),
                    id.to_hyphenated(),
                )
                .map_err(Self::err_write)?;
            }
        }
        let mut end = range.end + length;
        for (span, _) in plan.iter().rev().filter(|(_, t)| *t == Treatment::Remove) {
            let gone = span.to_usize_range();
            body.delete(gone.start, gone.len())
                .map_err(Self::err_write)?;
            end = end.saturating_sub(span.len());
        }
        // The next typed text is a suggestion of its own.
        self.burst = None;
        Ok(end)
    }

    /// Accept or reject one suggestion, or every one.
    pub(super) fn decide_suggestions(&mut self, verdict: SuggestionVerdict) -> ProseOutcome {
        match verdict {
            SuggestionVerdict::Accept { suggestion_id } => {
                self.resolve_suggestion(&suggestion_id, Verdict::Accept)
            }
            SuggestionVerdict::Reject { suggestion_id } => {
                self.resolve_suggestion(&suggestion_id, Verdict::Reject)
            }
            SuggestionVerdict::AcceptAll => self.resolve_all(Verdict::Accept),
            SuggestionVerdict::RejectAll => self.resolve_all(Verdict::Reject),
        }
    }

    /// Apply every span of suggestion `id`, or cancel it (`PROSE-FEAT-083`,
    /// `PROSE-FEAT-273`). A suggestion no longer in the document is nothing
    /// to do, so a second accept changes nothing (`PROSE-FEAT-084`,
    /// `PROSE-FEAT-274`).
    pub(super) fn resolve_suggestion(
        &mut self,
        id: &Id<Suggestion>,
        verdict: Verdict,
    ) -> ProseOutcome {
        match self.settle_suggestion(id, verdict) {
            Ok(Settled::Gone) => ProseOutcome::nothing(),
            Ok(Settled::Written) => self.commit_then(Self::suggestions_event),
            Err(e) => Self::err_write(e),
        }
    }

    /// Resolve every pending suggestion in one commit, each exactly as its
    /// own command would (`PROSE-FEAT-276`). The set is the one pending when
    /// the command starts: the command runs to its end before any remote
    /// delta is read.
    pub(super) fn resolve_all(&mut self, verdict: Verdict) -> ProseOutcome {
        let ids: Vec<Id<Suggestion>> = self
            .suggestions()
            .into_iter()
            .map(|s| s.suggestion_id)
            .collect();
        let mut wrote = false;
        for id in &ids {
            match self.settle_suggestion(id, verdict) {
                Ok(settled) => wrote |= settled == Settled::Written,
                Err(e) => return Self::err_write(e),
            }
        }
        if !wrote {
            return ProseOutcome::nothing();
        }
        self.commit_then(Self::suggestions_event)
    }

    /// Resolve one suggestion without committing, and say whether anything
    /// was written.
    ///
    /// Each span is acted on from its mark, never from the current text around
    /// it (`PROSE-FEAT-010`). Only this identity's key is read, so a span
    /// another suggestion carries is left alone (`PROSE-FEAT-271`,
    /// `PROSE-FEAT-275`). A rejected insertion leaves no trace: its text, its
    /// mark and its entry all go (`PROSE-FEAT-004`).
    fn settle_suggestion(
        &mut self,
        id: &Id<Suggestion>,
        verdict: Verdict,
    ) -> Result<Settled, document::WriteError> {
        let spans: Vec<_> =
            suggest::spans(&self.doc, &suggest::text_blocks(&self.doc, &self.roots))
                .into_iter()
                .filter(|(other, ..)| other == id)
                .collect();
        let entry = suggest::entry(&self.doc, &self.roots, id);
        if spans.is_empty() && entry.is_none() {
            return Ok(Settled::Gone);
        }
        for (_, kind, block, start, end) in spans.iter().rev() {
            let body = document::get_block_text(&self.doc, block);
            let range = Span::<DocChar>::new(*start, *end).to_usize_range();
            let removes = matches!(
                (kind, verdict),
                (SuggestionKind::Insertion, Verdict::Reject)
                    | (SuggestionKind::Deletion, Verdict::Accept)
            );
            let written = if removes {
                body.delete(range.start, range.len())
            } else {
                body.unmark(range, suggest::mark_key(*kind, id).as_str())
            };
            written?;
        }
        if entry.is_some() {
            document::annots(&self.doc).delete(&id.to_hyphenated())?;
        }
        if self.burst.is_some_and(|burst| burst.id == *id) {
            self.burst = None;
        }
        Ok(Settled::Written)
    }

    /// A header, a footer or a note is refused while suggesting. The pending
    /// list walks the flow alone, so a suggestion there could never be
    /// accepted.
    fn refuse_suggesting_in(&self, block: &TreeID) -> Option<ProseOutcome> {
        document::is_aside(&document::blocks(&self.doc), block)
            .then(|| ProseOutcome::refused(ProseRefusal::NotWhileSuggesting))
    }

    /// The per-block segments of a delete from `anchor` to `focus`, in
    /// document order.
    #[expect(
        clippy::type_complexity,
        reason = "the axis argument of the index family lengthens a tuple shape that predates it"
    )]
    fn pieces(
        &self,
        anchor: (TreeID, Pos<DocChar>),
        focus: (TreeID, Pos<DocChar>),
    ) -> Result<Vec<(TreeID, Pos<DocChar>, Pos<DocChar>)>, ProseOutcome> {
        for (block, _) in [anchor, focus] {
            if let Some(refused) = self.refuse_suggesting_in(&block) {
                return Err(refused);
            }
        }
        let length_of = |block: &TreeID| -> Option<Pos<DocChar>> {
            let body = self.body_of(block)?;
            Some(Len::<DocChar>::of(body.len_unicode()).as_end())
        };
        if anchor.0 == focus.0 {
            let length = length_of(&anchor.0).ok_or_else(|| Self::err_no_block(&anchor.0))?;
            let (start, end) = (anchor.1.min(focus.1), anchor.1.max(focus.1));
            if end > length {
                return Err(Self::err_bad_range());
            }
            return Ok(vec![(anchor.0, start, end)]);
        }
        let order = self.document_order();
        let at = |block: &TreeID| order.iter().position(|id| id == block);
        let (Some(anchor_at), Some(focus_at)) = (at(&anchor.0), at(&focus.0)) else {
            return Err(Self::err_no_block(&anchor.0));
        };
        let ((head, head_off), (tail, tail_off)) = if anchor_at <= focus_at {
            (anchor, focus)
        } else {
            (focus, anchor)
        };
        let (first, last) = (anchor_at.min(focus_at), anchor_at.max(focus_at));
        let mut out = Vec::new();
        for block in order.get(first..=last).unwrap_or_default() {
            let Some(length) = length_of(block) else {
                continue;
            };
            let start = if *block == head {
                head_off
            } else {
                Pos::<DocChar>::ZERO
            };
            let end = if *block == tail { tail_off } else { length };
            if start > length || end > length {
                return Err(Self::err_bad_range());
            }
            out.push((*block, start, end.max(start)));
        }
        Ok(out)
    }

    /// What a delete does to one run, read from the entries its marks point
    /// at and never from where the run sits (`PROSE-FEAT-260`).
    fn treatment(&self, run: &suggest::Run, me: Option<Id<ambre_core::id::User>>) -> Treatment {
        let owned_by_me = |id: &Id<Suggestion>| {
            suggest::entry(&self.doc, &self.roots, id)
                .and_then(|entry| suggest::owner(&entry, &self.binder()))
                .is_some_and(|owner| Some(owner) == me)
        };
        if run
            .marks
            .iter()
            .any(|(kind, _)| *kind == SuggestionKind::Deletion)
        {
            return Treatment::Keep;
        }
        let mine = run
            .marks
            .iter()
            .any(|(kind, id)| *kind == SuggestionKind::Insertion && owned_by_me(id));
        if mine {
            Treatment::Remove
        } else {
            Treatment::Mark
        }
    }

    /// The suggestion an edit of `kind` over `start..end` in `block` joins.
    /// It is the open burst, when that burst is of the same kind and block,
    /// touches the range, and is still in the document.
    fn joining(
        &self,
        kind: SuggestionKind,
        block: &TreeID,
        start: Pos<DocChar>,
        end: Pos<DocChar>,
    ) -> Option<Id<Suggestion>> {
        let burst = self.burst?;
        let touches =
            burst.kind == kind && burst.block == *block && start <= burst.end && end >= burst.start;
        (touches && suggest::entry(&self.doc, &self.roots, &burst.id).is_some()).then_some(burst.id)
    }

    fn extend_burst(
        &mut self,
        id: Id<Suggestion>,
        kind: SuggestionKind,
        block: &TreeID,
        start: Pos<DocChar>,
        end: Pos<DocChar>,
    ) {
        self.burst = Some(match self.burst {
            Some(burst) if burst.id == id => Burst {
                start: burst.start.min(start),
                end: match kind {
                    // Typed text pushes the end of the burst along with it.
                    SuggestionKind::Insertion => burst.end + end.len_from(start),
                    SuggestionKind::Deletion => burst.end.max(end),
                },
                ..burst
            },
            _ => Burst {
                id,
                kind,
                block: *block,
                start,
                end,
            },
        });
    }

    /// The burst after a delete: a marked deletion extends or opens one, and
    /// removing the caller's own typed text shrinks the insertion it came
    /// from.
    fn after_delete(
        &mut self,
        plan: &[(TreeID, Pos<DocChar>, Pos<DocChar>, Treatment)],
        id: Option<Id<Suggestion>>,
    ) {
        let removed = plan
            .iter()
            .filter(|(.., treatment)| *treatment == Treatment::Remove)
            .fold(Len::<DocChar>::ZERO, |sum, (_, start, end, _)| {
                sum + end.len_from(*start)
            });
        match id {
            Some(id) => {
                let first = plan.iter().find(|(.., t)| *t == Treatment::Mark);
                if let Some((block, start, end, _)) = first {
                    self.extend_burst(id, SuggestionKind::Deletion, block, *start, *end);
                }
            }
            None => {
                if let Some(burst) = self.burst.as_mut()
                    && burst.kind == SuggestionKind::Insertion
                {
                    burst.end = burst.end.saturating_sub(removed).max(burst.start);
                }
            }
        }
    }

    /// A new suggestion's entry: its kind and its author, from the session's
    /// identity and never from a command (`PROSE-FEAT-262`,
    /// `PROSE-FEAT-082`).
    fn write_entry(&self) -> Result<Id<Suggestion>, document::WriteError> {
        let user = self.my_user_id.ok_or(document::WriteError::NoIdentity)?;
        let id: Id<Suggestion> = self.ids.mint();
        let entry = document::annots(&self.doc)
            .insert_container(&id.to_hyphenated(), LoroMap::new())
            .map(document::Fields::<document::AnnotKey>::new)?;
        entry.insert(
            document::AnnotKey::Kind,
            document::AnnotKind::Suggestion.as_str(),
        )?;
        entry.insert(
            document::AnnotKey::Author,
            self.my_name
                .clone()
                .map(ambre_core::Validated::into_string)
                .unwrap_or_default(),
        )?;
        entry.insert(document::AnnotKey::User, user.to_string())?;
        Ok(id)
    }
}

/// The unit tests of the `suggestions` module.
#[cfg(test)]
#[path = "suggestions_tests.rs"]
mod tests;
