// ambre-canvas/src/lib.rs
// ============================================================================
// Content rendering runtime for the Ambre UI thread.
//
// Scope is the canvas *content* renderer only -- the widget framework was
// removed in favour of the DOM Leptos chrome (ambre-chrome). The UI chrome
// (menus, toolbars, dialogs, palette) lives in the DOM. This crate owns the
// wgpu surface, the quad/glyph pipeline, the GPU bootstrap + rAF primitives,
// and the per-frame value types. The frame DRIVER (FrameHost) and the closed
// AppView registry live in the launcher (ambre-app), downstream of the apps.
// ============================================================================

/// The selection anchor: a canvas-to-DOM signal for floating chrome.
pub mod anchor;
/// The busy level: a canvas-to-DOM signal for a view that refuses input.
pub mod busy;
/// The display density, read once, and the two sizes of the buffer.
pub mod density;
/// The inline text-editor core that Toile's and Trame's editors wrap.
pub mod editor;
/// The process-global fatal latch.
pub mod fatal;
/// The lazy font loading: a script's face fetched on a missing codepoint.
pub mod fonts;
/// The decisions one animation frame takes, on every target.
pub mod frame;
/// The UI thread host plumbing: GPU bootstrap and rAF primitives.
#[cfg(target_arch = "wasm32")]
pub mod host;
/// The one-shot UI intents: canvas-to-DOM pulses that open a surface now.
pub mod intent;
/// The perf snapshot: a canvas-to-DOM signal for the performance HUD.
pub mod perf;
/// The rendering pipeline: QuadRenderer, GlyphAtlas, WgpuSurface.
pub mod render;
/// The generator of `render/shader_ir.rs`, for `just shaders-write`.
#[cfg(feature = "shaders")]
pub mod shaders;
/// The pixel spaces of a parley layout and of a glyph raster.
pub mod space;
/// The cache of parley layouts.
pub mod text_cache;
/// The largest font size at which a text fits a height.
pub mod text_fit;
/// The transparent `<textarea>` keyboard and IME pipe.
// Pure web_sys DOM glue; it compiles on every target so app crates can name
// the handle in host-side tests.
pub mod text_input;
/// The look of a range of a text, and the lines of its paragraphs.
pub mod text_shape;
/// The design tokens: Palette, Theme and ThemeControl.
pub mod theme;
/// The committed output of `just tokens-write`, re-exported by `theme`.
mod theme_gen;
/// The generator of `theme_gen.rs` and `theme.css`, for `just tokens-write`.
#[cfg(feature = "tokens")]
pub mod tokens;
/// The received videos of a call, which a paint copies into textures.
pub mod video;
/// The per-frame view value types, GPU-agnostic.
pub mod view;

// -- Convenience re-exports --------------------------------------------------
pub use ambre_draw::wheel::{WHEEL_LINE, WheelAmount, WheelDelta, WheelDeltaMode};
pub use anchor::AnchorPublisher;
pub use busy::{BusyLevel, BusyPublisher};
pub use density::SurfaceSize;
#[cfg(target_arch = "wasm32")]
pub use density::{DensityWatch, density_query, size_backing_store};
pub use editor::{
    CARET_WIDTH, Caret, EditIntent, Extend, Stride, TextEditor, TextEditorStyle, TextSpan,
};
pub use fatal::{fatal_message, signal_fatal};
pub use frame::{
    Cover, FATAL_BACKDROP, FatalScreen, Health, LoopState, Phases, Present, RafControl, Shown,
    Tick, drive_frame, paint_fatal,
};
#[cfg(target_arch = "wasm32")]
pub use host::{GpuSettled, GpuState, bootstrap_gpu, start_raf_loop};
pub use intent::{FilterOpenPublisher, ListOpenPublisher, NoticePublisher};
pub use perf::PerfPublisher;
pub use render::{ContentRepaint, Layer, LayerRepaint, QuadRenderer, VideosDrawn, WgpuSurface};
pub use space::{Parley, WholeParley};
pub use text_cache::{
    CachedLayouts, FaceWeight, GlyphHits, LineHeight, Look, Slant, TextCache, TextLength, Weight,
    WordBreak, from_hundredths, hundredths, registered_face,
};
pub use text_fit::FitRange;
pub use text_input::{
    Composition, ContentKind, Embedding, FocusRequests, TYPING_ATTR, TextInput, Typing, pipe_spot,
};
pub use text_shape::{SpanShape, alignment, paragraph_start};
pub use theme::{Palette, Theme, ThemeControl};
pub use view::{
    CellsDrawn, FrameStats, GlyphMisses, HudTick, InputEvent, PerfSnapshot, PointerButton,
    RepaintPlan,
};
