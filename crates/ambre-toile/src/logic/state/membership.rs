//! What a move carries, and the frame that takes what it drops, for
//! [`ToileState`](super::ToileState) (`toile-frames`).

use ambre_core::hash::{HashMap, HashSet};
use ambre_core::id::{Element, Id};
use kurbo::Vec2;

use super::ToileState;
use super::codec::{has_type, kind_of, rotation_of, store_corner, stored_box};
use crate::logic::document::values::{ElementKind, NodeId};
use crate::message::{Placed, Side};

impl ToileState {
    /// The one container that holds `id`: its enclosing group, else a frame.
    /// Two peers can each drop an element into another frame at once, and both
    /// lists then name it. The smallest id wins, so every peer names the same
    /// frame (`TOILE-266`).
    pub(super) fn holder_of(&self, id: &Id<Element>) -> Option<Id<Element>> {
        self.enclosing_group(id).or_else(|| self.frame_of(id))
    }

    /// The frame whose list names `id`, the smallest id when several do.
    pub(super) fn frame_of(&self, id: &Id<Element>) -> Option<Id<Element>> {
        self.parents_of(id)
            .iter()
            .filter(|p| self.is_frame(p))
            .min_by(|a, b| a.as_str().cmp(b.as_str()))
            .cloned()
    }

    /// The members that travel with `id`: every member of a group, and each
    /// member a frame holds. A list can name an element the board no longer
    /// holds, or one another container holds, and such an entry travels with
    /// nothing.
    pub(super) fn carried_members(&self, id: &Id<Element>) -> Vec<Id<Element>> {
        let mut members = self.children_of(id);
        let framed = self.is_frame(id);
        members.retain(|m| {
            self.element_map(m).is_some() && (!framed || self.holder_of(m).as_ref() == Some(id))
        });
        members
    }

    /// The elements with a text that the groups of `ids` hold, at any depth,
    /// each once (`TOILE-UI-589`). A peer can write a group into itself, so the
    /// walk enters each group once.
    pub(super) fn grouped_texts(&self, ids: &[Id<Element>]) -> Vec<Id<Element>> {
        let kind = |id: &Id<Element>| self.element_map(id).map(|em| kind_of(&em));
        let mut texts = Vec::new();
        let mut met = HashSet::default();
        let mut groups: Vec<_> = ids.to_vec();
        groups.retain(|id| kind(id) == Some(ElementKind::Group));
        while let Some(group) = groups.pop() {
            for member in self.carried_members(&group) {
                match kind(&member) {
                    Some(ElementKind::Group) if met.insert(member.clone()) => groups.push(member),
                    Some(kind) if kind.carries_body() && met.insert(member.clone()) => {
                        texts.push(member);
                    }
                    _ => {}
                }
            }
        }
        texts
    }

    /// The elements of `ids` a gesture moves by themselves: each once, none
    /// locked, and none that another of them carries.
    pub(super) fn moving_roots(&self, ids: &[Id<Element>]) -> Vec<Id<Element>> {
        let held = self.under_lock(ids);
        let mut free = HashSet::default();
        let mut roots = ids.to_vec();
        roots.retain(|id| {
            !held.contains(id) && self.element_map(id).is_some() && free.insert(id.clone())
        });
        roots.retain(|id| {
            // A peer can write a container into itself, so the climb stops at
            // the first holder it has met.
            let mut met = HashSet::default();
            let mut holder = self.holder_of(id);
            while let Some(h) = holder {
                if &h == id || !met.insert(h.clone()) {
                    return true;
                }
                if free.contains(&h) {
                    return false;
                }
                holder = self.holder_of(&h);
            }
            true
        });
        roots
    }

    /// Move `root` and everything it carries by `delta`, without committing.
    /// A locked member travels with its container: its place is the one it
    /// holds in that container (`TOILE-033`). `moved` gains every element
    /// reached, and an element it already held stays put.
    pub(super) fn carry(
        &mut self,
        root: &Id<Element>,
        delta: Vec2,
        moved: &mut HashSet<Id<Element>>,
    ) {
        self.store_as_drawn(root);
        let mut content = HashSet::default();
        self.collect_content(root, &mut content);
        for id in content {
            if let Some(em) = self.element_map(&id)
                && moved.insert(id.clone())
                && !has_type(&em, ElementKind::Group)
            {
                store_corner(&em, stored_box(&em).as_stored().origin() + delta);
                if let Some(solved) = self.solved.get_mut(&id) {
                    *solved = *solved + delta;
                }
                self.update_bounds(&id, &em);
            }
        }
    }

    /// Where `id` lies, and its kind. A group lies in the union of its members.
    fn placed(&self, id: &Id<Element>) -> Option<(Placed, ElementKind)> {
        let em = self.element_map(id)?;
        let kind = kind_of(&em);
        let placed = if kind == ElementKind::Group {
            Placed {
                bounds: self.bounds.get(id).copied()?,
                turn: ambre_core::Radians::ZERO,
            }
        } else {
            Placed {
                bounds: self.drawn_box(id, &em),
                turn: rotation_of(&em),
            }
        };
        Some((placed, kind))
    }

    /// Put each of `roots`, just placed by the user, in the frame it now lies
    /// in, and take it out of any other, without committing. The caller's
    /// commit holds the place and the membership, so they undo together.
    ///
    /// The top-most frame that takes the element wins. A frame among `moved`
    /// travels with the gesture and takes nothing. A member of a group stays
    /// in its group. The caller has brought the group boxes up to date.
    pub(super) fn settle_in_frames(&mut self, roots: &[Id<Element>], moved: &HashSet<Id<Element>>) {
        let mut found: Vec<(&Id<Element>, Vec<Id<Element>>)> = Vec::new();
        for root in roots {
            if self.enclosing_group(root).is_some() {
                continue;
            }
            let Some((item, kind)) = self.placed(root) else {
                continue;
            };
            let mut takers: Vec<Id<Element>> = self
                .index
                .query_point(item.bounds.center())
                .filter(|f| f != root && !moved.contains(f) && self.is_frame(f))
                .filter(|f| {
                    self.placed(f)
                        .is_some_and(|(f, _)| f.takes(&item, kind) == Side::Inside)
                })
                .collect();
            takers.sort_unstable();
            found.push((root, takers));
        }
        // The paint order is walked once for all, and only when two frames
        // overlap under one element. A frame the order omits paints last
        // (`TOILE-121`).
        let mut rank: HashMap<&Id<Element>, usize> = HashMap::default();
        if found.iter().any(|(_, takers)| takers.len() > 1) {
            rank.extend(self.layers.iter().enumerate().filter_map(|(i, n)| match n {
                NodeId::Element(e) => Some((e, i)),
                NodeId::Connector(_) => None,
            }));
        }
        let joins: Vec<(Id<Element>, Option<Id<Element>>)> = found
            .into_iter()
            .map(|(root, takers)| {
                let top = takers
                    .into_iter()
                    .max_by_key(|f| rank.get(f).copied().unwrap_or(usize::MAX));
                (root.clone(), top)
            })
            .collect();

        let dropped: Vec<_> = joins
            .iter()
            .filter_map(|(root, frame)| Some((root.clone(), frame.clone()?)))
            .collect();
        let mut taken: Vec<(Id<Element>, Vec<Id<Element>>)> = Vec::new();
        for (root, frame) in joins {
            let mut held = false;
            for parent in self.parents_of(&root).to_vec() {
                if Some(&parent) == frame.as_ref() {
                    held = true;
                } else if self.is_frame(&parent) {
                    self.remove_child(&parent, &root);
                }
            }
            let Some(frame) = frame.filter(|_| !held) else {
                continue;
            };
            match taken.iter_mut().find(|(f, _)| *f == frame) {
                Some((_, members)) => members.push(root),
                None => taken.push((frame, vec![root])),
            }
        }
        for (frame, members) in &taken {
            self.frame_children_inner(frame, members, &[]);
        }
        self.rank_in_frames(&dropped);
        if !taken.is_empty() {
            self.rematerialize_layers();
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "membership_tests.rs"]
mod tests;
