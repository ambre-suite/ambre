//! Adding a slide to the show of a [`ToileState`](super::ToileState)
//! (`toile-presentation`).

use ambre_bus::Token;
use ambre_core::hash::HashSet;
use ambre_core::id::{Element, Frame, Id};
use kurbo::{Point, Rect};
use loro::LoroValue;

use super::ToileState;
use super::codec::{locked, stored_rect};
use super::names::Root;
use crate::logic::command::{InitContent, ToileEvent, ToileOutcome};
use crate::logic::document::values::{ElementKind, NodeId};
use crate::message::{ElementCreation, FIRST_SLIDE, FrameArea, SlideFormat, slide_beside};
use ambre_core::crdt::CrdtName as _;

impl ToileState {
    /// Add an empty slide after the current one, as one undo item. The current
    /// slide is the frame that holds `near`, `near` itself when it is a frame,
    /// and else the last slide of the show. The first slide of a board is
    /// centred on `at`.
    pub(super) fn add_slide(
        &mut self,
        near: Option<&Id<Element>>,
        at: Point,
        format: SlideFormat,
    ) -> ToileOutcome {
        let shown = self.show_order();
        let current = near
            .and_then(|id| self.slide_of(id))
            .or_else(|| shown.last().cloned());
        let beside = current.as_ref().and_then(|frame| {
            let id = Id::<Element>::from(frame.clone());
            let size = stored_rect(&self.element_map(&id)?).size();
            Some((*self.bounds.get(&id)?, format.size(size)))
        });
        let (corner, size) = match beside {
            Some((bounds, size)) => (
                slide_beside(bounds, size, self.bounds.values().copied()),
                size,
            ),
            None => {
                let size = format.size(FIRST_SLIDE);
                (Rect::from_center_size(at, size).origin(), size)
            }
        };
        let id = match self.create_element_inner(
            ElementKind::Frame,
            corner,
            size,
            InitContent::None,
            None,
        ) {
            Ok(id) => id,
            Err(e) => return ToileOutcome::display_only(vec![ToileEvent::Error(e)]),
        };
        let before = self.slide_order();
        if let Some(frame) = self.frame(&id) {
            self.order_slide(&shown, current.as_ref(), &frame);
        }
        self.doc.commit();
        let mut events = vec![ToileEvent::SlideAdded(id), self.viewport_event()];
        events.extend(self.deck_change(&before));
        self.emit_with_update(events)
    }

    /// Create the frame of the frame tool, as one undo item. It lies under all
    /// the board holds, so it hides nothing. It takes each element that lies
    /// wholly inside it and that no container holds. It plays last in a written
    /// order, and a board with none gets none.
    pub(super) fn draw_frame(
        &mut self,
        area: FrameArea,
        correlate: Option<Token<ElementCreation>>,
    ) -> ToileOutcome {
        let last = self.show_order().pop().and_then(|frame| {
            let em = self.element_map(&Id::<Element>::from(frame))?;
            Some(stored_rect(&em).size())
        });
        let rect = area.rect(last);
        let id = match self.create_element_inner(
            ElementKind::Frame,
            rect.origin(),
            rect.size(),
            InitContent::None,
            None,
        ) {
            Ok(id) => id,
            Err(e) => return ToileOutcome::display_only(vec![ToileEvent::Error(e)]),
        };
        self.send_new_to_back();
        self.settle_in_frames(std::slice::from_ref(&id), &HashSet::default());
        self.fill_drawn_frame(&id);
        let before = self.slide_order();
        if !before.is_empty() {
            let _ = self.order_list().push(id.as_str());
        }
        self.doc.commit();
        self.rematerialize_layers();
        let mut events = vec![
            ToileEvent::ElementCreated { id, correlate },
            self.viewport_event(),
        ];
        events.extend(self.deck_change(&before));
        self.emit_with_update(events)
    }

    /// Move the element just created, the last of the paint order, below all
    /// the others, without committing.
    fn send_new_to_back(&self) {
        let list = self.doc.get_movable_list(Root::Layers.as_str());
        if let Some(last) = list.len().checked_sub(1) {
            let _ = list.mov(last, 0);
        }
    }

    /// Put in `frame`, just drawn, each element that lies wholly inside it and
    /// that no container holds, without committing. A locked one stays out.
    fn fill_drawn_frame(&mut self, frame: &Id<Element>) {
        let Some(bounds) = self.bounds.get(frame).copied() else {
            return;
        };
        let inside: Vec<Id<Element>> = self
            .layer_order()
            .iter()
            .filter_map(|node| match node {
                NodeId::Element(id) => Some(id),
                NodeId::Connector(_) => None,
            })
            .filter(|id| *id != frame && self.holder_of(id).is_none())
            .filter(|id| {
                self.bounds
                    .get(id)
                    .is_some_and(|b| bounds.contains_rect(*b))
                    && self.element_map(id).is_some_and(|em| !locked(&em))
            })
            .cloned()
            .collect();
        self.frame_children_inner(frame, &inside, &[]);
    }

    /// The frames among `ids`, top to bottom by the top edge, then left to
    /// right: the order a page is read in.
    pub(super) fn reading_order<'a>(
        &self,
        ids: impl Iterator<Item = &'a Id<Element>>,
    ) -> Vec<Id<Frame>> {
        let mut frames: Vec<(Rect, Id<Frame>)> = ids
            .filter_map(|id| Some((self.element_rect(id)?, self.frame(id)?)))
            .collect();
        // `total_cmp` keeps a stored NaN from breaking the sort.
        frames.sort_by(|(a, _), (b, _)| a.y0.total_cmp(&b.y0).then(a.x0.total_cmp(&b.x0)));
        frames.into_iter().map(|(_, frame)| frame).collect()
    }

    /// Give the frames among `copies` their place in a written order, without
    /// committing. `originals` names what each one copies, for a duplicate:
    /// the copy of a slide plays right after it. A paste names none, and its
    /// frames play last. A board with no written order gets none.
    pub(super) fn order_copies(&self, originals: &[Id<Element>], copies: &[Id<Element>]) {
        let list = self.order_list();
        let LoroValue::List(written) = list.get_deep_value() else {
            return;
        };
        if written.is_empty() {
            return;
        }
        if originals.is_empty() {
            for frame in self.reading_order(copies.iter()) {
                let _ = list.push(frame.as_str());
            }
            return;
        }
        let frames: Vec<_> = originals
            .iter()
            .zip(copies)
            .filter(|(_, copy)| self.frame(copy).is_some())
            .collect();
        // From the end, so each rank still names the slide it was read at.
        for (rank, slide) in written.iter().enumerate().rev() {
            let LoroValue::String(slide) = slide else {
                continue;
            };
            if let Some((_, copy)) = frames.iter().find(|(id, _)| id.as_str() == slide.as_str()) {
                let _ = list.insert(rank + 1, copy.as_str());
            }
        }
    }

    /// The frame `id` is, or the nearest one that holds it.
    fn slide_of(&self, id: &Id<Element>) -> Option<Id<Frame>> {
        // A peer can write a container into itself, so each is met once.
        let mut met = HashSet::default();
        let mut next = Some(id.clone());
        while let Some(id) = next {
            if let Some(frame) = self.frame(&id) {
                return Some(frame);
            }
            next = self.holder_of(&id);
            if !met.insert(id) {
                break;
            }
        }
        None
    }

    /// Put `frame` right after `current` in the show, without committing.
    /// `shown` is the show before it. A board with no written order gets one
    /// only when the reading order would play the slide elsewhere.
    fn order_slide(&self, shown: &[Id<Frame>], current: Option<&Id<Frame>>, frame: &Id<Frame>) {
        let list = self.order_list();
        let LoroValue::List(written) = list.get_deep_value() else {
            return;
        };
        let after = |id: &str| current.is_some_and(|c| c.as_str() == id);
        if written.is_empty() {
            let show = self.show_order();
            let at = show.iter().position(|f| f == frame);
            let previous = at.and_then(|at| show.get(at.checked_sub(1)?));
            if previous == current {
                return;
            }
            for id in shown {
                let _ = list.push(id.as_str());
                if after(id.as_str()) {
                    let _ = list.push(frame.as_str());
                }
            }
            return;
        }
        // The raw list, since a peer can leave an entry the order skips.
        let place = written
            .iter()
            .position(|v| matches!(v, LoroValue::String(id) if after(id)))
            .map_or(written.len(), |at| at + 1);
        let _ = list.insert(place, frame.as_str());
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "slides_tests.rs"]
mod tests;
