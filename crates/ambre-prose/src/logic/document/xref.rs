//! What a cross reference stores and what it shows
//! (`features/ambre-spec-prose-cross-references.md`).
//!
//! A reference is one carrier character marked `ref`, whose value is a
//! length-prefixed record in hex (`PROSE-FEAT-072`). The record names the
//! target by its tree id, never by its text (`PROSE-FEAT-073`). What it shows
//! is resolved here from a layout and the heading numbers, and never written
//! back (`PROSE-FEAT-129`).

use loro::{LoroDoc, TreeID};
use serde::{Deserialize, Serialize};

use crate::logic::Roots;
use crate::logic::document;
use crate::logic::document::numbering;
use crate::logic::layout::pass::PageLayout;
use crate::logic::outcome::block_id;
use crate::message::{CrossRefKind, ResolvedCrossRef};

/// The record's wire form. `postcard` prefixes a label with its length, so
/// no character of it can be read as a delimiter.
#[derive(Serialize, Deserialize)]
struct Record {
    peer: ambre_core::PeerId,
    counter: ambre_core::OpCounter,
    kind: CrossRefKind,
}

/// The value the carrier mark of a reference stores: its `Record` in hex,
/// two digits a byte. [`decode`] reads it back. It spells a label of the
/// document, so it has no `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct CrossRefMark(String);

/// The longest mark value [`decode`] reads, in hex digits: a record of
/// 512 bytes, so a label of some 490 bytes. A peer writes the value, and each
/// reference copies its label into every read (`PROSE-154`, audit `W453`).
pub(crate) const MARK_MAX_HEX: ambre_core::index::Len<ambre_core::Byte> =
    ambre_core::index::Len::<ambre_core::Byte>::new(1_024);

impl CrossRefMark {
    /// Whether [`decode`] reads this value back: a value past
    /// [`MARK_MAX_HEX`] reads as no reference, so no command writes one.
    #[must_use]
    pub fn fits(&self) -> bool {
        ambre_core::index::Len::<ambre_core::Byte>::of(self.0.len()) <= MARK_MAX_HEX
    }

    /// The hex text, as the mark stores it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The mark value of a reference to `target`.
#[must_use]
pub fn encode(target: TreeID, kind: &CrossRefKind) -> CrossRefMark {
    let record = Record {
        peer: ambre_core::PeerId::new(target.peer),
        counter: ambre_core::OpCounter::new(target.counter),
        kind: kind.clone(),
    };
    CrossRefMark(
        postcard::to_allocvec(&record)
            .map(|bytes| bytes.iter().map(|byte| format!("{byte:02x}")).collect())
            .unwrap_or_default(),
    )
}

/// The target and the kind a mark value names. A value that is not a record
/// this build writes reads as `None`, and so does one past [`MARK_MAX_HEX`].
#[must_use]
pub fn decode(value: &str) -> Option<(TreeID, CrossRefKind)> {
    if !value.len().is_multiple_of(2)
        || !value.is_ascii()
        || ambre_core::index::Len::<ambre_core::Byte>::of(value.len()) > MARK_MAX_HEX
    {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..value.len())
        .step_by(2)
        .map(|at| {
            value
                .get(at..at + 2)
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
        })
        .collect();
    let record: Record = postcard::from_bytes(&bytes?).ok()?;
    Some((
        TreeID::new(record.peer.get(), record.counter.get()),
        record.kind,
    ))
}

/// What a reference to `target` shows, or `None` for the broken mark
/// (`PROSE-FEAT-014`).
///
/// A label needs no target and survives it (`PROSE-UI-048`). Otherwise the
/// target is read by its own id and no other: a gone target is broken, never
/// a neighbour's value (`PROSE-FEAT-132`). A page is the one the target starts
/// on in `layout` (`PROSE-FEAT-130`); a section is the number its heading is
/// drawn with (`PROSE-FEAT-131`). A document without the tree holds no
/// target, and the read attaches nothing (`PROSE-142`).
#[must_use]
pub fn resolve(
    document: &LoroDoc,
    roots: &Roots,
    layout: Option<&PageLayout>,
    target: &TreeID,
    kind: &CrossRefKind,
) -> Option<String> {
    if let CrossRefKind::CustomText(label) = kind {
        return Some(label.clone());
    }
    let tree = document::blocks_read(document, roots)?;
    document::node_of(&tree, target)?;
    match kind {
        CrossRefKind::PageNumber => layout?
            .blocks
            .iter()
            .find(|placed| placed.block_id == *target)
            .map(|placed| placed.page_start.number().to_string()),
        CrossRefKind::HeadingNumber => {
            numbering::compute_heading_number(&tree, target).map(|number| number.to_string())
        }
        CrossRefKind::CustomText(_) => None,
    }
}

/// Every reference of the document, in document order, resolved against
/// `layout`. A document without the tree holds no reference, and the read
/// attaches nothing (`PROSE-142`).
#[must_use]
pub fn resolve_all(
    document: &LoroDoc,
    roots: &Roots,
    layout: Option<&PageLayout>,
) -> Vec<ResolvedCrossRef> {
    document::anchors(
        document,
        roots,
        crate::logic::document::mark::MarkRoot::CrossRef,
        decode,
    )
    .into_iter()
    .map(|anchor| {
        let (target, kind) = anchor.value;
        ResolvedCrossRef {
            block_id: block_id(anchor.block),
            offset: anchor.offset,
            target: block_id(target),
            shown: resolve(document, roots, layout, &target, &kind),
        }
    })
    .collect()
}

/// The unit tests of the `xref` module.
#[cfg(test)]
#[path = "xref_tests.rs"]
mod tests;
