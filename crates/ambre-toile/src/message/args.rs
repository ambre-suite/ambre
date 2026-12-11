//! The values a command carries: the initial content, the media references,
//! the z-order targets, the find options and the text deltas.

use super::WebAddress;
use ambre_core::id::{Document, Element, Id};
use ambre_core::index::{Axis, Len, Pos};
use ambre_core::{DocType, Validated};
use kurbo::BezPath;
use std::fmt;

/// Type-specific seed passed to `CreateElement`. The variant must match `kind`
/// (the handler rejects a mismatch). `Debug` prints the length of a text
/// body alone.
#[derive(Clone)]
pub enum InitContent {
    None,
    Path(BezPath),
    Image(MediaRef),              // the picture's blob, key into `media` once stored
    Embed(Validated<WebAddress>), // web url (sandboxed iframe)
    DocEmbed {
        document_id: Id<Document>,
        doc_type: DocType,
    }, // nested Ambre document (`toile-embeds`)
    Text(String),                 // initial plain body (sticky / text)
}

impl fmt::Debug for InitContent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::Path(path) => f.debug_tuple("Path").field(path).finish(),
            Self::Image(media) => f.debug_tuple("Image").field(media).finish(),
            Self::Embed(address) => f.debug_tuple("Embed").field(address).finish(),
            Self::DocEmbed {
                document_id,
                doc_type,
            } => f
                .debug_struct("DocEmbed")
                .field("document_id", document_id)
                .field("doc_type", doc_type)
                .finish(),
            Self::Text(text) => f
                .debug_tuple("Text")
                .field(&ambre_core::RedactedChars::of(text))
                .finish(),
        }
    }
}

/// The rank of a media blob in one import batch (`toile-media`). It names
/// the blob until Sync returns the blob's address, and it means nothing
/// outside that batch.
#[derive(PartialEq, Eq)]
pub enum ImportSlot {}

impl Axis for ImportSlot {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ImportSlot");
}

/// The blob a picture names: one Sync stored, or one an import still holds.
///
/// An import names its blobs by slot until Sync answers. A pending blob is
/// therefore never spelled as an address, and never lands in the document
/// (`TOILE-IO-059`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MediaRef {
    /// The content address Sync returned.
    Stored(ambre_core::Validated<ambre_core::ContentHash>),
    /// The blob at this slot of an import, before Sync answers.
    Pending(Pos<ImportSlot>),
}

impl MediaRef {
    /// The address, or `None` while the blob is pending. An empty address
    /// is no address either.
    #[must_use]
    pub fn stored(&self) -> Option<&ambre_core::Validated<ambre_core::ContentHash>> {
        match self {
            Self::Stored(hash) if !hash.as_str().is_empty() => Some(hash),
            Self::Stored(_) | Self::Pending(_) => None,
        }
    }
}

/// A place in the board's z-order, 0 at the back.
#[derive(PartialEq, Eq)]
pub enum ZOrder {}

impl Axis for ZOrder {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ZOrder");
}

/// Z-order target for `Reorder` (`toile-z-order`).
#[derive(Clone, Copy, Debug)]
pub enum ZTarget {
    Front,
    Back,
    Forward,
    Backward,
    Index(Pos<ZOrder>),
}

/// Which endpoint of a connector to retarget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    From,
    To,
}

/// Options for a board `Find` (`toile-find`). Search runs against
/// each element's plaintext body (sticky / text) and frame title; `case`
/// toggles case folding, `word` may require a word-boundary match. Replace is
/// out of MVP scope (`toile-find`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FindOptions {
    pub case: ambre_core::CaseMatch,
    pub word: ambre_core::WordMatch,
}

/// Result of a board `Find` (`toile-find`). `hits` are the matching
/// elements in stable z-order; `focus` is the element to recenter the camera on
/// (the next hit after `from`, wrapping around). Purely local view state -- never
/// synced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindResults {
    pub hits: Vec<Id<Element>>,
    pub focus: Option<Id<Element>>,
}

/// A single char-CRDT splice on a `LoroText` (`toile-text-editing`,
/// speaker notes). Encodes any editor edit as "at codepoint `at`, remove `delete`
/// codepoints, then insert `insert`". Indices are loro unicode-codepoint
/// positions; the engine clamps them to the current length. This is the
/// `TextDelta` the specs defer for element text -- introduced here for notes
/// only, where the spec demands char-CRDT convergence (`toile-text-editing`).
/// `Debug` prints the length of `insert` alone.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct TextDelta {
    pub at: Pos<ambre_core::Char>,
    pub delete: Len<ambre_core::Char>,
    pub insert: String,
}

impl fmt::Debug for TextDelta {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextDelta")
            .field("at", &self.at)
            .field("delete", &self.delete)
            .field("insert", &ambre_core::RedactedChars::of(&self.insert))
            .finish()
    }
}

impl TextDelta {
    /// Where the delta lands in a text of `len` code points, and how many it
    /// removes there. Both are clamped to that text, so neither runs past its
    /// end.
    pub fn clamped(
        &self,
        len: Len<ambre_core::Char>,
    ) -> (Pos<ambre_core::Char>, Len<ambre_core::Char>) {
        let at = self.at.min(len.as_end());
        (at, self.delete.min(len.as_end().len_from(at)))
    }
}
