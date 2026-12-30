//! The versions a document keeps (`ambre-spec-versions.md`): the state an old
//! one opens in, and the restore.

use ambre_core::crdt::{CrdtName as _, FoundationRoot};
use ambre_core::hash::HashSet;
use ambre_core::id::{Id, User};
use ambre_core::schema::SchemaError;
use ambre_core::{DeltaBytes, Payload, SnapshotBytes};
use ambre_crdt::replant::{Moved, Rules, Slot, Travels};
use ambre_crdt::rewind::{Nodes, rewind_as_a_step};
use loro::{Container, LoroDoc, LoroResult, LoroValue};

use super::document::{self, AnnotKey, AnnotKind, comment, schema};
use super::duplicate::reference;
use super::outcome::ProseOutcome;
use super::{ProseState, ids};
use crate::message::mark::MarkRoot;

/// What a restore leaves as the document holds it now.
struct Restored {
    /// The member who restores.
    reader: Option<Id<User>>,
    /// The mark of each comment the document still has.
    comments: HashSet<String>,
}

impl Restored {
    /// Whether `at` is the mark of a comment.
    fn is_comment(at: Slot<'_>) -> bool {
        at.key
            .split_once(':')
            .is_some_and(|(root, _)| root == MarkRoot::Comment.as_str())
    }
}

impl Rules for Restored {
    fn value(&self, at: Slot<'_>, value: LoroValue, moved: &Moved) -> Option<LoroValue> {
        if at.root == document::Root::Meta.as_str() {
            // Both states are under the version of this build, and the stamp
            // says when the document last changed: now.
            let stays = [
                ambre_core::schema::MetaKey::SchemaVersion.as_str(),
                document::MetaKey::UpdatedAt.as_str(),
            ];
            return (!stays.contains(&at.key)).then_some(value);
        }
        // The comments stay (`VERSION-009`).
        if Self::is_comment(at) {
            return None;
        }
        // This session writes the suggestion, so it binds to nobody else. The
        // name of its first author stays, as in a copy (`DUP-004`).
        if at.root == document::Root::Annots.as_str()
            && at.key == AnnotKey::User.as_str()
            && let Some(reader) = self.reader
        {
            return Some(reader.to_string().into());
        }
        if at.key == MarkRoot::CrossRef.as_str()
            && let LoroValue::String(text) = &value
        {
            return Some(reference(text, moved).unwrap_or(value));
        }
        Some(value)
    }

    fn container(&self, at: Slot<'_>, child: &Container) -> Travels {
        let foundation = [FoundationRoot::Peers, FoundationRoot::Versions];
        if foundation.iter().any(|root| at.root == root.as_str()) {
            return Travels::Stays;
        }
        match child {
            Container::Map(entry)
                if at.root == document::Root::Annots.as_str()
                    && document::kind_of(&document::Fields::new(entry.clone()))
                        == Some(AnnotKind::Comment) =>
            {
                Travels::Stays
            }
            _ => Travels::Goes,
        }
    }

    fn comes_back(&self, at: Slot<'_>) -> Travels {
        <Travels as ambre_core::Flag>::from_bool(self.comments.contains(at.key))
    }
}

/// How this application marks the blocks a restore hides and makes.
fn marks() -> Nodes {
    Nodes {
        hide: document::hiding(),
        replaces: document::NodeKey::Replaces.as_str().into(),
    }
}

impl ProseState {
    /// The document `payload` holds, in a state no peer writes. It takes no
    /// scaffolding first: a state with no history lands in an empty document
    /// alone.
    ///
    /// # Errors
    /// Bytes this build cannot read, or a document a newer one wrote.
    pub fn over(payload: &Payload<SnapshotBytes>) -> Result<Self, SchemaError> {
        let gated = schema::gate_version(payload)?;
        let mut state = Self::filled(LoroDoc::new(), ids::IdSource::Random, |doc| {
            doc.import(gated.as_bytes()).ok().map(drop)
        })
        .ok_or(SchemaError::PayloadRejected)?;
        state.import_gated(gated)?;
        Ok(state)
    }

    /// Write back what `then` shows, a state of this document at an earlier
    /// version, as one step of the undo (`VERSION-008`). A refusal of the CRDT
    /// engine comes beside the answer, and leaves the content as it was.
    pub fn restore(&mut self, then: &LoroDoc) -> (ProseOutcome, LoroResult<()>) {
        let landed = self.land_conversion();
        self.doc.commit();
        let rules = Restored {
            reader: self.my_user_id,
            comments: comment::all(&self.doc, &self.roots)
                .into_iter()
                .map(|id| comment::mark_key(&id).as_str().to_owned())
                .collect(),
        };
        let before = self.doc.state_frontiers();
        let rewound = rewind_as_a_step(&self.doc, then, &self.history, &rules, Some(&marks()));
        let outcome = self.after_a_step(&before);
        let mut outcome = self.carry_landed(landed, outcome);
        self.report_style(&mut outcome);
        self.report_history(&mut outcome);
        (outcome, rewound)
    }

    /// Run `write` over the list of versions, and answer the delta it leaves.
    /// The list is no content, so the text and its layout stand.
    pub fn write_versions<T>(
        &mut self,
        write: impl FnOnce(&LoroDoc) -> T,
    ) -> (T, Option<Payload<DeltaBytes>>) {
        self.doc.commit();
        let written = write(&self.doc);
        (written, self.flush_delta())
    }

    /// The versions the document lists, the newest first.
    #[must_use]
    pub fn versions(&self) -> Vec<ambre_core::DocVersion> {
        ambre_crdt::versions::all(&self.doc, &self.binder())
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "versions_tests.rs"]
mod tests;
