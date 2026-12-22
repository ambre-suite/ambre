//! The label at the bottom right of the canvas that names the page in view
//! (`features/ambre-spec-prose-viewport.md section 3`).

use leptos::prelude::*;

use super::scroll_bar::BAR_WIDTH;
use super::signals::ProseSignals;

/// The page in view out of the page count, over the bottom right corner of
/// the canvas, left of the scroll bar (`PROSE-UI-416`).
///
/// It renders the label the view published, outside the document: it homes
/// no command and the pointer passes through it. It is a polite status, and
/// its text is a memo, so a screen reader hears it when the page changes
/// alone (`PROSE-UI-417`).
#[component]
pub fn ProsePageLabel(signals: ProseSignals) -> impl IntoView {
    let shown = Memo::new(move |_| signals.page_label.with(Option::is_some));
    let text = Memo::new(move |_| {
        signals
            .page_label
            .with(|label| label.as_ref().map(|label| label.text()).unwrap_or_default())
    });
    let corner = move || {
        let origin = signals.canvas_origin.get();
        signals.page_label.with(|label| {
            label.as_ref().map_or((0.0, 0.0), |label| {
                let right = label.canvas_width.on_page(origin.x) - BAR_WIDTH;
                let bottom = label.canvas_height.on_page(origin.y);
                (right.get(), bottom.get())
            })
        })
    };
    let px = |length: f32| format!("{length}px");
    move || {
        shown.get().then(|| {
            view! {
                <div
                    class="ambre-prose-page-label"
                    role="status"
                    aria-live="polite"
                    aria-atomic="true"
                    style:position="fixed"
                    style:left=move || px(corner().0)
                    style:top=move || px(corner().1)
                >
                    {move || text.get()}
                </div>
            }
        })
    }
}
