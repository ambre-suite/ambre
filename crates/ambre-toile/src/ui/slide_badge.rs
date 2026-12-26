// ambre-toile/src/ui/slide_badge.rs
// ============================================================================
// The slide number of a frame (`TOILE-UI-492`). A disc in the accent sits
// before the title, so a user reads the deck order on the board itself. The
// title band moves past the disc, for the painter and the hit test alike.
// ============================================================================

use ambre_canvas::{Palette, TextCache};
use ambre_draw::{Affine, Brush, DrawSurface, FontContext, Point, PositionedLayoutItem, Rect};

use super::render::{FRAME_TITLE_GAP, FRAME_TITLE_HEIGHT, FrameTitle, frame_title_box};
use super::tool::world_rect_to_screen;
use super::viewport::ViewportTransform;
use super::walk::BoardWalk;
use crate::message::{DisplayElement, DisplayNode, DisplayViewport};

/// The band of one frame's title: after its slide number when the show plays
/// it (`TOILE-UI-492`), at its left edge otherwise.
pub(crate) fn frame_band(
    vp: &DisplayViewport,
    e: &DisplayElement,
    cam: &ViewportTransform,
    shown: FrameTitle<'_>,
) -> Option<Rect> {
    let screen = world_rect_to_screen(e.bounds, cam);
    let screen = if vp.slides.contains_key(&e.id) {
        let advance = SLIDE_BADGE.get() + SLIDE_BADGE_GAP.get();
        screen.with_origin((screen.x0 + f64::from(advance), screen.y0))
    } else {
        screen
    };
    frame_title_box(screen, shown)
}

/// The diameter of the slide number's disc, a little taller than the title.
const SLIDE_BADGE: ambre_core::Px<ambre_core::View> = ambre_core::Px::<ambre_core::View>::new(18.0);

/// The gap between the slide number's disc and the title after it.
const SLIDE_BADGE_GAP: ambre_core::Px<ambre_core::View> =
    ambre_core::Px::<ambre_core::View>::new(6.0);

/// Paint the slide number of each visible frame the show plays, a disc in the
/// accent before the title (`TOILE-UI-492`). The number is the frame's place in
/// the show, so a user reads the deck order on the board itself.
pub(super) fn paint_slide_badges<S: DrawSurface>(
    surface: &mut S,
    vp: &DisplayViewport,
    cam: &ViewportTransform,
    palette: &Palette,
    font_cx: &mut FontContext,
    text_cache: &mut TextCache,
) {
    let tall = f64::from(FRAME_TITLE_HEIGHT.get());
    let radius = f64::from(SLIDE_BADGE.get()) / 2.0;
    for node in &vp.nodes {
        let DisplayNode::Element(e) = node else {
            continue;
        };
        let Some(rank) = vp.slides.get(&e.id) else {
            continue;
        };
        let screen = world_rect_to_screen(e.bounds, cam);
        let bottom = screen.y0 - f64::from(FRAME_TITLE_GAP.get());
        let centre = Point::new(screen.x0 + radius, bottom - tall / 2.0);
        surface.fill_path(
            &kurbo::Shape::to_path(&kurbo::Circle::new(centre, radius), 0.1),
            &Brush::Solid(palette.selection),
        );
        let label = format!("{}", rank.number());
        paint_label(
            surface,
            centre,
            &label,
            palette,
            BoardWalk {
                font_cx: &mut *font_cx,
                text_cache: &mut *text_cache,
            },
        );
    }
}

/// The size a drawn frame would take, in whole board units: `640 x 360`.
fn frame_size_label(rect: Rect) -> String {
    format!("{:.0} \u{d7} {:.0}", rect.width(), rect.height())
}

/// Paint the size of the frame a drag draws, centred under its box
/// (`TOILE-UI-549`).
pub(super) fn paint_frame_size<S: DrawSurface>(
    surface: &mut S,
    rect: Rect,
    cam: &ViewportTransform,
    palette: &Palette,
    walk: BoardWalk<'_>,
) {
    let screen = world_rect_to_screen(rect, cam);
    let label = frame_size_label(rect);
    let gap = f64::from(FRAME_TITLE_GAP.get());
    let tall = f64::from(SLIDE_BADGE.get());
    let centre = Point::new(screen.center().x, screen.y1 + gap + tall / 2.0);
    let wide = f64::from(label_layout(&label, walk.font_cx, walk.text_cache).width()) + 2.0 * gap;
    let chip = Rect::from_center_size(centre, (wide, tall));
    surface.fill_path(
        &kurbo::Shape::to_path(&chip.to_rounded_rect(tall / 4.0), 0.1),
        &Brush::Solid(palette.selection),
    );
    paint_label(surface, centre, &label, palette, walk);
}

/// The layout of a short label, a little smaller than a frame title.
fn label_layout<'c>(
    label: &str,
    font_cx: &mut FontContext,
    text_cache: &'c mut TextCache,
) -> &'c ambre_draw::Layout<Brush> {
    text_cache.get_or_build(
        font_cx,
        label,
        ambre_canvas::Look::body(
            ambre_core::Px::<ambre_core::View>::new(FRAME_TITLE_HEIGHT.get() * 0.85),
            ambre_core::Px::<ambre_core::View>::new(f32::MAX),
        ),
    )
}

/// Paint `label` centred on `centre`, in the colour that reads on the accent.
fn paint_label<S: DrawSurface>(
    surface: &mut S,
    centre: Point,
    label: &str,
    palette: &Palette,
    walk: BoardWalk<'_>,
) {
    let layout = label_layout(label, walk.font_cx, walk.text_cache);
    let width = f64::from(layout.width());
    let height = f64::from(layout.height());
    for line in layout.lines() {
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let tx = centre.x - width / 2.0 + run.offset() as f64;
            let ty = centre.y - height / 2.0 + run.baseline() as f64;
            surface.draw_glyphs(
                &run,
                ambre_draw::LayoutText::whole(label),
                &Brush::Solid(palette.content_bg),
                Affine::translate((tx, ty)),
            );
        }
    }
}
