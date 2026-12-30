//! The comment threads of a sheet (`trame-cell-comments`).
//!
//! `comments_{sheet}` holds one map per thread under a minted id:
//!
//! ```text
//! comments_{sheet} (LoroMap)
//! `-- {thread_id} (LoroMap): anchor: String (the cell key), resolved: bool
//!     `-- replies (LoroList)
//!         `-- [n] (LoroMap): author: String, user_id: String, created_at: i64,
//!             |              edited_at: i64, once the author corrected it
//!             `-- text (LoroText)
//! ```
//!
//! **Why the anchor is the cell key.** A sort and a move change the order of
//! the lines, never their elements, so the thread follows its cell
//! (`TRAME-FEAT-051`). A key no line places is a thread without a cell: the
//! thread stays, and only the delete command removes it (`TRAME-FEAT-052`).
//!
//! **Why the reply is Prose's.** One comment model serves the suite, under one
//! author rule. A reader shows a reply only when every write to it resolves to
//! the user it names (`TRAME-FEAT-054`, `AUTHOR-039`).
//!
//! **Why no comment leaves an undo item.** `Ctrl+Z` reverts what the user
//! typed in a cell. A teammate may have read the comment, so taking it back is
//! a deletion nobody asked for. Every write here commits under
//! [`CommitOrigin::Comment`](ambre_core::crdt::CommitOrigin::Comment), which the
//! history skips (`TRAME-FEAT-057`).

use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Id, Sheet, Thread, User};
use ambre_core::{
    Authored, DisplayName, Flag as _, Instant, StoredAsI64 as _, ThreadState, Validated,
};
use loro::{
    Container, ContainerID, ContainerTrait as _, LoroList, LoroMap, LoroText, LoroValue,
    UpdateOptions, ValueOrContainer,
};

use super::TrameState;
use super::document::SheetIndex;
use super::document::schema::{Fields, ReplyKey, SheetRoot, ThreadKey};
use super::outcome::TrameOutcome;
use crate::message::{
    CellReply, CellThread, ReplyId, ReplyOwner, TrameConstruct, TrameEvent, TrameReport,
};
use crate::{TOTAL_COLS, TOTAL_ROWS};
use ambre_bus::CellPos;
use ambre_bus::interop::{Occurrences, Outcome};
use ambre_core::Count;
use ambre_core::index::Pos;
use ambre_xlsx::report::XlsxConstruct;

impl TrameState {
    /// Seed the user the session belongs to, from `SessionReady`. A comment
    /// reply carries it (`TRAME-FEAT-053`).
    pub fn set_user_id(&mut self, user: Id<User>) {
        self.my_user_id = Some(user);
    }

    /// Seed the display name of the session, from the same `SessionReady`.
    /// A reply shows it beside the user, and nothing decides on it.
    pub fn set_display_name(&mut self, name: Validated<DisplayName>) {
        self.my_name = Some(name);
    }

    /// Write again, under this session, each reply that binds to no user,
    /// for a workbook that lands from a `.ambre` file alone (`TRAME-FEAT-068`,
    /// `DOCFILE-024`). A file lands under a new document, so no reply of it
    /// resolves to its writer. Each copy keeps the name and the stamp the file
    /// gives. In a shared workbook such a reply is a forgery and stays hidden.
    ///
    /// The writes are no gesture: no undo takes them back, and no delta
    /// carries them, as none carries the rest of the file.
    pub fn claim_landed_review(&mut self) {
        let Some(user) = self.my_user_id else {
            return;
        };
        for sheet in self.sheet_order_ids() {
            let root = self.comments_root(&sheet);
            let threads: Vec<String> = root.keys().map(|key| key.to_string()).collect();
            for id in threads {
                let Some(ValueOrContainer::Container(Container::Map(map))) = root.get(&id) else {
                    continue;
                };
                let Some(list) = replies_of(&Fields::<ThreadKey>::new(map)) else {
                    continue;
                };
                for at in 0..list.len() {
                    let Some(ValueOrContainer::Container(Container::Map(map))) = list.get(at)
                    else {
                        continue;
                    };
                    let reply = Fields::<ReplyKey>::new(map);
                    if self.binder().author(&reply, ReplyKey::ALL).is_some() {
                        continue;
                    }
                    if claim_reply(&list, at, &reply, user).is_none() {
                        tracing::warn!("[Logic] a reply of an opened file was not claimed");
                    }
                }
            }
        }
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Comment.as_str());
        self.doc.commit();
        self.last_exported_vv = self.doc.oplog_vv();
    }

    /// The author binding of this document (`AUTHOR-039`).
    pub(super) fn binder(&self) -> ambre_crdt::authored::Binder<'_> {
        ambre_crdt::authored::Binder::new(
            &self.doc,
            self.my_user_id,
            &self.signers,
            &self.container_writers,
        )
    }

    /// The comment map of `sheet`.
    pub(super) fn comments_root(&self, sheet: &Id<Sheet>) -> LoroMap {
        self.sheet_map(SheetRoot::Comments, sheet)
    }

    /// Whether `sheet` holds a thread.
    pub(super) fn holds_threads(&self, sheet: &Id<Sheet>) -> bool {
        !self.comments_root(sheet).is_empty()
    }

    /// Open a thread on the active cell, seeded with a reply holding `text`
    /// (`TRAME-FEAT-058`). An empty text and a session with no user write
    /// nothing (`TRAME-FEAT-059`).
    pub(super) fn add_comment(&mut self, text: &str, now: Instant<Authored>) -> TrameOutcome {
        if text.is_empty() || self.my_user_id.is_none() {
            return TrameOutcome::display_only(Vec::new());
        }
        // The anchor is the key of the cell, so the cell needs its lines. They
        // commit under the materialize origin, which the history skips too.
        if let Err(refused) = self.materialize(self.active) {
            return TrameOutcome::display_only(vec![refused.notice()]);
        }
        let Some(anchor) = self.index.key_at(self.active) else {
            return TrameOutcome::display_only(Vec::new());
        };
        let Some(user) = self.my_user_id else {
            return TrameOutcome::display_only(Vec::new());
        };
        let name = self
            .my_name
            .clone()
            .map(Validated::into_string)
            .unwrap_or_default();
        if !self.open_thread(anchor.as_str(), &name, user, now, text) {
            tracing::warn!("[Logic] a comment thread was not written whole");
        }
        self.commit_comments()
    }

    /// Open a thread on `at` of the active sheet for a note an Excel import
    /// brought, its reply under the name the file gives (`TRAME-IO-111`).
    /// The reply binds to the user who imports it, as a Word import does in
    /// Prose. The file holds no date for a note, so the reply
    /// carries none. The caller commits, inside the import's step. `false`
    /// when nothing was written.
    pub(super) fn import_note(&mut self, at: CellPos, author: &str, text: &str) -> bool {
        let Some(user) = self.my_user_id else {
            return false;
        };
        if self.materialize(at).is_err() {
            return false;
        }
        let Some(anchor) = self.index.key_at(at) else {
            return false;
        };
        self.open_thread(
            anchor.as_str(),
            author,
            user,
            Instant::<Authored>::default(),
            text,
        )
    }

    /// Open a thread for each of up to `room` of `notes`, and count each
    /// note no thread takes, which the import report reads (`TRAME-IO-111`).
    /// Answers how many it took. The caller commits, inside the import's step.
    pub(super) fn import_notes(&mut self, notes: &mut Vec<ImportedNote>, room: usize) -> usize {
        let taken: Vec<_> = notes.drain(..notes.len().min(room)).collect();
        for (at, author, text) in &taken {
            if !self.import_note(*at, author, text) {
                self.notes_dropped = self.notes_dropped.saturating_add(1);
            }
        }
        taken.len()
    }

    /// Write a thread on the cell keyed `anchor`, open, its first reply
    /// `text` under `name` and `user`. One pass writes the whole thread, so
    /// no reply mints a rival list. `false` when no fresh id is left or Loro
    /// refused a write. The caller commits.
    fn open_thread(
        &mut self,
        anchor: &str,
        name: &str,
        user: Id<User>,
        now: Instant<Authored>,
        text: &str,
    ) -> bool {
        let Some(counter) = self.thread_counter else {
            tracing::warn!("[Logic] the session has no fresh thread id");
            return false;
        };
        self.thread_counter = counter.next();
        let thread = Id::<Thread>::mint_from(ambre_core::PeerId::new(self.doc.peer_id()), counter);
        self.comments_root(&self.active_sheet.clone())
            .insert_container(thread.as_str(), LoroMap::new())
            .ok()
            .map(Fields::<ThreadKey>::new)
            .and_then(|entry| {
                entry.insert(ThreadKey::Anchor, anchor).ok()?;
                entry.insert(ThreadKey::Resolved, false).ok()?;
                let replies = entry
                    .insert_container(ThreadKey::Replies, LoroList::new())
                    .ok()?;
                write_reply(&replies, name, user, now, text)
            })
            .is_some()
    }

    /// Append a reply holding `text` to `thread`, and reopen it
    /// (`TRAME-FEAT-061`). A thread the sheet does not hold writes nothing
    /// (`TRAME-FEAT-062`).
    pub(super) fn reply_comment(
        &mut self,
        thread: &Id<Thread>,
        text: &str,
        now: Instant<Authored>,
    ) -> TrameOutcome {
        if text.is_empty() || self.my_user_id.is_none() {
            return TrameOutcome::display_only(Vec::new());
        }
        let Some(entry) = self.thread_entry(thread) else {
            return TrameOutcome::display_only(Vec::new());
        };
        let Some(replies) = replies_of(&entry) else {
            return TrameOutcome::display_only(Vec::new());
        };
        if self.push_reply(&replies, text, now).is_none() {
            tracing::warn!("[Logic] a comment reply was not written whole");
        }
        let _ = entry.insert(ThreadKey::Resolved, false);
        self.commit_comments()
    }

    /// Write `text` in place of the text of `reply`, which then says when it
    /// was corrected (`TRAME-FEAT-109`). A reply another user wrote, a reply
    /// the sheet no longer holds, a blank text and the text it already holds
    /// write nothing (`TRAME-FEAT-110`).
    pub(super) fn edit_reply(
        &mut self,
        thread: &Id<Thread>,
        reply: ReplyId,
        text: &str,
        now: Instant<Authored>,
    ) -> TrameOutcome {
        let own = self.my_user_id;
        let found = self
            .thread_entry(thread)
            .and_then(|entry| replies_of(&entry))
            .and_then(|list| {
                reply_maps(&list)
                    .find(|(id, _)| *id == reply)
                    .map(|(_, map)| map)
            })
            .filter(|map| own.is_some() && bound_user(map, &self.binder()) == own);
        let body = found
            .as_ref()
            .and_then(|map| match map.get(ReplyKey::Text) {
                Some(ValueOrContainer::Container(Container::Text(body))) => Some(body),
                _ => None,
            });
        let Some((map, body)) = found.as_ref().zip(body) else {
            return TrameOutcome::display_only(Vec::new());
        };
        if text.trim().is_empty() || body.to_string() == text {
            return TrameOutcome::display_only(Vec::new());
        }
        if body.update(text, UpdateOptions::default()).is_err()
            || map
                .insert(ReplyKey::Edited, now.to_i64_saturating())
                .is_err()
        {
            tracing::warn!("[Logic] a reply was not corrected whole");
        }
        self.commit_comments()
    }

    /// Resolve or reopen `thread`, whoever opened it (`TRAME-FEAT-063`). A
    /// thread already in `state` writes nothing.
    pub(super) fn set_comment_state(
        &mut self,
        thread: &Id<Thread>,
        state: ThreadState,
    ) -> TrameOutcome {
        let Some(entry) = self.thread_entry(thread) else {
            return TrameOutcome::display_only(Vec::new());
        };
        let resolved = state.is_resolved();
        if matches!(entry.value(ThreadKey::Resolved), Some(LoroValue::Bool(now)) if now == resolved)
        {
            return TrameOutcome::display_only(Vec::new());
        }
        let _ = entry.insert(ThreadKey::Resolved, resolved);
        self.commit_comments()
    }

    /// Remove `thread` with its replies, and leave its cell as it was
    /// (`TRAME-FEAT-064`). Any collaborator may, as in Prose.
    pub(super) fn delete_comment(&mut self, thread: &Id<Thread>) -> TrameOutcome {
        if self.thread_entry(thread).is_none() {
            return TrameOutcome::display_only(Vec::new());
        }
        let _ = self
            .comments_root(&self.active_sheet.clone())
            .delete(thread.as_str());
        self.commit_comments()
    }

    /// One reply at the end of `replies`, stamped from the session and never
    /// from the command (`TRAME-FEAT-053`). `None` when a write was refused.
    fn push_reply(&self, replies: &LoroList, text: &str, now: Instant<Authored>) -> Option<()> {
        let user = self.my_user_id?;
        let name = self
            .my_name
            .clone()
            .map(Validated::into_string)
            .unwrap_or_default();
        write_reply(replies, &name, user, now, text)
    }

    /// Commit the comment writes outside the history, and answer the
    /// threads of the active sheet with the delta.
    fn commit_comments(&mut self) -> TrameOutcome {
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Comment.as_str());
        self.doc.commit();
        let update = self.flush_delta();
        TrameOutcome {
            display: vec![self.sheet_comments_event()],
            update,
            ephemeral: None,
        }
    }

    /// The map of `thread` on the active sheet, when it holds one.
    fn thread_entry(&self, thread: &Id<Thread>) -> Option<Fields<ThreadKey>> {
        match self
            .comments_root(&self.active_sheet.clone())
            .get(thread.as_str())?
        {
            ValueOrContainer::Container(Container::Map(map)) => Some(Fields::new(map)),
            _ => None,
        }
    }

    /// The threads of the active sheet, as [`TrameEvent::SheetComments`]
    /// carries them. It records what it described, so a window answer sends
    /// them again only once the workbook or the sheet moved (`TRAME-UI-223`).
    pub(super) fn sheet_comments_event(&mut self) -> TrameEvent {
        self.comments_sent = Some((self.doc.state_frontiers(), self.active_sheet.clone()));
        self.sheet_comments()
    }

    /// The threads of the active sheet, read again with the signers as they
    /// stand. A signer admitted after a batch binds the replies it wrote
    /// (`AUTHOR-039`).
    #[must_use]
    pub fn sheet_comments(&self) -> TrameEvent {
        TrameEvent::SheetComments(self.threads_of(&self.active_sheet, &self.index))
    }

    /// [`Self::sheet_comments_event`], when the workbook or the active sheet
    /// moved since the last send. A scroll over an unchanged workbook reads
    /// no thread.
    pub(super) fn sheet_comments_if_moved(&mut self) -> Option<TrameEvent> {
        let unchanged = self.comments_sent.as_ref().is_some_and(|(at, sheet)| {
            *sheet == self.active_sheet && *at == self.doc.state_frontiers()
        });
        (!unchanged).then(|| self.sheet_comments_event())
    }

    /// Take each thread of the block `by` moves to the cell it lands on
    /// (`TRAME-389`), uncommitted. A move to another sheet leaves the threads
    /// on the cell they were opened on. A thread lives in the map of its
    /// sheet, and this session would write the copy into another one. Its
    /// replies would then name users who did not write them (`AUTHOR-039`).
    pub(super) fn move_threads(&self, by: &super::formula::relocate::Relocation<'_>) {
        if by.from_sheet != by.to_sheet {
            return;
        }
        for thread in self.threads_of(by.from_sheet, by.to_index) {
            let landed = thread
                .at
                .filter(|&at| by.from.contains(at))
                .and_then(|at| by.to_index.key_at(by.note_landing(at)?));
            if let Some((entry, key)) = self.thread_entry(&thread.id).zip(landed) {
                let _ = entry.insert(ThreadKey::Anchor, key.as_str());
            }
        }
    }

    /// Every thread of `sheet`, in id order so two peers list them alike. Each
    /// is placed by `index`, the line order of that sheet; a key it places
    /// nowhere is a thread without a cell (`TRAME-FEAT-052`).
    pub(super) fn threads_of(&self, sheet: &Id<Sheet>, index: &SheetIndex) -> Vec<CellThread> {
        let root = self.comments_root(sheet);
        let mut ids: Vec<String> = root.keys().map(|key| key.to_string()).collect();
        if ids.is_empty() {
            return Vec::new();
        }
        ids.sort_unstable();
        let binder = self.binder();
        ids.into_iter()
            .filter_map(|id| {
                let ValueOrContainer::Container(Container::Map(map)) = root.get(&id)? else {
                    return None;
                };
                let entry = Fields::<ThreadKey>::new(map);
                let Some(LoroValue::String(anchor)) = entry.value(ThreadKey::Anchor) else {
                    return None;
                };
                let resolved = matches!(
                    entry.value(ThreadKey::Resolved),
                    Some(LoroValue::Bool(true))
                );
                let replies = replies_of(&entry)
                    .map(|list| read_replies(&list, &binder))
                    .unwrap_or_default();
                Some(CellThread {
                    id: Id::<Thread>::from_text(id),
                    at: index.place(&anchor).map(|(at, _)| at),
                    state: ThreadState::resolved_if(resolved),
                    replies,
                })
            })
            .collect()
    }
}

/// One note of a running import: its cell, the author the file names and
/// its text.
pub(super) type ImportedNote = (CellPos, String, String);

/// The notes of one sheet of an Excel import whose cell lies in the grid,
/// each a thread to open (`TRAME-IO-111`). `report` counts each note past
/// the grid as dropped, as the import drops its cell.
pub(super) fn sheet_notes(
    notes: &[ambre_xlsx::model::Note],
    report: &mut TrameReport,
) -> Vec<ImportedNote> {
    let kept: Vec<ImportedNote> = notes
        .iter()
        .filter_map(|note| {
            let (row, col) = (note.at.row.get(), note.at.col.get());
            (row < TOTAL_ROWS.get() && col < TOTAL_COLS.get()).then(|| {
                let at = CellPos::new(Pos::new(row), Pos::new(col));
                (at, note.author.clone(), note.text.clone())
            })
        })
        .collect();
    report.record_count(
        TrameConstruct::Excel(XlsxConstruct::Comment),
        Outcome::Dropped,
        Count::<Occurrences>::of(notes.len() - kept.len()),
    );
    kept
}

/// Write one reply at the end of `replies`: the name, the user, the clock and
/// the body container, in one pass. `None` when Loro refused a write.
pub(super) fn write_reply(
    replies: &LoroList,
    name: &str,
    user: Id<User>,
    now: Instant<Authored>,
    text: &str,
) -> Option<()> {
    let reply = replies
        .push_container(LoroMap::new())
        .ok()
        .map(Fields::<ReplyKey>::new)?;
    reply.insert(ReplyKey::Author, name).ok()?;
    reply.insert(ReplyKey::User, user.to_string()).ok()?;
    reply
        .insert(ReplyKey::Created, now.to_i64_saturating())
        .ok()?;
    let body = reply
        .insert_container(ReplyKey::Text, LoroText::new())
        .ok()?;
    body.insert(0, text).ok()
}

/// Put a copy of `reply`, written under `user`, at its place `at` of
/// `replies`. The copy pushes the original one place down, where it goes.
fn claim_reply(
    replies: &LoroList,
    at: usize,
    reply: &Fields<ReplyKey>,
    user: Id<User>,
) -> Option<()> {
    let name = match reply.value(ReplyKey::Author) {
        Some(LoroValue::String(name)) => name.to_string(),
        _ => String::new(),
    };
    let created = stamp_of(reply, ReplyKey::Created).unwrap_or_default();
    let text = match reply.get(ReplyKey::Text) {
        Some(ValueOrContainer::Container(Container::Text(body))) => body.to_string(),
        _ => String::new(),
    };
    let copy = replies
        .insert_container(at, LoroMap::new())
        .ok()
        .map(Fields::<ReplyKey>::new)?;
    copy.insert(ReplyKey::Author, name).ok()?;
    copy.insert(ReplyKey::User, user.to_string()).ok()?;
    copy.insert(ReplyKey::Created, created.to_i64_saturating())
        .ok()?;
    if let Some(edited) = stamp_of(reply, ReplyKey::Edited) {
        copy.insert(ReplyKey::Edited, edited.to_i64_saturating())
            .ok()?;
    }
    copy.insert_container(ReplyKey::Text, LoroText::new())
        .ok()?
        .insert(0, &text)
        .ok()?;
    replies.delete(at.saturating_add(1), 1).ok()
}

/// The reply list of a thread map.
pub(super) fn replies_of(entry: &Fields<ThreadKey>) -> Option<LoroList> {
    match entry.get(ThreadKey::Replies)? {
        ValueOrContainer::Container(Container::List(list)) => Some(list),
        _ => None,
    }
}

/// The user `reply` names, when every write to it resolves to that user
/// (`TRAME-FEAT-054`).
pub(super) fn bound_user(
    reply: &Fields<ReplyKey>,
    binder: &ambre_crdt::authored::Binder<'_>,
) -> Option<Id<User>> {
    let named = match reply.value(ReplyKey::User)? {
        LoroValue::String(user) => Id::<User>::parse_str(&user).ok()?,
        _ => return None,
    };
    binder
        .author(reply, ReplyKey::ALL)
        .filter(|user| *user == named)
}

/// Each reply of `list` with the id a command names it by, in list order.
fn reply_maps(list: &LoroList) -> impl Iterator<Item = (ReplyId, Fields<ReplyKey>)> + '_ {
    (0..list.len()).filter_map(|at| match list.get(at)? {
        ValueOrContainer::Container(Container::Map(map)) => {
            let ContainerID::Normal { peer, counter, .. } = map.id() else {
                return None;
            };
            let id = ReplyId {
                peer: ambre_core::PeerId::new(peer),
                counter: ambre_core::OpCounter::new(counter),
            };
            Some((id, Fields::<ReplyKey>::new(map)))
        }
        _ => None,
    })
}

/// A clock `reply` stores under `key`, if it stores one.
fn stamp_of(reply: &Fields<ReplyKey>, key: ReplyKey) -> Option<Instant<Authored>> {
    match reply.value(key)? {
        LoroValue::I64(at) => Some(Instant::<Authored>::from_i64(at)),
        _ => None,
    }
}

/// The replies of `list` a reader may show, in list order. Each binds to the
/// user it names, and no other user wrote inside it (`TRAME-FEAT-054`).
fn read_replies(list: &LoroList, binder: &ambre_crdt::authored::Binder<'_>) -> Vec<CellReply> {
    reply_maps(list)
        .filter_map(|(id, reply)| {
            let named = bound_user(&reply, binder)?;
            let author = match reply.value(ReplyKey::Author) {
                Some(LoroValue::String(name)) => {
                    Validated::<DisplayName>::try_from(name.to_string()).ok()
                }
                _ => None,
            };
            let text = match reply.get(ReplyKey::Text)? {
                ValueOrContainer::Container(Container::Text(body)) => body.to_string(),
                _ => return None,
            };
            Some(CellReply {
                id,
                author,
                user: named,
                owner: ReplyOwner::from_bool(binder.own() == Some(named)),
                created_at: stamp_of(&reply, ReplyKey::Created).unwrap_or_default(),
                edited_at: stamp_of(&reply, ReplyKey::Edited),
                text,
            })
        })
        .collect()
}

/// The unit tests of the comment threads.
#[cfg(test)]
#[path = "comments_tests.rs"]
mod tests;
