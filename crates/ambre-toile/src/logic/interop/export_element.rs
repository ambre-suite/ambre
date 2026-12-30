//! The view model of one element on the SVG export path.

use super::{ChartDrawing, ChartOnFile};
use crate::logic::document::values::{ElementKind, ElementStyle};
use kurbo::{BezPath, Rect};

/// A single element to serialize on the **export** path (high-res SVG). A
/// round-trippable view model decoupled from the CRDT `DisplayElement`, so the
/// SVG serializer stays pure and host-testable; a Phase-1 adapter maps a
/// `DisplayViewport` into `[ExportElement]`.
#[derive(Clone, PartialEq)]
pub struct ExportElement {
    pub kind: ElementKind,
    /// World-space AABB (unrotated) the element occupies.
    pub rect: Rect,
    /// The rotation about the rect center (zero is axis-aligned).
    pub rotation: ambre_core::Radians,
    pub style: ElementStyle,
    /// For `Shape(Path)`: the vector geometry (`toile-vector-paths` stores it as SVG,
    /// so this round-trips through `BezPath::to_svg`). `None` for other kinds.
    pub path: Option<BezPath>,
    /// For `Text` / `Sticky`: the plain body. For a rectangle, an ellipse
    /// and a triangle: the label.
    pub text: Option<crate::message::Body>,
    /// For `Image`: the media content hash referencing a `MediaBlob`.
    pub media_hash: Option<ambre_core::Validated<ambre_core::ContentHash>>,
    /// For `Image`: the PNG bytes the export writes inline, so a reader outside
    /// Ambre resolves the picture (`TOILE-IO-087`). This is the thumbnail the
    /// board holds in plaintext; the full blob is ciphertext on the relay and
    /// no path here fetches it (`TOILE-IO-100`).
    pub image_png: Option<ambre_core::Payload<ambre_core::ThumbnailPng>>,
    /// For `Chart`: its values and its settings, as an office file takes them.
    pub chart: Option<Box<ChartOnFile>>,
    /// For `Chart`: what the painter draws, for the export that holds shapes
    /// alone. `None` on every other path.
    pub drawing: Option<ChartDrawing>,
}

/// The body and the outline print as their sizes alone (`ZK-006`); the
/// thumbnail prints its own length.
impl std::fmt::Debug for ExportElement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use crate::logic::PathLen;
        f.debug_struct("ExportElement")
            .field("kind", &self.kind)
            .field("rect", &self.rect)
            .field("rotation", &self.rotation)
            .field("style", &self.style)
            .field("path", &self.path.as_ref().map(PathLen::new))
            .field("text", &self.text)
            .field("media_hash", &self.media_hash)
            .field("image_png", &self.image_png)
            .field("is_chart", &self.chart.is_some())
            .field("drawing", &self.drawing)
            .finish()
    }
}

impl ExportElement {
    /// A minimal element of the given kind at `rect` with the default style.
    pub fn new(kind: ElementKind, rect: Rect) -> Self {
        Self {
            kind,
            rect,
            rotation: ambre_core::Radians::ZERO,
            style: ElementStyle::default(),
            path: None,
            text: None,
            media_hash: None,
            image_png: None,
            chart: None,
            drawing: None,
        }
    }
}
