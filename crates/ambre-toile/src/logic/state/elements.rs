//! Element / stroke lifecycle for [`ToileState`](super::ToileState):
//! create, move, resize, rotate, restyle, lock, delete, z-order reorder and
//! freehand stroke commit. Split out of `state/mod.rs`; every method here is a
//! `handle_command` target and commits exactly one undo item.

use ambre_core::Rgba;
use ambre_core::hash::HashSet;

use kurbo::{Point, Rect, Size, Vec2};
use loro::{LoroMap, LoroMovableList, LoroText, LoroValue};

use crate::logic::align::{AlignOp, align_deltas};
use crate::logic::command::{
    ElementCreation, InitContent, MediaRef, ToileError, ToileEvent, ToileOutcome, ZTarget,
};
use crate::logic::document::chart::ChartMap;
use crate::logic::document::style_keys;
use crate::logic::document::values::{
    ElementKind, ElementStyle, LinkTarget, NodeId, ShapeKind, StrokePoint,
};
use crate::logic::index::ElementBounds;
use crate::message::{Body, LookEdit, PlaceField};
use ambre_bus::Token;
use ambre_core::id::{Connector, Element, Id};

use super::ToileState;
use super::codec::{
    FieldWrite, content_matches, expanded_aabb, locked, seed_body, store_corner, store_place,
    store_size, stored_box, stroke_aabb,
};
use super::codec::{has_type, kind_of};
use super::names::{ElementKey, Fields, Root};
use ambre_core::crdt::CrdtName as _;

/// Seed an empty body on each element whose kind carries one and whose map
/// holds none. It is the step of a board to version 3, where a shape with an
/// area gains its label (`TOILE-309`).
///
/// The walk visits the elements in key order and writes nothing else, so two
/// peers migrating one history write the same operations (`SCHEMA-020`). A
/// note or a text was born with its body, so the step finds nothing to do on
/// those.
pub(crate) fn seed_missing_bodies(doc: &loro::LoroDoc) {
    let _ = seed_bodies_of(doc, None);
}

/// Seed an empty body on each element of `ids`, or of the whole board for
/// `None`, whose kind carries one and whose map holds none. Answers whether
/// it wrote anything.
pub(super) fn seed_bodies_of(
    doc: &loro::LoroDoc,
    ids: Option<&ambre_core::hash::HashSet<Id<Element>>>,
) -> bool {
    let elems = doc.get_map(Root::Elements.as_str());
    let mut keys: Vec<String> = match ids {
        Some(ids) => ids.iter().map(|id| id.as_str().to_owned()).collect(),
        None => elems.keys().map(|k| k.to_string()).collect(),
    };
    keys.sort_unstable();
    let mut wrote = false;
    for key in keys {
        let Some(em) = elems
            .get(&key)
            .and_then(|v| v.into_container().ok())
            .and_then(|c| c.into_map().ok())
            .map(Fields::<ElementKey>::new)
        else {
            continue;
        };
        if kind_of(&em).carries_body() && em.get(ElementKey::Body).is_none() {
            wrote |= em
                .insert_container(ElementKey::Body, LoroText::new())
                .is_ok();
        }
    }
    wrote
}

impl ToileState {
    pub(super) fn create_element(
        &mut self,
        kind: ElementKind,
        at: Point,
        size: kurbo::Size,
        content: InitContent,
        fill: Option<Rgba>,
        correlate: Option<Token<ElementCreation>>,
    ) -> ToileOutcome {
        let id = match self.create_element_inner(kind, at, size, content, fill) {
            Ok(id) => id,
            Err(e) => return ToileOutcome::display_only(vec![ToileEvent::Error(e)]),
        };
        self.settle_in_frames(std::slice::from_ref(&id), &HashSet::default());
        self.doc.commit();
        self.emit_with_update(vec![
            ToileEvent::ElementCreated { id, correlate },
            self.viewport_event(),
        ])
    }

    /// Create one element and update the incremental caches, **without**
    /// committing. The caller owns the `doc.commit()`, so an import can
    /// land N creates in a single undo group (`toile-import-export`). Returns the
    /// minted id, or the rejection reason as a plain [`ToileError`] (validation
    /// is identical to [`create_element`](Self::create_element)).
    pub(super) fn create_element_inner(
        &mut self,
        kind: ElementKind,
        at: Point,
        size: kurbo::Size,
        content: InitContent,
        fill: Option<Rgba>,
    ) -> Result<Id<Element>, ToileError> {
        // Group and Drawing are not creatable here: a group is born via
        // GroupElements, a stroke via CommitStroke.
        if matches!(kind, ElementKind::Group | ElementKind::Drawing) {
            return Err(ToileError::NotCreatable { kind });
        }
        if !content_matches(kind, &content) {
            return Err(ToileError::ContentKindMismatch);
        }
        // A birth box must be finite and not negative, with one side at least.
        // A flat pen stroke has no height and is still drawn (`TOILE-188`).
        let usable = |v: f64| v.is_finite() && v >= 0.0;
        if !usable(size.width) || !usable(size.height) || size.width + size.height == 0.0 {
            return Err(ToileError::UnusableSize);
        }
        if !at.x.is_finite() || !at.y.is_finite() {
            return Err(ToileError::UnusableSize);
        }

        let id = self.mint_element_id()?;
        let elems = self.doc.get_map(Root::Elements.as_str());
        let Ok(em) = elems
            .insert_container(id.as_str(), LoroMap::new())
            .map(Fields::<ElementKey>::new)
        else {
            return Err(ToileError::NoSuchElement(id));
        };
        let _ = em.insert(ElementKey::Type, kind.type_tag());
        store_corner(&em, at);
        store_size(&em, size);
        let _ = em.insert(ElementKey::Rot, 0.0);
        let _ = em.insert(ElementKey::Locked, false);
        // Seed a per-kind default style (sticky = yellow card, others = white),
        // then apply an optional creation-time fill override.
        let mut style = ElementStyle::for_kind(kind);
        if let Some(f) = fill {
            style.fill = Some(f);
        }
        if let InitContent::Chart(chart) = &content {
            ChartMap::create(&em, chart, || self.mint_chart_line())?;
        }
        self.seed_payload(&em, kind, &content);
        // The default look depends on the shape tag the payload just wrote.
        let _ = style_keys::write(&em, &style);
        // Push onto the top of the z-order.
        let _ = self
            .doc
            .get_movable_list(Root::Layers.as_str())
            .push(NodeId::Element(id.clone()).encode().as_str());

        let rect = expanded_aabb(
            Rect::new(at.x, at.y, at.x + size.width, at.y + size.height),
            ambre_core::Radians::ZERO,
        );
        if let ElementKind::Shape(shape) = kind {
            self.note_outline(
                &id,
                crate::message::Outline::of(shape, rect, ambre_core::Radians::ZERO),
            );
        }
        self.bounds.insert(id.clone(), rect);
        self.index
            .insert(ElementBounds::from_rect(id.clone(), rect));
        if let InitContent::Image(MediaRef::Stored(hash)) = content {
            self.pictures.insert(id.clone(), hash);
        }
        self.layers.push(NodeId::Element(id.clone()));
        Ok(id)
    }

    /// Seed the per-type payload fields. Kept minimal for Phase 0.
    fn seed_payload(&self, em: &Fields<ElementKey>, kind: ElementKind, content: &InitContent) {
        match (kind, content) {
            (ElementKind::Shape(sk), _) => {
                let _ = em.insert(ElementKey::Shape, sk.tag());
                if let (ShapeKind::Path, InitContent::Path(p)) = (sk, content) {
                    let _ = em.insert(ElementKey::Path, p.to_svg());
                }
                // A shape with an area is born with its label, so two peers
                // typing its first words type into one text (`TOILE-309`,
                // `TOILE-029`). The label is empty unless an import seeds it
                // (`TOILE-IO-203`).
                match content {
                    InitContent::Text(body) if kind.carries_body() => seed_body(em, body),
                    _ if kind.carries_body() => seed_body(em, &Body::default()),
                    _ => {}
                }
            }
            (ElementKind::Image, InitContent::Image(MediaRef::Stored(hash))) => {
                let _ = em.insert(ElementKey::Hash, hash.as_str());
            }
            (ElementKind::Embed, InitContent::Embed(url)) => {
                let _ = em.insert(ElementKey::Url, url.as_str());
            }
            (
                ElementKind::DocEmbed,
                InitContent::DocEmbed {
                    document_id,
                    doc_type,
                },
            ) => {
                let _ = em.insert(ElementKey::DocId, document_id.to_string());
                let _ = em.insert(ElementKey::DocType, format!("{doc_type:?}"));
            }
            // The body is a text seeded at birth, as a frame's notes are, so
            // every peer types into the one container (`TOILE-030`).
            (ElementKind::Sticky | ElementKind::Text, InitContent::Text(body)) => {
                seed_body(em, body);
            }
            (ElementKind::Sticky | ElementKind::Text, InitContent::None) => {
                seed_body(em, &Body::default());
            }
            (ElementKind::Frame, _) => {
                // Frame content: an empty membership list plus an empty
                // speaker-notes text at birth. Notes MUST be seeded here, not
                // lazily on first edit. Seeding at creation gives every peer the
                // same shared LoroText container (broadcast in the creation delta)
                // before any edit, so concurrent notes edits converge. A lazy
                // first edit on each peer would mint two rival containers under
                // the same map key -> LWW collision, one side's notes lost.
                // Autolayout stays lazy (absent = free positioning).
                let _ = em.insert_container(ElementKey::Children, LoroMovableList::new());
                let _ = em.insert_container(ElementKey::Notes, LoroText::new());
            }
            _ => {}
        }
    }

    /// Set or clear one element's link register (`toile-links`). The register is
    /// its own field, never part of the style. A style is written whole. A link
    /// folded into it would be erased by any restyle of a selection the element
    /// happens to be in (`TOILE-062`). A locked element refuses the write like
    /// it refuses every other edit.
    pub(super) fn set_link(&mut self, id: &Id<Element>, link: Option<LinkTarget>) -> ToileOutcome {
        let Some(em) = self.element_map(id) else {
            return self.err_no_element(id);
        };
        if self.lock_over(id).is_locked() {
            return ToileOutcome::display_only(Vec::new());
        }
        match link {
            Some(l) => {
                let _ = em.insert(ElementKey::Link, LoroValue::Binary(l.to_bytes().into()));
            }
            // Absence is the value (`TOILE-230`): a cleared link is a missing
            // key, not a key holding an empty blob.
            None => {
                let _ = em.delete(ElementKey::Link);
            }
        }
        self.doc.commit();
        self.emit_with_update(vec![self.viewport_event()])
    }

    pub(super) fn move_elements(&mut self, ids: &[Id<Element>], delta: Vec2) -> ToileOutcome {
        // An id the board does not hold answers an error, not a silent skip
        // (`TOILE-194`).
        for id in ids {
            if self.element_map(id).is_none() {
                return self.err_no_element(id);
            }
        }
        // A group and a frame move as one, with all they hold.
        let roots = self.moving_roots(ids);
        let mut moved = HashSet::default();
        for id in &roots {
            self.carry(id, delta, &mut moved);
        }
        if moved.is_empty() {
            return ToileOutcome::display_only(Vec::new());
        }
        self.land(&roots, &moved)
    }

    /// End a move: bring the group boxes up to date, put each of `roots` in
    /// the frame it now lies in, and commit.
    fn land(&mut self, roots: &[Id<Element>], moved: &HashSet<Id<Element>>) -> ToileOutcome {
        self.recompute_groups();
        self.settle_in_frames(roots, moved);
        self.doc.commit();
        self.emit_with_update(vec![self.viewport_event()])
    }

    /// Align or distribute the named nodes, as one batch and one undo item
    /// (`TOILE-037`).
    ///
    /// The boxes are the derived, rotation-expanded ones the picker and the
    /// selection box already use. A rotated element then aligns by what the user
    /// sees rather than by an edge hidden under its own tilt. A group or a frame
    /// is one box, and all it holds takes its translation, which is what
    /// `move_elements` does for a drag. A locked element is dropped before the
    /// union is measured. It cannot move, and letting it set the reference edge
    /// would let a locked background swallow the whole operation (`TOILE-234`).
    pub(super) fn align_elements(&mut self, ids: &[Id<Element>], op: AlignOp) -> ToileOutcome {
        // Selection order. An id repeated in the selection, or one another
        // carries, would otherwise weigh twice in a distribution.
        let mut roots = self.moving_roots(ids);
        // A rule places the members of its frame, so none of them aligns.
        roots.retain(|id| self.bounds.contains_key(id) && self.laid_by(id).is_none());
        let boxes: Vec<Rect> = roots
            .iter()
            .filter_map(|id| self.bounds.get(id).copied())
            .collect();
        let deltas = align_deltas(&boxes, op);

        let mut moved = HashSet::default();
        for (id, delta) in roots.iter().zip(deltas) {
            if delta != Vec2::ZERO {
                self.carry(id, delta, &mut moved);
            }
        }
        if moved.is_empty() {
            return ToileOutcome::display_only(Vec::new());
        }
        roots.retain(|id| moved.contains(id));
        self.land(&roots, &moved)
    }

    pub(super) fn resize_element(&mut self, id: &Id<Element>, new: Rect) -> ToileOutcome {
        let r = new.abs();
        self.reshape(id, r)
    }

    /// Write one field of the place of an element and no other
    /// (`CHROME-688`), so a peer's write to another field stands. A size
    /// keeps the top-left corner (`CHROME-248`).
    pub(super) fn place_element(&mut self, id: &Id<Element>, field: PlaceField) -> ToileOutcome {
        match field {
            PlaceField::Rotation(radians) if radians.is_finite() => {
                self.rotate_element(id, radians)
            }
            PlaceField::X(_) | PlaceField::Y(_) => self.place_corner(id, field),
            _ => self.reshape_field(id, field),
        }
    }

    /// Put the corner of `id` where `field` says, and move all it holds with
    /// it, as a drag does (`TOILE-371`). The element takes the written value
    /// itself, never a sum that rounds.
    fn place_corner(&mut self, id: &Id<Element>, field: PlaceField) -> ToileOutcome {
        let Some(em) = self.element_map(id) else {
            return self.err_no_element(id);
        };
        // A rule gives a member of its frame its place.
        if self.lock_over(id).is_locked()
            || has_type(&em, ElementKind::Group)
            || self.laid_by(id).is_some()
        {
            return ToileOutcome::display_only(Vec::new());
        }
        self.store_as_drawn(id);
        let from = stored_box(&em).as_stored().origin();
        if store_place(&em, field) == FieldWrite::Refused {
            return ToileOutcome::display_only(Vec::new());
        }
        let delta = stored_box(&em).as_stored().origin() - from;
        if let Some(solved) = self.solved.get_mut(id) {
            *solved = *solved + delta;
        }
        self.update_bounds(id, &em);
        let mut moved = HashSet::from_iter([id.clone()]);
        self.carry(id, delta, &mut moved);
        self.land(std::slice::from_ref(id), &moved)
    }

    /// Whether a new size may be written to the unlocked element `id`. A
    /// group's box is derived from its members, so a resize has nothing to
    /// write (`TOILE-150`, `TOILE-155`).
    fn takes_size(&self, id: &Id<Element>, em: &Fields<ElementKey>) -> bool {
        !self.lock_over(id).is_locked() && !has_type(em, ElementKind::Group)
    }

    /// Give the unlocked element `id` the box `new`, as one commit.
    fn reshape(&mut self, id: &Id<Element>, new: Rect) -> ToileOutcome {
        let Some(em) = self.element_map(id) else {
            return self.err_no_element(id);
        };
        if !self.takes_size(id, &em) {
            return ToileOutcome::display_only(Vec::new());
        }
        self.store_as_drawn(id);
        let drawn = self.drawn_box(id, &em);
        store_corner(&em, new.origin());
        // The user sees the drawn size, so a drag changes the stored one by as
        // much. The two differ where a rule stretched the element.
        let size = if self.solved.contains_key(id) {
            let own = stored_box(&em).as_stored().size() + (new.size() - drawn.size());
            Size::new(own.width.max(1.0), own.height.max(1.0))
        } else {
            new.size()
        };
        self.store_fixed_size(id, &em, (drawn.size(), new.size()), size);
        self.note_rule(id);
        if self.solved.contains_key(id) {
            self.solved.insert(id.clone(), new);
        }
        self.reshaped(id, &em)
    }

    /// Write the width or the height of `id`, and no other field, unless a rule
    /// gives it the other one.
    fn reshape_field(&mut self, id: &Id<Element>, field: PlaceField) -> ToileOutcome {
        let Some(em) = self.element_map(id) else {
            return self.err_no_element(id);
        };
        if self.solved.contains_key(id) {
            let drawn = self.drawn_box(id, &em);
            let size = match field {
                PlaceField::Width(w) if w.get() > 0.0 && w.is_finite() => {
                    Size::new(w.get(), drawn.height())
                }
                PlaceField::Height(h) if h.get() > 0.0 && h.is_finite() => {
                    Size::new(drawn.width(), h.get())
                }
                _ => return ToileOutcome::display_only(Vec::new()),
            };
            return self.reshape(id, Rect::from_origin_size(drawn.origin(), size));
        }
        if !self.takes_size(id, &em) || store_place(&em, field) == FieldWrite::Refused {
            return ToileOutcome::display_only(Vec::new());
        }
        self.reshaped(id, &em)
    }

    /// Bring the caches in step with the new box of `id`, and commit.
    fn reshaped(&mut self, id: &Id<Element>, em: &Fields<ElementKey>) -> ToileOutcome {
        self.update_bounds(id, em);
        self.recompute_groups();
        self.doc.commit();
        self.emit_with_update(vec![self.viewport_event()])
    }

    /// Turn the fresh element `id` by `radians`, without committing: the
    /// import's own pass (`TOILE-IO-150`).
    pub(super) fn turn_inner(&mut self, id: &Id<Element>, radians: ambre_core::Radians) {
        if let Some(em) = self.element_map(id) {
            let _ = em.insert(ElementKey::Rot, radians.get());
            self.update_bounds(id, &em);
        }
    }

    pub(super) fn rotate_element(
        &mut self,
        id: &Id<Element>,
        radians: ambre_core::Radians,
    ) -> ToileOutcome {
        let Some(em) = self.element_map(id) else {
            return self.err_no_element(id);
        };
        if self.lock_over(id).is_locked() {
            return ToileOutcome::display_only(Vec::new());
        }
        let _ = em.insert(ElementKey::Rot, radians.get());
        // A group holds no coordinates: its box stays the union of its members'
        // (`TOILE-009`), never a leaf box read from absent fields.
        if !has_type(&em, ElementKind::Group) {
            self.update_bounds(id, &em);
        }
        self.recompute_groups();
        self.doc.commit();
        self.emit_with_update(vec![self.viewport_event()])
    }

    pub(super) fn restyle_elements(
        &mut self,
        ids: &[Id<Element>],
        edits: &[LookEdit],
    ) -> ToileOutcome {
        // An id the board does not hold answers an error, not a silent skip
        // (`TOILE-194`).
        for id in ids {
            if self.element_map(id).is_none() {
                return self.err_no_element(id);
            }
        }
        if !self.restyle_merge_inner(ids, edits) {
            return ToileOutcome::display_only(Vec::new());
        }
        self.doc.commit();
        self.emit_with_update(vec![self.viewport_event()])
    }

    /// Lay `edits` over the style of every unlocked element in `ids`,
    /// **without** committing. Returns whether anything changed. The caller owns
    /// the `doc.commit()`. The surface's whole-selection restyle uses this; the
    /// import path uses [`restyle_inner`](Self::restyle_inner), which overwrites
    /// whole. Each element keeps every field no edit names (`TOILE-UI-174`).
    pub(super) fn restyle_merge_inner(&mut self, ids: &[Id<Element>], edits: &[LookEdit]) -> bool {
        let mut touched = false;
        let held = self.under_lock(ids);
        for id in ids {
            let Some(em) = self.element_map(id) else {
                continue;
            };
            if held.contains(id) {
                continue;
            }
            let mut style = self.style_read(&em);
            for edit in edits {
                edit.apply_to(&mut style);
            }
            let _ = style_keys::write(&em, &style);
            touched = true;
        }
        touched
    }

    /// Write the whole style of every unlocked element in `ids`, **without**
    /// committing. Returns whether anything changed. The caller owns the
    /// `doc.commit()`, so an import can restyle a fresh element inside the same
    /// undo group as its `CreateElement`.
    pub(super) fn restyle_inner(&mut self, ids: &[Id<Element>], style: &ElementStyle) -> bool {
        let mut touched = false;
        for id in ids {
            let Some(em) = self.element_map(id) else {
                continue;
            };
            if locked(&em) {
                continue;
            }
            let _ = style_keys::write(&em, style);
            touched = true;
        }
        touched
    }

    pub(super) fn lock_elements(
        &mut self,
        ids: &[Id<Element>],
        lock: crate::message::LockState,
    ) -> ToileOutcome {
        let mut touched = false;
        for id in ids {
            let Some(em) = self.element_map(id) else {
                continue;
            };
            let _ = em.insert(ElementKey::Locked, lock.is_locked());
            touched = true;
        }
        if !touched {
            return ToileOutcome::display_only(Vec::new());
        }
        self.doc.commit();
        self.emit_with_update(vec![self.viewport_event()])
    }

    pub(super) fn delete_elements(&mut self, ids: &[Id<Element>]) -> ToileOutcome {
        self.delete_all(ids, &[])
    }

    /// Delete elements and arrows in one commit (`TOILE-351`).
    pub(super) fn delete_nodes(&mut self, nodes: Vec<NodeId>) -> ToileOutcome {
        let (mut elements, mut arrows) = (Vec::new(), Vec::new());
        for node in nodes {
            match node {
                NodeId::Element(id) => elements.push(id),
                NodeId::Connector(id) => arrows.push(id),
            }
        }
        self.delete_all(&elements, &arrows)
    }

    fn delete_all(&mut self, ids: &[Id<Element>], arrows: &[Id<Connector>]) -> ToileOutcome {
        // An id the board does not hold answers an error, not a silent skip
        // (`TOILE-201`).
        for id in ids {
            if self.element_map(id).is_none() {
                return self.err_no_element(id);
            }
        }
        for id in arrows {
            if self.connector_map(id).is_none() {
                return self.err_no_connector(id);
            }
        }
        // A locked element refuses the delete as it refuses every other write
        // (`TOILE-033`). A group with a locked member is kept whole, since its
        // cascade would remove that member.
        let held = self.under_lock(ids);
        let ids: Vec<Id<Element>> = ids
            .iter()
            .filter(|id| !held.contains(*id) && !self.holds_a_lock(id))
            .cloned()
            .collect();
        let deck_before = self.slide_order();
        if !arrows.is_empty() {
            self.drop_connectors(arrows);
        }
        let deleted = !ids.is_empty() && self.delete_from_doc(&ids);
        if !deleted && arrows.is_empty() {
            return ToileOutcome::display_only(Vec::new());
        }
        self.doc.commit();

        self.rematerialize_layers();
        self.recompute_groups();
        let mut events = vec![self.viewport_event()];
        events.extend(self.deck_change(&deck_before));
        self.emit_with_update(events)
    }

    /// Whether `id` or any element of its subtree is locked.
    pub(super) fn holds_a_lock(&self, id: &Id<Element>) -> bool {
        let mut subtree = HashSet::default();
        self.collect_subtree(id, &mut subtree);
        subtree
            .iter()
            .any(|e| self.element_map(e).is_some_and(|em| locked(&em)))
    }

    /// Remove `ids` (and, for groups, their whole subtree) from the CRDT and the
    /// incremental caches, without committing. Drops group membership, orphaned
    /// connectors and layer entries, and prunes emptied groups (`toile-elements`).
    /// Returns whether anything was removed. The caller owns the `doc.commit()`
    /// so a deletion shares one commit and one undo item with a sibling
    /// mutation: a boolean op consuming its sources.
    pub(super) fn delete_from_doc(&mut self, ids: &[Id<Element>]) -> bool {
        // Deleting a group cascades to its members: expand the request
        // to the full subtree of every listed group before removing anything.
        let mut expanded: HashSet<Id<Element>> = HashSet::default();
        for id in ids {
            self.collect_subtree(id, &mut expanded);
        }
        let del: HashSet<&Id<Element>> = expanded.iter().collect();
        let mut removed_any = false;
        let elems = self.doc.get_map(Root::Elements.as_str());
        for id in &expanded {
            if elems.get(id.as_str()).is_some() {
                let _ = elems.delete(id.as_str());
                removed_any = true;
            }
        }
        if !removed_any {
            return false;
        }
        // Drop the id from every list that names it, a frame's as a group's
        // (`TOILE-271`). The removal is a document write, so a peer that
        // refreshes the list unlinks the id too. The parent cache names
        // each list once per entry, so a list holding the id twice loses both.
        // A deleted frame keeps its members on the board, and the cache drops
        // the links its list held.
        for id in &expanded {
            for parent in self.parents_of(id).to_vec() {
                self.remove_child(&parent, id);
            }
            self.forget_links(id);
        }
        // Drop locally-owned connectors whose endpoint was deleted and
        // strip both elements and orphaned connectors from `layers`.
        let orphan_conns = self.connectors_touching(&del);
        let conns = self.doc.get_map(Root::Connectors.as_str());
        for cid in &orphan_conns {
            let _ = conns.delete(cid.as_str());
        }
        self.strip_layers(|node| match node {
            NodeId::Element(e) => !del.contains(e),
            NodeId::Connector(c) => !orphan_conns.contains(c),
        });
        // A deleted frame leaves the deck in the same write, so the two never
        // disagree (`TOILE-FEAT-027`). A dead entry would be counted in the deck
        // length and stop the camera when a viewer reached it. The PDF export
        // already skips it.
        self.drop_slides(&del);
        for id in &expanded {
            self.bounds.remove(id);
            self.outlines.remove(id);
            self.pictures.remove(id);
            self.index.remove(id);
            self.rules.remove(id);
        }
        // A group whose members were all deleted is now empty and meaningless;
        // prune it so the incremental caches match a full rebuild.
        self.prune_empty_groups();
        true
    }

    // -- z-order --------------------------------------------------------

    /// Move each of `nodes` in turn, in one commit, so the whole move is one
    /// undo item (`CHROME-173`).
    pub(super) fn reorder(&mut self, nodes: &[NodeId], to: ZTarget) -> ToileOutcome {
        let mut moved = false;
        for node in nodes {
            moved |= self.move_in_layers(node, to);
        }
        if !moved {
            return ToileOutcome::display_only(Vec::new());
        }
        self.doc.commit();
        self.emit_with_update(vec![self.viewport_event()])
    }

    /// Move one node in the layer list, uncommitted. False when it stays.
    fn move_in_layers(&mut self, node: &NodeId, to: ZTarget) -> bool {
        let Some(from_idx) = self.layers.iter().position(|n| n == node) else {
            return false;
        };
        // A locked element keeps its place in the order (`TOILE-033`).
        if let NodeId::Element(id) = node
            && (self.lock_over(id).is_locked() || self.holds_a_lock(id))
        {
            return false;
        }
        let last = self.layers.len().saturating_sub(1);
        let to_idx = match to {
            ZTarget::Front => last,
            ZTarget::Back => 0,
            ZTarget::Forward => (from_idx + 1).min(last),
            ZTarget::Backward => from_idx.saturating_sub(1),
        };
        if to_idx == from_idx {
            return false;
        }
        let _ = self
            .doc
            .get_movable_list(Root::Layers.as_str())
            .mov(from_idx, to_idx);
        self.rematerialize_layers();
        true
    }

    // -- freehand ---------------------------------------------------------

    pub(super) fn commit_stroke(
        &mut self,
        points: Vec<StrokePoint>,
        style: ElementStyle,
    ) -> ToileOutcome {
        let id = match self.mint_element_id() {
            Ok(id) => id,
            Err(e) => return ToileOutcome::display_only(vec![ToileEvent::Error(e)]),
        };
        // World AABB of the raw samples.
        let rect = stroke_aabb(&points);
        let elems = self.doc.get_map(Root::Elements.as_str());
        let Ok(em) = elems
            .insert_container(id.as_str(), LoroMap::new())
            .map(Fields::<ElementKey>::new)
        else {
            return self.err_no_element(&id);
        };
        let _ = em.insert(ElementKey::Type, ElementKind::Drawing.type_tag());
        store_corner(&em, rect.origin());
        store_size(&em, rect.size());
        let _ = em.insert(ElementKey::Rot, 0.0);
        let _ = em.insert(ElementKey::Locked, false);
        let _ = style_keys::write(&em, &style);
        let _ = em.insert(
            ElementKey::Points,
            LoroValue::Binary(postcard::to_allocvec(&points).unwrap_or_default().into()),
        );
        let _ = self
            .doc
            .get_movable_list(Root::Layers.as_str())
            .push(NodeId::Element(id.clone()).encode().as_str());

        self.bounds.insert(id.clone(), rect);
        self.index
            .insert(ElementBounds::from_rect(id.clone(), rect));
        self.layers.push(NodeId::Element(id.clone()));
        self.settle_in_frames(std::slice::from_ref(&id), &HashSet::default());
        self.doc.commit();
        self.emit_with_update(vec![
            ToileEvent::ElementCreated {
                id,
                correlate: None,
            },
            self.viewport_event(),
        ])
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "elements_inner_tests.rs"]
mod inner_tests;
