//! The freehand stroke sample (`toile-freehand`), the connector anchoring
//! (`toile-connectors`) and the camera (`toile-viewport`).

use ambre_core::UnitFraction;
use ambre_core::{Bounded, Px, StoredBoard};
use kurbo::{Point, Rect, Size, Vec2};
use serde::{Deserialize, Serialize};

/// One sampled point of a freehand stroke. 12 bytes, fixed layout: three
/// `f32`s, the coordinates in board units then the pressure.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrokePoint {
    pub x: Px<StoredBoard>,
    pub y: Px<StoredBoard>,
    /// How hard the pen pressed, [`Bounded::<UnitFraction>::ONE`] when the input device
    /// reports none. The type refuses a value outside `0 ..= 1`; the board
    /// reader clamps a stored one (`TOILE-268`).
    pub pressure: Bounded<UnitFraction>,
}

impl StrokePoint {
    /// A sample at `(x, y)` on the board, pressed as hard as a device that
    /// reports no pressure reads.
    #[must_use]
    pub const fn full_pressure(x: Px<StoredBoard>, y: Px<StoredBoard>) -> Self {
        Self {
            x,
            y,
            pressure: Bounded::<UnitFraction>::ONE,
        }
    }
}

/// Where a connector attaches on an element's AABB. `Free` is a fraction of
/// the box's width and height, from the top-left.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Anchor {
    Top,
    Bottom,
    Left,
    Right,
    Center,
    Free {
        u: Bounded<UnitFraction>,
        v: Bounded<UnitFraction>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum PathType {
    #[default]
    Straight,
    Elbow,
    Curved,
}

ambre_core::define_flag! {
    /// What one end of a connector draws.
    pub enum Cap {
        /// The line ends with no head.
        Plain,
        /// The line ends in an arrowhead.
        Arrow,
    }

    /// Whether a nested document or a web embed takes the input
    /// (`toile-embeds`, "Input focus"). A click enters it, and a drag moves it.
    pub enum InputFocus {
        /// The board takes the input, so the pointer passes through the embed.
        Board,
        /// The embed takes the input.
        Entered,
    }
}

/// Arrowheads per connector end -- a restyle-class LWW field, persisted in the
/// CRDT and surfaced on the `DisplayConnector`. Each [`Cap`] writes the byte
/// of a `bool`.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct EndCaps {
    pub start: Cap,
    pub end: Cap,
}

/// One change of the line of an arrow: how it runs, or what one of its ends
/// draws. Each is a register of its own, so two peers who change two of them
/// keep both.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum WireEdit {
    /// How the line joins its two ends.
    Route(PathType),
    /// What the end named draws.
    Cap(super::End, Cap),
}

/// The smallest zoom the camera allows, and the floor every reader clamps to.
pub const MIN_ZOOM: ambre_core::Scale<ambre_core::Board, ambre_core::View> =
    ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(0.1);
/// The largest zoom the camera allows, and the ceiling every reader clamps to.
pub const MAX_ZOOM: ambre_core::Scale<ambre_core::Board, ambre_core::View> =
    ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(10.0);

/// The factors the board supports, through the one zoom engine
/// (`ZOOM-002`). The widest range of the suite: the ladder spans it.
pub const ZOOM_RANGE: ambre_core::ZoomRange<ambre_core::Board> =
    ambre_core::ZoomRange::new(MIN_ZOOM, MAX_ZOOM);

/// The camera: a world-space center, a zoom factor, and the physical screen
/// size. Drives culling via [`to_world_rect`](Viewport::to_world_rect).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub center: Point,
    /// Read through [`clamped_zoom`](Viewport::clamped_zoom), never raw.
    pub zoom: ambre_core::Scale<ambre_core::Board, ambre_core::View>,
    pub size: Size, // screen size in physical pixels
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            center: Point::ZERO,
            zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::ONE,
            size: Size::new(1280.0, 800.0),
        }
    }
}

impl Viewport {
    /// The zoom inside `MIN_ZOOM ..= MAX_ZOOM`, so a reader can divide by it
    /// (`TOILE-UI-281`). The fields are public, so the clamp sits on the read.
    pub fn clamped_zoom(&self) -> ambre_core::Scale<ambre_core::Board, ambre_core::View> {
        ZOOM_RANGE.clamp(self.zoom)
    }

    /// The world-space rectangle currently visible: the screen box mapped back
    /// through the inverse view transform.
    pub fn to_world_rect(&self) -> Rect {
        let half = Vec2::new(self.size.width, self.size.height) / (2.0 * self.clamped_zoom().get());
        Rect::from_center_size(self.center, Size::new(2.0 * half.x, 2.0 * half.y))
    }
}
