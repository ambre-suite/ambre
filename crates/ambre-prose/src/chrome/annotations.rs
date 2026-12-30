//! The suggestion popover beside the page
//! (`features/ambre-spec-prose-track-changes.md section 4`).

use crate::message::SuggestionChange;
use crate::ui::annotate::AnnotationIntent;
use ambre_core::{Css, Px};
use leptos::prelude::*;

use super::signals::ProseSignals;

/// How far above the suggestion the popover sits, in CSS pixels.
const POPOVER_LIFT: Px<Css> = Px::<Css>::new(30.0);

/// The accept and reject buttons over the suggestion under the pointer, or
/// at the caret, and over no other (`PROSE-UI-148`, `PROSE-UI-272`).
#[component]
pub fn ProseSuggestionPopover(signals: ProseSignals) -> impl IntoView {
    move || {
        let origin = signals.canvas_origin.get();
        signals.hovered.get().map(|hovered| {
            let suggestion_id = hovered.suggestion_id;
            let (accept, reject) = match hovered.change {
                SuggestionChange::Insertion => (
                    ambre_commands::tr!("Accept the insertion"),
                    ambre_commands::tr!("Reject the insertion"),
                ),
                SuggestionChange::Replacement => (
                    ambre_commands::tr!("Accept the replacement"),
                    ambre_commands::tr!("Reject the replacement"),
                ),
                SuggestionChange::Deletion => (
                    ambre_commands::tr!("Accept the deletion"),
                    ambre_commands::tr!("Reject the deletion"),
                ),
            };
            let left = format!("{}px", hovered.rect.x0.on_page(origin.x).get());
            let top = format!(
                "{}px",
                (hovered.rect.y0.on_page(origin.y) - POPOVER_LIFT)
                    .max(Px::<Css>::ZERO)
                    .get()
            );
            view! {
                <div
                    class="ambre-prose-suggestion"
                    style:position="fixed"
                    style:left=left
                    style:top=top
                    style:z-index="61"
                    role="group"
                >
                    <button
                        r#type="button"
                        class="ambre-prose-suggestion-accept"
                        aria-label=accept
                        on:click=move |_| signals
                            .intent
                            .set(Some(AnnotationIntent::Accept { suggestion_id }))
                    >
                        {ambre_commands::tr!("Accept")}
                    </button>
                    <button
                        r#type="button"
                        class="ambre-prose-suggestion-reject"
                        aria-label=reject
                        on:click=move |_| signals
                            .intent
                            .set(Some(AnnotationIntent::Reject { suggestion_id }))
                    >
                        {ambre_commands::tr!("Reject")}
                    </button>
                </div>
            }
        })
    }
}
