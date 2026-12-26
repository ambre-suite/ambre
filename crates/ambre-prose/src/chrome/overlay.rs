//! The words and the frames the page draws over its canvas. One element type
//! draws them all, whatever they say: each more type of element costs Main
//! about two kilobytes.

use ambre_core::{Point, Px, View};
use leptos::prelude::*;

use super::ProseSignals;

/// What an element of the overlay takes from its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Shape {
    /// A box of this width and this height, from its top left corner.
    Box((Px<View>, Px<View>)),
    /// Words on one line of this height, from its top left corner.
    Line(Px<View>),
    /// A box that rises from its bottom left corner. The place then counts
    /// from the bottom of the canvas.
    Above,
}

fn px(length: Px<View>) -> String {
    format!("{}px", length.get())
}

/// One element of the overlay, at `at` on the canvas.
pub(super) fn overlay_box(
    class: &'static str,
    at: Point<Px<View>>,
    shape: Shape,
    children: AnyView,
) -> AnyView {
    let size = match shape {
        Shape::Box(size) => Some(size),
        Shape::Line(_) | Shape::Above => None,
    };
    let line = match shape {
        Shape::Line(tall) => Some(tall),
        Shape::Box(_) | Shape::Above => None,
    };
    let above = shape == Shape::Above;
    view! {
        <div
            class=class
            style:left=px(at.x)
            style:top=(!above).then(|| px(at.y))
            style:bottom=above.then(|| px(at.y))
            style:width=size.map(|(width, _)| px(width))
            style:height=size.map(|(_, height)| px(height))
            style:line-height=line.map(px)
            style:font-size=line.map(|tall| px(tall * 0.75))
        >
            {children}
        </div>
    }
    .into_any()
}

/// The elements `shown` over the canvas, which clips them. The pointer
/// passes through.
pub(super) fn overlay(
    signals: ProseSignals,
    canvas: (Px<View>, Px<View>),
    shown: Vec<AnyView>,
) -> AnyView {
    let origin = signals.canvas_origin.get();
    view! {
        <div
            class="ambre-prose-band"
            style:left=format!("{}px", origin.x.get())
            style:top=format!("{}px", origin.y.get())
            style:width=px(canvas.0)
            style:height=px(canvas.1)
        >
            {shown}
        </div>
    }
    .into_any()
}
