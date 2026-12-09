//! Grouping, frame membership and the group/frame tree helpers for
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
use crate::logic::index::ElementBounds;
use crate::logic::model::{ElementKind, NodeId};
use crate::message::{Elements, FRAME_NAME_MAX};

use super::ToileState;
use super::codec::{bool_of, em_seed_group, str_of};
use super::codec::{has_type, value_has_type};
use super::names::{BoardKey, ElementKey, FieldValues, Fields, Root, board};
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
        let id = match self.group_inner(ids) {
            Ok(id) => id,
            Err(e) => return ToileOutcome::display_only(vec![ToileEvent::Error(e)]),
        };
        self.doc.commit();
        self.rematerialize_layers();
        // Seed the group's derived bounds from its members, then feed the R-tree.
        self.recompute_groups();
        self.emit_with_update(vec![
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
                && list.push(id.as_str()).is_ok()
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
        let mut seen = HashSet::default();
        for group in groups {
            if !seen.insert(group) {
                continue;
            }
            match self.element_map(group) {
                None => display.push(ToileEvent::Error(ToileError::NoSuchElement(group.clone()))),
                Some(gm) if !has_type(&gm, ElementKind::Group) => {
                    not_a_group = not_a_group.or(Some(group));
                }
                Some(_) => {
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
        let children = self.children_of(group);
        // The group's own parent takes the children (`TOILE-157`): its
        // enclosing group, else the frame that holds it. Concurrent adds can
        // put it in two frames, and the smallest id makes the pick
        // deterministic. Peers that saw different frames can still pick two.
        let parent = self.enclosing_group(group).or_else(|| {
            self.parents_of(group)
                .iter()
                .filter(|p| self.is_frame(p))
                .min_by(|a, b| a.as_str().cmp(b.as_str()))
                .cloned()
        });

        // Remove the group element; the caller strips its layers node.
        let _ = self
            .doc
            .get_map(Root::Elements.as_str())
            .delete(group.as_str());

        // Drop the group from every list that names it, else it lingers as a
        // dangling entry, desyncing the parent cache from a full rebuild. Then
        // append the surviving children to its parent (the board, when it
        // had none).
        for holder in self.parents_of(group).to_vec() {
            self.remove_child(&holder, group);
        }
        if let Some(p) = &parent
            && let Some(list) = self.children_list(p)
        {
            for c in &children {
                if list.push(c.as_str()).is_ok() {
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

    // -- frames ---------------------------------------------------------

    /// Set a frame's membership: remove then add ids on the frame's `children`
    /// list, and enforce the frame/child z-order invariant. A node belongs
    /// to at most one group or frame, so an added id is first detached from any group.
    /// One undo item.
    pub(super) fn set_frame_children(
        &mut self,
        frame: &Id<Element>,
        add: &[Id<Element>],
        remove: &[Id<Element>],
    ) -> ToileOutcome {
        let Some(fm) = self.element_map(frame) else {
            return self.err_no_element(frame);
        };
        // Refused aloud, as a rename of a non-frame is, so a surface can tell
        // the refusal from a gesture that changed nothing (`TOILE-050`).
        if !has_type(&fm, ElementKind::Frame) {
            return ToileOutcome::display_only(vec![ToileEvent::Error(
                ToileError::ContentKindMismatch,
            )]);
        }
        if !self.frame_children_inner(frame, add, remove) {
            return ToileOutcome::display_only(Vec::new());
        }
        self.doc.commit();
        self.rematerialize_layers();
        // A member taken from its group leaves that group's box (`TOILE-009`).
        self.recompute_groups();
        self.emit_with_update(vec![self.viewport_event()])
    }

    /// Write a frame's membership, **without** committing: remove then add
    /// ids, prune the groups emptied, and clamp the frame's paint order. The
    /// caller checked `frame` is a frame and owns the commit, so an import
    /// fills a frame inside its own undo group. Returns whether anything
    /// changed.
    pub(super) fn frame_children_inner(
        &mut self,
        frame: &Id<Element>,
        add: &[Id<Element>],
        remove: &[Id<Element>],
    ) -> bool {
        let Some(list) = self.children_list(frame) else {
            return false;
        };

        let mut changed = false;
        // Remove first, so a same-id remove+add re-appends at the end. Every
        // entry goes: two concurrent adds leave one id on the list twice.
        for id in remove {
            if self.delete_entries(&list, frame, id) > Count::<Elements>::ZERO {
                changed = true;
            }
        }
        // Add: skip the frame itself, unknown ids, and current members.
        let existing = self.children_of(frame);
        for id in add {
            if id == frame || !self.bounds.contains_key(id) || existing.contains(id) {
                continue;
            }
            if let Some(g) = self.enclosing_group(id) {
                self.remove_child(&g, id);
            }
            if list.push(id.as_str()).is_ok() {
                self.link_parent(id, frame);
            }
            changed = true;
        }
        if !changed {
            return false;
        }
        // Prune any group emptied by moving its last child into the frame.
        self.prune_empty_groups();
        // The clamp joins the same commit: membership and order undo together
        // (`TOILE-048`).
        self.enforce_frame_zorder(frame);
        true
    }

    /// Take each of `ids` out of every frame whose membership list holds it
    /// (`TOILE-UI-149`). Membership is read here, never inferred from a box: an
    /// element dragged out of its frame's box is still that frame's member. A
    /// concurrent add can leave one id in two lists, so every list is swept.
    /// Nothing held writes nothing. One commit, so one undo item.
    pub(super) fn remove_from_frames(&mut self, ids: &[Id<Element>]) -> ToileOutcome {
        let gone: HashSet<&str> = ids.iter().map(Id::<Element>::as_str).collect();
        let mut changed = false;
        for frame in &self.frame_ids() {
            let Some(list) = self.children_list(frame) else {
                continue;
            };
            let LoroValue::List(items) = list.get_deep_value() else {
                continue;
            };
            // Back to front, so a delete never shifts an index still to visit.
            for (idx, v) in items.iter().enumerate().rev() {
                if let LoroValue::String(s) = v
                    && gone.contains(s.as_str())
                {
                    if list.delete(idx, 1).is_ok() {
                        self.unlink_parent(&Id::<Element>::from_text(s.to_string()), frame);
                    }
                    changed = true;
                }
            }
        }
        if !changed {
            return ToileOutcome::display_only(Vec::new());
        }
        self.doc.commit();
        self.emit_with_update(vec![self.viewport_event()])
    }

    /// Every frame in paint order.
    pub(super) fn frame_ids(&self) -> Vec<Id<Element>> {
        self.layers
            .iter()
            .filter_map(|node| match node {
                NodeId::Element(id) if self.is_frame(id) => Some(id.clone()),
                _ => None,
            })
            .collect()
    }

    /// The ids of `ids` that some frame's children list holds, in the order
    /// given. Membership is the list, never the box (`TOILE-UI-384`). Read from
    /// the parent cache, so the cost follows `ids`, not the board (`TOILE-056`).
    /// An id the board no longer holds is no member, though a list still names
    /// it (`TOILE-272`). A frame add concurrent with the delete leaves that
    /// entry, and so does a board the delete of an earlier build wrote.
    pub(super) fn framed_among(&self, ids: &[Id<Element>]) -> Vec<Id<Element>> {
        ids.iter()
            .filter(|id| self.element_map(id).is_some())
            .filter(|id| self.parents_of(id).iter().any(|p| self.is_frame(p)))
            .cloned()
            .collect()
    }

    /// The title a frame carries, `None` until it is named or for no frame.
    /// Test / integration accessor; every surface reads it off the display
    /// payload instead.
    pub fn frame_name(&self, frame: &Id<Element>) -> Option<String> {
        self.element_map(frame)
            .and_then(|em| str_of(&em, ElementKey::Name))
    }

    /// Name a frame (`TOILE-247`). The title is one LWW register, so two users
    /// naming one frame converge on one of the two whole names rather than
    /// interleaving them (`TOILE-252`).
    ///
    /// The name is trimmed and cut to [`FRAME_NAME_MAX`] characters, so no
    /// title outgrows what every peer replicates (`TOILE-249`). A name that
    /// did not change writes nothing (`TOILE-250`), and an element that is not
    /// a frame is refused (`TOILE-251`). One commit, so one undo item
    /// (`TOILE-248`).
    pub(super) fn rename_frame(&mut self, frame: &Id<Element>, name: &str) -> ToileOutcome {
        let Some(fm) = self.element_map(frame) else {
            return self.err_no_element(frame);
        };
        if !has_type(&fm, ElementKind::Frame) {
            return ToileOutcome::display_only(vec![ToileEvent::Error(
                ToileError::ContentKindMismatch,
            )]);
        }
        let name: String = name
            .trim()
            .chars()
            .take(FRAME_NAME_MAX.to_usize())
            .collect();
        if str_of(&fm, ElementKey::Name).unwrap_or_default() == name {
            return ToileOutcome::display_only(Vec::new());
        }
        let _ = fm.insert(ElementKey::Name, name.as_str());
        self.doc.commit();
        // The deck panel reads a frame by its title, and holds no copy of its
        // own (`TOILE-UI-343`).
        self.emit_with_update(vec![self.viewport_event(), ToileEvent::DeckChanged])
    }

    /// The board's locale, [`DocumentLocale::NONE`] when the register is
    /// absent or holds no well-formed tag.
    ///
    /// [`DocumentLocale::NONE`]: ambre_client_core::DocumentLocale::NONE
    #[must_use]
    pub fn document_locale(&self) -> ambre_client_core::DocumentLocale {
        let value = self
            .doc
            .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
            .get(ambre_core::schema::MetaKey::Locale.as_str())
            .and_then(|value| value.into_value().ok());
        match value {
            Some(loro::LoroValue::String(text)) => {
                ambre_client_core::DocumentLocale::from_register(Some(text.as_str()))
            }
            _ => ambre_client_core::DocumentLocale::NONE,
        }
    }

    /// Write `locale` into the `meta` register: one delta, and no element
    /// moves (`LOCALE-009`). The same locale writes nothing.
    pub(super) fn set_document_locale(
        &mut self,
        locale: &ambre_client_core::DocumentLocale,
    ) -> ToileOutcome {
        if *locale == self.document_locale() {
            return ToileOutcome::display_only(Vec::new());
        }
        let meta = self
            .doc
            .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str());
        let key = ambre_core::schema::MetaKey::Locale.as_str();
        let _ = match locale.as_str() {
            Some(tag) => meta.insert(key, tag),
            None => meta.delete(key),
        };
        self.doc.commit();
        self.emit_with_update(Vec::new())
    }

    /// Write the defaults of a new board: the grid unit of the mockup
    /// (`TOILE-UI-440`). The write is the board's opening, so an undo never
    /// retracts it (`CommitOrigin::Load`). It is an ordinary edit, never the
    /// scaffold, so no schema version moves.
    pub(super) fn seed_new_document(&mut self) -> ToileOutcome {
        let _ = board(&self.doc).insert(BoardKey::GridSize, super::NEW_GRID_UNIT.get());
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Load.as_str());
        self.doc.commit();
        self.emit_with_update(Vec::new())
    }

    /// Whether the board asks its gestures to land on the grid. A register
    /// a peer wrote as anything but a `bool` reads as free (`TOILE-UI-025`).
    pub(super) fn grid_snap(&self) -> crate::message::GridSnap {
        match bool_of(&board(&self.doc), BoardKey::GridSnap) {
            Some(true) => crate::message::GridSnap::Snapped,
            _ => crate::message::GridSnap::Free,
        }
    }

    /// What the board lies on (`TOILE-UI-430`). The scaffold wrote a dark
    /// grey that no build drew. That grey reads as the ground of the theme,
    /// and so do a clear colour and a register of another kind.
    pub(super) fn board_ground(&self) -> crate::message::BoardGround {
        match board(&self.doc).value(BoardKey::BgColor) {
            Some(LoroValue::I64(bits)) => u32::try_from(bits)
                .ok()
                .filter(|&b| b != 0 && b != super::BOARD_BG.bits())
                .map_or(crate::message::BoardGround::Theme, |b| {
                    crate::message::BoardGround::Tint(ambre_core::Rgba::from_bits(b))
                }),
            _ => crate::message::BoardGround::Theme,
        }
    }

    /// Write one setting of the board, one register of `board`. A setting
    /// already held writes nothing, so it makes no undo item.
    pub(super) fn edit_board(&mut self, edit: crate::message::BoardEdit) -> ToileOutcome {
        use crate::message::{BoardEdit, BoardGround, GridSnap};
        let board = board(&self.doc);
        let _ = match edit {
            BoardEdit::Snap(snap) if snap != self.grid_snap() => {
                board.insert(BoardKey::GridSnap, snap == GridSnap::Snapped)
            }
            // The ground of the theme is stored as the scaffold wrote it, so
            // a board back on it reads as a board never tinted.
            BoardEdit::Ground(ground) if ground != self.board_ground() => {
                let bits = match ground {
                    BoardGround::Theme => super::BOARD_BG,
                    BoardGround::Tint(c) => c,
                };
                board.insert(BoardKey::BgColor, i64::from(bits.bits()))
            }
            _ => return ToileOutcome::display_only(Vec::new()),
        };
        self.doc.commit();
        self.emit_with_update(Vec::new())
    }

    /// Clamp every child of `frame` to paint after (above) the frame in
    /// `layers`. A child sitting below the frame is moved to just above it, and
    /// this repeats until the invariant holds. The caller commits, so the
    /// reordering joins its batch, and rematerializes `layers`. The raw list
    /// already holds the caller's uncommitted writes.
    ///
    /// Indices are read from the raw list, never from the materialized order.
    /// Concurrent rewrites leave duplicate and unreadable entries the
    /// materialized order drops, so its indices name other raw slots. Moving
    /// by them once moved the wrong node forever. Each move here takes one child
    /// entry from below the frame's first entry, so the loop ends within the
    /// list's length.
    fn enforce_frame_zorder(&self, frame: &Id<Element>) {
        let children: HashSet<Id<Element>> = self.children_of(frame).into_iter().collect();
        if children.is_empty() {
            return;
        }
        let list = self.doc.get_movable_list(Root::Layers.as_str());
        for _ in 0..=list.len() {
            let LoroValue::List(raw) = list.get_deep_value() else {
                break;
            };
            // The frame paints at its first entry; any child entry before it
            // paints below it.
            let mut below = None;
            let mut fidx = None;
            for (i, v) in raw.iter().enumerate() {
                let LoroValue::String(s) = v else {
                    continue;
                };
                match NodeId::decode(s) {
                    Some(NodeId::Element(e)) if &e == frame => {
                        fidx = Some(i);
                        break;
                    }
                    Some(NodeId::Element(e)) if below.is_none() && children.contains(&e) => {
                        below = Some(i);
                    }
                    _ => {}
                }
            }
            let (Some(fidx), Some(ci)) = (fidx, below) else {
                break;
            };
            // Removing ci (< fidx) shifts the frame down to fidx-1, so moving the
            // child to fidx lands it just above the frame.
            if list.mov(ci, fidx).is_err() {
                break;
            }
        }
    }

    /// Add `members` to the membership list of `frame`, in order, and name
    /// it `name`, without committing: the import's own pass
    /// (`TOILE-IO-149`). The members are fresh elements the import created
    /// after the frame, so each paints above it and none sits in a group.
    /// The import's last commit carries the writes.
    pub(super) fn fill_frame_inner(
        &mut self,
        frame: &Id<Element>,
        members: &[Id<Element>],
        name: &str,
    ) {
        let Some(list) = self.children_list(frame) else {
            return;
        };
        for id in members {
            if id != frame && self.bounds.contains_key(id) && list.push(id.as_str()).is_ok() {
                self.link_parent(id, frame);
            }
        }
        let name: String = name
            .trim()
            .chars()
            .take(FRAME_NAME_MAX.to_usize())
            .collect();
        if !name.is_empty()
            && let Some(fm) = self.element_map(frame)
        {
            let _ = fm.insert(ElementKey::Name, name.as_str());
        }
        self.enforce_frame_zorder(frame);
    }

    // -- tree helpers ----------------------------------------------------------

    /// The `children` movable-list handle of a group / frame element, if present.
    fn children_list(&self, id: &Id<Element>) -> Option<LoroMovableList> {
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
    fn delete_entries(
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

    /// Append `id`'s subtree leaves (non-group descendants) to `out`. A plain
    /// element contributes itself; a group recurses into its children. A peer
    /// can write a group into its own subtree, so each group is entered once
    /// (`TOILE-276`).
    pub(super) fn collect_leaves(&self, id: &Id<Element>, out: &mut HashSet<Id<Element>>) {
        self.collect_leaves_once(id, out, &mut HashSet::default());
    }

    /// [`collect_leaves`](Self::collect_leaves), skipping a group already in
    /// `entered`. A peer writes the nesting and nothing bounds its depth, so
    /// the walk holds its own stack, never the call stack (`TOILE-306`).
    fn collect_leaves_once(
        &self,
        id: &Id<Element>,
        out: &mut HashSet<Id<Element>>,
        entered: &mut HashSet<Id<Element>>,
    ) {
        let mut pending = vec![id.clone()];
        while let Some(id) = pending.pop() {
            if !self.is_group(&id) {
                out.insert(id);
            } else if entered.insert(id.clone()) {
                pending.extend(self.children_of(&id));
            }
        }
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

#[cfg(test)]
mod tests {
    use ambre_core::crdt::CrdtName as _;
    use kurbo::{Point, Size};

    use crate::logic::command::{InitContent, ToileCommand, ToileEvent, ToileOutcome};
    use crate::logic::model::{ElementKind, NodeId, ShapeKind};
    use ambre_core::id::{Element, Id};

    use super::super::{Root, ToileState};

    pub(super) fn create(st: &mut ToileState, kind: ElementKind) -> Id<Element> {
        let out: ToileOutcome = st.handle_command(ToileCommand::CreateElement {
            kind,
            at: Point::ZERO,
            size: Size::new(10.0, 10.0),
            content: InitContent::None,
            fill: None,
            correlate: None,
        });
        out.display
            .iter()
            .find_map(|e| match e {
                ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
                _ => None,
            })
            .expect("a create names its element")
    }

    /// `LOCALE-001`, `LOCALE-004`, `LOCALE-005`: a board carries one locale,
    /// two peers setting it at once converge, and a save and an open keep it.
    #[test]
    fn the_board_locale_converges_and_survives_a_reopen() {
        let tag = |t: &str| ambre_client_core::DocumentLocale::parse(t).unwrap();
        let mut alice = ToileState::new();
        let mut bob = ToileState::new();
        assert_eq!(
            alice.document_locale(),
            ambre_client_core::DocumentLocale::NONE
        );
        let from_alice =
            alice.handle_command(ToileCommand::SetDocumentLocale { locale: tag("fr") });
        let from_bob = bob.handle_command(ToileCommand::SetDocumentLocale { locale: tag("de") });
        alice.apply_remote(from_bob.update.as_ref().expect("a set is one delta"));
        bob.apply_remote(from_alice.update.as_ref().expect("a set is one delta"));
        assert_eq!(alice.document_locale(), bob.document_locale());
        let mut reopened = ToileState::new();
        reopened.import_snapshot(&alice.export_snapshot()).unwrap();
        assert_eq!(reopened.document_locale(), alice.document_locale());
    }

    /// `TOILE-UI-427`: the snap is one register of the board. A write is one
    /// undo item, the frame carries it, two peers converge on it, and a write
    /// of the value held makes no delta.
    #[test]
    fn the_board_snap_is_one_undoable_register_that_converges() {
        use crate::message::{BoardEdit, GridSnap};
        let snap = |s| ToileCommand::EditBoard(BoardEdit::Snap(s));
        let mut alice = ToileState::new();
        let mut bob = ToileState::new();
        assert_eq!(
            alice.derive_viewport().snap,
            GridSnap::Free,
            "a new board lands free"
        );
        assert!(alice.handle_command(snap(GridSnap::Free)).update.is_none());
        let mut from_alice = vec![alice.handle_command(snap(GridSnap::Snapped))];
        assert_eq!(alice.derive_viewport().snap, GridSnap::Snapped);
        from_alice.push(alice.handle_command(ToileCommand::Undo));
        assert_eq!(
            alice.derive_viewport().snap,
            GridSnap::Free,
            "one undo takes it back"
        );
        from_alice.push(alice.handle_command(ToileCommand::Redo));
        let from_bob =
            [snap(GridSnap::Snapped), snap(GridSnap::Free)].map(|c| bob.handle_command(c));
        for out in &from_bob {
            alice.apply_remote(out.update.as_ref().expect("a write is one delta"));
        }
        for out in &from_alice {
            bob.apply_remote(out.update.as_ref().expect("a write is one delta"));
        }
        assert_eq!(alice.derive_viewport().snap, bob.derive_viewport().snap);
    }

    /// `TOILE-UI-427`, `TOILE-UI-430`: the background is one register of the
    /// board. The scaffold's grey and a clear colour read as the theme's
    /// ground. A write is one undo item, and two peers converge on it.
    #[test]
    fn the_board_ground_is_one_undoable_register_that_converges() {
        use crate::logic::state::names::{BoardKey, board};
        use crate::message::{BoardEdit, BoardGround};
        let ground = |g| ToileCommand::EditBoard(BoardEdit::Ground(g));
        let mint = BoardGround::Tint(ambre_core::Rgba::from_bits(0xE6F4_EAFF));
        let sky = BoardGround::Tint(ambre_core::Rgba::from_bits(0xE8F1_FBFF));
        let mut alice = ToileState::new();
        let mut bob = ToileState::new();
        assert_eq!(
            alice.derive_viewport().ground,
            BoardGround::Theme,
            "the scaffold's grey"
        );
        let _ = board(&alice.doc).insert(BoardKey::BgColor, 0i64);
        assert_eq!(alice.board_ground(), BoardGround::Theme, "a clear colour");
        let _ = board(&alice.doc).insert(BoardKey::BgColor, 1.5);
        assert_eq!(
            alice.board_ground(),
            BoardGround::Theme,
            "a register of another kind"
        );
        assert!(
            alice
                .handle_command(ground(BoardGround::Theme))
                .update
                .is_none()
        );
        let mut from_alice = vec![alice.handle_command(ground(mint))];
        assert_eq!(alice.derive_viewport().ground, mint);
        from_alice.push(alice.handle_command(ToileCommand::Undo));
        assert_eq!(
            alice.board_ground(),
            BoardGround::Theme,
            "one undo takes it back"
        );
        from_alice.push(alice.handle_command(ToileCommand::Redo));
        from_alice.push(alice.handle_command(ground(BoardGround::Theme)));
        assert_eq!(
            alice.board_ground(),
            BoardGround::Theme,
            "back on the theme"
        );
        let from_bob = bob.handle_command(ground(sky));
        alice.apply_remote(from_bob.update.as_ref().expect("a write is one delta"));
        for out in &from_alice {
            bob.apply_remote(out.update.as_ref().expect("a write is one delta"));
        }
        assert_eq!(alice.board_ground(), bob.board_ground());
    }

    /// `TOILE-011`: the clamp ends on a paint order holding a duplicate entry,
    /// as two concurrent rewrites leave one. It once moved by the materialized
    /// order's indices, which the duplicate shifts, and looped forever.
    #[test]
    fn the_frame_clamp_ends_on_a_duplicate_entry() {
        let mut st = ToileState::new();
        let r = create(&mut st, ElementKind::Shape(ShapeKind::Rect));
        let f = create(&mut st, ElementKind::Frame);
        let tag = NodeId::Element(r.clone()).encode();
        let _ = st
            .doc
            .get_movable_list(Root::Layers.as_str())
            .insert(0, tag.as_str());
        st.doc.commit();
        st.rematerialize_layers();

        st.handle_command(ToileCommand::SetFrameChildren {
            frame: f.clone(),
            add: vec![r.clone()],
            remove: vec![],
        });
        let at = |id: &Id<Element>| {
            st.layer_order()
                .iter()
                .position(|n| n == &NodeId::Element(id.clone()))
        };
        assert!(at(&f) < at(&r), "the child paints below its frame");
    }

    /// Bind `ids` into a group and name it.
    fn group(st: &mut ToileState, ids: Vec<Id<Element>>) -> Id<Element> {
        st.handle_command(ToileCommand::GroupElements { ids: ids.clone() });
        let first = ids.first().expect("a group binds members");
        st.enclosing_group(first).expect("the binding made a group")
    }

    /// `TOILE-276`: a peer writes a group into its own list, and two groups
    /// into each other's. The delta reaches the incremental path, so both
    /// groups keep a box and the alignment expands them. A move and an
    /// alignment of either group end, and the move reaches each leaf once.
    #[test]
    fn a_group_cycle_a_peer_writes_ends_a_move_and_an_alignment() {
        let mut peer = ToileState::new();
        let rect = ElementKind::Shape(ShapeKind::Rect);
        let leaves: Vec<Id<Element>> = (0..4).map(|_| create(&mut peer, rect)).collect();
        let g1 = group(&mut peer, leaves.iter().take(2).cloned().collect());
        let g2 = group(&mut peer, leaves.iter().skip(2).cloned().collect());
        let mut st = ToileState::new();
        st.apply_remote_snapshot(&peer.export_snapshot());
        let base = peer.doc.oplog_vv();
        for (holder, member) in [(&g1, &g1), (&g1, &g2), (&g2, &g1)] {
            let list = peer.children_list(holder).expect("a group holds a list");
            list.push(member.as_str()).expect("a raw member");
        }
        peer.doc.commit();
        let delta = peer
            .doc
            .export(loro::ExportMode::updates(&base))
            .expect("a delta");
        st.apply_remote(&ambre_core::Payload::<ambre_core::DeltaBytes>::new(delta));
        assert!(
            st.bounds.contains_key(&g1) && st.bounds.contains_key(&g2),
            "both groups keep a box, so the alignment reaches them"
        );

        let before: Vec<_> = leaves.iter().map(|l| st.bounds.get(l).copied()).collect();
        st.handle_command(ToileCommand::MoveElements {
            ids: vec![g1.clone()],
            delta: kurbo::Vec2::new(5.0, 0.0),
        });
        for (leaf, was) in leaves.iter().zip(before) {
            let moved = was.map(|r| r.x0 + 5.0);
            assert_eq!(st.bounds.get(leaf).map(|r| r.x0), moved, "moved once");
        }
        st.handle_command(ToileCommand::AlignElements {
            ids: vec![g1, g2],
            op: crate::logic::align::AlignOp::Left,
        });
    }

    /// `TOILE-306`, audit `P48`: a peer writes twenty thousand groups, each
    /// one the only member of the next. A fresh board opens them, and a move
    /// of the top group reaches the leaf, on a call stack of 1 MiB. The leaf
    /// walk recursed once per level, and each recomputation of the boxes took
    /// a pass per level.
    #[test]
    fn twenty_thousand_nested_groups_open_and_move_on_a_small_stack() {
        let mut peer = ToileState::new();
        let leaf = create(&mut peer, ElementKind::Shape(ShapeKind::Rect));
        let elements = peer.doc.get_map(Root::Elements.as_str());
        let mut inner = leaf.clone();
        for level in 0..20_000 {
            let id = Id::<Element>::from_text(format!("nest-{level:05}"));
            let em = super::Fields::<super::ElementKey>::new(
                elements
                    .insert_container(id.as_str(), loro::LoroMap::new())
                    .expect("a group map"),
            );
            super::em_seed_group(&em);
            em.insert_container(super::ElementKey::Children, loro::LoroMovableList::new())
                .expect("a member list")
                .push(inner.as_str())
                .expect("the member");
            inner = id;
        }
        peer.doc.commit();
        let (snapshot, top) = (peer.export_snapshot(), inner);
        let moved = std::thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn(move || {
                let mut st = ToileState::new();
                st.apply_remote_snapshot(&snapshot);
                let before = st.bounds.get(&leaf).copied();
                let top_box = st.bounds.get(&top).copied();
                st.handle_command(ToileCommand::MoveElements {
                    ids: vec![top.clone()],
                    delta: kurbo::Vec2::new(5.0, 0.0),
                });
                (
                    before == top_box,
                    st.bounds.get(&leaf).map(|r| r.x0) == before.map(|r| r.x0 + 5.0),
                    st.bounds.get(&top).map(|r| r.x0) == before.map(|r| r.x0 + 5.0),
                )
            })
            .expect("a thread")
            .join()
            .expect("no stack overflow");
        assert_eq!(
            moved,
            (true, true, true),
            "(top box, leaf moved, top moved)"
        );
    }
}

/// The membership tests that read the caches, which print on the host only.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod cache_tests {
    use crate::logic::command::{ToileCommand, ToileError};
    use crate::logic::model::{ElementKind, ShapeKind};
    use ambre_core::crdt::CrdtName as _;
    use ambre_core::id::{Element, Id};

    use super::super::ToileState;
    use super::tests::create;

    /// The caches a fresh state builds from `st`'s document.
    fn rebuilt_caches(st: &ToileState) -> String {
        let mut fresh = ToileState::new();
        fresh
            .import_snapshot(&st.export_snapshot())
            .expect("a board this build wrote");
        fresh.debug_caches()
    }

    fn frame_with(st: &mut ToileState, child: &Id<Element>) -> Id<Element> {
        let frame = create(st, ElementKind::Frame);
        st.handle_command(ToileCommand::SetFrameChildren {
            frame: frame.clone(),
            add: vec![child.clone()],
            remove: vec![],
        });
        frame
    }

    /// `TOILE-273`: a board that refuses the group's map refuses the group, and
    /// each member stays in the frame it sat in. The group was once written
    /// after the detach, so the cache dropped the frame link the board kept.
    #[test]
    fn a_refused_group_leaves_each_member_where_it_was() {
        let mut st = ToileState::new();
        let framed = create(&mut st, ElementKind::Shape(ShapeKind::Rect));
        let free = create(&mut st, ElementKind::Shape(ShapeKind::Rect));
        let frame = frame_with(&mut st, &framed);
        // A detached document refuses every write.
        st.doc.detach();
        assert!(st.doc.is_detached(), "the board is detached");

        let refused = st.group_inner(&[framed.clone(), free]);

        assert!(
            matches!(refused, Err(ToileError::WriteFailed)),
            "{refused:?}"
        );
        assert_eq!(st.membership_of(&frame), vec![framed.clone()]);
        assert_eq!(st.parents_of(&framed), std::slice::from_ref(&frame));
        assert_eq!(st.debug_caches(), rebuilt_caches(&st));
    }

    /// `TOILE-157`, the board side: ungrouping a group that no group or frame
    /// holds leaves its children on the board. No parent names them, in the
    /// caches or in the document.
    #[test]
    fn a_top_level_ungroup_hands_its_children_to_the_board() {
        let mut st = ToileState::new();
        let [x, y] = [(); 2].map(|()| create(&mut st, ElementKind::Shape(ShapeKind::Rect)));
        let group = st
            .group_inner(&[x.clone(), y.clone()])
            .expect("a group of two members");
        st.doc.commit();
        assert!(st.parents_of(&group).is_empty(), "the group is top-level");

        st.handle_command(ToileCommand::UngroupElements {
            groups: vec![group.clone()],
        });

        assert!(st.membership_of(&group).is_empty(), "the group is gone");
        for child in [&x, &y] {
            assert_eq!(st.parents_of(child), &[] as &[Id<Element>], "{child:?}");
        }
        assert_eq!(st.debug_caches(), rebuilt_caches(&st));
    }

    /// `TOILE-049`: an element joins a frame only out of its group. Two
    /// concurrent adds leave its id twice on the group's list, and the test
    /// writes the two entries directly. Moving it into a frame takes both
    /// entries, so it is no longer grouped.
    #[test]
    fn a_member_listed_twice_leaves_its_group_for_a_frame() {
        let mut st = ToileState::new();
        let [x, y, r] = [(); 3].map(|()| create(&mut st, ElementKind::Shape(ShapeKind::Rect)));
        let group = st.group_inner(&[x, y]).expect("a group of two members");
        st.doc.commit();
        let list = st.children_list(&group).expect("the group's list");
        for _ in 0..2 {
            list.push(r.as_str()).expect("an attached board");
        }
        st.doc.commit();
        let mut st = {
            let mut fresh = ToileState::new();
            fresh
                .import_snapshot(&st.export_snapshot())
                .expect("a board this build wrote");
            fresh
        };
        assert_eq!(st.parents_of(&r), [group.clone(), group.clone()]);

        let frame = frame_with(&mut st, &r);

        assert_eq!(st.parents_of(&r), std::slice::from_ref(&frame));
        assert!(!st.children_of(&group).contains(&r), "still grouped");
        assert_eq!(st.debug_caches(), rebuilt_caches(&st));
    }

    /// A board stored before `TOILE-271` can name a deleted element on a
    /// frame's list. Such a board loads, and a remove of the stale id or a
    /// delete of the frame leaves caches equal to a rebuild.
    #[test]
    fn a_stored_frame_list_naming_a_deleted_element_still_edits() {
        let mut old = ToileState::new();
        let gone = create(&mut old, ElementKind::Shape(ShapeKind::Rect));
        let frame = frame_with(&mut old, &gone);
        // The delete of an older build: the element goes, its entry stays.
        old.doc
            .get_map(super::super::Root::Elements.as_str())
            .delete(gone.as_str())
            .expect("an attached board takes the delete");
        old.doc.commit();
        let stored = old.export_snapshot();
        let load = || {
            let mut st = ToileState::new();
            st.import_snapshot(&stored)
                .expect("a board this build wrote");
            st
        };

        let mut st = load();
        assert!(st.bounds_of(&gone).is_none(), "the element is gone");
        assert_eq!(st.membership_of(&frame), vec![gone.clone()]);
        st.handle_command(ToileCommand::SetFrameChildren {
            frame: frame.clone(),
            add: vec![],
            remove: vec![gone.clone()],
        });
        assert_eq!(st.membership_of(&frame), Vec::<Id<Element>>::new());
        assert_eq!(st.debug_caches(), rebuilt_caches(&st));

        let mut st = load();
        st.handle_command(ToileCommand::DeleteElements { ids: vec![frame] });
        assert_eq!(st.parents_of(&gone), &[] as &[Id<Element>]);
        assert_eq!(st.debug_caches(), rebuilt_caches(&st));
    }
}
