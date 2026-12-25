//! The change a list diff makes to an axis: the slot edits, the moved and
//! dropped lines, and the layout change the view replays.

use crate::logic::document::sheet_index::Uid;
use crate::logic::document::{Element, Slot};
use ambre_bus::{Col, Row};
use ambre_core::index::{Axis, Len, Pos};
use loro::LoroValue;

/// One run of a list diff, over the slots of an axis list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotEdit {
    /// Keep this many slots.
    Retain(Len<Slot>),
    /// Remove this many slots.
    Delete(Len<Slot>),
    /// Insert these elements.
    Insert(Vec<Element>),
}

/// The runs of one list diff an import reports, its inserted values read as
/// elements. `None` when a value is no element this build reads: only a read
/// of the list then says what the view holds (`SCHEMA-003`).
#[must_use]
pub fn slot_edits(diff: &[loro::event::ListDiffItem]) -> Option<Vec<SlotEdit>> {
    diff.iter()
        .map(|item| match item {
            loro::event::ListDiffItem::Retain { retain } => {
                Some(SlotEdit::Retain(Len::<Slot>::of(*retain)))
            }
            loro::event::ListDiffItem::Delete { delete } => {
                Some(SlotEdit::Delete(Len::<Slot>::of(*delete)))
            }
            loro::event::ListDiffItem::Insert { insert, .. } => insert
                .iter()
                .map(|value| match value {
                    loro::ValueOrContainer::Value(LoroValue::String(text)) => Element::parse(text),
                    _ => None,
                })
                .collect::<Option<Vec<Element>>>()
                .map(SlotEdit::Insert),
        })
        .collect()
}

/// What a list diff did to one axis. It names the lines it removed and the
/// lines it added. It says whether a line it removed and added again kept
/// its element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxisChange<L: Axis> {
    pub gone: Vec<Uid>,
    pub added: Vec<Uid>,
    /// The elements the diffs removed for good, and those a dropped register
    /// named once the list had lost them. A key under one of them places on no
    /// cell any more.
    pub removed: Vec<Element>,
    /// The first line an edit reached, or `None` for an axis no diff
    /// reached.
    pub first: Option<Pos<L>>,
    pub kept: Kept,
}

impl<L: Axis> AxisChange<L> {
    /// The change of an axis no diff reached.
    pub(super) fn untouched() -> Self {
        Self {
            gone: Vec::new(),
            added: Vec::new(),
            removed: Vec::new(),
            first: None,
            kept: Kept::Same,
        }
    }

    /// `next` after `self`: a line that went then came back counts as
    /// neither, and the first line reached is the earlier one.
    pub(crate) fn fold(&mut self, next: AxisChange<L>) {
        for uid in next.gone {
            match self.added.iter().position(|u| *u == uid) {
                Some(i) => {
                    self.added.swap_remove(i);
                }
                None => self.gone.push(uid),
            }
        }
        for uid in next.added {
            match self.gone.iter().position(|u| *u == uid) {
                Some(i) => {
                    self.gone.swap_remove(i);
                }
                None => self.added.push(uid),
            }
        }
        self.removed.extend(next.removed);
        if next.kept == Kept::Changed {
            self.kept = Kept::Changed;
        }
        self.first = match (self.first, next.first) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
    }
}

/// What the list diffs of one batch did to a sheet's two axes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutChange {
    pub rows: AxisChange<Row>,
    pub cols: AxisChange<Col>,
}

impl LayoutChange {
    /// `next` after `self`, axis by axis ([`AxisChange::fold`]).
    pub(crate) fn fold(&mut self, next: LayoutChange) {
        self.rows.fold(next.rows);
        self.cols.fold(next.cols);
    }

    /// Whether each line the diffs removed and added again kept its element.
    #[must_use]
    pub fn kept(&self) -> Kept {
        if self.rows.kept == Kept::Same && self.cols.kept == Kept::Same {
            Kept::Same
        } else {
            Kept::Changed
        }
    }
}

/// The view a list diff leaves, before it is taken.
pub(super) struct AxisPlan<L: Axis> {
    pub(super) elements: Vec<Element>,
    /// The elements the diffs removed for good.
    pub(super) removed: Vec<Element>,
    /// The elements the diffs added that stay.
    pub(super) added: Vec<Element>,
    /// The first line an edit reached: the lines before it are untouched.
    /// A view with no hidden element holds one slot per line, in order.
    pub(super) first: Pos<L>,
    pub(super) change: AxisChange<L>,
    pub(super) _axis: std::marker::PhantomData<L>,
}

/// Whether a diff removed an element from its slot or added it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Touch {
    Removed,
    Added,
}

/// How many elements of one id, or of one uid, a view holds before a diff
/// and after it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Count {
    pub(super) start: Len<Slot>,
    pub(super) end: Len<Slot>,
}

impl Count {
    /// One element before the diff.
    pub(super) fn held() -> Self {
        Self {
            start: Len::<Slot>::ONE,
            end: Len::<Slot>::ONE,
        }
    }

    /// No element before the diff.
    pub(super) fn absent() -> Self {
        Self {
            start: Len::<Slot>::ZERO,
            end: Len::<Slot>::ZERO,
        }
    }

    /// The count after one more touch. A removal never takes it below zero.
    pub(super) fn step(&mut self, touch: Touch) {
        self.end = match touch {
            Touch::Removed => self.end.saturating_sub(Len::<Slot>::ONE),
            Touch::Added => self.end + Len::<Slot>::ONE,
        };
    }
}

ambre_core::define_flag! {
    /// Whether each line a list diff kept sits on the element it sat on.
    pub enum Kept {
        /// Every kept line sits on its element.
        Same,
        /// A kept line now sits on another element.
        Changed,
    }
}
