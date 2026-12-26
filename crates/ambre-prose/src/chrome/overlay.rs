//! The words and the frames the page draws over its canvas. One element type
//! draws them all, whatever they say: each more type of element costs Main
//! about two kilobytes.

use ambre_core::{Point, Px, View};
use leptos::prelude::*;

use super::ProseSignals;
use crate::ui::note::LineHint;
use crate::ui::paint::{DARK_GROUND_SHEET, PAPER};

/// What an element of the overlay takes from its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Shape {
    /// A box of this width and this height, from its top left corner.
    Box((Px<View>, Px<View>)),
    /// Words on one line of this height, in this size, from its top left
    /// corner.
    Line(Px<View>, Px<View>),
    /// A box that rises from its bottom left corner. The place then counts
    /// from the bottom of the canvas.
    Above,
}

fn px(length: Px<View>) -> String {
    format!("{}px", length.get())
}

/// A colour of the paper as the style sheet reads it. The painter declares
/// the paper, so the veil over a body has the colour of the sheet under it.
pub(super) fn hex(colour: ambre_draw::Color) -> String {
    let [r, g, b, _] = colour.to_rgba8().to_u8_array();
    format!("#{r:02x}{g:02x}{b:02x}")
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
        Shape::Line(..) | Shape::Above => None,
    };
    let line = match shape {
        Shape::Line(tall, size) => Some((tall, size)),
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
            style:line-height=line.map(|(tall, _)| px(tall))
            style:font-size=line.map(|(_, size)| px(size))
        >
            {children}
        </div>
    }
    .into_any()
}

/// The hint of an empty line, set in the size of the text typed there.
pub(super) fn hint_box(hint: LineHint, words: AnyView) -> AnyView {
    let shape = Shape::Line(hint.tall, hint.size);
    overlay_box("ambre-prose-band-hint", hint.at, shape, words)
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
            style=("--prose-sheet", hex(PAPER.sheet))
            style=("--prose-sheet-dark", hex(DARK_GROUND_SHEET))
            style=("--prose-ink", hex(PAPER.ink))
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
