// ambre-draw/src/lib.rs
// ============================================================================
// Abstraction trait for shared rendering in Ambre.
//
// `DrawSurface` is the GPU- and PDF-agnostic drawing interface used by
// application-level rendering code (Trame grid, Prose page, Toile canvas, ...).
//
// Implementations:
//   - `WgpuSurface`   in `ambre-canvas` (lyon tessellation + wgpu, on-screen) -- live.
//   - `KrillaSurface` in `ambre-pdf` (krilla, PDF export, Logic thread, lazy-loaded) -- live.
//
// `kinetic` is the one kinetic scroll the applications share: pure arithmetic
// over timed pointer positions, beside the drawing primitives they share.
// `wheel` is the wheel delta with its unit, which every view reads as pixels.
// `consumed` is the answer every input handler gives: whether it took the event.
// `hit` is the trait each view's content hit-test implements, and `walk` the
// trait each application's document walk implements.
//
// Dependency rule: ambre-draw depends only on kurbo + peniko + parley.
// No GPU code, no WASM glue, no wgpu, no lyon, no krilla. This keeps the core
// drawing logic portable and testable.
// ============================================================================

/// The geometry, colour and text-layout types every back end shares.
pub mod types;
pub use types::{
    Affine, Affinity, Alignment, AlignmentOptions, BezPath, BoundingBox, Brush, BrushRef, Color,
    Cursor, Fill, FontContext, FontFamily, FontFamilyName, FontStyle, FontWeight, GlyphRun, Layout,
    LayoutContext, Line, ParleyBrush, PlainEditor, PlainEditorDriver, Point, PositionedLayoutItem,
    Rect, Selection, Size, Stroke, StyleProperty, Vec2,
};

/// The kinetic scroll every application shares, as pure arithmetic.
pub mod kinetic;

/// The wheel delta, with the unit the browser gave it.
pub mod wheel;
pub use wheel::{WHEEL_LINE, WheelAmount, WheelDelta, WheelDeltaMode};

/// The answer of an input handler: whether it took the event.
pub mod consumed;
pub use consumed::Consumed;

/// The content hit-test each view implements.
pub mod hit;
pub use hit::HitTest;

/// The presence colour of a peer, the same in every application.
pub mod peer;
pub use peer::{IDENTITY_COLOURS, peer_color, peer_rgb};

/// One copy of each font face per thread.
pub mod face;
pub use face::{FaceRegistry, FontFace, faces_of};

/// The font choices every thread makes the same way.
pub mod text;
pub use text::{
    BundledFamily, LazyFont, LazyScripts, MetricStyle, register_face, resolve_family,
    sealed_font_context,
};

/// The one constructor of a ranged text layout.
pub mod shaping;
pub use shaping::{TextBuilder, family_stack, holds_emoji_sequence, text_builder};

/// The walk each application draws its document with.
pub mod walk;
pub use walk::DocumentWalk;

/// A recorded draw list: the surface calls of a page, as data.
pub mod list;

/// The characters behind each glyph of a run.
pub mod cluster;
pub use cluster::{GlyphCluster, LayoutText, RunText, run_text};

/// The views a surface draws a picture from, decoded or still encoded.
mod image;
pub use image::{EncodedFormat, EncodedImage, ImageKey, ImageSource};

/// The clock a renderer times its phases with.
mod clock;
pub use clock::Clock;

/// The pixels of an image, and the pixel lengths of an image and of a stroke.
/// The size of an image is an `ambre_core::Size`, which this crate does not
/// re-export: its own `Size` is the kurbo one.
pub use ambre_core::{Image, Payload, Px, RgbaPixels, Surface};

/// Headless test doubles for the rendering layer.
#[cfg(feature = "testing")]
pub mod testing;

/// The GPU- and PDF-agnostic drawing trait.
mod surface;
pub use surface::DrawSurface;
