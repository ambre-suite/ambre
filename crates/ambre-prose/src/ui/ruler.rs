//! The ruler's state, published to the chrome
//! (`features/ambre-spec-prose-ruler.md section 3`).
//!
//! The ruler is a DOM element fixed above the page. This view knows where the
//! page column sits and which block holds the caret. It publishes a
//! [`RulerState`], and the element renders it. A drag lives in the element as
//! a [`RulerDrag`], which writes nothing. Its release comes back here as one
//! [`RulerRelease`] and leaves as one command (`PROSE-UI-063`,
//! `PROSE-UI-076`).

use ambre_core::{Doc, Px, View};
use ambre_core::{PrintLength, Pt};

use crate::logic::outcome::tree_id;
use crate::message::{ParagraphStyle, ProseCommand};
use crate::ui::state::ProseUiState;

/// One handle of the ruler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulerHandle {
    /// Where the first line starts, from the left indent.
    IndentFirst,
    /// Where every line of the paragraph starts.
    IndentLeft,
    /// Where every line of the paragraph ends.
    IndentRight,
}

ambre_core::define_flag! {
    /// Whether the ruler shows its handles.
    pub enum RulerHandles {
        /// The handles are hidden.
        Hidden,
        /// The handles show the caret block's indents.
        Visible,
    }
}

/// Whether this user shows the ruler: a setting of the account, hidden by
/// default (`PROSE-UI-307`). The toggle writes nothing into the document
/// (`PROSE-UI-284`).
pub use ambre_client_core::RulerShown;

/// What the ruler shows, rebuilt on every frame from the caret and the column.
///
/// The positions are in pixels of the view, from the canvas's corner. The
/// ruler sits on the canvas's top edge. The chrome moves it onto the page by
/// the canvas origin, and moves a pointer back by the same origin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RulerState {
    /// Hidden with no caret, or with a caret in a block the page column
    /// does not measure.
    pub visible: RulerHandles,
    /// Where the page's content column starts on the canvas.
    pub page_left: Px<View>,
    /// How wide the content column is on the canvas.
    pub content_width: Px<View>,
    /// How wide one point is on the canvas, at the zoom the column is drawn at.
    pub point_width: Px<View>,
    /// The caret block's indents as the page lays it out (`PROSE-UI-075`).
    pub indent_first: PrintLength<Pt>,
    pub indent_left: PrintLength<Pt>,
    pub indent_right: PrintLength<Pt>,
}

impl RulerState {
    /// A length in points, on the canvas.
    fn on_canvas(&self, length: PrintLength<Pt>) -> Px<View> {
        self.point_width * length.get()
    }

    /// A length on the canvas, in points.
    fn in_points(&self, length: Px<View>) -> PrintLength<Pt> {
        PrintLength::<Pt>::new(length / self.point_width)
    }

    /// Where a handle sits on the canvas.
    #[must_use]
    pub fn handle_x(&self, handle: RulerHandle) -> Px<View> {
        match handle {
            RulerHandle::IndentFirst => {
                self.page_left + self.on_canvas(self.indent_left + self.indent_first)
            }
            RulerHandle::IndentLeft => self.page_left + self.on_canvas(self.indent_left),
            RulerHandle::IndentRight => {
                self.page_left + self.content_width - self.on_canvas(self.indent_right)
            }
        }
    }

    /// The indent a handle dropped at `x` stands for, in whole points. It
    /// stays inside the content column and never passes the other handle, so
    /// no drag leaves a paragraph without room for its text (`PROSE-UI-228`,
    /// `PROSE-UI-229`).
    #[must_use]
    pub fn points_at(&self, handle: RulerHandle, x: Px<View>) -> PrintLength<Pt> {
        let held = match handle {
            RulerHandle::IndentFirst => self.indent_first,
            RulerHandle::IndentLeft => self.indent_left,
            RulerHandle::IndentRight => self.indent_right,
        };
        let column = self.in_points(self.content_width);
        let (raw, other) = match handle {
            // The first line counts from the left indent, and both side
            // indents narrow the room it has.
            RulerHandle::IndentFirst => (
                self.in_points(x - self.page_left) - self.indent_left,
                self.indent_left + self.indent_right,
            ),
            RulerHandle::IndentLeft => (self.in_points(x - self.page_left), self.indent_right),
            RulerHandle::IndentRight => (
                self.in_points(self.page_left + self.content_width - x),
                self.indent_left,
            ),
        };
        // A pointer that is not a number, or a point of no width, leaves the
        // indent where it is.
        if !raw.is_finite() || !column.is_finite() {
            return held;
        }
        let room = (column - other - MIN_TEXT).max(PrintLength::<Pt>::ZERO);
        raw.round().clamp(PrintLength::<Pt>::ZERO, room.floor())
    }
}

/// The narrowest text a drag may leave between the two handles.
const MIN_TEXT: PrintLength<Pt> = PrintLength::<Pt>::new(36.0);

/// A handle in motion, held by the element. It paints the handle at the
/// pointer and writes nothing until [`RulerDrag::release`] (`PROSE-UI-076`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RulerDrag {
    pub handle: RulerHandle,
    /// Where the handle is painted, on the canvas.
    pub at: Px<View>,
}

impl RulerDrag {
    /// A press on a handle.
    #[must_use]
    pub fn press(handle: RulerHandle, x: Px<View>) -> Self {
        Self { handle, at: x }
    }

    /// The pointer moved: the handle follows it, and nothing else happens.
    pub fn move_to(&mut self, x: Px<View>) {
        self.at = x;
    }

    /// The release: the one value the whole gesture stands for.
    #[must_use]
    pub fn release(self, ruler: &RulerState) -> RulerRelease {
        RulerRelease {
            handle: self.handle,
            points: ruler.points_at(self.handle, self.at),
        }
    }
}

/// A released handle, and the indent it set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RulerRelease {
    pub handle: RulerHandle,
    pub points: PrintLength<Pt>,
}

impl ProseUiState {
    /// The ruler as it stands. The handles follow the block the caret is in
    /// (`PROSE-UI-064`) and show the indents it is laid out with, not its
    /// stored keys (`PROSE-UI-075`). The scale is the page's content column,
    /// at the zoom and the offset the column is drawn at (`PROSE-UI-065`).
    #[must_use]
    pub fn ruler(&self) -> RulerState {
        let layout = &self.shaped.layout;
        let zoom = self.viewport.zoom;
        let mut ruler = RulerState {
            visible: RulerHandles::Hidden,
            page_left: self.column.left(&self.viewport) + layout.margin_left.zoomed(zoom),
            content_width: layout.content_width.zoomed(zoom),
            point_width: PrintLength::<Pt>::new(1.0).to_doc_px().zoomed(zoom),
            indent_first: PrintLength::<Pt>::ZERO,
            indent_left: PrintLength::<Pt>::ZERO,
            indent_right: PrintLength::<Pt>::ZERO,
        };
        let style = self
            .cursor
            .as_ref()
            .map(|cursor| tree_id(cursor.block_id))
            .filter(|id| self.flow_index(id).is_some())
            .and_then(|id| self.shaped.blocks.get(&id))
            .and_then(|run| run.data().style().cloned());
        if let Some(style) = style {
            ruler.visible = RulerHandles::Visible;
            // A hanging indent is laid out as none (`PROSE-FEAT-310`).
            ruler.indent_first = style.indent_first.max(Px::<Doc>::ZERO).to_pt();
            ruler.indent_left = style.indent_left.to_pt();
            ruler.indent_right = style.indent_right.to_pt();
        }
        ruler
    }

    /// The one command a released handle stands for. It carries the caret
    /// block's property that moved and no other, so a concurrent change to
    /// another property survives (`PROSE-FEAT-025`). A release that moved
    /// nothing writes nothing (`PROSE-UI-063`).
    #[must_use]
    pub fn ruler_release(&self, release: RulerRelease) -> Option<ProseCommand> {
        let ruler = self.ruler();
        if ruler.visible == RulerHandles::Hidden || !release.points.is_finite() {
            return None;
        }
        let block_id = self.cursor.as_ref()?.block_id;
        let mut style = ParagraphStyle::default();
        let points = Some(release.points);
        match release.handle {
            RulerHandle::IndentFirst if release.points != ruler.indent_first => {
                style.indent_first = points;
            }
            RulerHandle::IndentLeft if release.points != ruler.indent_left => {
                style.indent_left = points;
            }
            RulerHandle::IndentRight if release.points != ruler.indent_right => {
                style.indent_right = points;
            }
            _ => return None,
        }
        Some(ProseCommand::SetParagraphStyle { block_id, style })
    }
}

/// The unit tests of the `ruler` module.
#[cfg(test)]
#[path = "ruler_tests.rs"]
mod tests;
