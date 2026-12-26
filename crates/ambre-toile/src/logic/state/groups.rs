//! Grouping and the group/frame tree helpers for
//! [`ToileState`](super::ToileState). Split out of
//! `state/mod.rs`. A node belongs to at most one group or frame. Group
//! geometry is derived (never in the CRDT) and lives only in the `bounds` /
//! R-tree caches.

use ambre_core::Count;
use ambre_core::hash::{HashMap, HashSet};

use ambre_core::id::{Element, Id};
use kurbo::Rect;
use loro::{LoroMap, LoroMovableList, LoroValue};

use crate::logic::command::{ToileError, ToileEvent, ToileOutcome};
use crate::logic::document::values::{ElementKind, NodeId};
use crate::logic::index::ElementBounds;
use crate::message::{Elements, LockState};

use super::ToileState;
use super::codec::em_seed_group;
use super::codec::{has_type, locked, value_has_type};
use super::names::{ElementKey, FieldValues, Fields, Root};
use ambre_core::crdt::CrdtName as _;

impl ToileState {
    // -- groups -----------------------------------------------------

    /// Bind `ids` into a fresh group element. Members already in another group
    /// are first removed from it (a node belongs to at most one group). The group
    /// `NodeId` is inserted into `layers` just below its lowest member so the
    /// members keep painting above it in their current relative order.
    pub(super) fn group_elements(&mut self, ids: &[Id<Element>]) -> ToileOutcome {
        // A refusal is loud, never silent (`TOILE-055`): fewer than two
        // distinct members, or no fresh id.
        // A member of a locked group stays in it (`TOILE-367`).
        let mut free = ids.to_vec();
        free.retain(|id| {
            self.enclosing_group(id)
                .is_none_or(|group| !self.lock_over(&group).is_locked())
        });
        let id = match self.group_inner(&free) {
            Ok(id) => id,
            Err(e) => return ToileOutcome::display_only(vec![ToileEvent::Error(e)]),
        };
        self.doc.commit();
        self.rematerialize_layers();
        // Seed the group's derived bounds from its members, then feed the R-tree.
        self.recompute_groups();
        self.emit_with_update(vec![
            ToileEvent::Regrouped {
                from: ids.to_vec(),
                into: vec![id.clone()],
            },
            ToileEvent::ElementCreated {
                id,
                correlate: None,
            },
            self.viewport_event(),
        ])
    }

    /// Bind `ids` into a fresh group element **without** committing, returning the
    /// group id. Each refusal leaves every member where it was (`TOILE-273`).
    /// The refusal is [`ToileError::GroupNeedsTwo`] when fewer than two distinct members
    /// survive filtering. It is [`ToileError::IdsExhausted`] when the session
    /// has no fresh id, and [`ToileError::WriteFailed`] when the board refuses
    /// the group's map or its list.
    /// The caller owns the `doc.commit()` so an import rebuilds each `<g>` inside
    /// the one import undo group (`toile-import-export`). Intermediate cache reads
    /// (`prune_empty_groups`, `rematerialize_layers`) are pure and stay here so the
    /// `insert_at` computation sees the detached state.
    pub(super) fn group_inner(&mut self, ids: &[Id<Element>]) -> Result<Id<Element>, ToileError> {
        // Keep only existing, distinct members, in the request order.
        let mut members: Vec<Id<Element>> = Vec::new();
        for id in ids {
            if self.bounds.contains_key(id) && !members.contains(id) {
                members.push(id.clone());
            }
        }
        // Drop any member that is an ancestor of another member: selecting a group
        // together with one of its own descendants is contradictory. Keep the
        // descendants (the ancestor would otherwise be emptied by the detach below
        // and pruned mid-op, leaving a dangling child ref in the new group,).
        members = members
            .iter()
            .filter(|m| {
                let mut sub = HashSet::default();
                self.collect_subtree(m, &mut sub);
                sub.remove(*m);
                !members.iter().any(|o| o != *m && sub.contains(o))
            })
            .cloned()
            .collect();
        if members.len() < 2 {
            return Err(ToileError::GroupNeedsTwo);
        }
        // Mint before the first write: a spent counter refuses the group with
        // the board untouched, so no detach rides along with the next commit.
        let id = self.mint_element_id()?;
        // A member leaves every parent it sat in, a frame included, since
        // it belongs to one at most (`TOILE-149`). When every member sat in one
        // frame, the new group takes their place in it.
        let frame_of = |m: &Id<Element>| {
            self.parents_of(m)
                .iter()
                .find(|p| self.is_frame(p))
                .cloned()
        };
        let shared_frame = members
            .first()
            .and_then(frame_of)
            .filter(|f| members.iter().all(|m| frame_of(m).as_ref() == Some(f)));
        // What the members share is where they are drawn, not where a rule
        // left their stored box.
        let slot = shared_frame.as_ref().and_then(|f| {
            let list = self.children_of(f);
            list.iter().position(|id| members.contains(id))
        });
        for member in &members {
            self.store_as_drawn(member);
        }
        // Write the group and its member list before the first detach. A board
        // that refuses the group's map or list then refuses the group with the
        // members where they were.
        let refused = || {
            tracing::warn!("Toile: the board refused the new group");
            ToileError::WriteFailed
        };
        let elements = self.doc.get_map(Root::Elements.as_str());
        let Ok(em) = elements
            .insert_container(id.as_str(), LoroMap::new())
            .map(Fields::<ElementKey>::new)
        else {
            return Err(refused());
        };
        em_seed_group(&em);
        let Ok(children) = em.insert_container(ElementKey::Children, LoroMovableList::new()) else {
            let _ = elements.delete(id.as_str());
            return Err(refused());
        };
        let held: Vec<&Id<Element>> = members
            .iter()
            .filter(|m| children.push(m.as_str()).is_ok())
            .collect();

        // Detach each member the new group holds from the group or frame it
        // sat in; a member the list refused stays there. Then prune any group
        // the detach emptied, so the incremental caches stay equal to a full
        // rebuild. The new group holds its members already, so the prune keeps
        // it. Done before computing `insert_at` since pruning shifts `layers`.
        for m in &held {
            for p in self.parents_of(m).to_vec() {
                self.remove_child(&p, m);
            }
        }
        for m in held {
            self.link_parent(m, &id);
        }
        self.prune_empty_groups();
        self.rematerialize_layers();

        // Lowest layers index among the members (where the group node will sit).
        let insert_at = members
            .iter()
            .filter_map(|m| {
                self.layers
                    .iter()
                    .position(|n| n == &NodeId::Element(m.clone()))
            })
            .min()
            .unwrap_or(0);

        // Insert the group NodeId just below its lowest member.
        let _ = self
            .doc
            .get_movable_list(Root::Layers.as_str())
            .insert(insert_at, NodeId::Element(id.clone()).encode().as_str());
        if let Some(f) = shared_frame {
            if let Some(list) = self.children_list(&f)
                && list
                    .insert(slot.unwrap_or(list.len()).min(list.len()), id.as_str())
                    .is_ok()
            {
                self.link_parent(&id, &f);
            }
            self.enforce_frame_zorder(&f);
        }
        Ok(id)
    }

    /// Drop each group's binding: remove the group node and re-parent its
    /// children to the group's own parent (an enclosing group, or the board).
    /// The children survive with their `layers` order intact.
    ///
    /// The list is one gesture, so every unbind lands in one commit and one
    /// undo restores them all (`TOILE-094`). Each unbind reads the parent cache
    /// the previous one updated, so a group listed with its own enclosing group
    /// unbinds in either order.
    ///
    /// An id that is not a group changes nothing (`TOILE-159`). Beside a group
    /// it is answered with nothing, since the surface sends the whole selection
    /// and the user asked to ungroup what can be (`TOILE-264`). A list with no
    /// group answers one error, naming its first id. An id the board does not
    /// hold always answers its own error (`TOILE-160`).
    pub(super) fn ungroup_elements(&mut self, groups: &[Id<Element>]) -> ToileOutcome {
        let mut display = Vec::new();
        let mut unbound = Vec::new();
        let mut not_a_group = None;
        let mut frames = Vec::new();
        let mut children = Vec::new();
        let mut seen = HashSet::default();
        let held = self.under_lock(groups);
        for group in groups {
            if held.contains(group) || !seen.insert(group) {
                continue;
            }
            match self.element_map(group) {
                None => display.push(ToileEvent::Error(ToileError::NoSuchElement(group.clone()))),
                Some(gm) if !has_type(&gm, ElementKind::Group) => {
                    not_a_group = not_a_group.or(Some(group));
                }
                Some(_) => {
                    children.extend(self.children_of(group));
                    frames.extend(self.unbind_group(group));
                    unbound.push(group);
                }
            }
        }
        if unbound.is_empty() {
            if let Some(id) = not_a_group {
                display.push(ToileEvent::Error(ToileError::NotAGroup(id.clone())));
            }
            return ToileOutcome::display_only(display);
        }
        // One rewrite of the paint order for the whole list, not one per group.
        let gone: HashSet<&Id<Element>> = unbound.iter().copied().collect();
        self.strip_layers(|node| !matches!(node, NodeId::Element(e) if gone.contains(e)));
        // A frame that took children clamps them above it (`TOILE-011`). The
        // clamp lands in the same commit, so it undoes with the membership.
        for frame in &frames {
            self.enforce_frame_zorder(frame);
        }
        self.doc.commit();

        // A group listed with its own enclosing group is gone, and hands its
        // children over once.
        let mut listed = HashSet::default();
        children.retain(|c| !gone.contains(c) && listed.insert(c.clone()));
        display.push(ToileEvent::Regrouped {
            from: unbound.iter().map(|&group| group.clone()).collect(),
            into: children,
        });

        for group in unbound {
            self.bounds.remove(group);
            self.index.remove(group);
        }
        self.rematerialize_layers();
        self.recompute_groups();
        display.push(self.viewport_event());
        self.emit_with_update(display)
    }

    /// Write one group's unbind into the open transaction. The caller has
    /// checked that `group` is a group, and owns the paint order, the commit
    /// and the caches. Answers the frame that took the children, if one did,
    /// so the caller can clamp them above it once the group's node is gone.
    fn unbind_group(&mut self, group: &Id<Element>) -> Option<Id<Element>> {
        self.store_as_drawn(group);
        let children = self.children_of(group);
        // The group's own parent takes the children (`TOILE-157`): its
        // enclosing group, else the frame that holds it. Peers that saw
        // different frames can still pick two.
        let parent = self.holder_of(group);

        // Remove the group element; the caller strips its layers node.
        let _ = self
            .doc
            .get_map(Root::Elements.as_str())
            .delete(group.as_str());

        // Drop the group from every list that names it, else it lingers as a
        // dangling entry, desyncing the parent cache from a full rebuild. Then
        // append the surviving children to its parent (the board, when it
        // had none).
        let slot = parent
            .as_ref()
            .and_then(|p| self.children_of(p).iter().position(|id| id == group));
        for holder in self.parents_of(group).to_vec() {
            self.remove_child(&holder, group);
        }
        if let Some(p) = &parent
            && let Some(list) = self.children_list(p)
        {
            for (i, c) in children.iter().enumerate() {
                let at = slot.map_or(list.len(), |slot| slot + i).min(list.len());
                if list.insert(at, c.as_str()).is_ok() {
                    self.link_parent(c, p);
                }
            }
        }
        for c in &children {
            self.unlink_parent(c, group);
        }
        self.forget_parents(group);
        parent.filter(|p| self.is_frame(p))
    }

    // -- tree helpers ----------------------------------------------------------

    /// The `children` movable-list handle of a group / frame element, if present.
    pub(super) fn children_list(&self, id: &Id<Element>) -> Option<LoroMovableList> {
        self.element_map(id)?
            .get(ElementKey::Children)?
            .into_container()
            .ok()?
            .into_movable_list()
            .ok()
    }

    /// Member element ids of a group / frame, in `children` order.
    pub(super) fn children_of(&self, id: &Id<Element>) -> Vec<Id<Element>> {
        let mut out = Vec::new();
        if let Some(list) = self.children_list(id)
            && let LoroValue::List(items) = list.get_deep_value()
        {
            for v in items.iter() {
                if let LoroValue::String(s) = v {
                    out.push(Id::<Element>::from_text(s.to_string()));
                }
            }
        }
        out
    }

    /// The group whose `children` contains `id`, if any. A node belongs to at
    /// most one group; concurrent binds can break that, and the smallest id
    /// wins. The cache holds parents in arrival order, which differs per peer,
    /// so the first entry would not converge (`TOILE-266`). Read from the
    /// parent cache, never from a walk of the board (`TOILE-056`).
    pub(super) fn enclosing_group(&self, id: &Id<Element>) -> Option<Id<Element>> {
        self.parents_of(id)
            .iter()
            .filter(|p| self.is_group(p))
            .min_by(|a, b| a.as_str().cmp(b.as_str()))
            .cloned()
    }

    /// The elements of `ids` a lock holds: their own, or the one of a group
    /// around them, at any depth (`TOILE-367`). A command writes none of them, and
    /// no pick takes one (`TOILE-UI-006`). A frame's lock holds the frame alone.
    ///
    /// Each climb stops where an earlier one passed, so a deep nesting is read
    /// once, and a cycle a peer wrote ends.
    pub(super) fn under_lock(&self, ids: &[Id<Element>]) -> HashSet<Id<Element>> {
        let mut held = HashSet::default();
        let mut met = HashSet::default();
        for id in ids {
            let mut climbed = Vec::new();
            let mut at = Some(id.clone());
            while let Some(here) = at {
                if held.contains(&here) || self.element_map(&here).is_some_and(|em| locked(&em)) {
                    climbed.push(here);
                    held.extend(climbed);
                    break;
                }
                if !met.insert(here.clone()) {
                    break;
                }
                at = self.enclosing_group(&here);
                climbed.push(here);
            }
        }
        held
    }

    /// The lock that holds `id` ([`under_lock`](Self::under_lock)).
    pub(super) fn lock_over(&self, id: &Id<Element>) -> LockState {
        LockState::locked_if(!self.under_lock(std::slice::from_ref(id)).is_empty())
    }

    /// Remove every entry of `child` from the `children` list of `parent`,
    /// a group or a frame. Two concurrent adds leave one id on a list twice.
    /// The cache forgets the link even when `parent` is gone, as a
    /// cascading delete leaves it.
    pub(super) fn remove_child(&mut self, parent: &Id<Element>, child: &Id<Element>) {
        let Some(list) = self.children_list(parent) else {
            self.unlink_parent(child, parent);
            return;
        };
        if self.delete_entries(&list, parent, child) == Count::<Elements>::ZERO {
            self.unlink_parent(child, parent);
        }
    }

    /// Delete every entry of `list`, the `children` list of `parent`, that
    /// names `child`, and the cache link each one held. The last goes first,
    /// so each index still names its entry. Returns how many went.
    pub(super) fn delete_entries(
        &mut self,
        list: &LoroMovableList,
        parent: &Id<Element>,
        child: &Id<Element>,
    ) -> Count<Elements> {
        let LoroValue::List(items) = list.get_deep_value() else {
            return Count::<Elements>::ZERO;
        };
        let mut gone = Count::<Elements>::ZERO;
        let at = items
            .iter()
            .enumerate()
            .filter(|(_, v)| matches!(v, LoroValue::String(s) if s.as_str() == child.as_str()))
            .map(|(i, _)| i)
            .rev();
        for idx in at {
            if list.delete(idx, 1).is_ok() {
                self.unlink_parent(child, parent);
                gone = gone.incremented();
            }
        }
        gone
    }

    /// Append `id` and every descendant (groups included) to `out`, with a
    /// stack of its own (`TOILE-306`).
    pub(super) fn collect_subtree(&self, id: &Id<Element>, out: &mut HashSet<Id<Element>>) {
        let mut pending = vec![id.clone()];
        while let Some(id) = pending.pop() {
            if !out.insert(id.clone()) {
                continue;
            }
            if self.is_group(&id) {
                pending.extend(self.children_of(&id));
            }
        }
    }

    /// Append `id` and everything that travels with it to `out`: the members
    /// of a group and of a frame, at any depth (`TOILE-131`, `TOILE-132`). A
    /// list can name an element the board no longer holds, or one that another
    /// frame holds, and the walk skips that entry (`TOILE-333`). It holds its own stack, as
    /// [`collect_subtree`](Self::collect_subtree) does.
    pub(super) fn collect_content(&self, id: &Id<Element>, out: &mut HashSet<Id<Element>>) {
        let mut pending = vec![id.clone()];
        while let Some(id) = pending.pop() {
            if self.element_map(&id).is_some() && out.insert(id.clone()) {
                pending.extend(self.carried_members(&id));
            }
        }
    }

    fn is_group(&self, id: &Id<Element>) -> bool {
        self.element_map(id)
            .map(|em| has_type(&em, ElementKind::Group))
            .unwrap_or(false)
    }

    /// Delete every childless group to a fixpoint: the element, its layers node
    /// and its derived bounds. Pruning a group that was the last member of its
    /// parent cascades upward. An empty group is meaningless (created with >=2
    /// members, only shrinks via re-parent or member deletion). Left behind, it
    /// desyncs the incremental caches from a full rebuild, which never
    /// materializes one: a rebuild's `recompute_groups` skips a childless group.
    /// Runs inside the caller's single `doc.commit()` so it stays one undo item.
    pub(super) fn prune_empty_groups(&mut self) {
        loop {
            let empties: Vec<Id<Element>> = {
                let mut v = Vec::new();
                if let LoroValue::Map(m) = self.walk_elements() {
                    for (key, val) in m.iter() {
                        if matches!(val, LoroValue::Map(f)
                            if value_has_type(FieldValues::new(f), ElementKind::Group))
                        {
                            let id = Id::<Element>::from_text(key.clone());
                            if self.children_of(&id).is_empty() {
                                v.push(id);
                            }
                        }
                    }
                }
                v
            };
            if empties.is_empty() {
                break;
            }
            let removed: HashSet<Id<Element>> = empties.iter().cloned().collect();
            let elems = self.doc.get_map(Root::Elements.as_str());
            for id in &empties {
                let _ = elems.delete(id.as_str());
                self.bounds.remove(id);
                self.index.remove(id);
                // A frame can hold the emptied group, so every list that
                // names it drops it (`TOILE-271`).
                for holder in self.parents_of(id).to_vec() {
                    self.remove_child(&holder, id);
                }
                self.forget_links(id);
            }
            self.strip_layers(|node| !matches!(node, NodeId::Element(e) if removed.contains(e)));
        }
    }

    /// Seed the derived bounds of the one group `group` as the union of its
    /// members' boxes. A member with no box leaves the group unseeded, as
    /// [`Self::recompute_groups`] leaves it.
    pub(super) fn seed_group_bounds(&mut self, group: &Id<Element>) {
        let kids = self.children_of(group);
        let mut union: Option<Rect> = None;
        for k in &kids {
            let Some(r) = self.bounds.get(k) else {
                return;
            };
            union = Some(union.map_or(*r, |u| u.union(*r)));
        }
        if let Some(rect) = union {
            self.bounds.insert(group.clone(), rect);
            self.index
                .update(ElementBounds::from_rect(group.clone(), rect));
        }
    }

    /// Recompute every group's derived bounds as the union of its members', to a
    /// fixpoint (nested groups resolve bottom-up). Group geometry is derived and
    /// lives only in the `bounds` / R-tree caches, never in the CRDT.
    pub(super) fn recompute_groups(&mut self) {
        let groups: Vec<(Id<Element>, Vec<Id<Element>>)> = {
            let mut v = Vec::new();
            if let LoroValue::Map(m) = self.walk_elements() {
                for (key, val) in m.iter() {
                    if let LoroValue::Map(fields) = val
                        && value_has_type(FieldValues::new(fields), ElementKind::Group)
                    {
                        let id = Id::<Element>::from_text(key.clone());
                        let kids = self.children_of(&id);
                        v.push((id, kids));
                    }
                }
            }
            v
        };
        // Children before parents, so one pass settles a nesting of any
        // depth, and the next one finds nothing changed. Only a loop of
        // groups, which a peer can write, takes more. The cap ends the loop
        // then, and when a box never compares equal to itself, as a NaN box
        // does (`TOILE-275`, `TOILE-306`).
        let members: HashMap<&Id<Element>, &[Id<Element>]> = groups
            .iter()
            .map(|(g, kids)| (g, kids.as_slice()))
            .collect();
        let ids: Vec<Id<Element>> = groups.iter().map(|(g, _)| g.clone()).collect();
        let order = bottom_up(&ids, |g| members.get(g).copied().unwrap_or(&[]));
        let groups: Vec<(Id<Element>, Vec<Id<Element>>)> = order
            .into_iter()
            .filter_map(|g| {
                let kids = members.get(&g).map(|kids| kids.to_vec())?;
                Some((g, kids))
            })
            .collect();
        let mut changed = true;
        // Three passes: one settles an order without a loop, the next finds
        // nothing changed, and a third gives a loop one more round.
        let mut passes = 0..3;
        while changed && passes.next().is_some() {
            changed = false;
            for (g, kids) in &groups {
                let mut union: Option<Rect> = None;
                let mut all = !kids.is_empty();
                for k in kids {
                    match self.bounds.get(k) {
                        Some(r) => {
                            union = Some(match union {
                                Some(u) => u.union(*r),
                                None => *r,
                            })
                        }
                        None => all = false,
                    }
                }
                if let (true, Some(rect)) = (all, union)
                    && self.bounds.get(g) != Some(&rect)
                {
                    self.bounds.insert(g.clone(), rect);
                    self.index.update(ElementBounds::from_rect(g.clone(), rect));
                    changed = true;
                }
            }
        }
    }
}

/// `groups` in the order one pass of unions settles them. Each group comes
/// after every group of the set it holds, at any depth.
///
/// The walk keeps its own stack, so a nesting of any depth costs no call
/// stack. Each group is entered once, so a loop a peer wrote ends the walk
/// (`TOILE-306`). A group of a loop comes after the groups it reached first.
/// Ties keep the order of `groups`, so each peer derives the same order.
pub(super) fn bottom_up<'k>(
    groups: &[Id<Element>],
    kids_of: impl Fn(&Id<Element>) -> &'k [Id<Element>],
) -> Vec<Id<Element>> {
    let wanted: HashSet<&Id<Element>> = groups.iter().collect();
    let mut entered: HashSet<Id<Element>> = HashSet::default();
    let mut order = Vec::with_capacity(groups.len());
    for root in groups {
        if !entered.insert(root.clone()) {
            continue;
        }
        // Each frame is a group and the place of its next child.
        let mut frames = vec![(root.clone(), 0_usize)];
        while let Some((group, next)) = frames.last_mut() {
            let kid = kids_of(group).get(*next).cloned();
            *next += 1;
            match kid {
                Some(kid) => {
                    if wanted.contains(&kid) && entered.insert(kid.clone()) {
                        frames.push((kid, 0));
                    }
                }
                None => {
                    if let Some((done, _)) = frames.pop() {
                        order.push(done);
                    }
                }
            }
        }
    }
    order
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "groups_tests.rs"]
mod tests;

/// The membership tests that read the caches, which print on the host only.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "groups_cache_tests.rs"]
mod cache_tests;
