//! Where the layout rules place what their frames hold (`toile-auto-layout`).
//!
//! The document holds the rule and the order of the members. The place of each
//! one is solved here, into a cache [`ToileState::drawn_box`] reads. A solve
//! writes nothing to the document (`TOILE-FEAT-030`).

use ambre_core::hash::{HashMap, HashSet};
use ambre_core::id::{Element, Id};
use kurbo::{Rect, Size, Vec2};

use super::ToileState;
use super::codec::{expanded_aabb, has_type, rotation_of, store_corner, store_size, stored_box};
use super::names::{ElementKey, Fields};
use crate::logic::autolayout::{
    Direction, Growth, Item, Sizing, fitted, reading_order, slot_at, solve_layout,
};
use crate::logic::command::ToileOutcome;
use crate::logic::document::layout_keys;
use crate::logic::document::values::ElementKind;
use crate::message::{AutoLayout, LaidFrame, PlacedBy, RankStep};

ambre_core::define_flag! {
    /// Whether a solve moved an element or resized a frame.
    pub(super) enum Settled {
        Still,
        Moved,
    }
}

/// The boxes a solve gives, by element.
type Solved = HashMap<Id<Element>, Rect>;

impl ToileState {
    /// The unrotated box `id` is drawn in, `em` being its map: the one a layout
    /// rule gives it, else the one it stores. Every reader of a place asks here.
    /// A group has none: its box is the union of its members.
    pub(super) fn drawn_box(&self, id: &Id<Element>, em: &Fields<ElementKey>) -> Rect {
        drawn_in(&self.solved, id, em)
    }

    /// Write the size a resize gives `id`. A frame that fits its content takes
    /// the size the user set and stops fitting (`TOILE-FEAT-138`). The width of
    /// a wrapping one is the user's all along, so it goes on fitting its rows.
    pub(super) fn store_fixed_size(
        &self,
        id: &Id<Element>,
        em: &Fields<ElementKey>,
        (from, to): (Size, Size),
        own: Size,
    ) {
        let Some(rule) = self.rules.get(id).filter(|r| r.sizing == Sizing::Hug) else {
            store_size(em, own);
            return;
        };
        store_size(em, to);
        if rule.direction != Direction::Wrap || from.height != to.height {
            let fixed = AutoLayout {
                sizing: Sizing::Fixed,
                ..*rule
            };
            let _ = layout_keys::write(em, Some(&fixed));
        }
    }

    /// The frame whose rule places `id` itself, if any.
    pub(super) fn laid_by(&self, id: &Id<Element>) -> Option<Id<Element>> {
        if self.rules.is_empty() {
            return None;
        }
        self.holder_of(id).filter(|h| self.rules.contains_key(h))
    }

    /// The rule of `id` and what it places, for the surfaces.
    pub(super) fn laid_frame(&self, id: &Id<Element>) -> Option<Box<LaidFrame>> {
        self.rules.get(id).map(|rule| {
            Box::new(LaidFrame {
                rule: *rule,
                members: self.laid_members(id),
            })
        })
    }

    /// Who gives `id` its place, for the surfaces.
    pub(super) fn placer_of(&self, id: &Id<Element>) -> PlacedBy {
        match self.laid_by(id) {
            Some(_) => PlacedBy::Rule,
            None => PlacedBy::User,
        }
    }

    /// Read again the rule `id` carries, for a frame.
    pub(super) fn note_rule(&mut self, id: &Id<Element>) {
        let rule = self
            .element_map(id)
            .filter(|em| has_type(em, ElementKind::Frame))
            .and_then(|em| layout_keys::read(&em));
        match rule {
            Some(rule) => self.rules.insert(id.clone(), rule),
            None => self.rules.remove(id),
        };
    }

    /// Store where it is drawn all that shares the place of `id` under a rule,
    /// without committing. A write into a laid-out frame starts with it, so the
    /// stored corners of what moves together agree. It writes nothing for an
    /// element no rule places.
    pub(super) fn store_as_drawn(&mut self, id: &Id<Element>) {
        if self.solved.is_empty() {
            return;
        }
        // The member a rule places, `id` or what holds it. A peer can write a
        // container into itself, so the climb stops at a holder it has met.
        let mut met = HashSet::default();
        let mut member = id.clone();
        while self.laid_by(&member).is_none() {
            match self.holder_of(&member) {
                Some(holder) if met.insert(holder.clone()) => member = holder,
                _ => return,
            }
        }
        let mut content = HashSet::default();
        self.collect_content(&member, &mut content);
        for id in &content {
            self.store_drawn_corner(id);
        }
    }

    /// Store all that `frame` holds, and the frame, as they are drawn, before
    /// its rule goes (`TOILE-FEAT-139`).
    pub(super) fn store_solved(&mut self, frame: &Id<Element>) {
        let mut content = HashSet::default();
        self.collect_content(frame, &mut content);
        for id in &content {
            self.store_drawn_corner(id);
        }
        // The rule gave a size to the frame and to its own members alone.
        let mut sized = self.carried_members(frame);
        sized.push(frame.clone());
        for id in &sized {
            if let (Some(em), Some(solved)) = (self.element_map(id), self.solved.get(id))
                && stored_box(&em).as_stored().size() != solved.size()
            {
                store_size(&em, solved.size());
            }
        }
    }

    fn store_drawn_corner(&self, id: &Id<Element>) {
        if let (Some(em), Some(solved)) = (self.element_map(id), self.solved.get(id))
            && stored_box(&em).as_stored().origin() != solved.origin()
        {
            store_corner(&em, solved.origin());
        }
    }

    /// Put the members of `frame` in the order a reader meets them, without
    /// committing (`TOILE-FEAT-136`).
    pub(super) fn order_as_read(&mut self, frame: &Id<Element>, direction: Direction) {
        let members = self.laid_members(frame);
        let boxes: Vec<Rect> = members.iter().map(|(_, at)| *at).collect();
        let Some(list) = self.children_list(frame) else {
            return;
        };
        for (at, from) in reading_order(direction, &boxes).into_iter().enumerate() {
            let now = self.children_of(frame);
            let place = |id: Option<&(Id<Element>, Rect)>| {
                let (id, _) = id?;
                now.iter().position(|held| held == id)
            };
            // The members already in place come first, so the next one takes
            // the entry right after them.
            let held: Vec<usize> = members
                .iter()
                .filter_map(|member| place(Some(member)))
                .collect();
            let mut held = held;
            held.sort_unstable();
            if let (Some(from), Some(to)) = (place(members.get(from)), held.get(at))
                && from != *to
            {
                let _ = list.mov(from, *to);
            }
        }
    }

    /// Give each element a drop put in a laid-out frame the place it was
    /// dropped at, without committing (`TOILE-FEAT-137`).
    pub(super) fn rank_in_frames(&mut self, dropped: &[(Id<Element>, Id<Element>)]) {
        let mut frames: Vec<&Id<Element>> = Vec::new();
        for (_, frame) in dropped {
            if self.rules.contains_key(frame) && !frames.contains(&frame) {
                frames.push(frame);
            }
        }
        for frame in frames {
            let Some(direction) = self.rules.get(frame).map(|r| r.direction) else {
                continue;
            };
            let (taken, rest): (Vec<_>, Vec<_>) = self
                .laid_members(frame)
                .into_iter()
                .partition(|(id, _)| dropped.iter().any(|(d, f)| d == id && f == frame));
            let boxes: Vec<Rect> = taken.iter().map(|(_, at)| *at).collect();
            let Some(all) = boxes.iter().copied().reduce(|a, b| a.union(b)) else {
                continue;
            };
            let still: Vec<Rect> = rest.iter().map(|(_, at)| *at).collect();
            let before = rest.get(slot_at(direction, &still, all.center()));
            let Some(list) = self.children_list(frame) else {
                continue;
            };
            for at in reading_order(direction, &boxes) {
                let now = self.children_of(frame);
                let place = |id: &Id<Element>| now.iter().position(|held| held == id);
                let Some(from) = taken.get(at).and_then(|(id, _)| place(id)) else {
                    continue;
                };
                let to = before.and_then(|(id, _)| place(id)).unwrap_or(now.len());
                // The list closes on the entry that leaves.
                let to = if from < to { to - 1 } else { to };
                if from != to {
                    let _ = list.mov(from, to);
                }
            }
        }
    }

    /// Move `id` one place in the order of the frame whose rule places it, as
    /// one commit (`TOILE-UI-577`). The first and the last stay.
    pub(super) fn step_in_layout(&mut self, id: &Id<Element>, step: RankStep) -> ToileOutcome {
        let still = || ToileOutcome::display_only(Vec::new());
        if self.lock_over(id).is_locked() {
            return still();
        }
        let Some(frame) = self.laid_by(id) else {
            return still();
        };
        let members = self.members_once(&frame);
        let other = members.iter().position(|held| held == id).and_then(|at| {
            members.get(match step {
                RankStep::Back => at.checked_sub(1)?,
                RankStep::Forth => at + 1,
            })
        });
        let now = self.children_of(&frame);
        let place = |id: &Id<Element>| now.iter().position(|held| held == id);
        if let (Some(from), Some(to), Some(list)) =
            (place(id), other.and_then(place), self.children_list(&frame))
            && list.mov(from, to).is_ok()
        {
            self.doc.commit();
            self.settle_layouts();
            return self.emit_with_update(vec![self.viewport_event()]);
        }
        still()
    }

    /// What `frame` holds, each once and in its order, with the upright room
    /// it takes on the board.
    pub(super) fn laid_members(&self, frame: &Id<Element>) -> Vec<(Id<Element>, Rect)> {
        self.members_once(frame)
            .into_iter()
            .filter_map(|id| {
                let at = self.bounds.get(&id).copied()?;
                Some((id, at))
            })
            .collect()
    }

    /// The members that travel with `frame`, each once: two peers that add one
    /// element at once leave it on the list twice.
    fn members_once(&self, frame: &Id<Element>) -> Vec<Id<Element>> {
        let mut members = self.carried_members(frame);
        let mut seen = HashSet::default();
        members.retain(|id| id != frame && seen.insert(id.clone()));
        members
    }

    /// Solve every rule again, and bring the caches in step with what moved.
    /// A board with no rule pays for one test.
    pub(super) fn settle_layouts(&mut self) -> Settled {
        if self.rules.is_empty() && self.solved.is_empty() {
            return Settled::Still;
        }
        let next = self.solve_rules();
        let changed: HashSet<Id<Element>> = next
            .iter()
            .filter(|(id, at)| self.solved.get(id) != Some(at))
            .map(|(id, _)| id)
            .chain(self.solved.keys().filter(|id| !next.contains_key(id)))
            .cloned()
            .collect();
        self.solved = next;
        if changed.is_empty() {
            return Settled::Still;
        }
        for id in &changed {
            if let Some(em) = self.element_map(id) {
                self.update_bounds(id, &em);
            }
        }
        self.refresh_groups(&changed);
        Settled::Moved
    }

    /// Every box the rules give. The inner frames size first, since a frame
    /// that fits its content reads theirs. The outer frames place first, since
    /// an inner one lies where its own holder puts it.
    fn solve_rules(&self) -> Solved {
        let mut frames: Vec<(usize, &Id<Element>)> = self
            .rules
            .keys()
            .map(|frame| (self.rules_above(frame), frame))
            .collect();
        frames.sort_unstable();
        let members: HashMap<&Id<Element>, Vec<Id<Element>>> = frames
            .iter()
            .map(|(_, frame)| (*frame, self.members_once(frame)))
            .collect();
        let of = |frame: &Id<Element>| members.get(frame).map_or(&[][..], Vec::as_slice);

        let mut solved = Solved::default();
        for (_, frame) in frames.iter().rev() {
            let (Some(rule), Some(em)) = (self.rules.get(*frame), self.element_map(frame)) else {
                continue;
            };
            if rule.sizing == Sizing::Hug {
                let own = stored_box(&em).as_stored();
                let size = fitted(own.size(), rule, &self.items(&solved, of(frame)));
                solved.insert((*frame).clone(), Rect::from_origin_size(own.origin(), size));
            }
        }
        for (_, frame) in &frames {
            let (Some(rule), Some(em)) = (self.rules.get(*frame), self.element_map(frame)) else {
                continue;
            };
            let at = drawn_in(&solved, frame, &em);
            let items = self.items(&solved, of(frame));
            for (id, slot) in of(frame).iter().zip(solve_layout(at, rule, &items)) {
                self.put(&mut solved, id, slot);
            }
        }
        solved
    }

    /// How many laid-out frames hold `frame`, at any depth.
    fn rules_above(&self, frame: &Id<Element>) -> usize {
        let mut met = HashSet::default();
        let mut above = 0;
        let mut at = self.holder_of(frame);
        while let Some(holder) = at.filter(|h| h != frame && met.insert(h.clone())) {
            above += usize::from(self.rules.contains_key(&holder));
            at = self.holder_of(&holder);
        }
        above
    }

    /// `members` as the solver reads them.
    fn items(&self, solved: &Solved, members: &[Id<Element>]) -> Vec<Item> {
        members
            .iter()
            .map(|id| Item {
                size: self.room(solved, id).size(),
                growth: self.growth(id),
            })
            .collect()
    }

    /// Whether a rule that fills its frame may stretch `id`.
    fn growth(&self, id: &Id<Element>) -> Growth {
        let fits = self.rules.get(id).is_some_and(|r| r.sizing == Sizing::Hug);
        let kept = fits
            || self.element_map(id).is_none_or(|em| {
                has_type(&em, ElementKind::Group) || rotation_of(&em) != ambre_core::Radians::ZERO
            });
        if kept { Growth::Kept } else { Growth::Free }
    }

    /// The upright room `id` takes on the board under `solved`. A group takes
    /// the union of its members, and one with none takes no room.
    fn room(&self, solved: &Solved, id: &Id<Element>) -> Rect {
        let mut leaves = HashSet::default();
        self.collect_subtree(id, &mut leaves);
        leaves
            .iter()
            .filter_map(|id| {
                let em = self.element_map(id)?;
                (!has_type(&em, ElementKind::Group))
                    .then(|| expanded_aabb(drawn_in(solved, id, &em), rotation_of(&em)))
            })
            .reduce(|a, b| a.union(b))
            .unwrap_or_default()
    }

    /// Put `id` in `slot`, and all it carries along.
    fn put(&self, solved: &mut Solved, id: &Id<Element>, slot: Rect) {
        let delta: Vec2 = slot.origin() - self.room(solved, id).origin();
        let mut content = HashSet::default();
        self.collect_content(id, &mut content);
        for held in content {
            let Some(em) = self
                .element_map(&held)
                .filter(|em| !has_type(em, ElementKind::Group))
            else {
                continue;
            };
            let at = drawn_in(solved, &held, &em) + delta;
            solved.insert(held, at);
        }
        if self.growth(id) == Growth::Free
            && let Some(at) = solved.get_mut(id)
        {
            let size: Size = slot.size();
            *at = Rect::from_origin_size(at.origin(), size);
        }
    }
}

/// The box of `id` under `solved`, else the one its map `em` stores.
fn drawn_in(solved: &Solved, id: &Id<Element>, em: &Fields<ElementKey>) -> Rect {
    solved
        .get(id)
        .copied()
        .unwrap_or_else(|| stored_box(em).as_stored())
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "layout_solve_tests.rs"]
mod tests;
