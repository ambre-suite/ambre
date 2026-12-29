// ambre-trame/src/chrome/form_actions.rs
// ============================================================================
// The buttons that end a form of the panel, wasm-only (`TRAME-UI-386`).
// ============================================================================

use leptos::prelude::*;

/// Save, whose full name is `name`, then Cancel: in words, as the mockup draws
/// the end of each form.
pub(super) fn save_and_cancel(
    name: &'static str,
    on_save: Callback<()>,
    on_cancel: Callback<()>,
) -> impl IntoView {
    view! {
        <div class="ambre-trame-form-actions">
            {save(name, on_save)}
            <button type="button" class="ambre-btn-secondary" on:click=move |_| on_cancel.run(())>
                {ambre_commands::tr!("Cancel")}
            </button>
        </div>
    }
}

/// Save alone, whose full name is `name`.
pub(super) fn save(name: &'static str, on_save: Callback<()>) -> impl IntoView {
    view! {
        <button
            type="button"
            class="ambre-btn-primary"
            aria-label=name
            on:click=move |_| on_save.run(())
        >
            {ambre_commands::tr!("Save")}
        </button>
    }
}
