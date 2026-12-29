//! The drawing trait every back end implements: the screen surface of
//! `ambre-canvas` and the PDF surface of `ambre-pdf` (`CANVAS-056`).

use crate::{
    Affine, BezPath, Brush, Color, EncodedImage, GlyphRun, ImageSource, LayoutText, Line,
    ParleyBrush, Px, Rect, Stroke, Surface,
};

/// GPU- and PDF-agnostic drawing interface.
///
/// All coordinates are in logical pixels (f64). The origin is the top-left
/// corner of the rendering surface; Y increases downward.
///
/// Each `draw_*` call appends a draw command -- the surface is append-only
/// within a frame. The only stateful mechanism is the clip stack
/// (`push_clip`/`pop_clip`) and the transform stack
/// (`push_transform`/`pop_transform`), which must always be balanced.
///
/// ## Text rendering
///
/// Text layout (Parley `Layout<ParleyBrush>`) is the caller's responsibility.
/// Shape once, cache the `Layout`, then call `draw_glyphs` for each `GlyphRun`
/// every frame. This keeps shaping out of the trait and enables per-frame
/// zero-allocation rendering on cache hits.
///
/// ## Path rendering
///
/// `fill_path` and `stroke_path` accept `kurbo::BezPath`. On screen this is
/// tessellated by lyon; in PDF it maps to krilla path primitives. Callers never
/// depend on lyon directly.
pub trait DrawSurface {
    // -------------------------------------------------------------------------
    // Geometry -- primitives
    // -------------------------------------------------------------------------

    /// Fill a rectangle with a solid color.
    fn fill_rect(&mut self, rect: Rect, color: Color);

    /// Stroke a rectangle outline, `width` across.
    fn stroke_rect(&mut self, rect: Rect, color: Color, width: Px<Surface>);

    /// Stroke a line segment, `width` across.
    fn stroke_line(&mut self, line: Line, color: Color, width: Px<Surface>);

    // -------------------------------------------------------------------------
    // Text
    // -------------------------------------------------------------------------

    /// Render a pre-shaped Parley glyph run at the given transform.
    ///
    /// `transform` positions the run origin (typically
    /// `Affine::translate((x, baseline_y))`). The run's own advance offsets
    /// are embedded in `GlyphRun::positioned_glyphs()`.
    ///
    /// `text` is the text the run's layout was built from. The PDF surface
    /// reads each glyph's characters from it, so a reader can select and
    /// search the words (`PDF-005`). A text that is not the layout's own
    /// draws the shapes with no characters, and never panics. The screen
    /// surface ignores it.
    ///
    /// On screen: glyphs are rasterized via Swash into a GPU atlas and drawn
    /// as textured quads. In PDF: mapped to krilla glyph placement.
    fn draw_glyphs(
        &mut self,
        run: &GlyphRun<'_, ParleyBrush>,
        text: LayoutText<'_>,
        brush: &Brush,
        transform: Affine,
    );

    // -------------------------------------------------------------------------
    // Clip stack
    // -------------------------------------------------------------------------

    /// Push a rectangular clip. All subsequent draw calls are scissored to
    /// `rect` until the matching `pop_clip`. Calls must be balanced.
    fn push_clip(&mut self, rect: Rect);

    /// Pop the most recently pushed clip region.
    fn pop_clip(&mut self);

    // -------------------------------------------------------------------------
    // Geometry -- arbitrary paths (default no-ops until lyon is wired)
    // -------------------------------------------------------------------------

    /// Fill an arbitrary path with a solid color. Default no-op; overridden by
    /// `WgpuSurface` (lyon tessellation) and `KrillaSurface` (PDF paths).
    fn fill_path(&mut self, path: &BezPath, brush: &Brush) {
        let _ = (path, brush);
    }

    /// Stroke an arbitrary path. Default no-op; overridden by `WgpuSurface`
    /// (lyon tessellation) and `KrillaSurface` (PDF paths).
    fn stroke_path(&mut self, path: &BezPath, brush: &Brush, stroke: &Stroke) {
        let _ = (path, brush, stroke);
    }

    // -------------------------------------------------------------------------
    // Raster images (default no-op until a surface supports raster)
    // -------------------------------------------------------------------------

    /// Paint a decoded raster image into the world-space `dest` rect (the element
    /// AABB after the active transform). The image is scaled to fill `dest`;
    /// preserving aspect ratio is the caller's responsibility (Toile stores the
    /// element rect at the imported aspect).
    ///
    /// Default no-op: a surface without raster support (for example a base
    /// `KrillaSurface` built without the raster feature) still renders text and
    /// vector geometry. `KrillaSurface` hands the pixels to krilla as a raster
    /// image.
    ///
    /// `WgpuSurface` draws the image as a textured quad. Each corner of `dest`
    /// maps through the active transform, so a rotated element turns its
    /// picture with it. A clip rejects the quad by its bounding box and never
    /// trims it (`ambre-spec-drawing-surface.md` section 5).
    ///
    /// Per `toile-media`, the caller paints a Toile image as a placeholder rect
    /// (via `fill_rect`) until its pixels arrive from the media cache. It is
    /// repainted through this method once the pixels are known. The trait carries
    /// no placeholder logic itself.
    fn draw_image(&mut self, image: &ImageSource<'_>, dest: Rect) {
        let _ = (image, dest);
    }

    /// Draw a picture still encoded, stretched to `dest` in the current
    /// space. Only a print back end draws it; the default draws nothing, so
    /// a screen surface never holds a file it would have to decode.
    fn draw_encoded_image(&mut self, image: &EncodedImage<'_>, dest: Rect) {
        let _ = (image, dest);
    }

    // -------------------------------------------------------------------------
    // Paint order
    // -------------------------------------------------------------------------

    /// What is drawn from here on covers what was drawn before, its letters
    /// included (`CANVAS-122`).
    ///
    /// A surface that paints in the order of the calls does nothing. The screen
    /// surface draws the letters of a layer last, so a walk raises it before it
    /// draws an object over others. Each raise costs a few draw calls.
    fn raise(&mut self) {}

    // -------------------------------------------------------------------------
    // Transform stack (default no-ops until Toile needs it)
    // -------------------------------------------------------------------------

    /// Push an affine transform. Subsequent draw calls are in the transformed
    /// coordinate space. Calls must be balanced with `pop_transform`.
    ///
    /// Used by Toile (infinite canvas pan/zoom) and Prose (page margins).
    /// Default no-op -- override when transform support is implemented.
    fn push_transform(&mut self, transform: Affine) {
        let _ = transform;
    }

    /// Pop the most recently pushed transform. Default no-op.
    fn pop_transform(&mut self) {}
}
