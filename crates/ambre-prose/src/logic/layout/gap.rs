//! The space between two blocks that follow each other
//! (`features/ambre-spec-prose-pagination.md section 3`).
//!
//! The space under a block and the space over the next one share one gap.
//! A paragraph that asks for it adds none toward a neighbour of its own
//! style, as the contextual spacing of Word does (`PROSE-UI-752`).

use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use ambre_core::{Doc, Px};

use super::effective::EffectiveStyle;
use super::place::MeasuredBlock;
use crate::message::{SameStyleGap, StyleId};

/// A name for the style of a block, which a neighbour compares. It is a hash
/// of the style id, so the walk that carries it copies one number. A block
/// with no style equals no other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SameStyle(Option<u64>);

impl SameStyle {
    /// The name of `style`.
    #[must_use]
    pub fn of(style: &StyleId) -> Self {
        let mut hasher = DefaultHasher::new();
        style.hash(&mut hasher);
        Self(Some(hasher.finish()))
    }

    fn joins(self, other: Self) -> bool {
        self.0.is_some() && self.0 == other.0
    }
}

/// The spaces one block asks for, over and under itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Spaces {
    before: Px<Doc>,
    after: Px<Doc>,
    style: SameStyle,
    gap: SameStyleGap,
}

impl Spaces {
    /// The spaces of a block as pass 1 measured it.
    pub(super) fn of(block: &MeasuredBlock) -> Self {
        Self {
            before: block.space_before,
            after: block.space_after,
            style: block.same_style,
            gap: block.same_style_gap,
        }
    }

    /// The spaces of a text about to be measured in `style`.
    pub(super) fn of_style(style: &EffectiveStyle) -> Self {
        Self {
            before: style.space_before,
            after: style.space_after,
            style: style.same_style,
            gap: style.same_style_gap,
        }
    }

    /// What stands under this block and over `next`, each zero on the side
    /// that closes it.
    pub(super) fn toward(self, next: Self) -> (Px<Doc>, Px<Doc>) {
        let same = self.style.joins(next.style);
        let kept = |gap: SameStyleGap, space: Px<Doc>| {
            if same && gap == SameStyleGap::Closed {
                Px::<Doc>::ZERO
            } else {
                space
            }
        };
        (kept(self.gap, self.after), kept(next.gap, next.before))
    }

    /// The space under the last block of a cell.
    pub(super) fn under(self) -> Px<Doc> {
        self.after
    }

    /// The gap over `next`: the wider of the two spaces (`PROSE-069`).
    pub(super) fn gap(self, next: Self) -> Px<Doc> {
        let (after, before) = self.toward(next);
        after.max(before)
    }
}

/// The unit tests of the `gap` module.
#[cfg(test)]
#[path = "gap_tests.rs"]
mod tests;
