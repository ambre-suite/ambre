//! The ephemeral cursor frame, outbound and inbound
//! (`1-Foundations/ambre-spec-presence.md`).
//!
//! A caret never enters the CRDT, never persists and is not an undo item
//! (`PROSE-058`, `PROSE-UI-010`). Outbound, a local position becomes an encoded
//! `loro::Cursor` inside a postcard frame. Inbound, a frame is keyed by the
//! sender's canonical `Id<User>`. `ambre-sync` resolves that id from the
//! authenticated public key before the frame reaches this thread, so a peer
//! cannot assert another user's caret (`PRESENCE-002`, `PRESENCE-003`).
//!
//! **Why a cursor and not an offset** (`PROSE-004`). An offset names a
//! different character on a peer that has applied an insertion this one has
//! not. A `loro::Cursor` rides the operation it was taken against, so after
//! convergence every peer resolves it to the same absolute position.

use ambre_core::index::Pos;
use loro::cursor::{Cursor, Side};
use loro::{ContainerTrait, TreeID};

use ambre_core::id::{Id, User};

use crate::message::{DocChar, EncodedCursor};
use ambre_core::Payload;

use crate::logic::document;
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::message::{
    BlockId, CaretAudience, CursorPosition, PresencePayload, ProseEvent, RemoteCursor, SampledCaret,
};

use super::ProseState;

/// The caret of one peer: what its last sample named, and where that stands
/// in the document this replica holds.
pub(super) struct PeerCaret {
    block: BlockId,
    cursor: Cursor,
    anchor: Option<(BlockId, Cursor)>,
    /// Cosmetic, and written by this replica alone (`PRESENCE-017`).
    label: Option<ambre_core::Validated<ambre_core::DisplayName>>,
    /// `None` while this replica holds no such place (`PROSE-057`).
    at: Option<CursorPosition>,
}

impl PeerCaret {
    /// The caret `sample` names, not placed yet. `None` when a cursor does
    /// not decode.
    fn sampled(sample: &SampledCaret) -> Option<Self> {
        let decode = |bytes: &Payload<EncodedCursor>| Cursor::decode(bytes.as_bytes()).ok();
        let anchor = match &sample.anchor {
            Some((block, bytes)) => Some((*block, decode(bytes)?)),
            None => None,
        };
        Some(Self {
            block: sample.block_id,
            cursor: decode(&sample.cursor)?,
            anchor,
            label: None,
            at: None,
        })
    }
}

impl ProseState {
    /// Build the wire frame for the local caret, and return it as the outcome's
    /// ephemeral half.
    ///
    /// The local caret is drawn by the view itself, so nothing repaints here.
    /// The display name is stamped by this thread, which already holds it; it is
    /// cosmetic and decides nothing (`PRESENCE-004`).
    pub(super) fn update_cursor(
        &mut self,
        pos: &CursorPosition,
        told: CaretAudience,
    ) -> ProseOutcome {
        let Some(cursor) = self.cursor_at(&tree_id(pos.block_id), pos.offset) else {
            // A caret in a block this document does not carry is no caret at
            // all, and a frame is best-effort: the next sample corrects it.
            return ProseOutcome::nothing();
        };
        // A picture chosen from a file lands after the block the caret sits
        // in (`PROSE-FEAT-485`).
        self.caret = Some(tree_id(pos.block_id));
        if told == CaretAudience::LogicAlone {
            return ProseOutcome::nothing();
        }
        let anchor = pos.anchor.and_then(|(block_id, offset)| {
            self.cursor_at(&tree_id(block_id), offset)
                .map(|cursor| (block_id, Payload::new(cursor.encode())))
        });
        self.last_frame = self.frame(Some(SampledCaret {
            block_id: pos.block_id,
            cursor: Payload::new(cursor.encode()),
            anchor,
        }));
        ProseOutcome::sample(self.last_frame.clone())
    }

    /// A presence sample as it travels, under the name this session shows.
    fn frame(
        &self,
        caret: Option<SampledCaret>,
    ) -> Option<ambre_core::Payload<ambre_core::EphemeralBytes>> {
        let payload = PresencePayload {
            caret,
            display_name: self.my_name.clone(),
        };
        match postcard::to_allocvec(&payload) {
            Ok(bytes) => Some(ambre_core::Payload::new(bytes)),
            Err(e) => {
                tracing::warn!("Prose: the presence sample could not be encoded: {e}");
                None
            }
        }
    }

    /// The sample that tells the other sessions this one is open: the last one
    /// sent, or one with no caret (`PROSE-130`). Sent once the document is
    /// ready, so a session that never moves its caret still counts as running
    /// (`PROSE-121`).
    pub fn announce(&mut self) -> Option<ambre_core::Payload<ambre_core::EphemeralBytes>> {
        self.last_frame.clone().or_else(|| self.frame(None))
    }

    /// The answer owed to a session that joined since this one last spoke:
    /// it has not heard of this one yet. Taken once per newcomer.
    pub fn take_greeting(&mut self) -> Option<ambre_core::Payload<ambre_core::EphemeralBytes>> {
        if std::mem::take(&mut self.owe_greeting) == super::Greeting::Given {
            return None;
        }
        self.announce()
    }

    /// Whether a session of `user_id` is open on this document, as far as this
    /// peer knows.
    #[must_use]
    pub(crate) fn is_live(&self, user_id: &Id<User>) -> bool {
        self.live.contains(user_id)
    }

    /// Note that `user_id` has a session open on this document. A sample of
    /// the local user comes here alone and paints no caret (`PRESENCE-018`).
    /// The sweep still keeps what that session can undo.
    pub fn note_live(&mut self, user_id: Id<User>) {
        // A session this one has not met has not heard of it either.
        if self.live.insert(user_id) {
            self.owe_greeting = super::Greeting::Owed;
        }
    }

    /// Apply a remote presence sample.
    ///
    /// The author is the Sync-resolved `from_user_id`, never read from the
    /// payload. Nothing here touches the document, its history or the export
    /// cursor (`PROSE-058`). A frame naming a block this peer has not received,
    /// or one already tombstoned, draws no caret and raises nothing
    /// (`PROSE-057`). The caret shows once the delta lands
    /// ([`Self::follow_peers`]).
    pub fn apply_ephemeral(
        &mut self,
        from_user_id: Id<User>,
        payload: &ambre_core::Payload<ambre_core::EphemeralBytes>,
    ) -> Vec<ProseEvent> {
        let frame: PresencePayload = match postcard::from_bytes(payload.as_bytes()) {
            Ok(frame) => frame,
            Err(e) => {
                tracing::warn!("Prose: a presence sample was malformed: {e}");
                return Vec::new();
            }
        };
        self.note_live(from_user_id);
        let Some(mut caret) = frame.caret.as_ref().and_then(PeerCaret::sampled) else {
            // A session that runs and shows no caret.
            self.presence.remove(&from_user_id);
            return vec![self.live_presence_event()];
        };
        // The sender writes its name, so the label ends on the handle of the
        // user Sync resolved, which no sender writes (`PRESENCE-017`).
        caret.label = Some(ambre_core::attributed_label(
            &from_user_id,
            frame.display_name.as_ref(),
        ));
        caret.at = self.resolve(&mut caret);
        self.presence.insert(from_user_id, caret);
        vec![self.live_presence_event()]
    }

    /// Place each peer's caret again after the document changed, and answer
    /// the live set when one moved (`PROSE-175`). A peer sends no sample for
    /// the text it types, and a sample may arrive before the block it names.
    pub(super) fn follow_peers(&mut self, events: &mut Vec<ProseEvent>) {
        let mut peers = std::mem::take(&mut self.presence);
        let mut moved = false;
        for caret in peers.values_mut() {
            let at = self.resolve(caret);
            moved |= at != caret.at;
            caret.at = at;
        }
        self.presence = peers;
        if moved {
            events.push(self.live_presence_event());
        }
    }

    /// The users with a session open on this document, as far as this peer
    /// knows: the collaborators the header shows
    /// (`CHROME-264`).
    #[must_use]
    pub fn live_peers(&self) -> Vec<Id<User>> {
        self.live.iter().copied().collect()
    }

    /// Forget a peer's caret, when the session says they left.
    pub fn drop_presence(&mut self, user_id: Id<User>) -> Vec<ProseEvent> {
        self.live.remove(&user_id);
        if self.presence.remove(&user_id).is_none() {
            return Vec::new();
        }
        vec![self.live_presence_event()]
    }

    /// One remote peer's last resolved caret, for a test and for the overlay's
    /// own reads.
    #[must_use]
    pub fn presence_of(&self, user_id: Id<User>) -> Option<CursorPosition> {
        self.presence.get(&user_id)?.at
    }

    /// The whole live peer set, which the view adopts whole: a departure is the
    /// absence of an entry (`PRESENCE-009`).
    fn live_presence_event(&self) -> ProseEvent {
        let mut cursors: Vec<RemoteCursor> = self
            .presence
            .iter()
            .filter_map(|(user_id, caret)| {
                Some(RemoteCursor {
                    user_id: *user_id,
                    display_name: caret.label.clone(),
                    position: caret.at?,
                })
            })
            .collect();
        // By user, so two peers hand the overlay the same list in one order.
        ambre_core::order::sort_by_id(&mut cursors, |cursor| cursor.user_id);
        ProseEvent::RemoteCursors { cursors }
    }

    /// Where a peer's caret stands on this replica, or `None` when its block
    /// has not arrived or is deleted (`PROSE-057`).
    fn resolve(&self, caret: &mut PeerCaret) -> Option<CursorPosition> {
        let offset = self.follow(caret.block, &mut caret.cursor)?;
        let anchor = match &mut caret.anchor {
            Some((block, cursor)) => Some((*block, self.follow(*block, cursor)?)),
            None => None,
        };
        Some(CursorPosition {
            block_id: caret.block,
            offset,
            anchor,
        })
    }

    /// Where `cursor` stands now, as [`Self::place_of`] reads it. A cursor
    /// whose character was deleted is replaced by one on a live character.
    /// The walk of the history that finds its place then runs once.
    fn follow(&self, block: BlockId, cursor: &mut Cursor) -> Option<Pos<DocChar>> {
        self.body_of(&tree_id(block))?;
        let resolved = self.doc.get_cursor_pos(cursor).ok()?;
        if let Some(update) = resolved.update {
            *cursor = update;
        }
        u32::try_from(resolved.current.pos)
            .ok()
            .map(Pos::<DocChar>::new)
    }

    /// Where `cursor` stands now in the text of the live block `block`.
    pub(super) fn place_of(&self, block: BlockId, cursor: &Cursor) -> Option<Pos<DocChar>> {
        self.follow(block, &mut cursor.clone())
    }

    /// The encoded cursor for a local offset in a live block.
    pub(super) fn cursor_at(&self, block_id: &TreeID, offset: Pos<DocChar>) -> Option<Cursor> {
        let body = self.body_of(block_id)?;
        let (offset, len) = (offset.to_usize(), body.len_unicode());
        if offset > len {
            return None;
        }
        // Text typed at the caret goes before it. So the cursor rides the
        // character that follows, or the end of the text.
        let side = if offset == len {
            Side::Right
        } else {
            Side::Left
        };
        // Loro answers `None` for a place with no operation to ride. It is
        // still a place the view draws, so the frame carries a cursor pinned
        // to the container instead.
        body.get_cursor(offset, side).or_else(|| {
            Some(Cursor::new(
                None,
                document::get_block_text(&self.doc, block_id).id(),
                side,
                offset,
            ))
        })
    }
}

/// The unit tests of the `presence` module.
#[cfg(test)]
#[path = "presence_tests.rs"]
mod tests;
