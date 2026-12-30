//! The presence sample of the active cell, outbound and inbound
//! (`1-Foundations/ambre-spec-presence.md`).
//!
//! An active cell never enters the CRDT and is no undo item (`PRESENCE-011`).
//! A sample names the lines of the cell, never their positions: a peer inserts,
//! deletes and sorts lines while it travels (`PRESENCE-007`). The author is the
//! `Id<User>` Sync resolved, so no sample carries one (`PRESENCE-002`).

use ambre_core::id::User;
use ambre_core::{DisplayName, EphemeralBytes, Payload, Seq};
use serde::{Deserialize, Serialize};

use super::*;
use crate::message::{PeerStep, RemoteCursor};
use crate::{LAST_COL, LAST_ROW};

/// One line of a sampled cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound = "")]
enum LineAnchor<L: Line> {
    /// A line the document holds, followed wherever a peer moves it.
    At(Uid),
    /// A line past the used range. The document names no such line, and no
    /// edit of the used lines passes it.
    Past(Pos<L>),
}

impl<L: Line> LineAnchor<L> {
    fn of(index: &SheetIndex, pos: Pos<L>) -> Self {
        L::uid(index, pos).map_or(Self::Past(pos), Self::At)
    }

    /// Where the line stands now. `None` when this replica holds no such line,
    /// or when a sample names one past `last`.
    fn locate(&self, index: &SheetIndex, last: Pos<L>) -> Option<Pos<L>> {
        match self {
            Self::At(uid) => L::pos(index, uid),
            Self::Past(pos) => (*pos <= last).then_some(*pos),
        }
    }
}

/// The cell a sample names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct CellAnchor {
    sheet: Id<Sheet>,
    row: LineAnchor<Row>,
    col: LineAnchor<Col>,
}

/// The sample as it travels. It carries no user id (`PRESENCE-002`), and its
/// name is cosmetic (`PRESENCE-004`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct PresencePayload {
    /// `None` from a session whose view named no cell yet: it runs, and no
    /// peer draws it.
    cell: Option<CellAnchor>,
    display_name: Option<Validated<DisplayName>>,
}

/// The cell of one collaborator, as their last sample named it.
struct PeerCell {
    anchor: CellAnchor,
    label: Validated<DisplayName>,
    step: Seq<PeerStep>,
}

/// What this session knows of the cells of the others, and told of its own.
#[derive(Default)]
pub(super) struct Presence {
    peers: HashMap<Id<User>, PeerCell>,
    /// What the view last heard.
    told: Vec<RemoteCursor>,
    /// The cell the peers last heard of, once the view named one.
    sampled: Option<CellAnchor>,
}

impl TrameState {
    /// The sample of the active cell, when the peers have not heard of it.
    pub(super) fn sample_active(&mut self) -> Option<Payload<EphemeralBytes>> {
        let now = CellAnchor {
            sheet: self.active_sheet.clone(),
            row: LineAnchor::of(&self.index, self.active.row),
            col: LineAnchor::of(&self.index, self.active.col),
        };
        if self.presence.sampled.as_ref() == Some(&now) {
            return None;
        }
        self.presence.sampled = Some(now);
        self.announce()
    }

    /// The sample of the active cell after a command that may have moved it to
    /// other lines. Nothing before the view named a cell.
    pub(super) fn follow_active(&mut self) -> Option<Payload<EphemeralBytes>> {
        self.presence.sampled.as_ref()?;
        self.sample_active()
    }

    /// The sample that tells the other sessions this one is open, on the cell
    /// the peers last heard of. It goes once the workbook is ready, so a session
    /// that never moves still counts as running (`TRAME-305`).
    #[must_use]
    pub fn announce(&self) -> Option<Payload<EphemeralBytes>> {
        let payload = PresencePayload {
            cell: self.presence.sampled.clone(),
            display_name: self.my_name.clone(),
        };
        match postcard::to_allocvec(&payload) {
            Ok(bytes) => Some(Payload::new(bytes)),
            Err(e) => {
                tracing::warn!("Trame: the presence sample could not be encoded: {e}");
                None
            }
        }
    }

    /// Apply the presence sample of `author`, the user Sync resolved. Nothing
    /// here touches the document (`PRESENCE-012`). A cell this replica does not
    /// hold draws nothing, and shows once the delta lands (`PRESENCE-008`).
    pub fn apply_ephemeral(
        &mut self,
        author: Id<User>,
        payload: &Payload<EphemeralBytes>,
    ) -> Vec<TrameEvent> {
        self.note_live(author);
        let sample: PresencePayload = match postcard::from_bytes(payload.as_bytes()) {
            Ok(sample) => sample,
            Err(e) => {
                tracing::warn!("Trame: a presence sample was malformed: {e}");
                return Vec::new();
            }
        };
        match sample.cell {
            Some(anchor) => {
                let label = ambre_core::attributed_label(&author, sample.display_name.as_ref());
                // The answer to a newcomer names the same cell: no step.
                let step = match self.presence.peers.get(&author) {
                    Some(held) if held.anchor == anchor => held.step,
                    Some(held) => held.step.next(),
                    None => Seq::ZERO,
                };
                let cell = PeerCell {
                    anchor,
                    label,
                    step,
                };
                self.presence.peers.insert(author, cell);
            }
            None => {
                self.presence.peers.remove(&author);
            }
        }
        self.cursors_moved().into_iter().collect()
    }

    /// Forget `user`, on the relay's word that its last session left
    /// (`PRESENCE-014`). A sweep may then remove what its sessions hid.
    pub fn drop_live(&mut self, user: Id<User>) -> Vec<TrameEvent> {
        self.live.remove(&user);
        self.presence.peers.remove(&user);
        self.cursors_moved().into_iter().collect()
    }

    /// Place the cell of each peer again, and answer the whole set when one
    /// moved (`PRESENCE-009`). A cell on another sheet has no place on this one.
    pub(super) fn cursors_moved(&mut self) -> Option<TrameEvent> {
        let mut now: Vec<RemoteCursor> = self
            .presence
            .peers
            .iter()
            .filter(|(_, peer)| peer.anchor.sheet == self.active_sheet)
            .filter_map(|(user_id, peer)| {
                let row = peer.anchor.row.locate(&self.index, LAST_ROW)?;
                let col = peer.anchor.col.locate(&self.index, LAST_COL)?;
                Some(RemoteCursor {
                    user_id: *user_id,
                    label: peer.label.clone(),
                    at: CellPos::new(row, col),
                    step: peer.step,
                })
            })
            .collect();
        // By user, so two badges on one cell keep their order.
        ambre_core::order::sort_by_id(&mut now, |cursor| cursor.user_id);
        if now == self.presence.told {
            return None;
        }
        self.presence.told = now;
        Some(self.cursors_event())
    }

    /// The cells of the peers as the view last heard them.
    pub(super) fn cursors_event(&self) -> TrameEvent {
        TrameEvent::RemoteCursors {
            cursors: self.presence.told.clone(),
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "presence_tests.rs"]
mod tests;
