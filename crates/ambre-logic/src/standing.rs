// ambre-logic/src/standing.rs
// ============================================================================
// Whether this build reads an open document (`ambre-spec-residency.md`,
// `RESID-053`).
//
// The schema gate refuses a document whole (`SCHEMA-008`). What stays in memory
// is then a blank page, or an older state, that is not the document. An edit of
// it, a snapshot of it or a save of it would each replace the good one with it.
// So a refused document takes nothing and gives nothing until it reopens.
// ============================================================================

use super::*;
use crate::waiting::{Lacks, Supply};
use ambre_bus::Sending;
use ambre_core::SchemaRefusal;

/// Whether this build reads an open document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Standing {
    /// It does, or nothing says otherwise yet.
    #[default]
    Readable,
    /// It refused the copy of the device. The relay may still serve one it
    /// reads (`RESID-012`).
    CopyRefused(SchemaRefusal),
    /// It does not, until the document reopens.
    Sealed,
}

/// What becomes of an edit of this user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edits {
    Taken,
    Refused,
}

/// Whether the relay brought something the document shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Served {
    Shown,
    Nothing,
}

impl LiveDoc {
    /// Whether an edit of this user may be written.
    pub(crate) fn edits(&self) -> Edits {
        let taken = self.standing == Standing::Readable
            && self.sending != Sending::Stopped
            && self.role.can_write_document();
        if taken { Edits::Taken } else { Edits::Refused }
    }

    /// The role the page hears of. A document this build does not read takes
    /// no edit, whatever the role (`BUS-050`). Nor does one whose edits no
    /// longer leave (`BUS-071`).
    pub(crate) fn told_role(&self) -> Role {
        match self.standing {
            Standing::Readable if self.sending != Sending::Stopped => self.role,
            Standing::Readable | Standing::CopyRefused(_) | Standing::Sealed => Role::Viewer,
        }
    }

    /// Whether an operation the relay sent is part of what the document shows.
    /// A delta that waits on another is not (`AUTHOR-025`).
    fn served(&self) -> Served {
        let held = self.state.crdt().oplog_vv();
        let shown = self
            .relay
            .iter()
            .any(|(peer, end)| *end > 0 && held.get(peer).is_some_and(|held| *held > 0));
        if shown {
            Served::Shown
        } else {
            Served::Nothing
        }
    }
}

impl LogicState {
    /// Whether this build reads the document. One this thread does not hold is
    /// not refused.
    pub(crate) fn standing(&self, document_id: Id<Document>) -> Standing {
        self.docs
            .get(&document_id)
            .map(|doc| doc.standing)
            .unwrap_or_default()
    }

    /// The gate refused the copy of the device. What the relay sent already,
    /// or sends next, may be readable, so the document waits for it.
    pub(crate) fn copy_refused(&mut self, document_id: Id<Document>, refusal: SchemaRefusal) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        if doc.standing != Standing::Readable || doc.served() == Served::Shown {
            return;
        }
        doc.standing = Standing::CopyRefused(refusal);
        if doc.ready == Readiness::Ready {
            // The relay answered already, and it holds nothing.
            self.seal(document_id, refusal);
        }
    }

    /// A copy of the device lands on a document the page says it cannot open.
    /// When it holds all that the deltas of the relay wait on, the document opens
    /// again from it (`RESID-054`). Hands back a copy that opens nothing.
    ///
    /// The closed document dropped every delta since, so it starts over and
    /// does not go on.
    pub(crate) fn reopen_closed(
        &mut self,
        document_id: Id<Document>,
        copy: HeldRestore,
    ) -> Option<HeldRestore> {
        let opens = self.docs.get(&document_id).is_some_and(|doc| {
            doc.standing == Standing::Sealed
                && doc.restoring.is_none()
                && self
                    .state_of(document_id, doc.state.doc_type(), &copy)
                    .is_some_and(|state| doc.waiting.supplied_by(state.crdt()) == Supply::Whole)
        });
        if !opens {
            return Some(copy);
        }
        tracing::info!("Logic: doc {document_id} opens again from the copy of the device");
        self.send_to_ui(UiEvent::DocumentReopens { document_id });
        self.reopen_from_copy(document_id);
        None
    }

    /// The gate refused the snapshot the relay serves.
    pub(crate) fn refuse_served(
        &mut self,
        document_id: Id<Document>,
        error: &ambre_core::schema::SchemaError,
    ) {
        tracing::warn!("Logic: doc {document_id} is refused as the relay serves it: {error}");
        self.seal(document_id, error.refusal());
    }

    /// The document takes and gives nothing more until it reopens. What the
    /// user wrote while it was readable reaches the device first. It leaves for
    /// the relay at an open that reads the document (`AUTHOR-028`).
    fn seal(&mut self, document_id: Id<Document>, refusal: SchemaRefusal) {
        self.drop_sends(document_id);
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        doc.replay.clear();
        // Before the ready, the state may be a blank page the relay had yet to
        // fill, and saving it would replace the copy.
        if doc.standing == Standing::Readable && doc.ready == Readiness::Ready {
            self.answer_document(document_id, AnswerFor::Open);
        }
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        if doc.standing == Standing::Sealed {
            return;
        }
        doc.standing = Standing::Sealed;
        tracing::warn!("Logic: doc {document_id} is closed to edits: this build cannot read it");
        let told = (doc.ready == Readiness::Ready).then(|| doc.told_role());
        // The refusal goes first: the page then says it in place of the
        // document, and the role that falls with it says nothing more.
        self.send_to_ui(UiEvent::DocumentRefused {
            document_id,
            refusal,
        });
        if let Some(role) = told {
            self.send_to_ui(UiEvent::DocumentRole { document_id, role });
        }
    }

    /// The relay's answer is whole: say whether this build reads the document.
    /// It does not when the copy of the device was refused and the relay
    /// brought nothing to show. Neither does it when every delta of the relay
    /// waits on an operation of another build (`AUTHOR-025`).
    pub(crate) fn settle_standing(&mut self, document_id: Id<Document>) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        let served = doc.served();
        match doc.standing {
            Standing::Readable
                if served == Served::Nothing && doc.waiting.stalled(doc.ledger.settled_end()) =>
            {
                // Nothing of this document reached the state, so none of what
                // the pass owes is saved.
                let refusal = match doc.waiting.lacks() {
                    Lacks::NewerBuild => SchemaRefusal::Newer,
                    Lacks::Delta => SchemaRefusal::Unreadable,
                };
                doc.standing = Standing::CopyRefused(refusal);
                self.seal(document_id, refusal);
            }
            Standing::CopyRefused(_) if served == Served::Shown => {
                doc.standing = Standing::Readable;
            }
            Standing::CopyRefused(refusal) => self.seal(document_id, refusal),
            Standing::Readable | Standing::Sealed => {}
        }
    }
}
