//! The ruler band above the page: its scale, its keys, its stops and the
//! drag of each (`features/ambre-spec-prose-ruler.md section 4`).

use crate::message::TabAlignment;
use crate::ui::ruler::{
    OnRuler, RulerAxis, RulerDrag, RulerHandle, RulerSheets, RulerShown, RulerState, length_text,
    next_alignment,
};
use ambre_core::Flag as _;
use ambre_core::{Css, Point, Px, View};
use leptos::prelude::*;

use super::signals::ProseSignals;

/// The height of the band, in CSS pixels. The sheet gives the canvas the
/// same room above it, so the page starts below the band (`PROSE-UI-379`).
pub const RULER_BAND: Px<Css> = Px::<Css>::new(42.0);

/// The width of the vertical band at the left of the canvas. The sheet
/// gives the canvas the same room beside it (`PROSE-UI-457`).
pub const RULER_SIDE: Px<Css> = Px::<Css>::new(24.0);

/// How far past the band a pointer pulls a stop off it (`PROSE-UI-388`).
const PULL_OFF: Px<Css> = Px::<Css>::new(24.0);

/// Where a pointer event falls on the canvas whose corner sits at `origin`.
fn pointer_x(ev: &web_sys::PointerEvent, origin: Point<Px<Css>>) -> Px<View> {
    Px::<Css>::new(ev.client_x() as f32).in_canvas(origin.x)
}

/// Where a pointer event falls along the band of `handle`: across the
/// canvas, or down it for an edge of the vertical ruler.
fn pointer_along(
    ev: &web_sys::PointerEvent,
    origin: Point<Px<Css>>,
    handle: RulerHandle,
) -> Px<View> {
    match handle.axis() {
        RulerAxis::Across => pointer_x(ev, origin),
        RulerAxis::Down => Px::<Css>::new(ev.client_y() as f32).in_canvas(origin.y),
    }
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
        _ => "",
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
            ambre_commands::tr!("First-line indent")
        }
        RulerHandle::Hanging => ambre_commands::tr!("Hanging indent"),
        RulerHandle::IndentLeft => ambre_commands::tr!("Left indent"),
        RulerHandle::IndentRight => ambre_commands::tr!("Right indent"),
        RulerHandle::Stop(stop) => alignment_name(stop.alignment),
        RulerHandle::NewStop => ambre_commands::tr!("New tab stop"),
        RulerHandle::MarginLeft => ambre_commands::tr!("Left margin"),
        RulerHandle::MarginRight => ambre_commands::tr!("Right margin"),
        RulerHandle::MarginTop => ambre_commands::tr!("Top margin"),
        RulerHandle::MarginBottom => ambre_commands::tr!("Bottom margin"),
    }
}

/// The name of an alignment of a stop.
fn alignment_name(alignment: TabAlignment) -> &'static str {
    match alignment {
        TabAlignment::Left => ambre_commands::tr!("Left tab stop"),
        TabAlignment::Center => ambre_commands::tr!("Centred tab stop"),
        TabAlignment::Right => ambre_commands::tr!("Right tab stop"),
        TabAlignment::Decimal => ambre_commands::tr!("Decimal tab stop"),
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

/// The attribute that tells the keys apart for the stylesheet; a stop has none.
fn handle_side(handle: RulerHandle) -> Option<&'static str> {
    match handle {
        RulerHandle::IndentFirst => Some("first"),
        RulerHandle::Hanging => Some("hanging"),
        RulerHandle::IndentLeft => Some("left"),
        RulerHandle::IndentRight => Some("right"),
        _ => None,
    }
}

/// The attribute that tells the four margin edges apart for the stylesheet.
fn edge_side(handle: RulerHandle) -> &'static str {
    match handle {
        RulerHandle::MarginRight => "right",
        RulerHandle::MarginTop => "top",
        RulerHandle::MarginBottom => "bottom",
        _ => "left",
    }
}

/// The edge of a margin, where the shade meets the paper (`PROSE-UI-455`).
/// It sits at its margin, or at the pointer while it is dragged. `own` is
/// its place on the band, and `band` moves a pointer on the canvas onto the
/// band.
fn edge<G, B>(
    ruler: &RulerState,
    handle: RulerHandle,
    own: Px<View>,
    band: B,
    drag: RwSignal<Option<RulerDrag>>,
    grab: G,
) -> AnyView
where
    G: Fn(&web_sys::PointerEvent, RulerHandle) + Copy + 'static,
    B: Fn(Px<View>) -> Px<View> + Copy + Send + Sync + 'static,
{
    let value = length_text(
        ruler.points_at(handle, ruler.handle_at(handle)),
        ruler.measure,
    );
    let place = move || {
        let at = match drag.get() {
            Some(d) if d.handle == handle => band(d.at),
            _ => own,
        };
        format!("{}px", at.get())
    };
    let held = move || drag.get().filter(|d| d.handle == handle).map(|_| "true");
    let across = handle.axis() == RulerAxis::Across;
    view! {
        <div
            class="ambre-ruler-edge"
            role="slider"
            aria-label=handle_name(handle)
            aria-valuetext=value
            data-edge=edge_side(handle)
            data-dragging=held
            style:position="absolute"
            style:left=move || if across { place() } else { String::new() }
            style:top=move || if across { String::new() } else { place() }
            style:touch-action="none"
            on:pointerdown=move |ev: web_sys::PointerEvent| grab(&ev, handle)
        ></div>
    }
    .into_any()
}

/// A key or a stop of the band, at its value or at the pointer while it is
/// dragged. One builder serves both, so the page carries one view type for
/// every marker.
fn marker<G>(
    ruler: &RulerState,
    handle: RulerHandle,
    drag: RwSignal<Option<RulerDrag>>,
    grab: G,
) -> AnyView
where
    G: Fn(&web_sys::PointerEvent, RulerHandle) + Copy + 'static,
{
    let sheet_left = ruler.sheet_left;
    let (own, left) = (
        ruler.handle_at(handle),
        ruler.handle_at(RulerHandle::IndentLeft),
    );
    let (class, role, value, anchor, glyph) = match handle {
        RulerHandle::Stop(stop) => (
            "ambre-prose-ruler-stop",
            "button",
            length_text(stop.position, ruler.measure),
            stop_anchor(stop.alignment),
            stop_svg(stop.alignment),
        ),
        _ => (
            "ambre-prose-ruler-handle",
            "slider",
            handle_value(ruler, handle, own),
            "translateX(-50%)",
            key_svg(handle),
        ),
    };
    // The left block carries the first-line and the hanging keys with it
    // (`PROSE-UI-385`).
    let carried = matches!(handle, RulerHandle::IndentFirst | RulerHandle::Hanging);
    let at = move || match drag.get() {
        Some(d) if d.handle == handle => d.at,
        Some(d) if carried && d.handle == RulerHandle::IndentLeft => own + (d.at - left),
        _ => own,
    };
    let held = move || drag.get().filter(|d| d.handle == handle);
    view! {
        <div
            class=class
            role=role
            aria-label=handle_name(handle)
            aria-valuetext=value
            data-handle=handle_side(handle)
            data-dragging=move || held().map(|_| "true")
            data-pulled=move || held().filter(|d| d.on == OnRuler::PulledOff).map(|_| "true")
            style:position="absolute"
            style:left=move || format!("{}px", (at() - sheet_left).get())
            style:transform=anchor
            style:touch-action="none"
            on:pointerdown=move |ev: web_sys::PointerEvent| grab(&ev, handle)
            inner_html=glyph
        ></div>
    }
    .into_any()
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
    // A reader reads the scale, and gets nothing to drag (`CHROME-696`).
    let access = ambre_chrome::PageAccess::here();
    let writes = move || access.writing() == ambre_chrome::Writing::Allowed;
    let drag = RwSignal::new(None::<RulerDrag>);
    let alignment = RwSignal::new(TabAlignment::Left);
    let release = move |ev: web_sys::PointerEvent| {
        let Some(mut held) = drag.get_untracked() else {
            return;
        };
        let origin = signals.canvas_origin.get_untracked();
        held.move_to(pointer_along(&ev, origin, held.handle));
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
        drag.set(Some(RulerDrag::press(
            handle,
            pointer_along(ev, origin, handle),
        )));
    };
    let follow = move |ev: web_sys::PointerEvent| {
        let origin = signals.canvas_origin.get_untracked();
        drag.update(|d| {
            if let Some(d) = d.as_mut() {
                d.move_to(pointer_along(&ev, origin, d.handle));
                d.pull(on_ruler(&ev, origin));
            }
        });
    };
    // Each band redraws on what it draws alone: a scroll down the column
    // moves the vertical band by its top, and redraws neither band.
    let across = Memo::new(move |_| signals.ruler.with(RulerState::across));
    let down = Memo::new(move |_| signals.ruler.with(RulerState::down));
    let sheet_top = Memo::new(move |_| signals.ruler.with(|r| r.sheet_top));
    let shown = move || {
        signals.ruler_shown.get() == RulerShown::Shown
            && across.with(|r| r.content_width > Px::<View>::ZERO)
    };
    let side = move || {
        shown().then(|| {
            side_band(
                &down.get(),
                signals.canvas_origin.get(),
                sheet_top,
                drag,
                grab,
                follow,
                release,
            )
        })
    };
    let top = move || {
        if !shown() {
            return None;
        }
        let ruler = across.get();
        let origin = signals.canvas_origin.get();
        let sheet_left = ruler.sheet_left;
        // Each position of the band counts from the sheet's left edge.
        let on_sheet = move |x: Px<View>| format!("{}px", (x - sheet_left).get());
        let pages = ruler.sheets == RulerSheets::Pages;
        // A margin's shade follows its edge while the edge is dragged.
        let dragged = move |handle: RulerHandle, own: Px<View>| match drag.get() {
            Some(d) if d.handle == handle => d.at,
            _ => own,
        };
        let (left_edge, right_edge) = (
            ruler.handle_at(RulerHandle::MarginLeft),
            ruler.handle_at(RulerHandle::MarginRight),
        );
        let sheet_right = ruler.sheet_left + ruler.sheet_width;
        let margin_left = move || {
            format!(
                "{}px",
                (dragged(RulerHandle::MarginLeft, left_edge) - sheet_left).get()
            )
        };
        let margin_right = move || {
            format!(
                "{}px",
                (sheet_right - dragged(RulerHandle::MarginRight, right_edge)).get()
            )
        };
        let edges = (pages && writes()).then(|| {
            [RulerHandle::MarginLeft, RulerHandle::MarginRight].map(|handle| {
                let own = ruler.handle_at(handle) - sheet_left;
                edge(&ruler, handle, own, move |x| x - sheet_left, drag, grab)
            })
        });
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
        let visible = ruler.visible.as_bool() && writes();
        let keys = visible.then(|| {
            [
                RulerHandle::IndentFirst,
                RulerHandle::Hanging,
                RulerHandle::IndentLeft,
                RulerHandle::IndentRight,
            ]
            .into_iter()
            .chain(ruler.tab_stops.iter().map(|&stop| RulerHandle::Stop(stop)))
            .map(|handle| marker(&ruler, handle, drag, grab))
            .collect::<Vec<AnyView>>()
        });
        // The guide and its badge, while a key, a stop or a side edge is
        // dragged (`PROSE-UI-382`, `PROSE-UI-461`).
        let guide_ruler = ruler.clone();
        let guide = move || {
            let held = drag
                .get()
                .filter(|d| d.handle.axis() == RulerAxis::Across)?;
            let x = held.at;
            let text = if held.on == OnRuler::PulledOff {
                ambre_commands::tr!("Remove").to_owned()
            } else {
                handle_value(&guide_ruler, held.handle, x)
            };
            Some(
                view! {
                    <div class="ambre-ruler-guide" style:left=on_sheet(x)></div>
                    <div class="ambre-ruler-badge" style:left=on_sheet(x)>{text}</div>
                }
                .into_any(),
            )
        };
        let selector = move || {
            let picked = alignment.get();
            view! {
                <button
                    r#type="button"
                    class="ambre-ruler-select"
                    title=ambre_commands::tr!("Type of the next tab stop")
                    aria-label=alignment_name(picked)
                    on:click=move |_| alignment.update(|a| *a = next_alignment(*a))
                    inner_html=stop_svg(picked)
                ></button>
            }
            .into_any()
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
                <div class="ambre-ruler-margin" style:left="0px" style:width=margin_left></div>
                <div class="ambre-ruler-margin" style:right="0px" style:width=margin_right></div>
                <div class="ambre-ruler-ticks" inner_html=ticks></div>
                {edges}
                {keys}
                {guide}
            </div>
        }
        .into_any();
        Some(view! {
            <div
                class="ambre-prose-ruler"
                style:position="fixed"
                style:height=format!("{}px", RULER_BAND.get())
                style:left=format!("{}px", origin.x.get())
                style:top=format!("{}px", (origin.y - RULER_BAND).get())
                style:width=format!("{}px", ruler.canvas_width.get())
                role="group"
                aria-label=ambre_commands::tr!("Ruler")
                on:pointermove=follow
                on:pointerup=release
                on:pointercancel=move |_| drag.set(None)
            >
                {writes().then_some(selector)}
                {paper}
            </div>
        })
    };
    view! {
        {top}
        {side}
    }
}

/// The marks of the vertical scale, as one SVG string, from the sheet's top
/// edge.
fn side_marks(ruler: &RulerState) -> String {
    let marks: String = ruler
        .ticks_down()
        .into_iter()
        .map(|tick| {
            let y = tick.x.get();
            match tick.figure {
                Some(units) => format!(
                    r#"<text class="num" x="50%" y="{y}" text-anchor="middle" dominant-baseline="central">{}</text>"#,
                    units.get()
                ),
                None => format!(r#"<line class="tick" x1="40%" x2="60%" y1="{y}" y2="{y}"/>"#),
            }
        })
        .collect();
    format!(r#"<svg width="100%" height="100%" aria-hidden="true">{marks}</svg>"#)
}

/// The vertical ruler at the left of the canvas: the sheet in view, its top
/// and bottom margins shaded, and their two edges (`PROSE-UI-457`,
/// `PROSE-UI-458`). `ruler` holds the sheet at the top of the band, and
/// `sheet_top` moves it to its place on the canvas. The band keeps its room
/// in a flow, so the canvas keeps its width, and shows no sheet there
/// (`PROSE-UI-459`).
fn side_band<G, F, R>(
    ruler: &RulerState,
    origin: Point<Px<Css>>,
    sheet_top: Memo<Px<View>>,
    drag: RwSignal<Option<RulerDrag>>,
    grab: G,
    follow: F,
    release: R,
) -> AnyView
where
    G: Fn(&web_sys::PointerEvent, RulerHandle) + Copy + 'static,
    F: Fn(web_sys::PointerEvent) + Copy + 'static,
    R: Fn(web_sys::PointerEvent) + Copy + 'static,
{
    let sheet = (ruler.sheets == RulerSheets::Pages).then(|| {
        // A pointer on the canvas, onto the sheet in view.
        let band = move |y: Px<View>| y - sheet_top.get();
        let dragged = move |handle: RulerHandle, own: Px<View>| match drag.get() {
            Some(d) if d.handle == handle => band(d.at),
            _ => own,
        };
        let (top_edge, bottom_edge) = (
            ruler.handle_at(RulerHandle::MarginTop),
            ruler.handle_at(RulerHandle::MarginBottom),
        );
        let height = ruler.sheet_height;
        let margin_top = move || format!("{}px", dragged(RulerHandle::MarginTop, top_edge).get());
        let margin_bottom = move || {
            format!(
                "{}px",
                (height - dragged(RulerHandle::MarginBottom, bottom_edge)).get()
            )
        };
        let guide_ruler = ruler.clone();
        let guide = move || {
            let held = drag.get().filter(|d| d.handle.axis() == RulerAxis::Down)?;
            let at = band(held.at);
            let text = length_text(guide_ruler.points_at(held.handle, at), guide_ruler.measure);
            let at = format!("{}px", at.get());
            Some(
                view! {
                    <div class="ambre-ruler-guide" style:top=at.clone()></div>
                    <div class="ambre-ruler-badge" style:top=at>{text}</div>
                }
                .into_any(),
            )
        };
        let writing = ambre_chrome::PageAccess::here().writing();
        let edges = (writing == ambre_chrome::Writing::Allowed).then(|| {
            [RulerHandle::MarginTop, RulerHandle::MarginBottom]
                .map(|handle| edge(ruler, handle, ruler.handle_at(handle), band, drag, grab))
        });
        view! {
            <div
                class="ambre-ruler-paper"
                style:position="absolute"
                style:top=move || format!("{}px", sheet_top.get().get())
                style:height=format!("{}px", height.get())
            >
                <div class="ambre-ruler-margin" style:top="0px" style:height=margin_top></div>
                <div class="ambre-ruler-margin" style:bottom="0px" style:height=margin_bottom></div>
                <div class="ambre-ruler-ticks" inner_html=side_marks(ruler)></div>
                {edges}
                {guide}
            </div>
        }
    });
    view! {
        <div
            class="ambre-prose-side-ruler"
            style:position="fixed"
            style:left=format!("{}px", (origin.x - RULER_SIDE).get())
            style:top=format!("{}px", origin.y.get())
            style:width=format!("{}px", RULER_SIDE.get())
            style:height=format!("{}px", ruler.canvas_height.get())
            role="group"
            aria-label=ambre_commands::tr!("Vertical ruler")
            on:pointermove=follow
            on:pointerup=release
            on:pointercancel=move |_| drag.set(None)
        >
            {sheet}
        </div>
    }
    .into_any()
}
