//! The read accessors and the debug hooks that tests and integrations call.

use ambre_core::Count;
use ambre_core::crdt::CrdtName as _;
#[cfg(test)]
use ambre_core::hash::HashMap;
use ambre_core::id::{Connector, Element, Id};
use kurbo::Rect;
use loro::LoroValue;
#[cfg(all(test, not(target_arch = "wasm32")))]
use loro::VersionVector;

use super::{BoardWalks, Root, ToileState};
use crate::logic::document::values::{ElementStyle, NodeId};

impl ToileState {
    // -- test / integration accessors -----------------------------------------

    /// Number of elements currently in the CRDT. Test helper.
    pub fn element_count(&self) -> ambre_core::Count<ambre_core::Elements> {
        ambre_core::Count::<ambre_core::Elements>::of(self.bounds.len())
    }

    /// How many times the whole element map has been resolved. Test helper.
    pub fn board_walks(&self) -> Count<BoardWalks> {
        self.board_walks.get()
    }

    /// Every derived cache, in an order that does not depend on how it was
    /// filled: bounds, leaves, both membership maps and the paint order. Two
    /// states whose caches agree print the same text. Test helper.
    #[cfg(test)]
    pub(crate) fn debug_caches(&self) -> String {
        fn sorted<K: Ord + std::fmt::Debug, V: std::fmt::Debug>(
            it: impl Iterator<Item = (K, V)>,
        ) -> Vec<String> {
            let mut v: Vec<(K, V)> = it.collect();
            v.sort_by(|a, b| a.0.cmp(&b.0));
            v.into_iter().map(|(k, v)| format!("{k:?}={v:?}")).collect()
        }
        let lists = |m: &HashMap<Id<Element>, Vec<Id<Element>>>| {
            sorted(m.iter().map(|(k, v)| {
                let mut v = v.clone();
                v.sort();
                (k.clone(), v)
            }))
        };
        let mut leaves: Vec<Id<Element>> = self.index.ids().collect();
        leaves.sort();
        format!(
            "bounds {:?}\noutlines {:?}\npictures {:?}\nleaves {leaves:?}\nparents {:?}\nmembers {:?}\nlayers {:?}\nrules {:?}\nsolved {:?}",
            sorted(self.bounds.iter().map(|(k, r)| (k.clone(), *r))),
            sorted(self.outlines.iter().map(|(k, o)| (k.clone(), *o))),
            sorted(self.pictures.iter().map(|(k, h)| (k.clone(), h.clone()))),
            lists(&self.parents),
            lists(&self.members),
            self.layers,
            sorted(self.rules.iter().map(|(k, r)| (k.clone(), *r))),
            sorted(self.solved.iter().map(|(k, r)| (k.clone(), *r))),
        )
    }

    /// The history this board holds, as a version vector. Test helper.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn history(&self) -> VersionVector {
        self.doc.oplog_vv()
    }

    /// How many times a call walked every leaf of the spatial index. Test helper.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn index_walks(&self) -> usize {
        self.index.walks()
    }

    /// Materialized paint order. Test helper.
    pub fn layer_order(&self) -> &[NodeId] {
        &self.layers
    }

    /// Derived world AABB of an element. Test helper.
    pub fn bounds_of(&self, id: &Id<Element>) -> Option<Rect> {
        self.bounds.get(id).copied()
    }

    /// The style of an element, or the default for one the board lacks.
    /// Test helper.
    pub fn style_of(&self, id: &Id<Element>) -> ElementStyle {
        self.element_map(id)
            .map(|em| self.style_read(&em))
            .unwrap_or_default()
    }

    /// Membership of a frame / group, in `children` order. Test helper.
    pub fn membership_of(&self, id: &Id<Element>) -> Vec<Id<Element>> {
        self.children_of(id)
    }

    /// The culled, z-ordered `DisplayViewport` for the current viewport. Test
    /// helper (the production path returns it inside a `ToileEvent`).
    pub fn debug_viewport(&self) -> crate::logic::command::DisplayViewport {
        self.derive_viewport()
    }

    /// Overwrite one raw string field of an element's map, behind the engine's
    /// back. Test helper: it exists to forge the state a newer or broken peer
    /// could merge into us, which no command of ours can produce. Its one
    /// caller, `convergence_tests`, is host-only, so the helper is too.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn debug_set_element_field(
        &mut self,
        id: &Id<Element>,
        key: super::ElementKey,
        value: &str,
    ) {
        if let Some(em) = self.element_map(id) {
            let _ = em.insert(key, value);
        }
        self.doc.commit();
    }

    /// The raw strings of the `layers` list, decode-or-not. Test helper: the
    /// only way to assert an entry this build cannot decode survives a delete
    /// (`TOILE-129`).
    pub fn debug_raw_layers(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let LoroValue::List(cur) = self
            .doc
            .get_movable_list(Root::Layers.as_str())
            .get_deep_value()
        {
            for v in cur.iter() {
                if let LoroValue::String(s) = v {
                    out.push(s.as_str().to_owned());
                }
            }
        }
        out
    }

    /// Push one raw string onto the `layers` list, decode-or-not. Test helper:
    /// it forges an entry a future version wrote and this build cannot read
    /// (`TOILE-129`).
    pub fn debug_push_layer_raw(&mut self, s: &str) {
        let _ = self.doc.get_movable_list(Root::Layers.as_str()).push(s);
        self.rematerialize_layers();
    }

    /// Remove one node's entry from the `layers` list, leaving the node in the
    /// document. Test helper: it forges the concurrent drop `TOILE-058` names, a
    /// state no command of ours can produce.
    pub fn debug_remove_layer_entry(&mut self, node: &NodeId) {
        let list = self.doc.get_movable_list(Root::Layers.as_str());
        if let LoroValue::List(cur) = list.get_deep_value() {
            for (i, v) in cur.iter().enumerate() {
                if let LoroValue::String(s) = v
                    && NodeId::decode(s).as_ref().is_some_and(|n| n == node)
                {
                    let _ = list.delete(i, 1);
                    break;
                }
            }
        }
        self.rematerialize_layers();
    }

    /// Connector ids currently in the CRDT, sorted. Test helper.
    pub fn connector_ids(&self) -> Vec<Id<Connector>> {
        let mut ids = Vec::new();
        if let LoroValue::Map(m) = self.doc.get_map(Root::Connectors.as_str()).get_deep_value() {
            ids.extend(m.keys().map(|k| Id::<Connector>::from_text(k.clone())));
        }
        ids.sort_unstable();
        ids
    }
}
