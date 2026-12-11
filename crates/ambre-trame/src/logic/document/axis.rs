//! The axis module: the one place that reads or writes the order of a sheet's
//! lines (`TRAME-275`).
//!
//! The rows and the columns of a sheet each live in a `LoroMovableList` whose
//! element value names a line. Two peers that derive one line push two
//! elements of one uid, so the merged list can hold a uid twice. The element
//! with the smallest element id is the line, and every other element of that
//! uid is hidden (`TRAME-270`). No write removes a hidden element: a formula
//! reference may be bound to it.
//!
//! Every other module of the crate sees the order through an [`AxisView`] alone.
//! A view is built here and nowhere else, from a private constructor. So code
//! outside this module cannot read the raw list and miscount a repeated uid:
//!
//! ```compile_fail,E0624
//! use ambre_trame::logic::document::AxisView;
//! use ambre_bus::Row;
//! let _view: AxisView<Row> =
//!     AxisView::read_hiding(&loro::LoroMovableList::new(), Default::default());
//! ```
//!
//! The struct literal is refused for the same reason:
//!
//! ```compile_fail
//! use ambre_trame::logic::document::AxisView;
//! use ambre_bus::Row;
//! let _view: AxisView<Row> = AxisView { elements: Default::default() };
//! ```
//!
//! A string names a container anywhere, so `scripts/crate_boundaries.py`
//! refuses an axis container name outside this file.

use crate::logic::hash::{HashMap, HashSet};

use ambre_bus::{Col, Row};
use ambre_core::Version;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::{Len, Pos, Span};
use loro::{LoroDoc, LoroMap, LoroMovableList, LoroValue};

use super::line::Line;
use super::sheet_index::{LineRead, Uid};
use crate::logic::{SheetContainer, SheetRoot};

/// The change a list diff makes to an axis.
mod change;
/// The element of an axis list, the register that hides one, and a slot.
mod element;
/// The generation key of a derived line, and the uid it mints.
mod generation;
/// The sheet index: both axes of a sheet and the position cache.
mod index;
/// The deduplicated view of one axis list.
mod view;

pub use change::{AxisChange, Kept, LayoutChange, SlotEdit, slot_edits};
pub use element::{Element, ElementId, HidingKey, Register, Slot};
pub(crate) use element::{HiddenEdit, parse_register, spell_register};
pub(crate) use generation::Growth;
pub use generation::LineGeneration;
use generation::{
    Before, GrowthStep, derive_uid, generation_key, line_of_generation_key, parse_generation_key,
};
#[cfg(test)]
pub(crate) use index::generation_owner;
pub use index::{CellRank, SheetIndex};
pub use view::AxisView;

/// Which line list a per-sheet container is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ListAxis {
    /// The row order.
    Rows,
    /// The column order.
    Cols,
    /// The generation record of both axes. No cache holds it: a write that
    /// derives a line reads it.
    Generations,
    /// The hiding registers of both axes (`TRAME-302`).
    Hidden,
}

/// The line list the family `root` names, or `None` for a family that holds
/// no line. The one place outside the axis reads that a remote batch
/// asks (`TRAME-282`).
#[must_use]
pub(crate) fn axis_list(root: SheetRoot) -> Option<ListAxis> {
    match root {
        SheetRoot::Rows => Some(ListAxis::Rows),
        SheetRoot::Cols => Some(ListAxis::Cols),
        SheetRoot::LineGen => Some(ListAxis::Generations),
        SheetRoot::LineHidden => Some(ListAxis::Hidden),
        _ => None,
    }
}

pub(crate) trait AxisOrder: Line {
    /// The key half that names the axis root in the generation record.
    #[doc(hidden)]
    const ROOT_KEY: &'static str;
    /// The line list of the axis.
    #[doc(hidden)]
    const LIST: ListAxis;
    /// The byte that names the axis in a derivation.
    #[doc(hidden)]
    const TAG: u8;
    /// The view of this axis inside a sheet index.
    #[doc(hidden)]
    fn view(index: &SheetIndex) -> &AxisView<Self>;
    /// The container family of the list.
    #[doc(hidden)]
    fn order_root() -> SheetRoot;
    /// The same view, to update in place.
    #[doc(hidden)]
    fn view_mut(index: &mut SheetIndex) -> &mut AxisView<Self>;
}

impl AxisOrder for Row {
    const ROOT_KEY: &'static str = "rows";
    const LIST: ListAxis = ListAxis::Rows;
    const TAG: u8 = 0;
    fn view(index: &SheetIndex) -> &AxisView<Row> {
        &index.rows
    }
    fn order_root() -> SheetRoot {
        SheetRoot::Rows
    }
    fn view_mut(index: &mut SheetIndex) -> &mut AxisView<Row> {
        &mut index.rows
    }
}

impl AxisOrder for Col {
    const ROOT_KEY: &'static str = "cols";
    const LIST: ListAxis = ListAxis::Cols;
    const TAG: u8 = 1;
    fn view(index: &SheetIndex) -> &AxisView<Col> {
        &index.cols
    }
    fn order_root() -> SheetRoot {
        SheetRoot::Cols
    }
    fn view_mut(index: &mut SheetIndex) -> &mut AxisView<Col> {
        &mut index.cols
    }
}

/// What a delete removed: the line, and the elements of it this peer held. A
/// purge drops the cells keyed by those elements alone. A cell another peer
/// wrote at the same moment under its own element survives (`TRAME-265`).
pub(crate) struct Removed {
    pub(crate) uid: Uid,
    pub(crate) elements: Vec<Element>,
}

/// What one slice of a sweep removed from one axis (`TRAME-305`).
pub(crate) struct Swept {
    /// Each line it removed elements of.
    pub(crate) lines: Vec<SweptLine>,
    /// Whether the axis still holds an element to sweep.
    pub(crate) more: SweepLeft,
    /// How many registers it deleted. A register can go with no element:
    /// its elements left the list, or a register of a running session still
    /// names them. The delete is a write all the same, so the slice commits
    /// it and the cached axis view follows.
    pub(crate) dropped: Len<Register>,
}

impl Default for Swept {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            more: SweepLeft::Done,
            dropped: Len::ZERO,
        }
    }
}

/// One line a sweep removed elements of.
pub(crate) struct SweptLine {
    pub(crate) removed: Removed,
    /// Whether another element of the list still carries the uid.
    pub(crate) uid_left: UidLeft,
}

ambre_core::define_flag! {
    /// Whether a sweep left an element to remove on an axis.
    pub(crate) enum SweepLeft {
        /// Nothing an ended session hid is left.
        Done,
        /// The budget of the slice ran out first.
        More,
    }
}

ambre_core::define_flag! {
    /// Whether another element still carries the uid of a swept line.
    pub(crate) enum UidLeft {
        /// No element of the uid is left: what the uid keys goes too.
        Gone,
        /// Another element carries it: its size and its filter mark stay.
        Carried,
    }
}

/// The axes of one sheet of one document: every read and write of a line
/// order goes through it.
pub(crate) struct Axes<'a> {
    doc: &'a LoroDoc,
    sheet: &'a Id<Sheet>,
}

impl<'a> Axes<'a> {
    /// The axes of `sheet` in `doc`.
    pub(crate) fn of(doc: &'a LoroDoc, sheet: &'a Id<Sheet>) -> Self {
        Self { doc, sheet }
    }

    /// The raw list of axis `L`. Private: no caller sees a repeated uid.
    fn list<L: AxisOrder>(&self) -> LoroMovableList {
        self.doc
            .get_movable_list(SheetContainer::of(L::order_root(), self.sheet).as_str())
    }

    /// The index of the sheet, both axes read from the document, less
    /// every element a hiding register names (`TRAME-303`).
    pub(crate) fn index(&self) -> SheetIndex {
        let (rows, cols) = self.registers();
        SheetIndex {
            rows: AxisView::read_hiding(&self.list::<Row>(), rows),
            cols: AxisView::read_hiding(&self.list::<Col>(), cols),
        }
    }

    /// The view of axis `L` alone, its hiding registers applied.
    fn read_view<L: AxisOrder>(&self) -> AxisView<L> {
        let (rows, cols) = self.registers();
        let registers = match L::LIST {
            ListAxis::Cols => cols,
            ListAxis::Rows | ListAxis::Generations | ListAxis::Hidden => rows,
        };
        AxisView::read_hiding(&self.list::<L>(), registers)
    }

    /// The hiding registers of the sheet, `line_hidden_{sheet}`. Private:
    /// the registers are part of the axes.
    fn hidden_map(&self) -> LoroMap {
        self.doc
            .get_map(SheetContainer::of(SheetRoot::LineHidden, self.sheet).as_str())
    }

    /// The hiding registers of each axis. A key or a value no build writes
    /// is logged and left out, so its lines show (`SCHEMA-003`).
    fn registers(
        &self,
    ) -> (
        HashMap<HidingKey, Vec<Element>>,
        HashMap<HidingKey, Vec<Element>>,
    ) {
        let mut rows = HashMap::default();
        let mut cols = HashMap::default();
        let map = self.hidden_map();
        if map.is_empty() {
            return (rows, cols);
        }
        let LoroValue::Map(entries) = map.get_value() else {
            return (rows, cols);
        };
        for (key, value) in entries.iter() {
            let read = match (HidingKey::parse(key), value) {
                (Some(key), LoroValue::Binary(bytes)) => parse_register(bytes).map(|e| (key, e)),
                _ => None,
            };
            let Some((key, elements)) = read else {
                tracing::error!("[Axes] unreadable hiding register {key}");
                continue;
            };
            match key.axis {
                ListAxis::Cols => cols.insert(key, elements),
                ListAxis::Rows | ListAxis::Generations | ListAxis::Hidden => {
                    rows.insert(key, elements)
                }
            };
        }
        (rows, cols)
    }

    /// Hide the lines at `span` under one register, where
    /// [`hide_lines`](Self::hide_lines) removes them: one map write, and
    /// no list, cell, style or generation key written (`TRAME-302`). Returns
    /// what each line hid, the last line first. A virtual line hides nothing.
    ///
    /// `layout` follows as in [`hide_lines`](Self::hide_lines).
    pub(crate) fn hide_lines<L: AxisOrder>(
        &self,
        layout: &mut Option<SheetIndex>,
        span: Span<L>,
    ) -> Vec<Removed> {
        let cached = layout
            .as_ref()
            .map(L::view)
            .filter(|view| view.read_state() == LineRead::Clean);
        #[cfg(test)]
        if let Some(view) = cached {
            assert_eq!(*view, self.read_view::<L>(), "the layout is the list's");
        }
        let read;
        let view = match cached {
            Some(view) => view,
            None => {
                read = self.read_view::<L>();
                &read
            }
        };
        let uids: Vec<Uid> = span.into_iter().filter_map(|at| view.uid(at)).collect();
        let gone: HashSet<Uid> = uids.iter().copied().collect();
        let mut elements: HashMap<Uid, Vec<Element>> = HashMap::default();
        let mut hidden = Vec::new();
        for element in view.elements.iter() {
            if gone.contains(&element.uid)
                && !view.is_concealed(&element.id)
                && !hidden.contains(element)
            {
                elements.entry(element.uid).or_default().push(*element);
                hidden.push(*element);
            }
        }
        let Some(first) = hidden.first().copied() else {
            return Vec::new();
        };
        // No live register of this session names its first element, so no
        // other write spells the key.
        let key = HidingKey::of::<L>(ambre_core::PeerId::new(self.doc.peer_id()), first);
        if self
            .hidden_map()
            .insert(
                &key.spell(),
                LoroValue::Binary(spell_register(&hidden).into()),
            )
            .is_err()
        {
            *layout = None;
            return Vec::new();
        }
        *layout = layout.take().map(|mut index| {
            L::view_mut(&mut index).conceal(key, hidden);
            index
        });
        uids.into_iter()
            .rev()
            .map(|uid| Removed {
                uid,
                elements: elements.remove(&uid).unwrap_or_default(),
            })
            .collect()
    }

    /// Insert the minted line `uid` before the line at `at`, or after the last
    /// line when `at` is the end. `None` when `at` lies further, or the list
    /// refuses the write.
    pub(crate) fn insert<L: AxisOrder>(&self, at: Pos<L>, uid: Uid) -> Option<()> {
        let list = self.list::<L>();
        let slot = self.read_view::<L>().insert_slot(at)?;
        list.insert(slot.to_index()?, Element::minted(uid).spell().as_str())
            .ok()
    }

    /// Delete the line at `at`: every element of its uid this peer holds, the
    /// hidden ones too (`TRAME-269`). Returns what it removed, `None` past the
    /// end.
    ///
    /// `layout` is the layout of the lists before the call, when the caller
    /// holds one. The slots are then read from it, not from the list. The call
    /// removes the line from `layout` too, so the next delete of one commit
    /// reads the layout after this one. `layout` turns `None` where the view
    /// cannot follow the list, and a later delete then reads the list.
    pub(crate) fn delete<L: AxisOrder>(
        &self,
        layout: &mut Option<SheetIndex>,
        at: Pos<L>,
    ) -> Option<Removed> {
        let list = self.list::<L>();
        let cached = layout
            .as_ref()
            .map(L::view)
            .filter(|view| view.read_state() == LineRead::Clean);
        #[cfg(test)]
        if let Some(view) = cached {
            assert_eq!(*view, self.read_view::<L>(), "the layout is the list's");
        }
        let read;
        let view = match cached {
            Some(view) => view,
            None => {
                read = self.read_view::<L>();
                &read
            }
        };
        let uid = view.uid(at)?;
        let slots = view.slots_of(&uid);
        // An undo that puts an element back while a peer moved it leaves the
        // list holding it twice: the purge names each element once.
        let mut elements: Vec<Element> = Vec::with_capacity(slots.len());
        for element in slots.iter().filter_map(|slot| view.elements.get(*slot)) {
            if !elements.contains(element) {
                elements.push(*element);
            }
        }
        let next = layout
            .take()
            .and_then(|index| index.without_line::<L>(&uid));
        for slot in slots {
            list.delete(slot.to_index()?, 1).ok()?;
        }
        *layout = next;
        Some(Removed { uid, elements })
    }

    /// Remove for good up to `budget` elements of axis `L` that a register of
    /// an ended session hides, in list order. Remove each register left with
    /// nothing to hide too (`TRAME-305`). An element a register of a running
    /// session also names stays. `runs` answers whether a session runs.
    /// The caller purges the cells, then commits under an origin no history
    /// records.
    pub(crate) fn sweep<L: AxisOrder>(
        &self,
        index: &SheetIndex,
        runs: &dyn Fn(ambre_core::PeerId) -> bool,
        budget: Len<Slot>,
    ) -> Swept {
        let view = L::view(index);
        let mut swept = Swept::default();
        if view.registers.is_empty() {
            return swept;
        }
        let (running, ended): (Vec<_>, Vec<_>) =
            view.registers.iter().partition(|(key, _)| runs(key.peer));
        if ended.is_empty() {
            return swept;
        }
        let kept: HashSet<ElementId> = running
            .iter()
            .flat_map(|(_, elements)| elements.iter().map(|e| e.id))
            .collect();
        let named: HashSet<ElementId> = ended
            .iter()
            .flat_map(|(_, elements)| elements.iter().map(|e| e.id))
            .filter(|id| !kept.contains(id))
            .collect();
        let mut slots = Vec::new();
        let mut left: HashSet<ElementId> = HashSet::default();
        let mut taken: HashMap<Uid, Vec<Element>> = HashMap::default();
        for (slot, element) in view.elements.iter_enumerated() {
            if !named.contains(&element.id) {
                continue;
            }
            if Len::<Slot>::of(slots.len()) < budget {
                slots.push(slot);
                taken.entry(element.uid).or_default().push(*element);
            } else {
                left.insert(element.id);
            }
        }
        let list = self.list::<L>();
        for run in slots.chunk_by(|a, b| b.prev() == Some(*a)).rev() {
            let Some(at) = run.first().and_then(|slot| slot.to_index()) else {
                continue;
            };
            if list.delete(at, run.len()).is_err() {
                return Swept::default();
            }
        }
        let map = self.hidden_map();
        for (key, elements) in &ended {
            if elements.iter().all(|e| !left.contains(&e.id)) && map.delete(&key.spell()).is_ok() {
                swept.dropped += Len::ONE;
            }
        }
        // A uid another element still carries keeps what its uid keys.
        let gone: HashSet<Uid> = taken.keys().copied().collect();
        let mut carried: HashSet<Uid> = HashSet::default();
        let swept_ids: HashSet<ElementId> = taken.values().flatten().map(|e| e.id).collect();
        for element in view.elements.iter() {
            if gone.contains(&element.uid) && !swept_ids.contains(&element.id) {
                carried.insert(element.uid);
            }
        }
        swept.more = if left.is_empty() {
            SweepLeft::Done
        } else {
            SweepLeft::More
        };
        swept.lines = taken
            .into_iter()
            .map(|(uid, elements)| (Removed { uid, elements }, carried.contains(&uid)))
            .map(|(removed, carried)| SweptLine {
                removed,
                uid_left: if carried {
                    UidLeft::Carried
                } else {
                    UidLeft::Gone
                },
            })
            .collect();
        swept
    }

    /// Whether a hiding register of either axis remains.
    pub(crate) fn hides_any(&self) -> bool {
        !self.hidden_map().is_empty()
    }

    /// Move the line at `from` so it shows at `to`. Only the visible element
    /// moves: a hidden one shows nothing wherever it sits (`TRAME-268`).
    pub(crate) fn move_line<L: AxisOrder>(&self, from: Pos<L>, to: Pos<L>) -> Option<()> {
        let list = self.list::<L>();
        let view = self.read_view::<L>();
        let src = view.shown.get(from)?.to_index()?;
        // The moved element lands on the slot of the line now at `to`: before
        // it when moving up, after it when moving down.
        let dst = view.shown.get(to)?.to_index()?;
        list.mov(src, dst).ok()
    }

    /// Reorder the rows from `start` so they show `target`, a permutation of
    /// the lines there. Each step moves one visible element, so cells keyed by
    /// the uid follow for free. The list stays mirrored in memory, one `mov` a
    /// step, rather than read again.
    pub(crate) fn reorder_rows(&self, start: Pos<Row>, target: &[Uid]) -> Option<()> {
        let list = self.list::<Row>();
        let view = self.read_view::<Row>();
        let mut elements: Vec<Element> = view.elements.as_slice().to_vec();
        // Visibility depends on the element ids alone, never on the order.
        let visible = |e: &Element| {
            view.pos(&e.uid)
                .and_then(|pos| view.element(pos))
                .is_some_and(|shown| shown.id == e.id)
        };
        let base = start.to_index()?;
        for (offset, want) in target.iter().enumerate() {
            let shown: Vec<usize> = elements
                .iter()
                .enumerate()
                .filter(|(_, e)| visible(e))
                .map(|(slot, _)| slot)
                .collect();
            let Some(dst) = shown.get(base + offset).copied() else {
                break;
            };
            if elements.get(dst).map(|e| e.uid) == Some(*want) {
                continue;
            }
            // Earlier positions are fixed, so the wanted line sits further on.
            let Some(src) = shown
                .iter()
                .skip(base + offset)
                .copied()
                .find(|slot| elements.get(*slot).map(|e| e.uid) == Some(*want))
            else {
                continue;
            };
            list.mov(src, dst).ok()?;
            let moved = elements.remove(src);
            elements.insert(dst, moved);
        }
        Some(())
    }

    /// Append `element` to axis `L`, and record it in `index` so the caller
    /// needs no rebuild. `None` when the list refuses the write.
    pub(crate) fn push<L: AxisOrder>(
        &self,
        index: &mut SheetIndex,
        element: Element,
    ) -> Option<()> {
        self.list::<L>().push(element.spell().as_str()).ok()?;
        L::view_mut(index).pushed(element);
        Some(())
    }

    /// Empty both axes and their record, for a sheet the workbook drops.
    pub(crate) fn clear(&self) {
        let _ = self.list::<Row>().clear();
        let _ = self.list::<Col>().clear();
        let _ = self.record().clear();
        let _ = self.hidden_map().clear();
    }

    /// The generation record of the sheet, `line_gen_{sheet}`. Private: the
    /// record is part of the axes.
    fn record(&self) -> LoroMap {
        self.doc
            .get_map(SheetContainer::of(SheetRoot::LineGen, self.sheet).as_str())
    }

    /// The highest generation the record holds under each line before.
    fn highest<L: AxisOrder>(&self) -> HashMap<Before, Version<LineGeneration>> {
        let mut highest: HashMap<Before, Version<LineGeneration>> = HashMap::default();
        for key in self.record().keys() {
            let Some((before, generation)) = parse_generation_key::<L>(&key) else {
                continue;
            };
            highest
                .entry(before)
                .and_modify(|seen| *seen = (*seen).max(generation))
                .or_insert(generation);
        }
        highest
    }

    /// Plan the lines a write past the used range adds on axis `L`, one per
    /// element id of `ids` (`TRAME-261`). Each line hangs after the last line
    /// of `index`, or after the line planned just before. Its generation is
    /// one more than the highest the record holds for that line, or 0. `None`
    /// when a generation would pass the last one: a repeat would make two
    /// lines one (`TRAME-271`).
    pub(crate) fn plan<L: AxisOrder>(
        &self,
        index: &SheetIndex,
        ids: &[ElementId],
    ) -> Option<Growth<L>> {
        let view = L::view(index);
        let mut before = view
            .len()
            .last()
            .and_then(|last| view.uid(last))
            .map_or(Before::Root, Before::Line);
        let highest = if ids.is_empty() {
            HashMap::default()
        } else {
            self.highest::<L>()
        };
        let mut steps = Vec::with_capacity(ids.len());
        for id in ids {
            let generation = match highest.get(&before) {
                Some(seen) if seen.get() == u32::MAX => return None,
                Some(seen) => seen.next(),
                None => Version::new(0),
            };
            let uid = derive_uid::<L>(self.sheet, before, generation)?;
            steps.push(GrowthStep {
                before,
                generation,
                element: Element::derived(uid, *id),
            });
            before = Before::Line(uid);
        }
        Some(Growth {
            steps,
            axis: std::marker::PhantomData,
        })
    }

    /// Write a planned growth: each derivation records its generation, drops
    /// the one below it (`TRAME-276`), and pushes its element. The caller
    /// commits, so the record rides the commit that pushes the line.
    pub(crate) fn grow<L: AxisOrder>(
        &self,
        index: &mut SheetIndex,
        growth: Growth<L>,
    ) -> Option<()> {
        let record = self.record();
        for step in growth.steps {
            record
                .insert(&generation_key::<L>(step.before, step.generation), true)
                .ok()?;
            if let Some(below) = step.generation.get().checked_sub(1) {
                let below = generation_key::<L>(step.before, Version::new(below));
                if record.get(&below).is_some() {
                    record.delete(&below).ok()?;
                }
            }
            self.push::<L>(index, step.element)?;
        }
        Some(())
    }

    /// Drop every generation the record holds under each line of `uids`, for
    /// a delete that removes them.
    pub(crate) fn purge_record(&self, uids: &[Uid]) {
        let record = self.record();
        // One walk of the record for every line, however many go. Each key
        // costs one hash: a sorted search compared the long peer prefix that
        // the uids of one peer share about nine times per key.
        let gone: HashSet<String> = uids.iter().map(Uid::to_key_part).collect();
        let keys: Vec<String> = record
            .keys()
            .filter(|key| line_of_generation_key(key).is_some_and(|before| gone.contains(before)))
            .map(|key| key.to_string())
            .collect();
        for key in keys {
            let _ = record.delete(&key);
        }
    }
}

/// The unit tests of the axis module.
#[cfg(test)]
#[path = "axis_tests.rs"]
mod tests;
