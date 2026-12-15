//! The ruler band above the page: its scale, its keys, its stops and the
//! drag of each (`features/ambre-spec-prose-ruler.md section 4`).

use crate::message::{TabAlignment, TabStop};
use crate::ui::ruler::{
    OnRuler, RulerDrag, RulerHandle, RulerShown, RulerState, length_text, next_alignment,
};
use ambre_core::Flag as _;
use ambre_core::{Css, Point, Px, View};
use leptos::prelude::*;

use super::signals::ProseSignals;

/// The height of the band, in CSS pixels. The sheet gives the canvas the
/// same room above it, so the page starts below the band (`PROSE-UI-379`).
pub const RULER_BAND: Px<Css> = Px::<Css>::new(42.0);

/// How far past the band a pointer pulls a stop off it (`PROSE-UI-388`).
const PULL_OFF: Px<Css> = Px::<Css>::new(24.0);

/// Where a pointer event falls on the canvas whose corner sits at `origin`.
fn pointer_x(ev: &web_sys::PointerEvent, origin: Point<Px<Css>>) -> Px<View> {
    Px::<Css>::new(ev.client_x() as f32).in_canvas(origin.x)
}

/// Whether a pointer is over the band or pulled off it. The band sits on
/// the canvas's top edge, its height above it.
fn on_ruler(ev: &web_sys::PointerEvent, origin: Point<Px<Css>>) -> OnRuler {
    let y = Px::<Css>::new(ev.client_y() as f32);
    let (top, bottom) = (origin.y - RULER_BAND, origin.y);
    if y < top - PULL_OFF || y > bottom + PULL_OFF {
        OnRuler::PulledOff
    } else {
        OnRuler::Over
    }
}

/// The glyph of a key, in the shapes of the chrome mockup. Each one points
/// at its value, and the first-line and hanging keys meet tip to tip.
fn key_svg(handle: RulerHandle) -> &'static str {
    match handle {
        RulerHandle::IndentFirst => {
            r#"<svg class="key" width="16" height="12" viewBox="0 0 16 12"><path d="M3 .5h10a1.5 1.5 0 0 1 1.5 1.5v4.2L8 11.5 1.5 6.2V2A1.5 1.5 0 0 1 3 .5z"/></svg>"#
        }
        RulerHandle::Hanging => {
            r#"<svg class="key" width="16" height="12" viewBox="0 0 16 12"><path d="M8 .5l6.5 5.3v5.7h-13V5.8z"/></svg>"#
        }
        RulerHandle::IndentLeft => {
            r#"<svg class="key" width="16" height="8" viewBox="0 0 16 8"><path d="M1.5 .5h13v5A1.5 1.5 0 0 1 13 7H3A1.5 1.5 0 0 1 1.5 5.5z"/><path class="g" d="M6 3.7h4"/></svg>"#
        }
        RulerHandle::IndentRight => {
            r#"<svg class="key" width="16" height="12" viewBox="0 0 16 12"><path d="M8 .5l6.5 5.3V10a1.5 1.5 0 0 1-1.5 1.5H3A1.5 1.5 0 0 1 1.5 10V5.8z"/></svg>"#
        }
        RulerHandle::Stop(_) | RulerHandle::NewStop => "",
    }
}

/// The glyph of a stop: a bare mark in the accent. Its upright stroke is
/// its position, and its foot shows which way the text runs from it.
fn stop_svg(alignment: TabAlignment) -> &'static str {
    match alignment {
        TabAlignment::Left => {
            r#"<svg class="tabmark" width="9" height="11" viewBox="0 0 9 11"><path d="M1 .9V10H8"/></svg>"#
        }
        TabAlignment::Center => {
            r#"<svg class="tabmark" width="13" height="11" viewBox="0 0 13 11"><path d="M6.5 .9V10 M1 10H12"/></svg>"#
        }
        TabAlignment::Right => {
            r#"<svg class="tabmark" width="9" height="11" viewBox="0 0 9 11"><path d="M8 .9V10H1"/></svg>"#
        }
        TabAlignment::Decimal => {
            r#"<svg class="tabmark" width="13" height="11" viewBox="0 0 13 11"><path d="M6.5 .9V10 M1 10H12"/><circle cx="10" cy="5.5" r="1.1"/></svg>"#
        }
    }
}

/// How a stop's glyph sits on its position: by its upright stroke.
fn stop_anchor(alignment: TabAlignment) -> &'static str {
    match alignment {
        TabAlignment::Left => "translateX(-1px)",
        TabAlignment::Center | TabAlignment::Decimal => "translateX(-50%)",
        TabAlignment::Right => "translateX(-8px)",
    }
}

/// The name of a key, or of a stop of an alignment, for a screen reader
/// and the hover tip.
fn handle_name(handle: RulerHandle) -> &'static str {
    match handle {
        RulerHandle::IndentFirst => {
            ambre_commands::tr!("First-line indent", "Retrait de premi\u{e8}re ligne")
        }
        RulerHandle::Hanging => ambre_commands::tr!("Hanging indent", "Retrait suspendu"),
        RulerHandle::IndentLeft => ambre_commands::tr!("Left indent", "Retrait gauche"),
        RulerHandle::IndentRight => ambre_commands::tr!("Right indent", "Retrait droit"),
        RulerHandle::Stop(stop) => alignment_name(stop.alignment),
        RulerHandle::NewStop => ambre_commands::tr!("New tab stop", "Nouveau taquet"),
    }
}

/// The name of an alignment of a stop.
fn alignment_name(alignment: TabAlignment) -> &'static str {
    match alignment {
        TabAlignment::Left => ambre_commands::tr!("Left tab stop", "Taquet gauche"),
        TabAlignment::Center => ambre_commands::tr!("Centred tab stop", "Taquet centr\u{e9}"),
        TabAlignment::Right => ambre_commands::tr!("Right tab stop", "Taquet droit"),
        TabAlignment::Decimal => ambre_commands::tr!("Decimal tab stop", "Taquet d\u{e9}cimal"),
    }
}

/// The value a handle shows, as the ruler names it.
fn handle_value(ruler: &RulerState, handle: RulerHandle, at: Px<View>) -> String {
    let points = ruler.points_at(handle, at);
    // The first line reads from the left margin, as the scale counts it.
    let shown = match handle {
        RulerHandle::IndentFirst => points + ruler.indent_left,
        _ => points,
    };
    length_text(shown, ruler.measure)
}

/// The ruler band above the page (`features/ambre-spec-prose-ruler.md
/// section 4`).
///
/// It renders what the view published. A handle in motion is painted at the
/// pointer, a guide drops from it into the page, and nothing is written
/// (`PROSE-UI-076`, `PROSE-UI-382`). Its release goes back to the view as
/// one value, and the view sends one command (`PROSE-UI-063`).
#[component]
pub fn ProseRuler(signals: ProseSignals) -> impl IntoView {
    let drag = RwSignal::new(None::<RulerDrag>);
    let alignment = RwSignal::new(TabAlignment::Left);
    let release = move |ev: web_sys::PointerEvent| {
        let Some(mut held) = drag.get_untracked() else {
            return;
        };
        let origin = signals.canvas_origin.get_untracked();
        held.move_to(pointer_x(&ev, origin));
        held.pull(on_ruler(&ev, origin));
        drag.set(None);
        let ruler = signals.ruler.get_untracked();
        signals
            .ruler_release
            .set(Some(held.release(&ruler, alignment.get_untracked())));
    };
    let grab = move |ev: &web_sys::PointerEvent, handle: RulerHandle| {
        ev.prevent_default();
        ev.stop_propagation();
        let target = event_target::<web_sys::Element>(ev);
        let _ = target.set_pointer_capture(ev.pointer_id());
        let origin = signals.canvas_origin.get_untracked();
        drag.set(Some(RulerDrag::press(handle, pointer_x(ev, origin))));
    };
    let follow = move |ev: web_sys::PointerEvent| {
        let origin = signals.canvas_origin.get_untracked();
        drag.update(|d| {
            if let Some(d) = d.as_mut() {
                d.move_to(pointer_x(&ev, origin));
                d.pull(on_ruler(&ev, origin));
            }
        });
    };
    move || {
        let ruler = signals.ruler.get();
        if ruler.content_width <= Px::<View>::ZERO
            || signals.ruler_shown.get() == RulerShown::Hidden
        {
            return None;
        }
        let origin = signals.canvas_origin.get();
        let sheet_left = ruler.sheet_left;
        // Each position of the band counts from the sheet's left edge.
        let on_sheet = move |x: Px<View>| format!("{}px", (x - sheet_left).get());
        let margin_left = (ruler.page_left - ruler.sheet_left).get();
        let margin_right =
            (ruler.sheet_left + ruler.sheet_width - ruler.page_left - ruler.content_width).get();
        // The marks of the scale are static for one frame of the ruler, so
        // they are one SVG string, not a view per mark. Positions are SVG
        // attributes: the page's style policy drops an inline style attribute
        // parsed from markup.
        let marks: String = ruler
            .ticks()
            .into_iter()
            .map(|tick| {
                let left = (tick.x - sheet_left).get();
                match tick.figure {
                    Some(units) => format!(
                        r#"<text class="num" x="{left}" y="50%" text-anchor="middle" dominant-baseline="central">{}</text>"#,
                        units.get()
                    ),
                    None => format!(r#"<line class="tick" x1="{left}" x2="{left}" y1="40%" y2="60%"/>"#),
                }
            })
            .collect();
        let ticks = format!(r#"<svg width="100%" height="100%" aria-hidden="true">{marks}</svg>"#);
        let visible = ruler.visible.as_bool();
        let keys = visible.then(|| {
            [
                (RulerHandle::IndentFirst, "first"),
                (RulerHandle::Hanging, "hanging"),
                (RulerHandle::IndentLeft, "left"),
                (RulerHandle::IndentRight, "right"),
            ]
            .map(|(handle, side)| {
                let value = handle_value(&ruler, handle, ruler.handle_x(handle));
                let (own, left) = (
                    ruler.handle_x(handle),
                    ruler.handle_x(RulerHandle::IndentLeft),
                );
                let at = move || {
                    let held = drag.get();
                    // The left block carries the first-line and the hanging
                    // keys with it (`PROSE-UI-385`).
                    match held {
                        Some(d) if d.handle == handle => d.at,
                        Some(d)
                            if d.handle == RulerHandle::IndentLeft
                                && matches!(
                                    handle,
                                    RulerHandle::IndentFirst | RulerHandle::Hanging
                                ) =>
                        {
                            own + (d.at - left)
                        }
                        _ => own,
                    }
                };
                let dragging = move || {
                    drag.get()
                        .is_some_and(|d| d.handle == handle)
                        .then_some("true")
                };
                view! {
                    <div
                        class="ambre-prose-ruler-handle"
                        role="slider"
                        aria-label=handle_name(handle)
                        aria-valuetext=value
                        data-handle=side
                        data-dragging=dragging
                        style:position="absolute"
                        style:left=move || on_sheet(at())
                        style:transform="translateX(-50%)"
                        style:touch-action="none"
                        on:pointerdown=move |ev: web_sys::PointerEvent| grab(&ev, handle)
                        inner_html=key_svg(handle)
                    ></div>
                }
            })
            .into_iter()
            .collect_view()
        });
        let stops = visible.then(|| {
            ruler
                .tab_stops
                .iter()
                .map(|&stop: &TabStop| {
                    let handle = RulerHandle::Stop(stop);
                    let x = ruler.handle_x(handle);
                    let at = move || {
                        drag.get()
                            .filter(|d| d.handle == handle)
                            .map_or(x, |d| d.at)
                    };
                    let pulled = move || {
                        drag.get()
                            .filter(|d| d.handle == handle && d.on == OnRuler::PulledOff)
                            .map(|_| "true")
                    };
                    let dragging = move || {
                        drag.get()
                            .is_some_and(|d| d.handle == handle)
                            .then_some("true")
                    };
                    view! {
                        <div
                            class="ambre-prose-ruler-stop"
                            role="button"
                            aria-label=handle_name(handle)
                            aria-valuetext=length_text(stop.position, ruler.measure)
                            data-dragging=dragging
                            data-pulled=pulled
                            style:position="absolute"
                            style:left=move || on_sheet(at())
                            style:transform=stop_anchor(stop.alignment)
                            style:touch-action="none"
                            on:pointerdown=move |ev: web_sys::PointerEvent| grab(&ev, handle)
                            inner_html=stop_svg(stop.alignment)
                        ></div>
                    }
                })
                .collect_view()
        });
        // The guide and its badge, while a key or a stop is dragged.
        let guide_ruler = ruler.clone();
        let guide = move || {
            let held = drag.get()?;
            let x = held.at;
            let text = if held.on == OnRuler::PulledOff {
                ambre_commands::tr!("Remove", "Retirer").to_owned()
            } else {
                handle_value(&guide_ruler, held.handle, x)
            };
            Some(view! {
                <div class="ambre-ruler-guide" style:left=on_sheet(x)></div>
                <div class="ambre-ruler-badge" style:left=on_sheet(x)>{text}</div>
            })
        };
        let selector = move || {
            let picked = alignment.get();
            view! {
                <button
                    class="ambre-ruler-select"
                    title=ambre_commands::tr!("Type of the next tab stop", "Type du prochain taquet")
                    aria-label=alignment_name(picked)
                    on:click=move |_| alignment.update(|a| *a = next_alignment(*a))
                    inner_html=stop_svg(picked)
                ></button>
            }
        };
        let paper = view! {
            <div
                class="ambre-ruler-paper"
                style:position="absolute"
                style:left=format!("{}px", sheet_left.get())
                style:width=format!("{}px", ruler.sheet_width.get())
                on:pointerdown=move |ev: web_sys::PointerEvent| {
                    let x = pointer_x(&ev, signals.canvas_origin.get_untracked());
                    if visible && signals.ruler.with_untracked(|r| r.takes_new_stop(x)) {
                        grab(&ev, RulerHandle::NewStop);
                    }
                }
            >
                <div class="ambre-ruler-margin" style:left="0px" style:width=format!("{margin_left}px")></div>
                <div class="ambre-ruler-margin" style:right="0px" style:width=format!("{margin_right}px")></div>
                <div class="ambre-ruler-ticks" inner_html=ticks></div>
                {keys}
                {stops}
                {guide}
            </div>
        };
        Some(view! {
            <div
                class="ambre-prose-ruler"
                style:position="fixed"
                style:height=format!("{}px", RULER_BAND.get())
                style:left=format!("{}px", origin.x.get())
                style:top=format!("{}px", (origin.y - RULER_BAND).get())
                style:width=format!("{}px", ruler.canvas_width.get())
                role="group"
                aria-label=ambre_commands::tr!("Ruler", "R\u{e8}gle")
                on:pointermove=follow
                on:pointerup=release
                on:pointercancel=move |_| drag.set(None)
            >
                {selector}
                {paper}
            </div>
        })
    }
}
