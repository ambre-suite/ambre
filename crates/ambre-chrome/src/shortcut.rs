// ambre-chrome/src/shortcut.rs
// ============================================================================
// Keybinding presentation. The canonical chord string lives on `KeyBinding`'s
// Display (ambre-commands, host-testable). This module only wraps it as a DOM
// element, so menus, tooltips and the palette render shortcuts consistently.
// ============================================================================

use ambre_commands::KeyBinding;
use leptos::prelude::*;

/// Renders a keyboard chord as a `<kbd>` element, for example `Ctrl+Shift+B`.
/// Styling is left to the theme via the `ambre-kbd` class.
#[component]
pub fn Kbd(binding: KeyBinding) -> impl IntoView {
    view! { <kbd class="ambre-kbd">{binding.to_string()}</kbd> }
}

/// The words of `binding` with a space between the modifiers and the key, as a
/// key cap reads it: `Ctrl K`, not `Ctrl+K`.
pub fn spaced_chord(binding: KeyBinding) -> String {
    binding
        .to_string()
        .replacen("Ctrl+", "Ctrl ", 1)
        .replacen("Alt+", "Alt ", 1)
        .replacen("Shift+", "Shift ", 1)
}

/// Renders a keyboard chord as a key cap: a `<kbd>` element whose words a
/// space separates, for example `Ctrl K`.
#[component]
pub fn KeyCap(binding: KeyBinding) -> impl IntoView {
    view! { <kbd class="ambre-kbd">{spaced_chord(binding)}</kbd> }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambre_commands::{KeyChar, ModifierKeys};

    /// A key cap separates each modifier from the key by a space, and keeps a
    /// key that is itself a sign (`CHROME-262`).
    #[test]
    fn a_key_cap_spaces_the_modifiers_from_the_key() {
        assert_eq!(
            spaced_chord(KeyBinding::primary(KeyChar::new('k'))),
            "Ctrl K"
        );
        let both = KeyBinding {
            mods: ModifierKeys::PRIMARY_SHIFT,
            key: ambre_commands::Key::Char(KeyChar::new('+')),
        };
        assert_eq!(spaced_chord(both), "Ctrl Shift +");
    }
}
