//! What a cross reference stores and what it shows
//! (`features/ambre-spec-prose-cross-references.md`).
//!
//! A reference is one carrier character marked `ref`, whose value is a
//! length-prefixed record in hex (`PROSE-FEAT-072`). The record names a block
//! by its tree id, and a note by the identity its call names, never by its
//! text (`PROSE-FEAT-073`). What it shows is resolved here from a layout and
//! the document, and never written back (`PROSE-FEAT-129`).

use ambre_core::Ordinal;
use ambre_core::id::{Footnote, Id};
use ambre_core::index::Pos;
use loro::{LoroDoc, TreeID};
use serde::{Deserialize, Serialize};

use crate::logic::Roots;
use crate::logic::document;
use crate::logic::document::{note, numbering};
use crate::logic::layout::pass::PageLayout;
use crate::logic::outcome::{block_id, tree_id};
use crate::message::{
    BlockType, CrossRefKind, CrossRefTarget, FootnoteCall, Page, RefGroup, RefTarget,
    ResolvedCrossRef,
};
use ambre_core::Rank;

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
    /// `record` in hex, two digits a byte.
    fn of(record: &impl Serialize) -> Self {
        Self(
            postcard::to_allocvec(record)
                .map(|bytes| bytes.iter().map(|byte| format!("{byte:02x}")).collect())
                .unwrap_or_default(),
        )
    }

    /// Whether [`decode`] reads this value back: a value past
    /// `MARK_MAX_HEX` reads as no reference, so no command writes one.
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

/// The record of a reference to a note.
#[derive(Serialize, Deserialize)]
struct NoteRecord {
    note: Id<Footnote>,
    kind: CrossRefKind,
}

/// The longest words a reference shows, before the ellipsis of a cut.
const MAX_WORDS: ambre_core::index::Len<ambre_core::Char> =
    ambre_core::index::Len::<ambre_core::Char>::new(160);

/// The mark value of a reference to `target`.
#[must_use]
pub fn encode(target: CrossRefTarget, kind: &CrossRefKind) -> CrossRefMark {
    let kind = kind.clone();
    match target {
        CrossRefTarget::Block(block) => {
            let id = tree_id(block);
            CrossRefMark::of(&Record {
                peer: ambre_core::PeerId::new(id.peer),
                counter: ambre_core::OpCounter::new(id.counter),
                kind,
            })
        }
        // No hex digit is an `n`, so no record of a block starts with it
        // (`PROSE-FEAT-513`).
        CrossRefTarget::Note(note) => CrossRefMark(format!(
            "n{}",
            CrossRefMark::of(&NoteRecord { note, kind }).0
        )),
    }
}

/// The target and the kind a mark value names. A value that is not a record
/// this build writes reads as `None`, and so does one past `MARK_MAX_HEX`.
#[must_use]
pub fn decode(value: &str) -> Option<(CrossRefTarget, CrossRefKind)> {
    if ambre_core::index::Len::<ambre_core::Byte>::of(value.len()) > MARK_MAX_HEX {
        return None;
    }
    let (hex, names_note) = match value.strip_prefix('n') {
        Some(note) => (note, true),
        None => (value, false),
    };
    if !hex.len().is_multiple_of(2) || !hex.is_ascii() {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..hex.len())
        .step_by(2)
        .map(|at| {
            hex.get(at..at + 2)
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
        })
        .collect();
    let bytes = bytes?;
    if names_note {
        let record: NoteRecord = postcard::from_bytes(&bytes).ok()?;
        return Some((CrossRefTarget::Note(record.note), record.kind));
    }
    let record: Record = postcard::from_bytes(&bytes).ok()?;
    let block = TreeID::new(record.peer.get(), record.counter.get());
    Some((CrossRefTarget::Block(block_id(block)), record.kind))
}

/// The block of the body that shows `target` in `layout`, and the page the
/// target starts on (`PROSE-FEAT-130`). A note is found under the block that
/// calls it, at the foot of its own page.
#[must_use]
pub fn place(layout: &PageLayout, target: CrossRefTarget) -> Option<(TreeID, Pos<Page>)> {
    layout.blocks.iter().find_map(|placed| {
        let page = match target {
            CrossRefTarget::Block(block) => {
                (placed.block_id == tree_id(block)).then_some(placed.page_start)
            }
            CrossRefTarget::Note(note) => placed
                .notes
                .iter()
                .find(|called| called.footnote_id == note)
                .map(|called| called.page),
        };
        page.map(|page| (placed.block_id, page))
    })
}

/// The page a target starts on in the layout a reference is drawn on.
pub type PageOf<'a> = dyn Fn(CrossRefTarget) -> Option<Rank<Page>> + 'a;

/// The number of each note, read once for all the references of one pass.
#[derive(Default)]
pub struct Ordinals(std::cell::OnceCell<Vec<(Id<Footnote>, Ordinal<FootnoteCall>)>>);

impl Ordinals {
    /// The number the call of `id` is drawn with, when a call reaches it.
    fn number(
        &self,
        document: &LoroDoc,
        roots: &Roots,
        id: Id<Footnote>,
    ) -> Option<Ordinal<FootnoteCall>> {
        self.0
            .get_or_init(|| note::ordinals(document, roots))
            .iter()
            .find(|(note, _)| *note == id)
            .map(|(_, number)| *number)
    }
}

/// The words of a block on one line: the caption of a picture, or the text of
/// any other. A field or a call in the text is no word, and a line break is a
/// space. Every read copies the words, so a text past the bound is cut
/// (`PROSE-154`).
fn words_of(document: &LoroDoc, tree: &loro::LoroTree, id: &TreeID) -> String {
    let text = match document::picture::read_image(tree, id) {
        Some(image) => image.caption.as_str().to_owned(),
        None => document::get_block_text(document, id).to_string(),
    };
    let kept = text.replace(document::CARRIER, "");
    let words = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut = words.char_indices().nth(MAX_WORDS.to_usize());
    match cut.and_then(|(at, _)| words.get(..at)) {
        Some(head) => format!("{}\u{2026}", head.trim_end()),
        None => words,
    }
}

/// What a reference can name: each heading that holds a word, each picture,
/// then each note a call reaches (`PROSE-UI-583`). The page is the one it
/// starts on in `layout`, a table standing for the blocks in it.
#[must_use]
pub fn targets(document: &LoroDoc, roots: &Roots, layout: Option<&PageLayout>) -> Vec<RefTarget> {
    let Some(tree) = document::blocks_read(document, roots) else {
        return Vec::new();
    };
    let mut starts = std::collections::HashMap::new();
    let mut notes = std::collections::HashMap::new();
    if let Some(layout) = layout {
        for placed in &layout.blocks {
            starts.insert(placed.block_id, layout.number_of(placed.page_start));
            for note in &placed.notes {
                notes.insert(note.footnote_id, layout.number_of(note.page));
            }
        }
    }
    let page = |id: TreeID| {
        let mut at = Some(id);
        while let Some(id) = at {
            if let Some(page) = starts.get(&id) {
                return Some(*page);
            }
            at = match tree.parent(id) {
                Some(loro::TreeParentId::Node(parent)) => Some(parent),
                _ => None,
            };
        }
        None
    };
    let (mut headings, mut figures) = (Vec::new(), Vec::new());
    for id in document::flow(&tree) {
        let (list, group) = match document::block_type_of(&tree, &id) {
            Some(BlockType::Heading) => (&mut headings, RefGroup::Headings),
            Some(BlockType::Image) => (&mut figures, RefGroup::Figures),
            _ => continue,
        };
        let words = words_of(document, &tree, &id);
        if words.is_empty() && group == RefGroup::Headings {
            continue;
        }
        list.push(RefTarget {
            target: CrossRefTarget::Block(block_id(id)),
            group,
            words,
            number: None,
            page: page(id),
        });
    }
    let called = note::ordinals(document, roots)
        .into_iter()
        .map(|(id, number)| RefTarget {
            target: CrossRefTarget::Note(id),
            group: RefGroup::Notes,
            words: note::block(document, roots, &id)
                .map(|block| words_of(document, &tree, &block))
                .unwrap_or_default(),
            number: Some(number),
            page: notes.get(&id).copied(),
        });
    headings.into_iter().chain(figures).chain(called).collect()
}

/// What a reference to `target` shows, or `None` for the broken mark
/// (`PROSE-FEAT-014`).
///
/// A label needs no target and survives it (`PROSE-UI-048`). Otherwise the
/// target is read by its own id and no other: a gone target is broken, never
/// a neighbour's value (`PROSE-FEAT-132`). A page is the one the target starts
/// on in `layout` (`PROSE-FEAT-130`). A number is the one its heading or its
/// note is drawn with (`PROSE-FEAT-131`, `PROSE-FEAT-513`). A target with no
/// words of its own shows its page (`PROSE-FEAT-512`). A document without the
/// tree holds no target, and the read attaches nothing (`PROSE-142`).
#[must_use]
pub fn resolve(
    document: &LoroDoc,
    roots: &Roots,
    (page_of, ordinals): (&PageOf<'_>, &Ordinals),
    target: CrossRefTarget,
    kind: &CrossRefKind,
) -> Option<String> {
    if let CrossRefKind::CustomText(label) = kind {
        return Some(label.clone());
    }
    let tree = document::blocks_read(document, roots)?;
    let page = || page_of(target).map(|page| page.to_string());
    match target {
        CrossRefTarget::Block(block) => {
            let id = tree_id(block);
            document::node_of(&tree, &id)?;
            match kind {
                CrossRefKind::Number => {
                    numbering::compute_heading_number(&tree, &id).map(|number| number.to_string())
                }
                CrossRefKind::Words => Some(words_of(document, &tree, &id))
                    .filter(|words| !words.is_empty())
                    .or_else(page),
                CrossRefKind::PageNumber | CrossRefKind::CustomText(_) => page(),
            }
        }
        // A note no call reaches has no number, and no page shows it.
        CrossRefTarget::Note(note) => {
            let number = ordinals.number(document, roots, note)?.to_string();
            match kind {
                CrossRefKind::PageNumber => page(),
                _ => Some(number),
            }
        }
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
    let page = |target| {
        let layout = layout?;
        place(layout, target).map(|(_, page)| layout.number_of(page))
    };
    let ordinals = Ordinals::default();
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
            target,
            shown: resolve(document, roots, (&page, &ordinals), target, &kind),
        }
    })
    .collect()
}

/// The unit tests of the `xref` module.
#[cfg(test)]
#[path = "xref_tests.rs"]
mod tests;
