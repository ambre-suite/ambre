// ambre-trame/src/chrome/popovers.rs
// ============================================================================
// The composed popover controls of the formatting chrome. The borders popover is
// a pen + preset grid, and the colour popover a palette + reset + custom. The
// shared filter popover is by-values / by-condition. The borders and colour
// popovers are `pub(crate)` so the context panel can mount them.
// ============================================================================

use crate::message::{
    BorderEdit, BorderLine, BorderPreset, CellFormat, CellHAlign, CellVAlign, FilterKind, FilterOp,
    StylePatch,
};
use ambre_bus::Col;
use leptos::html;
use leptos::prelude::*;
use leptos_icons::Icon;
use wasm_bindgen::JsCast;

use super::commands::CLEAR_FILTER;
use super::style::StyleState;

// The colour popover now lives in the shared `ambre-chrome` toolkit. It was
// promoted so Toile's style inspector reuses the identical control
// (`toile-styles`). It is re-exported here so the context panel and the borders
// popover mount it unchanged.
pub use ambre_chrome::ColorPopover;

// Popover components split by concern. They are re-globbed, so the
// `popovers::*` paths hold.
/// The shared autofilter popover and its state.
mod filter;
/// The formatting popovers: borders, font, number format, alignment, colour.
mod style;

pub use filter::{FilterPopover, FilterPopoverState, SheetFilter};
pub(crate) use style::{
    BorderColour, BorderStyleList, BordersPopover, FontPopover, H_ALIGNS, NUMBER_FORMATS, V_ALIGNS,
    WrapList,
};
