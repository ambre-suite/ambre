//! The deduplicated view of one axis list. The view is the only way other
//! modules see the order of the lines (`TRAME-270`).

use super::change::{AxisPlan, Count, Touch};
use crate::logic::document::sheet_index::{LineRead, Uid};
use crate::logic::document::{
    AxisChange, Element, ElementId, HiddenEdit, HidingKey, Kept, Register, Slot, SlotEdit,
};
use crate::logic::hash::{HashMap, HashSet};
use ambre_core::index::{Axis, IdxVec, Len, Pos};
use loro::{LoroMovableList, LoroValue};

/// The deduplicated order of one axis (`TRAME-270`, `TRAME-275`).
///
/// Each uid reads as one line, at the slot of its element with the smallest
/// element id. Every other element of the uid is hidden: it holds no position,
/// and a reference bound to it reads the line all the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxisView<L: Axis> {
    pub(super) elements: IdxVec<Slot, Element>,
    lines: IdxVec<L, Uid>,
    pub(super) shown: IdxVec<L, Pos<Slot>>,
    at: HashMap<Uid, Pos<L>>,
    pub(super) owner: HashMap<ElementId, Uid>,
    /// The hidden elements of each repeated uid, smallest id first.
    pub(super) hidden_of: HashMap<Uid, Vec<Element>>,
    read: LineRead,
    /// How many hiding registers name each element. An element a register
    /// names shows no line, and a reference bound to it reads `#REF!`, until
    /// the register goes (`TRAME-081`, `TRAME-303`).
    pub(super) concealed: HashMap<ElementId, Len<Register>>,
    /// The elements each hiding register of this axis names.
    pub(super) registers: HashMap<HidingKey, Vec<Element>>,
}

/// The visible element of each line, and its slot, keyed by uid.
type Winners = HashMap<Uid, (ElementId, Pos<Slot>)>;

impl<L: Axis> AxisView<L> {
    /// An axis with no line.
    pub(super) fn empty() -> Self {
        Self::build(IdxVec::default(), LineRead::Clean, HashMap::default())
    }

    /// The view of `list`, read in order, less every element one of
    /// `registers` names. An element no reader can parse is logged and
    /// skipped, so the view never holds a gap (`SCHEMA-003`).
    pub(super) fn read_hiding(
        list: &LoroMovableList,
        registers: HashMap<HidingKey, Vec<Element>>,
    ) -> Self {
        let (elements, read) = read_elements(list);
        Self::build(elements, read, registers)
    }

    /// The view the elements `elements` make, in list order, less every
    /// element one of `registers` names.
    fn build(
        elements: IdxVec<Slot, Element>,
        read: LineRead,
        registers: HashMap<HidingKey, Vec<Element>>,
    ) -> Self {
        let Built {
            lines,
            shown,
            owner,
            hidden_of,
            concealed,
        } = Built::of(&elements, &registers);
        let lines: IdxVec<L, Uid> = lines.into();
        let at = lines
            .iter_enumerated()
            .map(|(pos, uid)| (*uid, pos))
            .collect();
        Self {
            elements,
            lines,
            shown: shown.into(),
            at,
            owner,
            hidden_of,
            read,
            concealed,
            registers,
        }
    }

    /// The same view built again from its elements and its registers.
    pub(super) fn rebuilt(&mut self) {
        let elements = std::mem::take(&mut self.elements);
        let registers = std::mem::take(&mut self.registers);
        *self = Self::build(elements, self.read, registers);
    }

    /// Whether a hiding register names the element `id`.
    pub(super) fn is_concealed(&self, id: &ElementId) -> bool {
        !self.concealed.is_empty() && self.concealed.contains_key(id)
    }

    /// Hide the elements `elements` under the register `key`, with no read
    /// of the list (`TRAME-303`). Returns the lines that went. A line whose
    /// uid sits on another live element takes the full rebuild.
    pub(super) fn conceal(&mut self, key: HidingKey, elements: Vec<Element>) -> AxisChange<L> {
        let mut fresh = Vec::new();
        for element in &elements {
            let n = self.concealed.entry(element.id).or_default();
            if *n == Len::ZERO {
                fresh.push(*element);
            }
            *n += Len::ONE;
        }
        self.registers.insert(key, elements);
        if self.read == LineRead::Skipped
            || fresh.iter().any(|e| self.hidden_of.contains_key(&e.uid))
        {
            return self.recompute();
        }
        let mut gone: Vec<(Pos<L>, Uid)> = Vec::new();
        for element in &fresh {
            if self.owner.remove(&element.id).is_some()
                && let Some(pos) = self.at.remove(&element.uid)
            {
                gone.push((pos, element.uid));
            }
        }
        let mut change = AxisChange::untouched();
        let Some(first) = gone.iter().map(|(pos, _)| *pos).min() else {
            return change;
        };
        gone.sort_unstable_by_key(|(pos, _)| *pos);
        // One merge walk of the lines from the first one that goes: the
        // positions that go are sorted, so no line costs a lookup.
        let mut skip = gone.iter().map(|(pos, _)| *pos).peekable();
        let mut lines = Vec::with_capacity(self.lines.len().to_usize());
        let mut shown = Vec::with_capacity(self.lines.len().to_usize());
        for ((pos, uid), slot) in self.lines.iter_enumerated().zip(self.shown.iter()) {
            if skip.peek() == Some(&pos) {
                skip.next();
                continue;
            }
            lines.push(*uid);
            shown.push(*slot);
        }
        self.lines = lines.into();
        self.shown = shown.into();
        self.renumber_from(first);
        change.gone = gone.into_iter().map(|(_, uid)| uid).collect();
        change.first = Some(first);
        change
    }

    /// Drop the register `key`, and show again each element no other
    /// register names, with no read of the list (`TRAME-303`). Returns the
    /// lines that came back, and `None` for a key the view does not hold.
    ///
    /// An element the list lost while the register named it comes back
    /// nowhere. No register holds its cells any more, so it counts as removed
    /// (`TRAME-381`).
    fn unconceal(&mut self, key: &HidingKey) -> Option<AxisChange<L>> {
        let elements = self.registers.remove(key)?;
        let mut back: HashSet<ElementId> = HashSet::default();
        for element in &elements {
            if let Some(n) = self.concealed.get_mut(&element.id) {
                *n = n.saturating_sub(Len::ONE);
                if *n == Len::ZERO {
                    self.concealed.remove(&element.id);
                    back.insert(element.id);
                }
            }
        }
        // A uid that comes back on two elements, or that another element
        // already shows, takes the rule of the smallest element id again.
        // So does a view that holds a uid on two elements: the walk below
        // makes a line of every element no register names.
        let mut uids: HashSet<Uid> = HashSet::default();
        if self.read == LineRead::Skipped
            || !self.hidden_of.is_empty()
            || elements.iter().any(|e| {
                back.contains(&e.id) && (self.at.contains_key(&e.uid) || !uids.insert(e.uid))
            })
        {
            return Some(self.recompute_after(&elements, &back));
        }
        let mut change = AxisChange::untouched();
        // One walk of the slots: each element no register names is a line,
        // and the first one that comes back is where the positions move.
        let mut lines = IdxVec::default();
        let mut shown = IdxVec::default();
        let mut first = None;
        let mut twice = false;
        for (slot, element) in self.elements.iter_enumerated() {
            if !self.concealed.is_empty() && self.concealed.contains_key(&element.id) {
                continue;
            }
            let pos = lines.push(element.uid);
            shown.push(slot);
            if back.contains(&element.id) {
                // A move that crossed an undo leaves the list holding the
                // element twice, and its line shows once (`TRAME-270`).
                if self.owner.insert(element.id, element.uid).is_some() {
                    twice = true;
                    break;
                }
                change.added.push(element.uid);
                first.get_or_insert(pos);
            }
        }
        if twice {
            return Some(self.recompute_after(&elements, &back));
        }
        self.lines = lines;
        self.shown = shown;
        if let Some(first) = first {
            self.renumber_from(first);
        }
        change.first = first;
        change.removed = self.lost(&elements, &back);
        Some(change)
    }

    /// [`recompute`](Self::recompute), once a register that named `named` is
    /// gone and `back` came back.
    fn recompute_after(&mut self, named: &[Element], back: &HashSet<ElementId>) -> AxisChange<L> {
        let mut change = self.recompute();
        change.removed = self.lost(named, back);
        change
    }

    /// The elements of `named` that `back` holds and the list does not.
    fn lost(&self, named: &[Element], back: &HashSet<ElementId>) -> Vec<Element> {
        named
            .iter()
            .filter(|e| back.contains(&e.id) && !self.owner.contains_key(&e.id))
            .copied()
            .collect()
    }

    /// The view built again from its elements and its registers, and the
    /// lines that went and came back. It says when a line that stays reads
    /// other elements: only a reseed then tells which cells it shows.
    fn recompute(&mut self) -> AxisChange<L> {
        let old = self.lines.as_slice().to_vec();
        let owner = std::mem::take(&mut self.owner);
        self.rebuilt();
        let (gone, added) = line_diff(&old, self.lines.as_slice());
        let mut change = AxisChange::untouched();
        // A line that lost or took an element, and shows before and after,
        // reads other cells.
        let went = owner.iter().filter(|(id, _)| !self.owner.contains_key(*id));
        let came = self.owner.iter().filter(|(id, _)| !owner.contains_key(*id));
        let new: HashSet<Uid> = added.iter().copied().collect();
        let stays = |uid: &Uid| self.at.contains_key(uid) && !new.contains(uid);
        if went.chain(came).any(|(_, uid)| stays(uid)) {
            change.kept = Kept::Changed;
        }
        change.gone = gone;
        change.added = added;
        if old.as_slice() != self.lines.as_slice() {
            let differs = old
                .iter()
                .zip(self.lines.iter())
                .position(|(a, b)| a != b)
                .unwrap_or_else(|| old.len().min(self.lines.len().to_usize()));
            change.first = Pos::<L>::from_index(differs);
        }
        change
    }

    /// Take one register a change wrote or deleted. A write over a key the
    /// view holds drops the old register first.
    pub(super) fn hidden_edit(&mut self, edit: &HiddenEdit) -> AxisChange<L> {
        let mut change = AxisChange::untouched();
        if let Some(dropped) = self.unconceal(&edit.key) {
            change.fold(dropped);
        }
        if let Some(elements) = &edit.elements {
            let hidden = self.conceal(edit.key, elements.clone());
            change.fold(hidden);
        }
        change
    }

    /// How many lines the axis shows.
    #[must_use]
    pub fn len(&self) -> Len<L> {
        self.lines.len()
    }

    /// Whether the axis shows no line.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// The line at `pos`, or `None` past the used range.
    #[must_use]
    pub fn uid(&self, pos: Pos<L>) -> Option<Uid> {
        self.lines.get(pos).copied()
    }

    /// Where the line `uid` sits, or `None` once it is gone.
    #[must_use]
    pub fn pos(&self, uid: &Uid) -> Option<Pos<L>> {
        self.at.get(uid).copied()
    }

    /// The visible element of the line at `pos`: the one a reference binds to.
    #[must_use]
    pub fn element(&self, pos: Pos<L>) -> Option<Element> {
        let slot = *self.shown.get(pos)?;
        self.elements.get(slot).copied()
    }

    /// Every live element of the line at `pos`: the visible one first, then
    /// the hidden ones, smallest id first. A cell of the line may sit under
    /// any of them (`TRAME-279`).
    pub fn elements_at(&self, pos: Pos<L>) -> impl Iterator<Item = Element> + '_ {
        let visible = self.element(pos);
        let hidden = visible
            .and_then(|e| self.hidden_of.get(&e.uid))
            .into_iter()
            .flatten()
            .copied();
        visible.into_iter().chain(hidden)
    }

    /// Where the line of `element` sits. A live element, visible or hidden,
    /// reads the visible line of its uid. A deleted element reads `None`, even
    /// when another element now carries the uid (`TRAME-278`).
    #[must_use]
    pub fn pos_of_element(&self, element: &Element) -> Option<Pos<L>> {
        if self.owner.get(&element.id) != Some(&element.uid) {
            return None;
        }
        self.pos(&element.uid)
    }

    /// The lines in grid order.
    #[must_use]
    pub fn lines(&self) -> &IdxVec<L, Uid> {
        &self.lines
    }

    /// How many elements the list holds that show no line.
    #[must_use]
    pub fn hidden(&self) -> Len<Slot> {
        let shown = |pos: Pos<L>| self.shown.get(pos).copied();
        Len::of(
            self.elements
                .iter_enumerated()
                .filter(|(slot, e)| self.pos(&e.uid).and_then(shown) != Some(*slot))
                .count(),
        )
    }

    /// Whether the read skipped an element it could not parse.
    #[must_use]
    pub fn read_state(&self) -> LineRead {
        self.read
    }

    /// What the list diffs `edits` make of this view, one diff per import
    /// and in import order, derived with no read of the list (`TRAME-282`).
    /// Nothing changes until [`commit_diffs`](Self::commit_diffs) takes the plan.
    ///
    /// `None` when only a read can tell, in three cases:
    /// * the view skipped an element it could not read;
    /// * a uid sits on two elements before or after;
    /// * an edit runs past the end of the list.
    ///
    /// The plan costs a copy of the list and the elements the diffs touch,
    /// never a parse of the list.
    pub(super) fn plan_diffs(&self, edits: &[Vec<SlotEdit>]) -> Option<AxisPlan<L>> {
        if self.read == LineRead::Skipped || !self.hidden_of.is_empty() {
            return None;
        }
        let mut elements: Vec<Element> = self.elements.as_slice().to_vec();
        let mut touched: Vec<(Element, Touch)> = Vec::new();
        let mut first = elements.len();
        for delta in edits {
            let mut next = Vec::with_capacity(elements.len());
            let mut cursor = 0usize;
            for edit in delta {
                match edit {
                    SlotEdit::Retain(n) => {
                        let end = cursor.checked_add(n.to_usize())?;
                        next.extend_from_slice(elements.get(cursor..end)?);
                        cursor = end;
                    }
                    SlotEdit::Delete(n) => {
                        let end = cursor.checked_add(n.to_usize())?;
                        let removed = elements.get(cursor..end)?;
                        touched.extend(removed.iter().map(|e| (*e, Touch::Removed)));
                        first = first.min(next.len());
                        cursor = end;
                    }
                    SlotEdit::Insert(new) => {
                        first = first.min(next.len());
                        touched.extend(new.iter().map(|e| (*e, Touch::Added)));
                        next.extend_from_slice(new);
                    }
                }
            }
            next.extend_from_slice(elements.get(cursor..)?);
            elements = next;
        }
        // An element a register names shows no line, so its removal, a
        // sweep, removes no line. A diff that adds one leaves the lines to a
        // read.
        if !self.concealed.is_empty() {
            if touched
                .iter()
                .any(|(e, t)| *t == Touch::Added && self.concealed.contains_key(&e.id))
            {
                return None;
            }
            touched.retain(|(e, _)| !self.concealed.contains_key(&e.id));
        }
        // The first edit as a position: each hidden slot before it shows no
        // line.
        let first = match elements.get(..first) {
            Some(before) if !self.concealed.is_empty() => before
                .iter()
                .filter(|e| !self.concealed.contains_key(&e.id))
                .count(),
            _ => first,
        };
        // How many elements each touched id and each touched uid ends on. A
        // view with no hidden element holds one element per uid.
        let mut ids: HashMap<ElementId, Count> = HashMap::default();
        let mut uids: HashMap<Uid, Count> = HashMap::default();
        for (element, touch) in &touched {
            let id = ids.entry(element.id).or_insert_with(|| {
                if self.owner.contains_key(&element.id) {
                    Count::held()
                } else {
                    Count::absent()
                }
            });
            let uid = uids.entry(element.uid).or_insert_with(|| {
                if self.at.contains_key(&element.uid) {
                    Count::held()
                } else {
                    Count::absent()
                }
            });
            id.step(*touch);
            uid.step(*touch);
        }
        if ids
            .values()
            .chain(uids.values())
            .any(|n| n.end > Len::<Slot>::ONE)
        {
            return None;
        }
        let removed: Vec<Element> = touched
            .iter()
            .filter(|(e, _)| ids.get(&e.id).is_some_and(|n| n.end == Len::<Slot>::ZERO))
            .map(|(e, _)| *e)
            .collect();
        let mut change = AxisChange {
            gone: Vec::new(),
            added: Vec::new(),
            removed: removed.clone(),
            first: None,
            kept: Kept::Same,
        };
        for (uid, n) in &uids {
            let (start, end) = (n.start, n.end);
            if start == Len::<Slot>::ONE && end == Len::<Slot>::ZERO {
                change.gone.push(*uid);
            } else if start == Len::<Slot>::ZERO && end == Len::<Slot>::ONE {
                change.added.push(*uid);
            }
        }
        // A line deleted, then added again by a later import, keeps its
        // element or sits on another.
        for (element, touch) in &touched {
            let was = self.pos(&element.uid).and_then(|pos| self.element(pos));
            if *touch == Touch::Added
                && was.is_some_and(|was| was.id != element.id)
                && ids
                    .get(&element.id)
                    .is_some_and(|n| n.end == Len::<Slot>::ONE)
            {
                change.kept = Kept::Changed;
            }
        }
        let first = Pos::<L>::from_index(first)?;
        change.first = Some(first);
        Some(AxisPlan {
            elements,
            removed,
            added: touched
                .iter()
                .filter(|(e, t)| {
                    *t == Touch::Added && ids.get(&e.id).is_some_and(|n| n.end == Len::<Slot>::ONE)
                })
                .map(|(e, _)| *e)
                .collect(),
            first,
            change,
            _axis: std::marker::PhantomData,
        })
    }

    /// Take a plan [`plan_diffs`](Self::plan_diffs) made of this view. The positions
    /// before its first edit keep their entry, and each one after is
    /// recorded again.
    pub(super) fn commit_diffs(&mut self, plan: AxisPlan<L>) -> Option<AxisChange<L>> {
        let elements = plan.elements;
        let first = plan.first;
        for element in &plan.removed {
            self.owner.remove(&element.id);
            if self.at.get(&element.uid).is_some_and(|pos| *pos < first) {
                return None;
            }
        }
        // The plan holds each uid once, so each line after `first` is
        // recorded again over its old entry, and only a gone line is dropped.
        for uid in &plan.change.gone {
            self.at.remove(uid);
        }
        for element in &plan.added {
            self.owner.insert(element.id, element.uid);
        }
        if self.concealed.is_empty() {
            self.lines = elements.iter().map(|e| e.uid).collect();
            self.shown = (0..elements.len())
                .map(Pos::<Slot>::from_index)
                .collect::<Option<IdxVec<L, Pos<Slot>>>>()?;
        } else {
            // A hidden slot shows no line, so a line sits on the slot of its
            // element among the slots no register names.
            let mut lines = IdxVec::default();
            let mut shown = IdxVec::default();
            for (slot, element) in elements.iter().enumerate() {
                if self.concealed.contains_key(&element.id) {
                    continue;
                }
                lines.push(element.uid);
                shown.push(Pos::<Slot>::from_index(slot)?);
            }
            self.lines = lines;
            self.shown = shown;
        }
        self.renumber_from(first);
        self.elements = IdxVec::from(elements);
        Some(plan.change)
    }

    /// The view after `element` lands at the end of the list.
    pub(super) fn pushed(&mut self, element: Element) {
        let fresh = !self.at.contains_key(&element.uid);
        let slot = self.elements.push(element);
        self.owner.insert(element.id, element.uid);
        if fresh {
            self.at.insert(element.uid, self.lines.push(element.uid));
            self.shown.push(slot);
        } else {
            // A repeat of a live uid: the smallest element id decides again.
            self.rebuilt();
        }
    }

    /// The slot each element of `uid` sits at, last first, for a delete that
    /// removes every one of them (`TRAME-269`).
    pub(super) fn slots_of(&self, uid: &Uid) -> Vec<Pos<Slot>> {
        let mut slots: Vec<Pos<Slot>> = self
            .elements
            .iter_enumerated()
            .filter(|(_, e)| e.uid == *uid && !self.is_concealed(&e.id))
            .map(|(slot, _)| slot)
            .collect();
        slots.reverse();
        slots
    }

    /// Remove every element of the line `uid` from the view, as
    /// [`Axes::delete`] removes them from the list, with no read of the list.
    /// `None` when the view skipped an element it could not read, where its
    /// slots and the list's differ, or when `uid` shows no line. The view is
    /// then left half edited, so the caller drops it.
    pub(super) fn remove_line(&mut self, uid: &Uid) -> Option<()> {
        if self.read == LineRead::Skipped {
            return None;
        }
        let pos = self.pos(uid)?;
        // A hidden element stays: its register may still bring it back.
        let removed: Vec<Pos<Slot>> = self
            .elements
            .iter_enumerated()
            .filter(|(_, e)| e.uid == *uid && !self.is_concealed(&e.id))
            .map(|(slot, _)| slot)
            .collect();
        let next = self;
        for slot in removed.iter().rev() {
            let element = next.elements.remove(*slot)?;
            next.owner.remove(&element.id);
        }
        next.lines.remove(pos)?;
        next.shown.remove(pos)?;
        next.at.remove(uid);
        next.hidden_of.remove(uid);
        for shown in next.shown.iter_mut() {
            let before = *shown;
            for _ in removed.iter().filter(|r| **r < before) {
                *shown = shown.prev()?;
            }
        }
        next.renumber_from(pos);
        Some(())
    }

    /// Insert the minted line `uid` before the line at `at`, as
    /// [`Axes::insert`] writes it, with no read of the list. `None` where the
    /// view and the list may differ, as for
    /// [`remove_line`](Self::remove_line), or when `uid` already names a line.
    pub(super) fn insert_minted(&mut self, at: Pos<L>, uid: Uid) -> Option<()> {
        let element = Element::minted(uid);
        if self.read == LineRead::Skipped
            || self.at.contains_key(&uid)
            || self.owner.contains_key(&element.id)
        {
            return None;
        }
        let slot = self.insert_slot(at)?;
        let next = self;
        next.elements.insert(slot, element).ok()?;
        next.owner.insert(element.id, uid);
        for shown in next.shown.iter_mut() {
            if *shown >= slot {
                *shown += Len::<Slot>::ONE;
            }
        }
        next.lines.insert(at, uid).ok()?;
        next.shown.insert(at, slot).ok()?;
        next.renumber_from(at);
        Some(())
    }

    /// Record the position of every line from `from` on, after an edit
    /// shifted them.
    fn renumber_from(&mut self, from: Pos<L>) {
        let lines = &self.lines;
        let at = &mut self.at;
        for (pos, uid) in lines.iter_enumerated().skip(from.to_usize()) {
            at.insert(*uid, pos);
        }
    }

    /// The slot an insert at `at` writes to: before the line now at `at`, or at
    /// the end of the list.
    pub(super) fn insert_slot(&self, at: Pos<L>) -> Option<Pos<Slot>> {
        match self.shown.get(at) {
            Some(slot) => Some(*slot),
            None if at == self.len().as_end() => Some(self.elements.len().as_end()),
            None => None,
        }
    }
}

/// The elements of `list`, read in order. An element no reader can parse is
/// logged and skipped, so the view never holds a gap (`SCHEMA-003`). Apart
/// from the axis, so the wasm holds one copy for rows and columns.
fn read_elements(list: &LoroMovableList) -> (IdxVec<Slot, Element>, LineRead) {
    let LoroValue::List(items) = list.get_value() else {
        return (IdxVec::default(), LineRead::Clean);
    };
    let mut read = LineRead::Clean;
    let elements = items
        .iter()
        .enumerate()
        .filter_map(|(slot, item)| {
            let element = match item {
                LoroValue::String(value) => Element::parse(value),
                _ => None,
            };
            if element.is_none() {
                tracing::error!("[AxisView] unreadable line element at slot {slot}");
                read = LineRead::Skipped;
            }
            element
        })
        .collect();
    (elements, read)
}

/// The parts of a view that hold no position on its axis, so the wasm
/// builds them once for rows and columns.
struct Built {
    lines: Vec<Uid>,
    shown: Vec<Pos<Slot>>,
    owner: HashMap<ElementId, Uid>,
    hidden_of: HashMap<Uid, Vec<Element>>,
    concealed: HashMap<ElementId, Len<Register>>,
}

impl Built {
    /// The lines the elements `elements` make, in list order, less every
    /// element one of `registers` names.
    fn of(elements: &IdxVec<Slot, Element>, registers: &HashMap<HidingKey, Vec<Element>>) -> Self {
        let mut concealed: HashMap<ElementId, Len<Register>> = HashMap::default();
        for element in registers.values().flatten() {
            *concealed.entry(element.id).or_default() += Len::ONE;
        }
        let mut winners: Winners = HashMap::default();
        let mut owner =
            HashMap::with_capacity_and_hasher(elements.len().to_usize(), Default::default());
        for (slot, element) in elements.iter_enumerated() {
            if concealed.contains_key(&element.id) {
                continue;
            }
            owner.insert(element.id, element.uid);
            winners
                .entry(element.uid)
                .and_modify(|(id, at)| {
                    if element.id < *id {
                        *id = element.id;
                        *at = slot;
                    }
                })
                .or_insert((element.id, slot));
        }
        let mut lines = Vec::with_capacity(winners.len());
        let mut shown = Vec::with_capacity(winners.len());
        let mut hidden_of: HashMap<Uid, Vec<Element>> = HashMap::default();
        for (slot, element) in elements.iter_enumerated() {
            if concealed.contains_key(&element.id) {
                continue;
            }
            if winners.get(&element.uid).map(|(_, s)| *s) == Some(slot) {
                lines.push(element.uid);
                shown.push(slot);
            } else {
                hidden_of.entry(element.uid).or_default().push(*element);
            }
        }
        for hidden in hidden_of.values_mut() {
            hidden.sort_unstable_by_key(|e| e.id);
        }
        Self {
            lines,
            shown,
            owner,
            hidden_of,
            concealed,
        }
    }
}

/// The lines of `old` gone from `new`, and the lines of `new` not in `old`.
fn line_diff(old: &[Uid], new: &[Uid]) -> (Vec<Uid>, Vec<Uid>) {
    let before: HashSet<Uid> = old.iter().copied().collect();
    let after: HashSet<Uid> = new.iter().copied().collect();
    let gone = old.iter().filter(|u| !after.contains(u)).copied().collect();
    let added = new
        .iter()
        .filter(|u| !before.contains(u))
        .copied()
        .collect();
    (gone, added)
}
