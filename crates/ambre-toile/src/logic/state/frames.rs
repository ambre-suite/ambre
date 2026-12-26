//! Frame membership for [`ToileState`](super::ToileState): the children of a
//! frame, its name and its place in the paint order.

use ambre_core::Count;
use ambre_core::crdt::CrdtName as _;
use ambre_core::hash::HashSet;
use ambre_core::id::{Element, Id};
use loro::LoroValue;

use super::ToileState;
use super::codec::{has_type, str_of};
use super::names::{ElementKey, Root};
use crate::logic::command::{ToileError, ToileEvent, ToileOutcome};
use crate::logic::document::values::{ElementKind, NodeId};
use crate::message::{Elements, FRAME_NAME_MAX};

impl ToileState {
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

        // Its members lie where the solve put them, and a new one where it is
        // stored: they agree first.
        if !add.is_empty() {
            self.store_as_drawn(frame);
        }
        let mut changed = false;
        let mut ungrouped = false;
        // Remove first, so a same-id remove+add re-appends at the end. Every
        // entry goes: two concurrent adds leave one id on the list twice.
        for id in remove {
            self.store_as_drawn(id);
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
                ungrouped = true;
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
        if ungrouped {
            self.prune_empty_groups();
        }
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
        for id in ids {
            self.store_as_drawn(id);
        }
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
}

impl ToileState {
    /// Clamp the content of `frame` to paint after (above) the frame in
    /// `layers`. What sits below the frame is lifted right above it, in the
    /// order it had (`TOILE-348`). Each child rises with all it holds, and
    /// with its arrows: one left below would end under the frame. The caller
    /// commits, so the reordering joins its batch, and rematerializes `layers`.
    /// The raw list already holds the caller's uncommitted writes.
    ///
    /// Indices are read from the raw list, never from the materialized order.
    /// Concurrent rewrites leave duplicate and unreadable entries the
    /// materialized order drops, so its indices name other raw slots.
    pub(super) fn enforce_frame_zorder(&self, frame: &Id<Element>) {
        let mut content = HashSet::default();
        for child in self.children_of(frame) {
            self.collect_content(&child, &mut content);
        }
        content.remove(frame);
        let list = self.doc.get_movable_list(Root::Layers.as_str());
        let LoroValue::List(raw) = list.get_deep_value() else {
            return;
        };
        // The frame paints at its first entry; an entry before it paints
        // below it.
        let mut below = Vec::new();
        let mut at = None;
        for (i, v) in raw.iter().enumerate() {
            let LoroValue::String(s) = v else {
                continue;
            };
            match NodeId::decode(s) {
                Some(NodeId::Element(e)) if &e == frame => {
                    at = Some(i);
                    break;
                }
                Some(node) => below.push((i, node)),
                None => {}
            }
        }
        let Some(at) = at else {
            return;
        };
        let lifted: HashSet<Id<Element>> = below
            .iter()
            .filter_map(|(_, node)| match node {
                NodeId::Element(e) if content.contains(e) => Some(e.clone()),
                _ => None,
            })
            .collect();
        if lifted.is_empty() {
            return;
        }
        let wires = self.wires();
        below.retain(|(_, node)| match node {
            NodeId::Element(e) => lifted.contains(e),
            NodeId::Connector(c) => wires
                .get(c)
                .is_some_and(|w| lifted.contains(&w.conn.from) || lifted.contains(&w.conn.to)),
        });
        // The highest goes first. Each one lands right above the frame, so
        // below those already lifted, and takes the frame one place down.
        for ((from, _), to) in below.iter().rev().zip((0..=at).rev()) {
            if list.mov(*from, to).is_err() {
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
}
