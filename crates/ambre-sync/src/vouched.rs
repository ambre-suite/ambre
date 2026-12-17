//! The one way a key becomes the key of a document (`SYNC-357`).
//!
//! A document installs a key, and seals under it, only as a [`Vouched`] key:
//! the field that holds its current key has that type. Two things make one.
//! The checks of an open hand a [`crate::key_vouch::Passed`] token once they
//! pass, and nothing else can build that token. A fresh draw of this client is
//! the other: no relay chose that key. So a path that installs a key the
//! checks never saw does not compile.

use ambre_crypto::DocumentKey;

/// A document key that passed the checks of an open, or that this client drew
/// itself.
#[derive(Clone, Debug)]
pub(crate) struct Vouched(DocumentKey);

impl Vouched {
    /// A key this client draws fresh for a document it creates or rotates.
    pub(crate) fn generate() -> Self {
        Self(DocumentKey::generate())
    }

    /// `key`, once the checks of an open passed for it.
    pub(crate) fn checked(key: DocumentKey, _passed: crate::key_vouch::Passed) -> Self {
        Self(key)
    }

    /// `key`, taken as vouched by a test fixture.
    #[cfg(test)]
    pub(crate) fn assumed(key: DocumentKey) -> Self {
        Self(key)
    }

    /// The key itself.
    pub(crate) fn into_key(self) -> DocumentKey {
        self.0
    }
}

impl std::ops::Deref for Vouched {
    type Target = DocumentKey;

    fn deref(&self) -> &DocumentKey {
        &self.0
    }
}

#[cfg(test)]
impl crate::SyncDocumentState {
    /// The state of a document a test fixture opens under `doc_key`, taken as
    /// vouched.
    pub(crate) fn new(
        document_id: ambre_core::id::Id<ambre_core::id::Document>,
        doc_key: DocumentKey,
        doc_type: ambre_core::DocType,
        existence: crate::Existence,
    ) -> Self {
        Self::opened(document_id, Vouched::assumed(doc_key), doc_type, existence)
    }
}
