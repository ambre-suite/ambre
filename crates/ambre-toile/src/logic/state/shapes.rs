//! The shape the user draws with the shape tool.

use super::*;
use crate::ToileOutcome;
use crate::message::{
    DrawnArea, DrawnShape, ElementCreation, ElementKind, InitContent, LookEdit, ToileEvent,
};
use ambre_bus::Token;
use ambre_core::hash::HashSet;

impl ToileState {
    /// Create the shape the user drew, its corner and its turn included, as one
    /// undo item.
    pub(super) fn draw_shape(
        &mut self,
        shape: DrawnShape,
        area: DrawnArea,
        correlate: Option<Token<ElementCreation>>,
    ) -> ToileOutcome {
        let id = match self.create_element_inner(
            ElementKind::Shape(shape.kind()),
            area.rect.origin(),
            area.rect.size(),
            InitContent::None,
            None,
        ) {
            Ok(id) => id,
            Err(e) => return ToileOutcome::display_only(vec![ToileEvent::Error(e)]),
        };
        if let Some(corner) = shape.corner() {
            self.restyle_merge_inner(std::slice::from_ref(&id), &[LookEdit::Corner(corner)]);
        }
        if area.turn != ambre_core::Radians::ZERO {
            self.turn_inner(&id, area.turn);
        }
        self.settle_in_frames(std::slice::from_ref(&id), &HashSet::default());
        self.doc.commit();
        self.emit_with_update(vec![
            ToileEvent::ElementCreated { id, correlate },
            self.viewport_event(),
        ])
    }
}
