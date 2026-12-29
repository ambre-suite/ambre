// ambre-canvas/src/editor/mod.rs
// ============================================================================
// Shared inline text-editor core, built on `parley::PlainEditor` (the multi-line,
// layout-aware editor). Both apps drive the SAME core: Toile's sticky / text
// element editor and Trame's cell editor wrap it (`ambre-toile/src/ui/edit.rs`,
// `ambre-trame/src/ui/grid`).
//
// PlainEditor owns its own `Layout` and re-shapes on every edit, so it needs a
// live `FontContext` for *any* operation (move, select, hit, render). The render
// thread only holds that `FontContext` during paint (`ambre-app` frame host), so
// the editor cannot be driven at input time. The seam that resolves this: input
// handling records font-free [`EditIntent`]s in a queue. The paint pass drains
// and applies them through the PlainEditor driver, then renders caret / selection
// / glyphs. Reading the committed buffer needs no font context, so a view can
// emit its commit from the queue-flush.
//
// Coordinate spaces: PlainEditor lays out in its own local frame. The origin
// sits at the text's top-left screen corner, with the zoom baked into the font
// size and the wrap width. The host converts screen pointers to this local frame
// before queueing a pointer intent. This module therefore stays font-free at
// input time and purely geometric at paint time.
//
// A host may pin spans: ranges drawn in a look of their own. PlainEditor lays
// its text out with one style, so the spans get a layout of their own, and
// every geometry is read from it (`CANVAS-078`).
// ============================================================================

/// The deletion of a word beside the caret.
mod erase;
/// The values a host passes the editor: intents, style, spans and caret.
mod kinds;
/// The paint of the selection band, the glyphs and the caret.
mod paint;
/// The editor: its buffer, its intent queue and the layout it reads.
mod state;

pub use kinds::{
    CARET_WIDTH, Caret, EditIntent, Extend, Rewrite, Stride, TextEditorStyle, TextSpan,
};
pub use state::TextEditor;

/// The unit tests of this module.
#[cfg(test)]
mod tests;
