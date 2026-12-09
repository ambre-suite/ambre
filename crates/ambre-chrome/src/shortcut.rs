// ambre-chrome/src/shortcut.rs
// ============================================================================
// Keybinding presentation. The canonical text of a chip lives on the Display
// of `Chip` (ambre-commands, host-testable): a chord, a two-step chord or a
// slash word. This module only wraps it as a DOM element, so menus, tooltips
// and the palette render shortcuts consistently.
// ============================================================================

use ambre_commands::Chip;
use leptos::prelude::*;

/// Renders a chip as a `<kbd>` element, for example `Ctrl+Shift+B`,
/// `Ctrl+K K` or `/table`. Styling is left to the theme via the `ambre-kbd`
/// class. A chord converts into a chip, so a caller passes either.
#[component]
pub fn Kbd(#[prop(into)] binding: Chip) -> impl IntoView {
    view! { <kbd class="ambre-kbd">{binding.to_string()}</kbd> }
}
