//! The ruler as the view published it, and the drag of its handles
//! (`features/ambre-spec-prose-ruler.md section 4`).

use crate::view::ruler::{RulerDrag, RulerHandle, RulerShown};
use ambre_core::Flag as _;
use ambre_core::{Css, Point, Px, View};
use leptos::prelude::*;

use super::signals::ProseSignals;

/// The height of the ruler, in CSS pixels.
const RULER_HEIGHT: Px<Css> = Px::<Css>::new(22.0);

/// Where a pointer event falls on the canvas whose corner sits at `origin`.
fn pointer_x(ev: &web_sys::PointerEvent, origin: Point<Px<Css>>) -> Px<View> {
    Px::<Css>::new(ev.client_x() as f32).in_canvas(origin.x)
}

/// The ruler above the page (`features/ambre-spec-prose-ruler.md section 4`).
///
/// It renders what the view published. A handle in motion is painted at the
/// pointer and writes nothing (`PROSE-UI-076`). Its release goes back to the
/// view as one value, and the view sends one command (`PROSE-UI-063`).
#[component]
pub fn ProseRuler(signals: ProseSignals) -> impl IntoView {
    let drag = RwSignal::new(None::<RulerDrag>);
    let release = move |ev: web_sys::PointerEvent| {
        let Some(mut held) = drag.get_untracked() else {
            return;
        };
        held.move_to(pointer_x(&ev, signals.canvas_origin.get_untracked()));
        drag.set(None);
        let ruler = signals.ruler.get_untracked();
        signals.ruler_release.set(Some(held.release(&ruler)));
    };
    move || {
        let ruler = signals.ruler.get();
        if ruler.content_width <= Px::<View>::ZERO
            || signals.ruler_shown.get() == RulerShown::Hidden
        {
            return None;
        }
        let origin = signals.canvas_origin.get();
        let left = format!("{}px", ruler.page_left.on_page(origin.x).get());
        let top = format!("{}px", origin.y.get());
        let width = format!("{}px", ruler.content_width.get());
        let height = format!("{}px", RULER_HEIGHT.get());
        let handles = ruler.visible.as_bool().then(|| {
            [
                (
                    RulerHandle::IndentFirst,
                    ambre_commands::tr!("First-line indent", "Retrait de premi\u{e8}re ligne"),
                    "first",
                ),
                (
                    RulerHandle::IndentLeft,
                    ambre_commands::tr!("Left indent", "Retrait gauche"),
                    "left",
                ),
                (
                    RulerHandle::IndentRight,
                    ambre_commands::tr!("Right indent", "Retrait droit"),
                    "right",
                ),
            ]
            .map(|(handle, label, side)| {
                let x = move || {
                    drag.get()
                        .filter(|d| d.handle == handle)
                        .map_or_else(|| ruler.handle_x(handle), |d| d.at)
                        - ruler.page_left
                };
                // The sheet draws the marker from the tokens, and its hover and
                // drag states (`PROSE-UI-257`).
                let dragging = move || {
                    drag.get()
                        .is_some_and(|d| d.handle == handle)
                        .then_some("true")
                };
                view! {
                    <div
                        class="ambre-prose-ruler-handle"
                        role="slider"
                        aria-label=label
                        data-handle=side
                        data-dragging=dragging
                        style:position="absolute"
                        style:left=move || format!("{}px", x().get())
                        style:transform="translateX(-50%)"
                        style:touch-action="none"
                        style:cursor="ew-resize"
                        on:mousedown=|ev: web_sys::MouseEvent| ev.prevent_default()
                        on:pointerdown=move |ev: web_sys::PointerEvent| {
                            ev.prevent_default();
                            let target = event_target::<web_sys::Element>(&ev);
                            let _ = target.set_pointer_capture(ev.pointer_id());
                            drag.set(Some(RulerDrag::press(handle, pointer_x(&ev, origin))));
                        }
                        on:pointermove=move |ev: web_sys::PointerEvent| {
                            drag.update(|d| {
                                if let Some(d) = d.as_mut().filter(|d| d.handle == handle) {
                                    d.move_to(pointer_x(&ev, origin));
                                }
                            });
                        }
                        on:pointerup=release
                        on:pointercancel=move |_| drag.set(None)
                    ></div>
                }
            })
            .into_iter()
            .collect_view()
        });
        Some(view! {
            <div
                class="ambre-prose-ruler"
                style:position="fixed"
                style:left=left
                style:top=top
                style:width=width
                style:height=height
                style:z-index="59"
                role="group"
                aria-label=ambre_commands::tr!("Ruler", "R\u{e8}gle")
            >
                {handles}
            </div>
        })
    }
}
