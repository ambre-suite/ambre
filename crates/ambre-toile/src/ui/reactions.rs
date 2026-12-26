// ambre-toile/src/ui/reactions.rs
// ============================================================================
// Reaction badge overlay (toile-reactions). Each element carrying a derived
// reaction count (in `DisplayViewport.reactions`) gets a row of chips painted
// just below its bottom edge. They are drawn in screen space above all content
// and never culled -- the same overlay pass as presence. Badges are ALWAYS
// visible (edit and present modes).
//
// One chip per distinct emoji shows the color emoji glyph followed by its count,
// such as "thumbs-up 3". The emoji renders in full color through the shared
// color atlas (ambre-canvas), the digits as ordinary text, both in one layout.
// Votes collapse into one trailing badge: an arrow up, then the number of
// voters. It takes the accent when the vote of the user is in it.
//
// Chips are a constant screen size regardless of Toile zoom, like presence
// chips. The element rect is mapped to screen, but the chip metrics are in
// logical pixels. Pure over `DrawSurface`, so it is host-testable against
// `RecordingSurface` with no GPU.
// ============================================================================

use crate::message::{DisplayNode, DisplayViewport, ReactionCounts, Reactions, Voted, Votes};
use ambre_canvas::{Palette, TextCache};
use ambre_core::Count;
use ambre_draw::{
    Affine, Brush, Color, DrawSurface, FontContext, Point, PositionedLayoutItem, Rect,
};
use kurbo::{BezPath, RoundedRect, Shape, Vec2};

use super::viewport::ViewportTransform;

/// Chip label font size, in logical pixels.
const CHIP_FONT_SIZE: ambre_core::Px<ambre_core::View> =
    ambre_core::Px::<ambre_core::View>::new(13.0);
/// The text padding inside a chip: across, then down.
const CHIP_PAD: Vec2 = Vec2::new(6.0, 3.0);
/// Gap between adjacent chips, in logical pixels.
const CHIP_GAP: ambre_core::Px<ambre_core::View> = ambre_core::Px::<ambre_core::View>::new(4.0);
/// Gap between the element's bottom edge and its chip row, in logical pixels.
const ROW_MARGIN: ambre_core::Px<ambre_core::View> = ambre_core::Px::<ambre_core::View>::new(6.0);
/// Corner radius of a chip pill, in logical pixels.
const CHIP_RADIUS: ambre_core::Px<ambre_core::View> = ambre_core::Px::<ambre_core::View>::new(8.0);

/// The side of the box the arrow of a vote chip is drawn in, in logical
/// pixels.
const VOTE_SIGN: ambre_core::Px<ambre_core::View> = ambre_core::Px::<ambre_core::View>::new(10.0);

/// What one chip shows.
enum Chip<'a> {
    /// An emoji, then how many chose it.
    Emoji(&'a ambre_bus::Emoji, Count<Reactions>),
    /// How many voted, behind an arrow up (`TOILE-UI-304`).
    Votes(Count<Votes>, Voted),
}

/// Paint the reaction badge row for every element with a count. Pure over
/// `DrawSurface`: host-testable. Called from the overlay pass, unconditionally
/// (badges are always visible), after presence so chips sit above ghosts.
pub fn paint_reactions<S: DrawSurface>(
    surface: &mut S,
    vp: &DisplayViewport,
    cam: &ViewportTransform,
    font_cx: &mut FontContext,
    text_cache: &mut TextCache,
    palette: &Palette,
) {
    if vp.reactions.is_empty() {
        return;
    }
    let w2s = cam.world_to_screen();
    // Walk the display nodes (not the map) so chips paint in z-order and only for
    // elements actually on screen this frame.
    for node in &vp.nodes {
        let DisplayNode::Element(e) = node else {
            continue;
        };
        let Some(counts) = vp.reactions.get(&e.id) else {
            continue;
        };
        let rect = rect_to_screen(e.bounds, &w2s);
        paint_chip_row(surface, counts, rect, font_cx, text_cache, palette);
    }
}

/// Lay out one element's chips left-to-right below its bottom-left corner.
fn paint_chip_row<S: DrawSurface>(
    surface: &mut S,
    counts: &ReactionCounts,
    rect: Rect,
    font_cx: &mut FontContext,
    text_cache: &mut TextCache,
    palette: &Palette,
) {
    let mut x = rect.x0;
    let y = rect.y1 + f64::from(ROW_MARGIN.get());

    // Emoji chips first, in the count's stable sorted order.
    for (emoji, count) in &counts.emoji {
        let edge = paint_chip(
            surface,
            Chip::Emoji(emoji, *count),
            Point::new(x, y),
            font_cx,
            text_cache,
            palette,
        );
        x = f64::from((edge + CHIP_GAP).get());
    }

    // A single trailing vote badge when any vote exists: an arrow up, then the
    // number of voters.
    if counts.vote_count > Count::<Votes>::ZERO {
        paint_chip(
            surface,
            Chip::Votes(counts.vote_count, counts.own_vote),
            Point::new(x, y),
            font_cx,
            text_cache,
            palette,
        );
    }
}

/// Paint one chip (rounded pill + label) with its top-left at `at`.
/// Returns the chip's right edge x, a view coordinate, so the caller can place
/// the next one.
fn paint_chip<S: DrawSurface>(
    surface: &mut S,
    chip: Chip<'_>,
    at: Point,
    font_cx: &mut FontContext,
    text_cache: &mut TextCache,
    palette: &Palette,
) -> ambre_core::Px<ambre_core::View> {
    let (label, lead, voted) = match chip {
        Chip::Emoji(emoji, count) => (format!("{} {count}", emoji.as_str()), 0.0, Voted::No),
        Chip::Votes(count, voted) => {
            let sign = f64::from((VOTE_SIGN + CHIP_GAP).get());
            (count.to_string(), sign, voted)
        }
    };
    let layout = text_cache.get_or_build(
        font_cx,
        &label,
        ambre_canvas::Look::body(
            CHIP_FONT_SIZE,
            ambre_core::Px::<ambre_core::View>::new(1000.0),
        ),
    );
    let text_w = layout.width() as f64;
    let text_h = layout.height() as f64;
    let chip_w = lead + text_w + 2.0 * CHIP_PAD.x;
    let chip_h = text_h + 2.0 * CHIP_PAD.y;

    // Rounded pill background + hairline border, in the theme's header
    // colours, or on the accent for the vote of the user.
    let (ground, edge) = match voted {
        Voted::Yes => (palette.header_active, palette.selection),
        Voted::No => (palette.header_bg, palette.header_border),
    };
    let pill = RoundedRect::from_rect(
        Rect::new(at.x, at.y, at.x + chip_w, at.y + chip_h),
        f64::from(CHIP_RADIUS.get()),
    );
    let path = pill.to_path(0.1);
    surface.fill_path(&path, &Brush::Solid(ground));
    surface.stroke_path(&path, &Brush::Solid(edge), &ambre_draw::Stroke::new(1.0));

    // Label: color emoji glyphs route to the color atlas, digits to the mask
    // atlas -- both from a single layout via the shared `draw_glyphs` chokepoint.
    let brush = Brush::Solid(text_color(palette));
    if let Chip::Votes(..) = chip {
        let sign = vote_sign(Point::new(at.x + CHIP_PAD.x, at.y + chip_h / 2.0));
        surface.fill_path(&sign, &brush);
    }
    for line in layout.lines() {
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let tx = at.x + CHIP_PAD.x + lead + run.offset() as f64;
            let ty = at.y + CHIP_PAD.y + run.baseline() as f64;
            surface.draw_glyphs(
                &run,
                ambre_draw::LayoutText::whole(&label),
                &brush,
                Affine::translate((tx, ty)),
            );
        }
    }
    ambre_core::Px::<ambre_core::View>::new((at.x + chip_w) as f32)
}

/// The arrow up of a vote chip, from the middle of its left side.
fn vote_sign(at: Point) -> BezPath {
    let side = f64::from(VOTE_SIGN.get());
    let to = |x: f64, y: f64| Point::new(at.x + x * side, at.y + (y - 0.5) * side);
    let mut path = BezPath::new();
    path.move_to(to(0.5, 0.0));
    for (x, y) in [
        (1.0, 0.55),
        (0.7, 0.55),
        (0.7, 1.0),
        (0.3, 1.0),
        (0.3, 0.55),
        (0.0, 0.55),
    ] {
        path.line_to(to(x, y));
    }
    path.close_path();
    path
}

/// The non-emoji label colour (vote badges, counts). Emoji ignore it (they carry
/// their own colours), so this only tints the digits and vote text.
fn text_color(palette: &Palette) -> Color {
    palette.cell_text
}

/// Map a world-space rectangle to screen space through `w2s`.
fn rect_to_screen(b: Rect, w2s: &Affine) -> Rect {
    let tl = *w2s * Point::new(b.x0, b.y0);
    let br = *w2s * Point::new(b.x1, b.y1);
    Rect::new(tl.x, tl.y, br.x, br.y)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "reactions_tests.rs"]
mod tests;
