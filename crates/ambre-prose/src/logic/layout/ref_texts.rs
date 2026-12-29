//! What each cross reference of a layout is drawn as, kept between two
//! layouts (`features/ambre-spec-prose-cross-references.md section 3`).
//!
//! A reference is resolved once, when a block that holds it is first
//! shaped. An edit elsewhere may change what it shows: its target moves to
//! another page, or takes other words. A layout asks again before it reads a
//! block, and shapes only the blocks whose references changed. A document
//! with no reference pays nothing.

use super::marked::ShownRef;
use super::pass::PageLayout;
use super::run::Flow;
use crate::logic::Roots;
use crate::logic::document::{self, xref};
use crate::message::{CrossRefKind, CrossRefTarget, Page};
use ambre_core::Rank;
use ambre_core::id::{Footnote, Id};
use ambre_core::index::Pos;
use loro::{LoroDoc, TreeID, TreeParentId};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// What a reference whose target is gone is drawn as (`PROSE-FEAT-014`). It
/// names no word: two readers of two languages would else break their pages
/// at two places.
pub(crate) const BROKEN: &str = "[?]";

/// What a reference to a page shows before the first layout placed its
/// target.
const WAITING: &str = "\u{2026}";

/// The number of the page every block and every note stood on in one layout.
#[derive(Debug, Default)]
pub(crate) struct RefPages {
    order: Arc<HashMap<TreeID, Pos<Flow>>>,
    starts: Vec<Rank<Page>>,
    notes: HashMap<Id<Footnote>, Rank<Page>>,
}

impl RefPages {
    /// The pages of `layout`, whose blocks `order` numbers.
    pub(super) fn of(layout: &PageLayout, order: &Arc<HashMap<TreeID, Pos<Flow>>>) -> Self {
        Self {
            order: Arc::clone(order),
            starts: layout
                .blocks
                .iter()
                .map(|block| layout.number_of(block.page_start))
                .collect(),
            notes: layout
                .blocks
                .iter()
                .flat_map(|block| &block.notes)
                .map(|note| (note.footnote_id, layout.number_of(note.page)))
                .collect(),
        }
    }

    /// The page `target` starts on. A block in a table starts on the page of
    /// its table.
    fn page(&self, document: &LoroDoc, target: CrossRefTarget) -> Option<Rank<Page>> {
        let block = match target {
            CrossRefTarget::Note(note) => return self.notes.get(&note).copied(),
            CrossRefTarget::Block(block) => crate::logic::outcome::tree_id(block),
        };
        let tree = document::blocks(document);
        let mut at = Some(block);
        while let Some(block) = at {
            if let Some(index) = self.order.get(&block) {
                return self.starts.get(index.to_usize()).copied();
            }
            at = match tree.parent(block) {
                Some(TreeParentId::Node(parent)) => Some(parent),
                _ => None,
            };
        }
        None
    }
}

/// One reference: what it shows, and the blocks that hold it.
struct Entry {
    shown: ShownRef,
    blocks: HashSet<TreeID>,
}

/// What the references of a layout show, by the value their mark stores.
#[derive(Default)]
pub(crate) struct RefTexts {
    entries: RefCell<HashMap<String, Entry>>,
    pages: Arc<RefPages>,
}

impl RefTexts {
    /// What the reference storing `value` in `block` is drawn as.
    pub(crate) fn shown(
        &self,
        document: &LoroDoc,
        roots: &Roots,
        block: TreeID,
        value: &str,
    ) -> ShownRef {
        let mut entries = self.entries.borrow_mut();
        if let Some(entry) = entries.get_mut(value) {
            entry.blocks.insert(block);
            return entry.shown.clone();
        }
        let shown = self.read(document, roots, value, &xref::Ordinals::default());
        entries.insert(
            value.to_owned(),
            Entry {
                shown: shown.clone(),
                blocks: HashSet::from([block]),
            },
        );
        shown
    }

    /// Resolve `value` against the pages on hand.
    fn read(
        &self,
        document: &LoroDoc,
        roots: &Roots,
        value: &str,
        ordinals: &xref::Ordinals,
    ) -> ShownRef {
        let Some((target, kind)) = xref::decode(value) else {
            return ShownRef::new(BROKEN.into());
        };
        let page = |target| self.pages.page(document, target);
        let shown = xref::resolve(document, roots, (&page, ordinals), target, &kind);
        // A target the document holds has a page once a layout placed it.
        let stands = || match target {
            CrossRefTarget::Block(block) => document::blocks_read(document, roots)
                .and_then(|tree| document::node_of(&tree, &crate::logic::outcome::tree_id(block)))
                .is_some(),
            CrossRefTarget::Note(note) => document::note::entry(document, roots, &note).is_some(),
        };
        let shown = match shown {
            Some(shown) => shown.replace(char::is_control, " "),
            None if kind != CrossRefKind::Number && stands() => WAITING.to_owned(),
            None => String::new(),
        };
        if shown.trim().is_empty() {
            ShownRef::new(BROKEN.into())
        } else {
            ShownRef::new(shown.into())
        }
    }

    /// Whether the last layout met a reference.
    pub(super) fn is_empty(&self) -> bool {
        self.entries.borrow().is_empty()
    }

    /// The pages the references were last resolved against.
    pub(super) fn pages(&self) -> Arc<RefPages> {
        Arc::clone(&self.pages)
    }

    /// Resolve against `pages` from now on.
    pub(super) fn take_pages(&mut self, pages: Arc<RefPages>) {
        self.pages = pages;
    }

    /// Forget every reference: the whole document is about to be shaped.
    pub(super) fn clear(&mut self) {
        self.entries.borrow_mut().clear();
    }

    /// Resolve every reference again. Answers the blocks one changed in,
    /// each with its ancestors, since a table is measured whole.
    pub(super) fn refresh(&self, document: &LoroDoc, roots: &Roots) -> Vec<TreeID> {
        let mut entries = self.entries.borrow_mut();
        let ordinals = xref::Ordinals::default();
        let mut stale = HashSet::new();
        for (value, entry) in entries.iter_mut() {
            let shown = self.read(document, roots, value, &ordinals);
            if shown != entry.shown {
                entry.shown = shown;
                stale.extend(entry.blocks.iter().copied());
            }
        }
        if stale.is_empty() {
            return Vec::new();
        }
        let tree = document::blocks(document);
        let mut out = HashSet::new();
        for block in stale {
            let mut at = Some(block);
            while let Some(block) = at.filter(|block| out.insert(*block)) {
                at = match tree.parent(block) {
                    Some(TreeParentId::Node(parent)) => Some(parent),
                    _ => None,
                };
            }
        }
        out.into_iter().collect()
    }
}
