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
// Each control writes the one field it changed, as a `PanelEdit` in the queue
// the canvas view drains (`CHROME-688`). Look edits are DEBOUNCED: those of
// one burst leave as ONE `RestyleElements` over the whole selection, which
// names no field nobody touched (`TOILE-UI-172`).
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
/// What a lock takes from the sections.
mod lock;
/// The sections of the context panel and the fields of each.
mod sections;
/// The Slides section and the speaker notes of a frame.
mod slides;

pub use sections::{ToilePanelSignals, toile_panel};
