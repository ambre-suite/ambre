//! The label at the bottom right of the canvas that names the page in view
//! (`features/ambre-spec-prose-viewport.md section 3`).

use leptos::prelude::*;

use super::scroll_bar::BAR_WIDTH;
use super::signals::ProseSignals;

/// The bare number of the page in view, over the bottom right corner of
/// the canvas, left of the scroll bar (`PROSE-UI-428`).
///
/// It renders the label the view published, outside the document: it homes
/// no command and the pointer passes through it. The number is hidden from
/// a screen reader, which hears the page out of the count instead. That
/// polite status is a memo, so it is heard when the page changes alone
/// (`PROSE-UI-429`).
#[component]
pub fn ProsePageLabel(signals: ProseSignals) -> impl IntoView {
    let shown = Memo::new(move |_| signals.page_label.with(Option::is_some));
    let text = Memo::new(move |_| {
        signals
            .page_label
            .with(|label| label.as_ref().map(|label| label.text()).unwrap_or_default())
    });
    let spoken = Memo::new(move |_| {
        signals.page_label.with(|label| {
            label
                .as_ref()
                .map(|label| label.spoken())
                .unwrap_or_default()
        })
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
                    style:position="fixed"
                    style:left=move || px(corner().0)
                    style:top=move || px(corner().1)
                >
                    <span class="ambre-prose-page-number" aria-hidden="true">
                        {move || text.get()}
                    </span>
                    <span class="ambre-a11y-live" role="status" aria-live="polite" aria-atomic="true">
                        {move || spoken.get()}
                    </span>
                </div>
            }
        })
    }
}
