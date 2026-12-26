//! The one field a control of the panel or of the selection bar changes
//! (`CHROME-687`). The Logic thread lays it over the state it holds, so an
//! older value the surface showed is never written back.

use ambre_core::{Board, Bounded, Opacity, Px, Radians, Rgba, StoredBoard};

use super::ElementStyle;

/// One field of the look of an element or of an arrow. The look of a text is
/// a [`TextEdit`](super::TextEdit).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LookEdit {
    /// Fill colour (`None` == no fill).
    Fill(Option<Rgba>),
    /// Stroke colour (`None` == no stroke).
    Stroke(Option<Rgba>),
    /// Stroke width, floored at zero.
    StrokeWidth(Px<StoredBoard>),
    /// Opacity.
    Opacity(Bounded<Opacity>),
    /// The corner radius of a rectangle or a sticky, floored at zero
    /// (`CHROME-335`).
    Corner(Px<StoredBoard>),
}

impl LookEdit {
    /// Overwrite exactly the one field this edit carries, and leave every
    /// other attribute of `style` as it is.
    pub fn apply_to(self, style: &mut ElementStyle) {
        match self {
            Self::Fill(c) => style.fill = c,
            Self::Stroke(c) => style.stroke = c,
            Self::StrokeWidth(w) => style.stroke_w = w.max(Px::<StoredBoard>::ZERO),
            Self::Opacity(o) => style.opacity = o,
            Self::Corner(r) => style.corner = r.max(Px::<StoredBoard>::ZERO),
        }
    }

    /// Add this edit to those that wait for one command. It replaces an edit
    /// of the same field, as each step of a drag does, and no other.
    pub fn wait_in(self, waiting: &mut Vec<Self>) {
        let field = std::mem::discriminant(&self);
        waiting.retain(|w| std::mem::discriminant(w) != field);
        waiting.push(self);
    }

    /// The edits that write the fields of `style`, its corners aside.
    #[cfg(test)]
    pub(crate) fn all_of(style: &ElementStyle) -> Vec<Self> {
        vec![
            Self::Fill(style.fill),
            Self::Stroke(style.stroke),
            Self::StrokeWidth(style.stroke_w),
            Self::Opacity(style.opacity),
        ]
    }
}

/// One field of the place of a shape, with the value the user wrote. The box
/// is the one before the rotation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlaceField {
    /// The left edge. The width stays.
    X(Px<Board>),
    /// The top edge. The height stays.
    Y(Px<Board>),
    /// The width, from the left edge.
    Width(Px<Board>),
    /// The height, from the top edge.
    Height(Px<Board>),
    /// The rotation about the centre.
    Rotation(Radians),
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "panel_edit_tests.rs"]
mod tests;
