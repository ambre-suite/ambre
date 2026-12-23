// ambre-toile/src/chrome/style/mod.rs
// ============================================================================
// The board's sections of the context panel (`ambre-spec-shell.md` section 2,
// `toile-styles`), wasm-only. The shell owns the frame; this module writes the
// content of each section from the kit, and nothing else.
//
// The kind of the selection picks the sections (`ui::panel`). Nothing
// selected shows the board. Elements show a shape's style, its text and its
// arrangement: one element its position, folded, and two or more the Align
// section. An arrow shows a connector's stroke.
//
// Style edits are DEBOUNCED and emitted as ONE `RestyleElements` over the whole
// selection, the style register being written whole (`TOILE-018`). The panel
// keeps a local working `ElementStyle` seeded from the published common style
// and mutates one field per control. After a quiet interval it writes that
// style to the shared `restyle` signal the canvas view drains. Each control
// writes its one field through `StyleEdit`, so a field nobody touched keeps the
// selection's value (`TOILE-UI-172`).
//
// The order, group, lock and align buttons are `StaticKey<Commands>`s the view
// resolves against its selection. They reuse the shared `on_command` path, as
// the context menu does.
// ============================================================================

use crate::ui::panel;
use ambre_chrome::{ChoiceRow, ChoiceView, Pressed, Select};
use ambre_core::{Board, Commands, Px, Rgba, StaticKey};
use leptos::prelude::*;

/// The board section: its grounds and its grid.
mod board;
/// The sections of the context panel and the fields of each.
mod sections;
/// The Slides section and the speaker notes of a frame.
mod slides;

pub use sections::{ToilePanelSignals, toile_panel};
