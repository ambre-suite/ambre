//! Clipboard copy / paste / duplicate for [`ToileState`](super::ToileState)
//! Split out of `state/mod.rs`. A selection is snapshotted into an
//! id-free [`ClipboardPayload`] (subtrees, slot-referenced connectors and
//! membership) and rematerialized with fresh ids.

use ambre_core::Payload;
use ambre_core::crdt::CrdtName;
use ambre_core::hash::{HashMap, HashSet};
use ambre_core::index::{IdxVec, Pos};

use kurbo::{Rect, Vec2};
use loro::{LoroMap, LoroMovableList, LoroText, LoroValue};

use crate::ToileError;
use crate::logic::command::{
    ClipBytes, ClipConnector, ClipElement, ClipMembership, ClipSlot, ClipValue, ClipboardPayload,
    ToileEvent, ToileOutcome,
};
use crate::logic::interop::Limits;
use ambre_core::id::{Connector, Element, Id};

use crate::logic::document::chart::{ChartMap, ChartRecord};
use crate::logic::document::layout_keys;
use crate::logic::document::values::{ElementKind, NodeId};

use super::ToileState;
use super::codec::{
    body_of, capture_scalars, clip_style, has_type, kind_of, map_str, write_clip_fields,
};
use super::names::{ConnectorKey, ElementKey, FieldValues, Fields, Root, entry_in};
use crate::message::ChartContent;

/// What a copy carries beside the fields of an element.
const NOT_FIELDS: [ElementKey; 5] = [
    ElementKey::Notes,
    ElementKey::Style,
    ElementKey::SeriesIn,
    ElementKey::Solid,
    ElementKey::Description,
];

/// The layout rule of a frame, whole under one word (`TOILE-FEAT-131`).
fn clip_layout(em: &Fields<ElementKey>) -> Option<(ElementKey, ClipValue)> {
    let rule = postcard::to_allocvec(&layout_keys::read(em)?).ok()?;
    let rule = ClipValue::Bin(Payload::<ClipBytes>::new(rule));
    Some((ElementKey::Autolayout, rule))
}

/// Give a pasted frame the layout rule it was copied with (`TOILE-FEAT-131`).
fn write_clip_layout(em: &Fields<ElementKey>, clip: &ClipElement) {
    let rule = clip.fields.iter().find_map(|(key, value)| match value {
        ClipValue::Bin(bytes) if *key == ElementKey::Autolayout => {
            postcard::from_bytes(bytes.as_bytes()).ok()
        }
        _ => None,
    });
    if rule.is_some() && kind_of(em) == ElementKind::Frame {
        let _ = layout_keys::write(em, rule.as_ref());
    }
}

impl ToileState {
    /// Copy + paste fused into a single undo item, offset by `delta`.
    pub(super) fn duplicate_elements(&mut self, ids: &[Id<Element>], delta: Vec2) -> ToileOutcome {
        let (payload, originals) = self.build_clipboard(ids);
        self.insert_clipboard(&payload, delta, &originals)
    }

    /// The delete half of a cut: remove what the copy of `ids` took
    /// (`TOILE-330`). A frame leaves with its members, where a delete keeps
    /// them. A locked element stays, and so does a group that holds one, as
    /// under a delete (`TOILE-033`). One undo item.
    pub(super) fn cut_elements(&mut self, ids: &[Id<Element>]) -> ToileOutcome {
        let mut taken = Vec::new();
        let mut seen = HashSet::default();
        // An id the board does not hold stays listed: the delete answers it.
        let mut pending = ids.to_vec();
        while let Some(id) = pending.pop() {
            if !seen.insert(id.clone()) || self.holds_a_lock(&id) {
                continue;
            }
            pending.extend(self.carried_members(&id));
            taken.push(id);
        }
        self.delete_elements(&taken)
    }

    /// Snapshot a selection and its content into an id-free [`ClipboardPayload`].
    /// Elements are captured in z-order and referenced by slot; connectors survive
    /// only when both endpoints are captured; group / frame membership is remapped
    /// to slots. The second half names the element each slot copies: the
    /// payload crosses boards, so it holds no id.
    pub(super) fn build_clipboard(
        &self,
        ids: &[Id<Element>],
    ) -> (ClipboardPayload, Vec<Id<Element>>) {
        // A copied group and a copied frame carry their members, at any depth.
        let mut set: HashSet<Id<Element>> = HashSet::default();
        for id in ids {
            self.collect_content(id, &mut set);
        }
        // Stable slot order = z-order. Each arrow of the board notes how many
        // captured elements paint below it, so a paste keeps its place.
        let mut order: Vec<Id<Element>> = Vec::with_capacity(set.len());
        let mut arrows: Vec<(&Id<Connector>, Pos<ClipSlot>)> = Vec::new();
        for node in &self.layers {
            match node {
                NodeId::Element(e) if set.remove(e) => order.push(e.clone()),
                NodeId::Element(_) => {}
                NodeId::Connector(c) => arrows.push((c, Pos::from_usize(order.len()))),
            }
        }
        // A captured node the order omits paints last, by id (`TOILE-121`).
        let mut omitted: Vec<Id<Element>> = set.into_iter().collect();
        omitted.sort_unstable();
        order.extend(omitted);
        let slot_of: HashMap<Id<Element>, Pos<ClipSlot>> = order
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, id)| (id, Pos::<ClipSlot>::from_usize(i)))
            .collect();

        let mut elements = Vec::with_capacity(order.len());
        let mut membership = Vec::new();
        let mut origin: Option<Rect> = None;
        for (slot, id) in order.iter().enumerate() {
            let slot = Pos::<ClipSlot>::from_usize(slot);
            // `notes` reads as a plain string through the deep value. Writing
            // it back as one makes a frame whose notes are a scalar register,
            // so it is skipped here and carried beside the fields
            // (`TOILE-137`).
            let em = self.element_map(id);
            let mut fields = match em.as_ref().map(|em| em.map().get_deep_value()) {
                Some(LoroValue::Map(f)) => {
                    let f = FieldValues::<ElementKey>::new(&f);
                    capture_scalars(f, ElementKey::ALL, &NOT_FIELDS)
                }
                _ => Vec::new(),
            };
            // A member of a laid-out frame travels from where it is drawn.
            if let Some(drawn) = self.solved.get(id) {
                for (key, value) in &mut fields {
                    match key {
                        ElementKey::X => *value = ClipValue::F64(drawn.x0),
                        ElementKey::Y => *value = ClipValue::F64(drawn.y0),
                        _ => {}
                    }
                }
            }
            fields.extend(em.as_ref().map(clip_style));
            fields.extend(em.as_ref().and_then(clip_layout));
            // The deep value of a body is its letters alone. One that sets
            // looks travels whole (`TOILE-UI-505`).
            if let Some(body) = em.as_ref().and_then(body_of).filter(|b| !b.is_plain())
                && let Some((_, value)) = fields.iter_mut().find(|(k, _)| *k == ElementKey::Body)
            {
                *value = ClipValue::Body(body);
            }
            // A copied frame carries its notes, empty when it holds none.
            let notes = self
                .frame(id)
                .map(|frame| self.notes(&frame).unwrap_or_default());
            let chart = em.as_ref().filter(|em| has_type(em, ElementKind::Chart));
            let chart = chart.map(|em| Box::new(ChartRecord::read(em).content()));
            elements.push(ClipElement {
                fields,
                notes,
                chart,
            });
            // Group / frame membership -> child slots (captured children only).
            let child_slots: Vec<Pos<ClipSlot>> = self
                .children_of(id)
                .iter()
                .filter_map(|c| slot_of.get(c).copied())
                .collect();
            if !child_slots.is_empty() {
                membership.push(ClipMembership {
                    parent_slot: slot,
                    child_slots,
                });
            }
            if let Some(r) = self.bounds.get(id) {
                origin = Some(match origin {
                    Some(u) => u.union(*r),
                    None => *r,
                });
            }
        }

        // Connectors whose BOTH endpoints are captured, back to front: a
        // half-copied connector would dangle, so it is dropped.
        let conns = self.doc.get_map(Root::Connectors.as_str());
        let mut connectors = Vec::new();
        for (id, under) in arrows {
            let Some(cm) = entry_in::<ConnectorKey>(&conns, id) else {
                continue;
            };
            let LoroValue::Map(f) = cm.map().get_deep_value() else {
                continue;
            };
            let f = FieldValues::<ConnectorKey>::new(&f);
            let slot =
                |key| map_str(f, key).and_then(|id| slot_of.get(&Id::<Element>::from_text(id)));
            if let (Some(&from_slot), Some(&to_slot)) =
                (slot(ConnectorKey::From), slot(ConnectorKey::To))
            {
                let mut fields = capture_scalars(
                    f,
                    ConnectorKey::ALL,
                    &[ConnectorKey::From, ConnectorKey::To, ConnectorKey::Style],
                );
                fields.push(clip_style(&cm));
                connectors.push(ClipConnector {
                    under,
                    from_slot,
                    to_slot,
                    fields,
                });
            }
        }

        let payload = ClipboardPayload {
            elements,
            connectors,
            membership,
            origin: origin.unwrap_or_default(),
            // A duplicate stays on its board, and a copy adds them.
            pictures: Vec::new(),
        };
        (payload, order)
    }

    /// Any page can write the private type. A paste is held to the count one
    /// import creates at most, and refused whole past it (`UI-THREAD-082`,
    /// audit `W412`).
    pub(super) fn paste_too_large(payload: &ClipboardPayload) -> Option<ToileOutcome> {
        let items = payload
            .elements
            .len()
            .saturating_add(payload.connectors.len());
        (ambre_core::Count::<ambre_core::Elements>::of(items) > Limits::default().max_elements)
            .then(|| ToileOutcome::display_only(vec![ToileEvent::Error(ToileError::PasteTooLarge)]))
    }

    /// Materialize a clipboard payload with fresh ids, offset by `offset`, pushed
    /// above the current top of the z-order. One `doc.commit()` -> one undo item.
    /// `originals` names what each slot copies, for a duplicate alone.
    pub(super) fn insert_clipboard(
        &mut self,
        payload: &ClipboardPayload,
        offset: Vec2,
        originals: &[Id<Element>],
    ) -> ToileOutcome {
        if payload.elements.is_empty() {
            return ToileOutcome::display_only(Vec::new());
        }
        if let Some(refused) = Self::paste_too_large(payload) {
            return refused;
        }
        // Mint every fresh id up front so membership / connectors can remap slots
        // to new ids before anything is written. A session out of fresh ids
        // thus refuses the whole paste, and writes nothing.
        let new_ids: IdxVec<ClipSlot, Id<Element>> = match (0..payload.elements.len())
            .map(|_| self.mint_element_id())
            .collect()
        {
            Ok(ids) => ids,
            Err(e) => return ToileOutcome::display_only(vec![ToileEvent::Error(e)]),
        };
        let new_conns: Vec<Id<Connector>> = match (0..payload.connectors.len())
            .map(|_| self.mint_connector_id())
            .collect()
        {
            Ok(ids) => ids,
            Err(e) => return ToileOutcome::display_only(vec![ToileEvent::Error(e)]),
        };

        let elems = self.doc.get_map(Root::Elements.as_str());
        let layers = self.doc.get_movable_list(Root::Layers.as_str());
        let mut created = Vec::with_capacity(new_ids.len().to_usize());
        let mut arrows = new_conns.iter().zip(&payload.connectors).peekable();
        // `new_ids` and `new_conns` are minted one per payload entry. A slot
        // the payload names past them is a malformed paste, and it is skipped.
        for ((slot, id), clip) in new_ids.iter_enumerated().zip(&payload.elements) {
            // An arrow enters the order right below the element it was under
            // (`TOILE-331`).
            while let Some((arrow, clip)) = arrows.next_if(|(_, clip)| clip.under <= slot) {
                self.insert_clip_connector(arrow, clip, &new_ids);
            }
            let Ok(em) = elems
                .insert_container(id.as_str(), LoroMap::new())
                .map(Fields::<ElementKey>::new)
            else {
                continue;
            };
            // A key the schema does not name was skipped when the payload was
            // read, like a dangling slot.
            let fields = clip
                .fields
                .iter()
                .filter(|(key, _)| *key != ElementKey::Autolayout)
                .map(|(key, value)| (*key, value));
            write_clip_fields(&em, fields, offset);
            write_clip_layout(&em, clip);
            // A copy is a birth: a kind that carries a body is born with one,
            // even when the copied map held none (`TOILE-313`).
            if kind_of(&em).carries_body() && em.get(ElementKey::Body).is_none() {
                let _ = em.insert_container(ElementKey::Body, LoroText::new());
            }
            if kind_of(&em) == ElementKind::Chart {
                let empty = ChartContent::default();
                let chart = clip.chart.as_deref().unwrap_or(&empty);
                let _ = ChartMap::create(&em, chart, || self.mint_chart_line());
            }
            // A frame is born with its two containers, here as at every other
            // birth. The membership list makes the copy a frame an element can
            // be added to (`TOILE-138`). The notes text is the container every
            // peer must see before anyone edits it (`TOILE-137`, `TOILE-051`).
            if let Some(notes) = &clip.notes {
                let _ = em.insert_container(ElementKey::Children, LoroMovableList::new());
                if let Ok(text) = em.insert_container(ElementKey::Notes, LoroText::new())
                    && !notes.is_empty()
                {
                    let _ = text.insert(0, notes);
                }
            }
            let _ = layers.push(NodeId::Element(id.clone()).encode().as_str());
            created.push(id.clone());
        }
        // Rebuild each group / frame `children` list with the remapped ids.
        for m in &payload.membership {
            if let Some(parent) = new_ids.get(m.parent_slot)
                && let Some(em) = self.element_map(parent)
                && let Ok(children) =
                    em.insert_container(ElementKey::Children, LoroMovableList::new())
            {
                for child in m.child_slots.iter().filter_map(|&cs| new_ids.get(cs)) {
                    let _ = children.push(child.as_str());
                }
                // A copy lists each member above its frame. A crafted payload
                // may not (`TOILE-014`).
                if m.child_slots.iter().any(|slot| *slot < m.parent_slot)
                    && kind_of(&em) == ElementKind::Frame
                {
                    self.enforce_frame_zorder(parent);
                }
            }
        }
        for (arrow, clip) in arrows {
            self.insert_clip_connector(arrow, clip, &new_ids);
        }
        self.seed_clip_pictures(&payload.pictures);
        self.rebuild_caches();
        // What the paste brought joins the frame it lands in, like a drop.
        // A pasted member keeps the container it came with.
        let roots: Vec<Id<Element>> = created
            .iter()
            .filter(|id| self.holder_of(id).is_none())
            .cloned()
            .collect();
        self.settle_in_frames(&roots, &created.iter().cloned().collect());
        let before = self.slide_order();
        self.order_copies(originals, new_ids.as_slice());
        self.doc.commit();

        let mut display: Vec<ToileEvent> = created
            .into_iter()
            .map(|id| ToileEvent::ElementCreated {
                id,
                correlate: None,
            })
            .collect();
        display.push(ToileEvent::Copied(roots));
        display.push(self.viewport_event());
        display.push(self.undo_state_event());
        display.extend(self.deck_change(&before));
        self.emit_with_update(display)
    }

    /// Write the copy of an arrow on top of the order, between the copies of
    /// its two ends. Anchors, path and caps are kept.
    fn insert_clip_connector(
        &self,
        id: &Id<Connector>,
        clip: &ClipConnector,
        new_ids: &IdxVec<ClipSlot, Id<Element>>,
    ) {
        let (Some(from), Some(to)) = (new_ids.get(clip.from_slot), new_ids.get(clip.to_slot))
        else {
            return;
        };
        let conns = self.doc.get_map(Root::Connectors.as_str());
        let Ok(cm) = conns
            .insert_container(id.as_str(), LoroMap::new())
            .map(Fields::<ConnectorKey>::new)
        else {
            return;
        };
        let fields = clip.fields.iter().map(|(key, value)| (*key, value));
        write_clip_fields(&cm, fields, Vec2::ZERO);
        let _ = cm.insert(ConnectorKey::From, from.as_str());
        let _ = cm.insert(ConnectorKey::To, to.as_str());
        let layers = self.doc.get_movable_list(Root::Layers.as_str());
        let _ = layers.push(NodeId::Connector(id.clone()).encode().as_str());
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;
