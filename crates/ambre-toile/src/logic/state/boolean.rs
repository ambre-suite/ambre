//! Vector boolean operations for [`ToileState`](super::ToileState)
//! (`toile-vector-paths`): union / subtract / intersect / exclude over the
//! selected shape / path elements, producing one new `shape:path` element.
//!
//! The geometry math is the pure [`boolean_op`](crate::logic::boolean::boolean_op)
//! solver. This handler only resolves the selection to world-space paths, writes
//! the result element, and deletes the sources unless the caller keeps them. It
//! does all of that in a **single commit**, so the whole operation is one undo
//! item. A boolean is an ordinary geometry edit: the result is a plain element, no
//! special CRDT state (`toile-elements`).

use kurbo::{Affine, BezPath, Ellipse, Rect, Shape};
use loro::LoroMap;

use crate::logic::boolean::{FLATTEN_TOL, boolean_op, is_closed};
use crate::logic::command::{
    BoolOp, ElementCreation, Sources, ToileError, ToileEvent, ToileOutcome,
};
use ambre_core::hash::HashSet;
use ambre_core::id::{Element, Id};

use crate::logic::document::style_keys;
use crate::logic::document::values::{ElementKind, NodeId, ShapeKind};

use super::ToileState;
use super::codec::has_type;
use super::codec::{drawn_path, rotation_of, shape_of, store_corner, store_size};
use super::names::{ElementKey, Fields, Root};
use ambre_core::crdt::CrdtName as _;

impl ToileState {
    /// Combine the selected shape / path elements with `op`. Needs at least
    /// two eligible elements: an unlocked shape or path whose outline is
    /// closed. The others are ignored (`TOILE-FEAT-035`). The result is one new
    /// `shape:path` element carrying the combined geometry.
    ///
    /// The sources combine in paint order, so a subtraction cuts the bottom
    /// one, its subject, and keeps its style. The other combinators keep the
    /// style of the top one, as Figma does (`TOILE-FEAT-034`). The result takes
    /// the place of that source in the paint order and in its group
    /// (`TOILE-FEAT-134`). When `keep` is `Consume` the inputs are deleted in
    /// the same commit. A fully cancelled (empty) result is a rejected no-op.
    pub(super) fn boolean_op(
        &mut self,
        op: BoolOp,
        ids: &[Id<Element>],
        keep: Sources,
        correlate: Option<ambre_bus::Token<ElementCreation>>,
    ) -> ToileOutcome {
        // The eligible sources as world-space paths, in paint order.
        let held = self.under_lock(ids);
        let mut sources: Vec<(usize, Id<Element>, BezPath)> = ids
            .iter()
            .filter(|id| !held.contains(*id))
            .filter_map(|id| {
                let em = self.element_map(id)?;
                let path = element_world_path(&em, self.drawn_box(id, &em)).filter(is_closed)?;
                let node = NodeId::Element(id.clone());
                let rank = self.layers.iter().position(|n| *n == node)?;
                Some((rank, id.clone(), path))
            })
            .collect();
        sources.sort_by_key(|(rank, ..)| *rank);
        sources.dedup_by_key(|(rank, ..)| *rank);
        let kept = match op {
            BoolOp::Subtract => sources.first(),
            BoolOp::Union | BoolOp::Intersect | BoolOp::Exclude => sources.last(),
        };
        let Some((rank, kept, _)) = kept.filter(|_| sources.len() > 1) else {
            return ToileOutcome::display_only(vec![ToileEvent::Error(
                ToileError::BooleanNeedsTwo,
            )]);
        };
        let style = self
            .element_map(kept)
            .map(|em| self.style_read(&em))
            .unwrap_or_default();
        let group = self.enclosing_group(kept);
        let paths: Vec<BezPath> = sources.iter().map(|(.., path)| path.clone()).collect();

        let result = boolean_op(op, &paths, FLATTEN_TOL);
        if result.elements().is_empty() {
            let why = match op {
                BoolOp::Intersect => ToileError::NoOverlap,
                _ => ToileError::BooleanEmpty,
            };
            return ToileOutcome::display_only(vec![ToileEvent::Error(why)]);
        }
        let rect = result.bounding_box();

        // Write the result element. `path` is stored in absolute world coords,
        // exactly as `derive::geom_for` reads it back (the element's rotation is
        // identity here, so no local/world reframe is needed).
        let id = match self.mint_element_id() {
            Ok(id) => id,
            Err(e) => return ToileOutcome::display_only(vec![ToileEvent::Error(e)]),
        };
        if let Some(group) = &group {
            self.store_as_drawn(group);
        }
        let elems = self.doc.get_map(Root::Elements.as_str());
        let Ok(em) = elems
            .insert_container(id.as_str(), LoroMap::new())
            .map(Fields::<ElementKey>::new)
        else {
            return self.err_no_element(&id);
        };
        let _ = em.insert(
            ElementKey::Type,
            ElementKind::Shape(ShapeKind::Path).type_tag(),
        );
        let _ = em.insert(ElementKey::Shape, ShapeKind::Path.tag());
        store_corner(&em, rect.origin());
        store_size(&em, rect.size());
        let _ = em.insert(ElementKey::Rot, 0.0);
        let _ = em.insert(ElementKey::Locked, false);
        let _ = style_keys::write(&em, &style);
        let _ = em.insert(ElementKey::Path, result.to_svg());
        let _ = self
            .doc
            .get_movable_list(Root::Layers.as_str())
            .insert(rank + 1, NodeId::Element(id.clone()).encode().as_str());
        // Before the sources leave, so a group they fill is never empty.
        if let Some(list) = group.as_ref().and_then(|g| self.children_list(g)) {
            let _ = list.push(id.as_str());
        }

        // Consume the sources in the same commit so the op is one undo item.
        if keep == Sources::Consume {
            let consumed: Vec<_> = sources.iter().map(|(_, id, _)| id.clone()).collect();
            self.delete_from_doc(&consumed);
        }
        self.rebuild_caches();
        // The result is a new element, so it joins the frame it lies in. A
        // member of a group stays with its group.
        if group.is_none() {
            self.settle_in_frames(std::slice::from_ref(&id), &HashSet::default());
        }
        self.doc.commit();

        self.emit_with_update(vec![
            ToileEvent::ElementCreated { id, correlate },
            self.viewport_event(),
        ])
    }
}

/// Build the world-space outline of a shape / path element as a [`BezPath`], or
/// `None` when the element is not a shape kind. The local outline per
/// [`ShapeKind`] is transformed by the same rotation-about-center affine the
/// renderer uses (`derive::display_element`).
fn element_world_path(em: &Fields<ElementKey>, bounds: Rect) -> Option<BezPath> {
    if !has_type(em, ElementKind::Shape(ShapeKind::Rect)) {
        return None;
    }
    let kind = shape_of(em);
    let local = match kind {
        ShapeKind::Rect => bounds.to_path(FLATTEN_TOL.get().get()),
        ShapeKind::Ellipse => Ellipse::from_rect(bounds).to_path(FLATTEN_TOL.get().get()),
        ShapeKind::Triangle => crate::ui::hit::triangle_path(bounds),
        ShapeKind::Flow(shape) => shape.outline(bounds),
        ShapeKind::Line => {
            let mut p = BezPath::new();
            p.move_to((bounds.x0, bounds.y0));
            p.line_to((bounds.x1, bounds.y1));
            p
        }
        ShapeKind::Path => drawn_path(em, bounds).unwrap_or_default(),
    };
    // World transform: rotation about the AABB center (derive.rs:122-124).
    let rot = rotation_of(em);
    let center = bounds.center();
    let transform = Affine::translate(center.to_vec2())
        * Affine::rotate(rot.get())
        * Affine::translate(-center.to_vec2());
    Some(transform * local)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "boolean_tests.rs"]
mod tests;
