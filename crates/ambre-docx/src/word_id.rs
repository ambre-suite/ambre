//! The ids WordprocessingML pairs its parts with
//! (`ambre-spec-prose-import-export.md section 3`).
//!
//! A comment, a note, a tracked change and a list each carry a decimal id
//! in the file. The marker of the id says which of the four it names, so
//! two kinds of id never mix.

use std::fmt;
use std::marker::PhantomData;

use serde::{Deserialize, Serialize};

/// A decimal id of WordprocessingML, `ST_DecimalNumber`: the `w:id` that
/// pairs a comment with its markers, a note with its call, and names a
/// tracked change. The marker says which of the four it pairs.
///
/// The file fixes the meaning and the width, so the value is no count and no
/// order: it only matches. The writer numbers every id again, in the order of
/// the model (`WordDocument::renumbered`).
pub struct WordId<K>(u32, PhantomData<fn() -> K>);

impl<K> WordId<K> {
    /// The id the file spells as `value`.
    #[must_use]
    pub const fn new(value: u32) -> Self {
        Self(value, PhantomData)
    }

    /// The number the file spells.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }

    /// The same number under the marker `J`. A file numbers its comments
    /// and its tracked changes in one space of ids. So the first id of one
    /// kind can follow the last of the other.
    #[must_use]
    pub const fn shared_with<J>(self) -> WordId<J> {
        WordId::new(self.0)
    }
}

impl<K> Clone for WordId<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for WordId<K> {}

impl<K> PartialEq for WordId<K> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<K> Eq for WordId<K> {}

impl<K> PartialOrd for WordId<K> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<K> Ord for WordId<K> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

impl<K> std::hash::Hash for WordId<K> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl<K> fmt::Debug for WordId<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "WordId({})", self.0)
    }
}

impl<K> Serialize for WordId<K> {
    fn serialize<S: serde::Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(out)
    }
}

impl<'de, K> Deserialize<'de> for WordId<K> {
    fn deserialize<D: serde::Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        u32::deserialize(input).map(Self::new)
    }
}

/// The marker of a comment's id.
pub enum CommentMarker {}

/// The marker of a footnote's or an endnote's id.
pub enum NoteMarker {}

/// The marker of a tracked change's id.
pub enum RevisionMarker {}

/// The marker of a list's id, the `w:numId` of its paragraphs.
pub enum ListInstance {}
