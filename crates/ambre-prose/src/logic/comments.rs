//! The seven comment commands (`features/ambre-spec-prose-comments.md`).
//!
//! A thread is an entry of `annots` and a mark of its own key over the
//! passage. The identity is minted once, by the peer that opens the thread
//! (`PROSE-FEAT-001`). Every command commits under [`CommitOrigin::Comment`](ambre_core::crdt::CommitOrigin::Comment), which
//! the undo manager excludes: `Ctrl+Z` never retracts a message a collaborator
//! may have read.

use ambre_core::StoredAsI64;
use ambre_core::index::{self, Pos};
use std::collections::HashMap;

use crate::message::DocChar;
use ambre_core::id::{Comment, Id, Reply, User};
use loro::{LoroList, LoroMap, LoroText, TreeID, UpdateOptions};

use crate::logic::document;
use crate::logic::document::comment::{self, ReplySlot, Span};
use crate::logic::outcome::ProseOutcome;
use crate::message::{ProseEvent, ProseRefusal};

use super::ProseState;
use ambre_core::crdt::CrdtName as _;
use ambre_core::{Authored, Instant};

impl ProseState {
    /// A thread over `range` in `block`, opened by a reply holding `text`
    /// (`PROSE-FEAT-188`).
    ///
    /// A header or a footer is refused: a band is drawn on every page, and a
    /// thread anchored there would sit on all of them. An empty range, or one
    /// the block does not hold, is refused as well.
    pub(super) fn add_comment(
        &mut self,
        block: &TreeID,
        range: index::Span<DocChar>,
        text: &str,
        now: Instant<Authored>,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        if document::is_band(&tree, block) {
            return ProseOutcome::refused(ProseRefusal::CommentInBand);
        }
        if document::is_note(&tree, block) {
            return ProseOutcome::refused(ProseRefusal::CommentInNote);
        }
        let Some(body) = self.body_of(block) else {
            return Self::err_no_block(block);
        };
        let (start, end) = (range.start, range.end);
        if start >= end || end.to_usize() > body.len_unicode() {
            return Self::err_bad_range();
        }
        if self.my_user_id.is_none() {
            return ProseOutcome::refused(ProseRefusal::NoIdentity);
        }
        let id = self.ids.mint();
        let span = Span {
            block: *block,
            start,
            end,
        };
        let written = self.write_thread(&id, span).and_then(|entry| {
            let replies = comment::replies_of(&entry).ok_or(document::WriteError::Refused(
                document::RefusalCause::NoReplyList,
            ))?;
            self.write_reply(&replies, text, now)
        });
        if let Err(e) = written {
            return Self::err_write(e);
        }
        let key = comment::mark_key(&id);
        if let Err(e) = body.mark(
            start.to_usize()..end.to_usize(),
            key.as_str(),
            id.to_hyphenated(),
        ) {
            return Self::err_write(e);
        }
        self.commit_comments()
    }

    /// A reply at the end of thread `id`, which reopens it
    /// (`PROSE-FEAT-190`, `PROSE-FEAT-079`).
    pub(super) fn reply_to_comment(
        &mut self,
        id: &Id<Comment>,
        text: &str,
        now: Instant<Authored>,
    ) -> ProseOutcome {
        let Some(entry) = comment::entry(&self.doc, &self.roots, id) else {
            return ProseOutcome::refused(ProseRefusal::NoSuchComment(*id));
        };
        if self.my_user_id.is_none() {
            return ProseOutcome::refused(ProseRefusal::NoIdentity);
        }
        let Some(replies) = comment::replies_of(&entry) else {
            return Self::err_write(document::WriteError::Refused(
                document::RefusalCause::NoReplyList,
            ));
        };
        if let Err(e) = self.write_reply(&replies, text, now) {
            return Self::err_write(e);
        }
        if let Err(e) = entry.insert(document::AnnotKey::Resolved, false) {
            return Self::err_write(e);
        }
        self.commit_comments()
    }

    /// Close or reopen thread `id`, whoever opened it (`PROSE-FEAT-187`).
    pub(super) fn set_thread_state(
        &mut self,
        id: &Id<Comment>,
        state: ambre_core::ThreadState,
    ) -> ProseOutcome {
        let Some(entry) = comment::entry(&self.doc, &self.roots, id) else {
            return ProseOutcome::refused(ProseRefusal::NoSuchComment(*id));
        };
        if let Err(e) = entry.insert(document::AnnotKey::Resolved, state.is_resolved()) {
            return Self::err_write(e);
        }
        self.commit_comments()
    }

    /// Remove thread `id` and its mark, and leave the text under it
    /// (`PROSE-FEAT-200`, `PROSE-FEAT-279`).
    ///
    /// Only this thread's key is taken off, so another thread over the same
    /// characters keeps its span (`PROSE-FEAT-201`).
    pub(super) fn delete_comment(&mut self, id: &Id<Comment>) -> ProseOutcome {
        if comment::entry(&self.doc, &self.roots, id).is_none() {
            return ProseOutcome::refused(ProseRefusal::NoSuchComment(*id));
        }
        if let Err(e) = self.remove_thread(id) {
            return Self::err_write(e);
        }
        self.commit_comments()
    }

    /// Remove reply `reply` of thread `id`, or the thread when the reply is
    /// its head (`PROSE-FEAT-197`, `PROSE-FEAT-081`). Only its author may
    /// (`PROSE-FEAT-198`).
    pub(super) fn delete_reply(&mut self, id: &Id<Comment>, reply: &Id<Reply>) -> ProseOutcome {
        let (list, index) = match self.own_reply(id, reply) {
            Ok(found) => found,
            Err(outcome) => return outcome,
        };
        let removed = if index == Pos::<ReplySlot>::ZERO {
            self.remove_thread(id)
        } else {
            list.delete(index.to_usize(), 1)
                .map_err(document::WriteError::from)
        };
        if let Err(e) = removed {
            return Self::err_write(e);
        }
        self.commit_comments()
    }

    /// Rewrite reply `reply` of thread `id`. Only its author may
    /// (`PROSE-FEAT-195`, `PROSE-FEAT-080`), and the reply then says when it
    /// was corrected (`PROSE-FEAT-514`).
    pub(super) fn edit_reply(
        &mut self,
        id: &Id<Comment>,
        reply: &Id<Reply>,
        text: &str,
        now: Instant<Authored>,
    ) -> ProseOutcome {
        let (list, index) = match self.own_reply(id, reply) {
            Ok(found) => found,
            Err(outcome) => return outcome,
        };
        let found = comment::reply_at(&list, index).and_then(|map| {
            match map.get(document::ReplyKey::Text) {
                Some(loro::ValueOrContainer::Container(loro::Container::Text(text))) => {
                    Some((map, text))
                }
                _ => None,
            }
        });
        let Some((map, body)) = found else {
            return Self::err_write(document::WriteError::Refused(
                document::RefusalCause::ReplyEmpty,
            ));
        };
        // A text sent back as it was corrects nothing, so no mark says so.
        if body.to_string() == text {
            return ProseOutcome::nothing();
        }
        if let Err(e) = body.update(text, UpdateOptions::default()) {
            return Self::err_write(e);
        }
        if let Err(e) = map.insert(document::ReplyKey::Edited, now.to_i64_saturating()) {
            return Self::err_write(e);
        }
        self.commit_comments()
    }

    /// Every thread, marked or orphaned, as the view lists it.
    #[must_use]
    pub fn comments(&self) -> Vec<crate::message::CommentThread> {
        comment::threads(&self.doc, &self.roots, &self.binder())
    }

    /// Rewrite the cached anchor of every thread whose mark sits elsewhere
    /// than the cache says (`PROSE-FEAT-076`). A thread whose mark is gone
    /// keeps the last position it held (`PROSE-FEAT-203`).
    ///
    /// A keystroke reads the blocks the caches name, never the whole text. The
    /// whole text is read only for a thread missing from its block and not yet
    /// known to be an orphan. That is a mark a split carried away, or a thread
    /// that just lost its text. Returns whether anything was written.
    pub(super) fn refresh_anchors(&mut self) -> bool {
        let ids = comment::all(&self.doc, &self.roots);
        if ids.is_empty() {
            return false;
        }
        let tree = document::blocks(&self.doc);
        let mut blocks: Vec<TreeID> = ids
            .iter()
            .filter_map(|id| comment::entry(&self.doc, &self.roots, id))
            .filter_map(|entry| comment::cached(&entry))
            .map(|span| span.block)
            .filter(|block| document::node_of(&tree, block).is_some())
            .collect();
        blocks.sort_unstable();
        blocks.dedup();
        let mut spans = comment::live_spans(&self.doc, &blocks);
        let lost = ids
            .iter()
            .any(|id| !spans.contains_key(id) && !self.orphans.contains(id));
        if lost {
            spans = comment::live_spans(&self.doc, &comment::text_blocks(&self.doc, &self.roots));
            self.orphans = ids
                .iter()
                .filter(|id| !spans.contains_key(id))
                .copied()
                .collect();
        }
        self.write_anchors(&ids, &spans)
    }

    fn write_anchors(&self, ids: &[Id<Comment>], spans: &HashMap<Id<Comment>, Span>) -> bool {
        let mut wrote = false;
        for id in ids {
            let (Some(entry), Some(span)) =
                (comment::entry(&self.doc, &self.roots, id), spans.get(id))
            else {
                continue;
            };
            if comment::cached(&entry).as_ref() == Some(span) {
                continue;
            }
            if let Err(e) = Self::write_anchor(&entry, *span) {
                tracing::error!("Prose: the anchor of comment {id} was not cached: {e}");
                continue;
            }
            wrote = true;
        }
        wrote
    }

    /// The entry of a new thread: its kind, its anchor, open, no reply yet.
    pub(super) fn write_thread(
        &self,
        id: &Id<Comment>,
        span: Span,
    ) -> Result<document::Fields<document::AnnotKey>, document::WriteError> {
        let annots = document::annots(&self.doc);
        let entry = annots
            .insert_container(&id.to_hyphenated(), LoroMap::new())
            .map(document::Fields::new)?;
        entry.insert(
            document::AnnotKey::Kind,
            document::AnnotKind::Comment.as_str(),
        )?;
        entry.insert(document::AnnotKey::Resolved, false)?;
        Self::write_anchor(&entry, span)?;
        entry.insert_container(document::AnnotKey::Replies, LoroList::new())?;
        Ok(entry)
    }

    fn write_anchor(
        entry: &document::Fields<document::AnnotKey>,
        span: Span,
    ) -> Result<(), document::WriteError> {
        entry.insert(document::AnnotKey::AnchorBlock, span.block.to_string())?;
        entry.insert(document::AnnotKey::AnchorStart, i64::from(span.start.get()))?;
        entry
            .insert(document::AnnotKey::AnchorEnd, i64::from(span.end.get()))
            .map_err(document::WriteError::from)
    }

    /// One reply at the end of `list`, stamped from the session identity and
    /// never from the command (`PROSE-FEAT-077`).
    fn write_reply(
        &self,
        list: &LoroList,
        text: &str,
        now: Instant<Authored>,
    ) -> Result<(), document::WriteError> {
        let user = self.my_user_id.ok_or(document::WriteError::NoIdentity)?;
        let reply = list
            .push_container(LoroMap::new())
            .map(document::Fields::<document::ReplyKey>::new)?;
        reply.insert(
            document::ReplyKey::Id,
            self.ids.mint::<Id<Reply>>().to_hyphenated(),
        )?;
        reply.insert(
            document::ReplyKey::Author,
            self.my_name
                .clone()
                .map(ambre_core::Validated::into_string)
                .unwrap_or_default(),
        )?;
        reply.insert(document::ReplyKey::User, user.to_string())?;
        reply.insert(document::ReplyKey::Created, now.to_i64_saturating())?;
        let body = reply.insert_container(document::ReplyKey::Text, LoroText::new())?;
        body.insert(0, text).map_err(document::WriteError::from)
    }

    /// The list holding reply `reply` of thread `id`, and its place, when the
    /// caller wrote it.
    ///
    /// A peer running other code writes to the CRDT directly, so the check
    /// reads the user the reply binds to, never the field it fills.
    fn own_reply(
        &self,
        id: &Id<Comment>,
        reply: &Id<Reply>,
    ) -> Result<(LoroList, Pos<ReplySlot>), ProseOutcome> {
        let entry = comment::entry(&self.doc, &self.roots, id)
            .ok_or_else(|| ProseOutcome::refused(ProseRefusal::NoSuchComment(*id)))?;
        let list = comment::replies_of(&entry)
            .ok_or_else(|| ProseOutcome::refused(ProseRefusal::NoSuchReply(*reply)))?;
        let wanted = reply.to_hyphenated();
        let binder = self.binder();
        let named: Vec<(Pos<ReplySlot>, Option<Id<User>>)> = comment::reply_slots(&list)
            .into_iter()
            .filter_map(|slot| {
                let map = comment::reply_at(&list, slot)?;
                (document::read_string(&map, document::ReplyKey::Id)? == wanted)
                    .then(|| (slot, comment::reply_author(&map, &binder)))
            })
            .collect();
        if named.is_empty() {
            return Err(ProseOutcome::refused(ProseRefusal::NoSuchReply(*reply)));
        }
        // The reply binds to its writer, never to the field it fills
        // (`PROSE-FEAT-358`): a reply another member forged under this
        // identifier is not this user's.
        let me = self.my_user_id;
        let Some((index, _)) = named
            .into_iter()
            .find(|(_, author)| me.is_some() && *author == me)
        else {
            return Err(ProseOutcome::refused(ProseRefusal::NotYourReply));
        };
        Ok((list, index))
    }

    /// Take thread `id`'s mark off every run it covers, then its entry.
    fn remove_thread(&self, id: &Id<Comment>) -> Result<(), document::WriteError> {
        let key = comment::mark_key(id);
        let runs = comment::runs(&self.doc, &comment::text_blocks(&self.doc, &self.roots));
        for (_, span) in runs.iter().filter(|(thread, _)| thread == id) {
            document::get_block_text(&self.doc, &span.block)
                .unmark(span.start.to_usize()..span.end.to_usize(), key.as_str())?;
        }
        document::annots(&self.doc)
            .delete(&id.to_hyphenated())
            .map_err(document::WriteError::from)
    }

    /// Commit a comment command out of the undo stack, and answer the list
    /// it leaves.
    fn commit_comments(&mut self) -> ProseOutcome {
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Comment.as_str());
        self.commit_then(|state| ProseEvent::CommentsUpdated {
            threads: state.comments(),
        })
    }
}

/// The unit tests of the `comments` module.
#[cfg(test)]
#[path = "comments_tests.rs"]
mod tests;
