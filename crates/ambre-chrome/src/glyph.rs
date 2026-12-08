// ambre-chrome/src/glyph.rs
// ============================================================================
// The macro that writes a local glyph in the stroke of the Lucide set.
//
// The chrome draws Lucide. Some glyphs of the chrome mockup have no Lucide
// equivalent. Each one is copied from the path of the mockup into a `static`.
// It then renders through `leptos_icons::Icon` like every other glyph. Each
// application declares its own local glyphs in its icon module.
// ============================================================================

#[doc(hidden)]
pub use icondata_core as __icondata_core;

/// Declare a `static` icon from SVG `data` on a 24 px box, stroked as Lucide
/// strokes: `currentColor`, width 2, round caps and joins, no fill. A path
/// that the mockup fills sets `fill="currentColor"` on itself.
#[macro_export]
macro_rules! stroke_glyph {
    ($(#[$meta:meta])* $vis:vis $name:ident, $data:expr) => {
        $(#[$meta])*
        $vis static $name: $crate::glyph::__icondata_core::Icon =
            &$crate::glyph::__icondata_core::IconData {
                style: None,
                x: None,
                y: None,
                width: Some("24"),
                height: Some("24"),
                view_box: Some("0 0 24 24"),
                stroke_linecap: Some("round"),
                stroke_linejoin: Some("round"),
                stroke_width: Some("2"),
                stroke: Some("currentColor"),
                fill: Some("none"),
                data: $data,
            };
    };
}
