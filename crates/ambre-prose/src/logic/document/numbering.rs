//! The number drawn in front of a heading, computed from the document order
//! (`features/ambre-spec-prose-headings.md section 3`).
//!
//! Nothing here writes. The number is a vector of counters, one per level, and
//! the document holds none of it (`PROSE-FEAT-090`). Two peers whose trees have
//! converged read the same order, so they draw the same numbers without ever
//! agreeing on one.
//!
//! The list ordinal is the same idea one level down: [`compute_ordinal`] counts
//! the unbroken run of neighbours an ordered item belongs to
//! (`features/ambre-spec-prose-lists.md section 3`). It is read the same way
//! and stored just as little (`PROSE-FEAT-002`).
//!
//! [`heading_numbers`] is the shape a reader of the whole document wants: one
//! walk, every heading. [`compute_heading_number`] answers for one heading and
//! stops there, so neither form turns a numbering pass into a walk per heading.

use ambre_core::Count;
use ambre_core::Ordinal;
use std::ops::ControlFlow;

use loro::{LoroTree, TreeID};

use crate::logic::document::{self, Live};
use crate::message::{BlockType, HeadingLevel, HeadingNumber, ListStyle, OrderedStyle};

/// The number an ordered list item is drawn with, one for the first item
/// of its run. It is counted, never stored.
pub enum ListItem {}

impl ambre_core::OrdinalKind for ListItem {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ListOrdinal");
}

/// The width of the counter vector: one counter per level the format declares.
const LEVELS: usize = HeadingLevel::ALL.len();

/// The counters of a numbering walk, one per level.
///
/// A heading of level `n` bumps the `n`th counter and clears every counter
/// below it, so a new chapter restarts its sections.
struct Counters([u32; LEVELS]);

impl Counters {
    fn new() -> Self {
        Self([0; LEVELS])
    }

    /// Count one heading of `level`, and answer the number it is drawn with.
    /// A stored level outside one to six is brought inside before it gets
    /// here (`PROSE-FEAT-029`): it would index the counters outside them.
    fn bump(&mut self, level: HeadingLevel) -> Option<HeadingNumber> {
        let depth = HeadingLevel::ALL.iter().position(|each| *each == level)?;
        if let Some(counter) = self.0.get_mut(depth) {
            *counter = counter.saturating_add(1);
        }
        if let Some(below) = self.0.get_mut(depth + 1..) {
            below.fill(0);
        }
        HeadingNumber::new(self.0.iter().copied().take(depth + 1).collect())
    }
}

/// Every live heading of the document, in document order, with the number it is
/// drawn with (`PROSE-FEAT-030`).
///
/// One walk of the block tree, which is what the budget of the layout pass pays
/// for (`ambre-spec-budgets.md section 1`). A document with no heading answers
/// an empty vector.
#[must_use]
pub fn heading_numbers(tree: &LoroTree) -> Vec<(TreeID, HeadingNumber)> {
    numbered(tree)
        .into_iter()
        .map(|heading| (heading.place.block.id(), heading.number))
        .collect()
}

/// Where a walk stands: a live block, and what holds it.
///
/// The walk carries both holders down. A reader that climbed the parents of
/// each block would pay the depth of the tree for each one.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub(super) block: Live,
    /// The root block above it, or itself.
    pub(super) root: Live,
    /// The outermost table that holds it.
    pub(super) table: Option<Live>,
}

/// A live heading, the level it is numbered at and its number.
pub(super) struct Numbered {
    pub(super) place: Place,
    pub(super) level: HeadingLevel,
    pub(super) number: HeadingNumber,
}

/// Every live heading in document order. The same walk as
/// [`heading_numbers`].
pub(super) fn numbered(tree: &LoroTree) -> Vec<Numbered> {
    let mut counters = Counters::new();
    let mut out = Vec::new();
    walk(tree, &mut |tree, place| {
        if let Some(stored) = document::heading_level_of(tree, &place.block)
            && let level = stored.clamped()
            && let Some(number) = counters.bump(level)
        {
            out.push(Numbered {
                place,
                level,
                number,
            });
        }
        ControlFlow::Continue(())
    });
    out
}

/// The number one heading is drawn with, or `None` when the id names no live
/// heading (`PROSE-FEAT-030`).
///
/// The walk stops at the heading rather than numbering the rest of the
/// document. Numbering every heading is [`heading_numbers`], which costs one
/// walk for all of them.
#[must_use]
pub fn compute_heading_number(tree: &LoroTree, heading_id: &TreeID) -> Option<HeadingNumber> {
    let mut counters = Counters::new();
    let mut found = None;
    walk(tree, &mut |tree, place| {
        let Some(stored) = document::heading_level_of(tree, &place.block) else {
            return ControlFlow::Continue(());
        };
        let number = counters.bump(stored.clamped());
        if place.block.id() == *heading_id {
            found = number;
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    });
    found
}

/// The numbering style of a block, when it is an ordered list item.
///
/// A bullet, a checkbox, and a block that is no list item all answer `None`,
/// and each of those breaks a run (`PROSE-FEAT-026`).
fn ordered_style_of(tree: &LoroTree, id: &TreeID) -> Option<OrderedStyle> {
    match document::list_style_of(tree, id) {
        Some(ListStyle::Ordered(style)) => Some(style),
        _ => None,
    }
}

/// The ordinal an ordered item is drawn with, `None` when the id names no
/// ordered item (`PROSE-FEAT-002`).
///
/// A run is the unbroken stretch of neighbours under one parent that share one
/// numbering style. Any other neighbour ends it: a paragraph, a bullet, a
/// checkbox, or an item numbered differently (`PROSE-FEAT-026`). A run that
/// resumes after one of those starts again at one (`PROSE-FEAT-136`).
///
/// The count reads the sibling list backwards from the item, so it costs the
/// length of the run rather than the length of the document.
#[must_use]
pub fn compute_ordinal(tree: &LoroTree, item_id: &TreeID) -> Option<Ordinal<ListItem>> {
    let style = ordered_style_of(tree, item_id)?;
    let parent = match tree.parent(*item_id) {
        Some(loro::TreeParentId::Node(parent)) => Some(parent),
        Some(loro::TreeParentId::Root) => None,
        _ => return None,
    };
    let siblings = document::children_of(tree, parent);
    let here = siblings.iter().position(|sibling| sibling == item_id)?;
    let mut ordinal = Ordinal::<ListItem>::FIRST;
    for before in siblings.iter().take(here).rev() {
        if ordered_style_of(tree, before) != Some(style) {
            break;
        }
        ordinal = ordinal.next();
    }
    Some(ordinal)
}

/// How deep an item sits in its list, counting the list items above it in the
/// parent chain (`PROSE-005`).
///
/// A top-level item is at depth zero. The document stores none of this: the
/// answer is the tree's own parent chain, so it cannot disagree with the shape
/// the peers converged on.
#[must_use]
pub fn list_depth(tree: &LoroTree, item_id: &TreeID) -> Count<ListDepth> {
    let mut depth = Count::<ListDepth>::ZERO;
    let mut here = *item_id;
    while let Some(loro::TreeParentId::Node(parent)) = tree.parent(here) {
        if document::block_type_of(tree, &parent) != Some(crate::message::BlockType::ListItem) {
            break;
        }
        depth = depth.incremented();
        here = parent;
    }
    depth
}

/// How many list items an item nests inside: zero for a top item.
pub enum ListDepth {}

impl ambre_core::NarrowCount for ListDepth {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ListDepth");
}

/// Visit every live block in document order, depth first and parents before
/// children, until `visit` answers `Break`.
///
/// The same order the layout pass walks in, and the order the tree itself
/// holds, so no reader sorts anything.
///
/// A peer writes the tree, and nothing bounds its depth. So the walk holds
/// the blocks still to visit on a stack of its own (`PROSE-140`). Each block it
/// reaches is live, so a visit reads its fields in one lookup.
fn walk(tree: &LoroTree, visit: &mut impl FnMut(&LoroTree, Place) -> ControlFlow<()>) {
    let mut pending: Vec<Place> = document::live_children(tree, None)
        .into_iter()
        .rev()
        .map(|root| Place {
            block: root,
            root,
            table: None,
        })
        .collect();
    while let Some(place) = pending.pop() {
        if visit(tree, place).is_break() {
            return;
        }
        let children = document::live_children(tree, Some(place.block));
        if children.is_empty() {
            continue;
        }
        let table = place.table.or_else(|| {
            let holds = document::block_type_of(tree, &place.block) == Some(BlockType::Table);
            holds.then_some(place.block)
        });
        pending.extend(children.into_iter().rev().map(|block| Place {
            block,
            table,
            ..place
        }));
    }
}

/// The unit tests of the `numbering` module.
#[cfg(test)]
#[path = "numbering_tests.rs"]
mod tests;
