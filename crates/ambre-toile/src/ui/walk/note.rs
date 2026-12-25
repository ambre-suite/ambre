//! The card of a note: its shadow, and the size its body fits at.

use ambre_canvas::FitRange;
use ambre_core::{Board, Doc, Px, Rgba};
use ambre_draw::Rect;

use super::board::{BoardWalk, STICKY_FONT_FLOOR, TextHost, sticky_or_style_font_size};
use super::body::{body_look, body_spans, spanned_look};
use crate::message::{Body, ElementStyle};

/// How far the shadow of a note falls right of and below the card, in world
/// units: the `5px 5px` of the mockup's `5px 5px 10px -1px #0002`.
const SHADOW_DROP: Px<Board> = Px::<Board>::new(5.0);
/// How far the shadow shrinks before its blur, in world units: the `-1px` of
/// that shadow. With the drop, it keeps the whole blur under the card at its
/// top and left edges, as from a light at the top left.
const SHADOW_SPREAD: Px<Board> = Px::<Board>::new(-1.0);
/// The blur of that shadow, in world units: its `10px`.
const SHADOW_BLUR: Px<Board> = Px::<Board>::new(10.0);
/// The count of layers that stand in for the blur. Six keep each step of the
/// fade under two units wide at a blur of ten.
const SHADOW_LAYERS: u8 = 6;
/// The colour of one layer: black at an alpha of 6. Under the whole stack,
/// six layers compose to `0x22`, the `#0002` of the mockup. Under the
/// outermost layer alone, a pixel reads one sixth of it.
pub(crate) const SHADOW_LAYER: Rgba = Rgba::from_bits(0x0000_0006);

/// The layers of the shadow under a note of box `card`, innermost first
/// (`TOILE-UI-447`). The surface has no blur, so the shadow is six cards, each
/// moved by the mockup's offset and shrunk by its spread. Their growth steps
/// from half the blur inside that box to half the blur outside it. So the
/// stack fades out over the width a blur fades over. Each layer is painted in
/// [`SHADOW_LAYER`].
pub(crate) fn sticky_shadow_layers(card: Rect) -> impl Iterator<Item = Rect> {
    let drop = SHADOW_DROP.get();
    (0..SHADOW_LAYERS).map(move |at| {
        let step = (f64::from(at) + 0.5) / f64::from(SHADOW_LAYERS);
        let grow = SHADOW_SPREAD.get() + SHADOW_BLUR.get() * (step - 0.5);
        card.inflate(grow, grow) + ambre_draw::Vec2::new(drop, drop)
    })
}

/// How close a fit gets to the largest size that fits before it stops: a
/// quarter of a unit, finer than a reader sees.
const FIT_PRECISION: Px<Doc> = Px::<Doc>::new(0.25);

/// The size the body `body` of `host` is drawn at in a box of `bounds`
/// (`TOILE-UI-448`). A size the style names, a text element and a shape label
/// keep [`sticky_or_style_font_size`]. A note with an automatic size starts
/// from the size that tracks its card. A body laid out at that size can be
/// taller than the card less its padding. The size then shrinks to the
/// largest that fits, and never below [`STICKY_FONT_FLOOR`]. The walk and the inline
/// editor both call this, so a body keeps its size across an edit.
///
/// The search shapes the body at the tracked size, and at the size it picks,
/// which is the layout the walk draws. A page of a deck export so pays two
/// shapings for a note, not one per probe (`TOILE-IO-099`). The cache keeps
/// the size found, so a later frame searches nothing.
pub(crate) fn fitted_body_size(
    walk: BoardWalk<'_>,
    body: &Body,
    host: TextHost,
    style: &ElementStyle,
    bounds: Rect,
) -> Px<Doc> {
    let tracked = sticky_or_style_font_size(host, style, bounds);
    if host != TextHost::Sticky || style.font.size.as_fixed().is_some() || body.text().is_empty() {
        return tracked;
    }
    let pad = host.inset().get();
    // The layout is in world units, as the walk lays it out.
    #[expect(clippy::cast_possible_truncation, reason = "a box size in world units")]
    let (wrap_w, room) = (
        Px::<Doc>::new((bounds.width() - 2.0 * pad).max(1.0) as f32),
        Px::<Doc>::new((bounds.height() - 2.0 * pad) as f32),
    );
    let BoardWalk {
        font_cx,
        text_cache,
    } = walk;
    text_cache.fit_font_size(
        font_cx,
        body.text(),
        spanned_look(
            body_look(host, style, tracked, wrap_w),
            &body_spans(host, body, style, tracked),
        ),
        &|size| body_spans(host, body, style, size),
        room,
        FitRange {
            floor: STICKY_FONT_FLOOR,
            precision: FIT_PRECISION,
        },
    )
}
