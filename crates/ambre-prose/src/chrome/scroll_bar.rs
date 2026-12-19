//! The scroll bar over the right edge of the canvas, its thumb and the
//! label of a drag (`features/ambre-spec-prose-viewport.md section 2`, the
//! scroll bar).

use crate::ui::scroll_bar::{BarJump, BarPress, ScrollBar};
use ambre_core::{Css, Point, Px, View};
use leptos::prelude::*;

use super::signals::ProseSignals;

/// How wide the bar is, in CSS pixels.
pub const BAR_WIDTH: Px<Css> = Px::<Css>::new(12.0);

/// Where a pointer event falls on the track of the canvas whose corner
/// sits at `origin`.
fn pointer_y(ev: &web_sys::PointerEvent, origin: Point<Px<Css>>) -> Px<View> {
    Px::<Css>::new(ev.client_y() as f32).in_canvas(origin.y)
}

/// The label of a drag: the page at the top of the canvas, out of the
/// page count (`PROSE-UI-403`).
fn page_label(bar: &ScrollBar) -> String {
    let count = bar.page_count.get().max(1);
    let on = bar.page.number().get().min(count);
    ambre_commands::trf!("Page {} of {}", "Page {} sur {}", on, count)
}

/// The scroll bar of the page (`PROSE-UI-399`, `PROSE-UI-405`).
///
/// It renders the bar the view published. A drag of the thumb hands the
/// view the thumb top under the pointer. A press on the track hands it the
/// side of the thumb it fell on, and the view turns one page that way. The view moves the column from either, and
/// nothing is written (`PROSE-UI-401`, `PROSE-UI-402`, `PROSE-UI-404`).
#[component]
pub fn ProseScrollBar(signals: ProseSignals) -> impl IntoView {
    // Where the pointer held the thumb, from its top, while it drags.
    let grab = RwSignal::new(None::<Px<View>>);
    let press = move |ev: web_sys::PointerEvent| {
        let Some(bar) = signals.scroll_bar.get_untracked() else {
            return;
        };
        ev.prevent_default();
        ev.stop_propagation();
        let y = pointer_y(&ev, signals.canvas_origin.get_untracked());
        match bar.press_at(y) {
            BarPress::Thumb => {
                let target = event_target::<web_sys::Element>(&ev);
                let _ = target.set_pointer_capture(ev.pointer_id());
                grab.set(Some(y - bar.thumb_top));
            }
            BarPress::Track(side) => signals.bar_jump.set(Some(BarJump::Page(side))),
        }
    };
    let follow = move |ev: web_sys::PointerEvent| {
        let Some(held) = grab.get_untracked() else {
            return;
        };
        let y = pointer_y(&ev, signals.canvas_origin.get_untracked());
        signals.bar_jump.set(Some(BarJump::Thumb(y - held)));
    };
    // The bar is built once while it shows, and its places follow the
    // signal: a bar built again under a drag would lose the pointer.
    let shown = Memo::new(move |_| signals.scroll_bar.with(Option::is_some));
    let read = move |pick: fn(&ScrollBar) -> Px<View>| {
        signals
            .scroll_bar
            .with(|bar| bar.as_ref().map_or(0.0, |bar| pick(bar).get()))
    };
    let px = |length: f32| format!("{length}px");
    let left = move || {
        let origin = signals.canvas_origin.get();
        (origin.x + Px::<Css>::new(read(|bar| bar.canvas_width)) - BAR_WIDTH).get()
    };
    let text = move || signals.scroll_bar.get().map(|bar| page_label(&bar));
    let label = move || {
        grab.get()?;
        Some(view! {
            <div
                class="ambre-prose-scrollbar-label"
                style:top=move || px(read(|bar| bar.thumb_top + bar.thumb_length * 0.5))
            >
                {text}
            </div>
        })
    };
    move || {
        shown.get().then(|| {
            view! {
                <div
                    class="ambre-prose-scrollbar"
                    role="scrollbar"
                    aria-orientation="vertical"
                    aria-label=ambre_commands::tr!("Pages", "Pages")
                    aria-valuemin="1"
                    aria-valuemax=move || signals.scroll_bar.get().map(|bar| bar.page_count.get().max(1).to_string())
                    aria-valuenow=move || signals.scroll_bar.get().map(|bar| bar.page.number().get().to_string())
                    aria-valuetext=text
                    data-dragging=move || grab.get().map(|_| "true")
                    style:position="fixed"
                    style:left=move || px(left())
                    style:top=move || px(signals.canvas_origin.get().y.get())
                    style:width=px(BAR_WIDTH.get())
                    style:height=move || px(read(|bar| bar.track))
                    style:touch-action="none"
                    on:pointerdown=press
                    on:pointermove=follow
                    on:pointerup=move |_| grab.set(None)
                    on:pointercancel=move |_| grab.set(None)
                >
                    <div
                        class="ambre-prose-scrollbar-thumb"
                        style:position="absolute"
                        style:top=move || px(read(|bar| bar.thumb_top))
                        style:height=move || px(read(|bar| bar.thumb_length))
                    ></div>
                    {label}
                </div>
            }
        })
    }
}
