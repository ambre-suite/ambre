// ambre-toile/src/ui/render.rs
// ============================================================================
// The Toile screen passes (toile-board-rendering). Toile owns only "what to
// draw": it emits ABSTRACT `DrawSurface` calls. Tessellation, the glyph atlas
// and GPU submission are `ambre-canvas`'s job. So the passes are host-testable
// against `RecordingSurface` (a mock `DrawSurface`): assert the ordered
// `DrawOp` sequence with no GPU.
//
// Two passes:
//   paint_content -- board bg + adaptive grid, then the board walk
//                    (`walk.rs`) under the camera transform, then the frame
//                    titles in screen space.
//   paint_overlay -- selection bounding box + transform handles (screen space).
// ============================================================================

use ambre_core::hash::HashMap;

use crate::message::{
    DisplayElement, DisplayGeom, DisplayNode, DisplayViewport, PresentMode, ShapeKind,
};
use ambre_canvas::{Palette, TextCache};
use ambre_core::id::{Connector, Element, Id};
use ambre_draw::{
    Affine, BezPath, Brush, DocumentWalk, DrawSurface, FontContext, Point, PositionedLayoutItem,
    Rect, Stroke,
};

use crate::logic::animate::AnimatedElement;

use super::grid;
use super::tool::{
    HANDLE_SIZE, Preview, is_group, resize_handle_points, rotate_handle_point, selection_bounds,
    world_rect_to_screen,
};
use super::viewport::ViewportTransform;
pub use super::walk::DecodedImage;
use super::walk::{
    BoardView, BoardWalk, ellipse_path, polyline_path, rect_path, roundrect_path, triangle_path,
};
pub(crate) use super::walk::{paint_label_plate, rotate_about};

/// The media addresses a display list names and the view cannot paint: not in
/// the store, not already asked for, each listed once.
///
/// It is the culled list that is walked, so only what survived the viewport
/// query is asked for. A board of two hundred photographs transfers the ones
/// on screen (`toile-media`).
pub fn missing_media(
    nodes: &[DisplayNode],
    images: &HashMap<ambre_core::Validated<ambre_core::ContentHash>, DecodedImage>,
    requested: &ambre_core::hash::HashSet<ambre_core::Validated<ambre_core::ContentHash>>,
) -> Vec<ambre_core::Validated<ambre_core::ContentHash>> {
    let mut out: Vec<ambre_core::Validated<ambre_core::ContentHash>> = Vec::new();
    for node in nodes {
        let DisplayNode::Element(de) = node else {
            continue;
        };
        let DisplayGeom::Image(Some(hash)) = &de.geom else {
            continue;
        };
        if images.contains_key(hash) || requested.contains(hash) || out.iter().any(|h| h == hash) {
            continue;
        }
        out.push(hash.clone());
    }
    out
}

/// Stroke width, in screen pixels, of the line traced over a selected arrow.
/// Heavier than the arrow itself so the selection reads at any zoom.
const ARROW_SELECT_W: ambre_core::Px<ambre_core::View> =
    ambre_core::Px::<ambre_core::View>::new(3.0);

/// What one frame of the content layer paints: the board, its theme, its
/// decoded images and its overrides. The screen, the PDF export and the
/// benches each fill one.
pub struct Scene<'s> {
    /// The culled, z-ordered nodes of the region drawn.
    pub viewport: &'s DisplayViewport,
    /// The theme the board paints in.
    pub palette: &'s Palette,
    /// Decoded image pixels for this frame, keyed by media hash. An `Image`
    /// element whose hash is present paints real pixels via `draw_image`; one
    /// absent paints a placeholder box (`toile-media`). Empty on a board with
    /// no images or whose media has not yet been decoded.
    pub images: &'s HashMap<ambre_core::Validated<ambre_core::ContentHash>, DecodedImage>,
    /// Smart Animate overrides for an in-flight slide transition. Keyed by
    /// element id, each replaces the element's transform, bounds, opacity and
    /// fill for this frame. Empty when no transition is active. Fade-only ids
    /// (a new or gone element) still appear here so their opacity ramp holds.
    pub anim: &'s HashMap<Id<Element>, AnimatedElement>,
    /// Whether this user shows the grid. A hidden grid leaves the ground bare.
    pub grid: grid::GridShown,
}

/// Paint the persistent content layer: board background + adaptive grid, then
/// the board walk under the camera transform, then the frame titles.
///
/// The walk draws what the PDF page draws, from the same view, at board units
/// (`CANVAS-074`). The camera is the only thing the screen adds to it.
/// `mode` is presentation focus mode: the UI hides the board grid so the
/// audience sees only the slide content.
pub fn paint_content<S: DrawSurface>(
    surface: &mut S,
    cam: &ViewportTransform,
    scene: Scene<'_>,
    walk: BoardWalk<'_>,
    editing: Option<&super::edit::EditTarget>,
    mode: PresentMode,
) {
    let Scene {
        viewport: vp,
        palette,
        images,
        anim,
        grid: shown,
    } = scene;
    let BoardWalk {
        font_cx,
        text_cache,
    } = walk;
    // 1. Background + adaptive grid (screen space). Focus mode drops the grid.
    let ground = grid::GroundColours::of(palette, vp.ground);
    if mode.is_presenting() || shown == grid::GridShown::Hidden {
        grid::paint_background(surface, cam, ground);
    } else {
        grid::paint_grid(surface, cam, ground, vp.grid_unit);
    }

    // 2. The board walk, in board units under the camera. The body or the
    // caption under inline edit is left out: the editor overlay paints its
    // live buffer instead.
    let view = BoardView {
        viewport: vp,
        palette,
        images,
        // The screen draws decoded pixels alone (`TOILE-IO-034`).
        files: &crate::ui::walk::StoredPictures::default(),
        anim,
        muted_body: editing.and_then(|t| t.element()),
        muted_caption: editing.and_then(|t| t.connector()),
    };
    surface.push_transform(cam.world_to_screen());
    BoardWalk {
        font_cx,
        text_cache,
    }
    .walk(&view, cam.visible_world(), surface);
    surface.pop_transform();

    // 3. Frame titles, in screen space, so a title reads the same at every
    // zoom. A title is board structure, not content: the page does not print
    // it, and a presentation drops it with the grid (`TOILE-255`).
    if !mode.is_presenting() {
        paint_frame_titles(surface, vp, cam, palette, font_cx, text_cache, editing);
    }
}

/// The screen-space rotation (radians) to apply to the selection box + handles of
/// a single selected element. That is its live gesture angle when a resize /
/// rotate / move is in flight, else the angle baked into its display transform.
/// `0.0` when the id is not in the culled set.
fn selection_rotation(
    id: &Id<Element>,
    vp: &DisplayViewport,
    gesture: &HashMap<Id<Element>, AnimatedElement>,
) -> ambre_core::Radians {
    if let Some(a) = gesture.get(id) {
        return a.rotation;
    }
    vp.nodes
        .iter()
        .find_map(|n| match n {
            DisplayNode::Element(e) if &e.id == id => {
                let c = e.transform.as_coeffs();
                Some(ambre_core::Radians::new(c[1].atan2(c[0])))
            }
            _ => None,
        })
        .unwrap_or(ambre_core::Radians::ZERO)
}

/// The marks of one frame the overlay paints over the board.
pub struct Marks<'m> {
    /// The selected elements.
    pub selection: &'m [Id<Element>],
    /// The live gesture preview, if a gesture is in flight.
    pub preview: Option<&'m Preview>,
    /// The elements the find matches.
    pub find_hits: &'m [Id<Element>],
    /// The focused find match.
    pub find_focus: Option<&'m Id<Element>>,
    /// Live transform overrides for an in-flight resize, rotate or move. The
    /// selection box and handles of a selected id with an entry follow its
    /// preview bounds, not the committed geometry. They stay on the object
    /// during the drag. Empty at rest.
    pub gesture: &'m HashMap<Id<Element>, AnimatedElement>,
    /// The selected arrow, if one is (`toile-connectors`). Exclusive with
    /// `selection`, so at most one of the two boxes is drawn.
    pub arrow: Option<&'m Id<Connector>>,
}

/// Paint the transient overlay: find highlights, the selection bounding box + 8
/// resize handles + the rotate handle, in screen space (`toile-selection`, pass 3).
/// The selection box is skipped for an empty selection, but find
/// highlights are painted regardless (a search can be active with nothing
/// selected).
///
/// `present` is presentation mode. It skips every editing surface of this pass:
/// the gesture preview, the arrow box, the find highlights, the selection box
/// and its handles (`TOILE-UI-083`). A slide is what the room is looking at.
/// The link badges stay: following a link is navigation, and a presenter uses
/// it.
pub fn paint_overlay<S: DrawSurface>(
    surface: &mut S,
    vp: &DisplayViewport,
    cam: &ViewportTransform,
    palette: &Palette,
    marks: Marks<'_>,
    mode: PresentMode,
) {
    let Marks {
        selection,
        preview,
        find_hits,
        find_focus,
        gesture,
        arrow,
    } = marks;
    if mode.is_presenting() {
        // Navigation only: a badge says a slide carries a link.
        paint_link_badges(surface, vp, cam, palette);
        return;
    }
    // Live gesture preview (world -> screen), a thin outline / trail.
    if let Some(p) = preview {
        paint_preview(surface, p, cam, palette);
    }

    // A selected arrow gets its line traced in the selection colour and a handle
    // on each end, which is what a re-aim grabs (`toile-connectors`).
    if let Some(id) = arrow {
        paint_arrow_selection(surface, id, vp, cam, palette);
    }

    // Link badges (`toile-links`): one per linked element, in screen space so
    // they keep their size through the zoom. They are always painted rather
    // than shown on hover: a link nobody can see is a link nobody follows.
    paint_link_badges(surface, vp, cam, palette);

    // Find highlights: outline every matching element visible in the
    // culled set, with a heavier outline on the focused hit. Off-screen hits
    // simply have no box until the camera (recentered on `focus`) brings them in.
    paint_find_highlights(surface, find_hits, find_focus, vp, cam, palette);

    let Some(wb) = selection_preview_bounds(selection, vp, gesture) else {
        return;
    };
    let b = world_rect_to_screen(wb, cam);
    // A single selected element carries the box + handles rotated with it; a
    // multi-selection keeps an axis-aligned union box (no shared rotation). The
    // camera has no rotation, so the element's world angle is also its screen
    // angle.
    //
    // The rotation is applied by mapping each corner / handle point through a
    // screen-space rotation about `b`'s center, NOT via `push_transform`. The
    // WgpuSurface's `stroke_rect` / `fill_rect` degrade a rotated rect to its
    // axis-aligned bounding box, since they only carry an AABB. A pushed rotation
    // would paint a bigger upright box instead. `stroke_line` maps its endpoints
    // through the transform faithfully, so the box is drawn as four rotated edges.
    // Each handle square is drawn axis-aligned (screen-aligned, Miro-style) at its
    // rotated center.
    let single = match selection {
        [only] => Some(only),
        _ => None,
    };
    let theta = single.map_or(ambre_core::Radians::ZERO, |only| {
        selection_rotation(only, vp, gesture)
    });
    let place = |p: Point| {
        if theta == ambre_core::Radians::ZERO {
            p
        } else {
            rotate_about(b.center(), theta) * p
        }
    };

    // A lone shape wears the outline of the mockup and four hollow corner
    // squares. The outline is an accent line a few pixels outside the shape,
    // its rounded corners included. It has no rotate handle: the angle field
    // of the context panel turns it (`TOILE-UI-229`, `TOILE-UI-442`).
    if let Some(only) = single.filter(|only| !is_group(only, vp)) {
        if let Some(e) = displayed_element(vp, only) {
            paint_shape_outline(surface, e, wb, cam, theta, palette);
        }
        for (_, p) in resize_handle_points(b) {
            draw_hollow_handle(surface, place(p), palette);
        }
        return;
    }

    // Bounding box. Axis-aligned: the crisp `stroke_rect` fast path. Rotated: four
    // `stroke_line` edges between the rotated corners (stroke_rect would degrade to
    // an upright AABB on the WgpuSurface, see above).
    if theta == ambre_core::Radians::ZERO {
        surface.stroke_rect(
            b,
            palette.selection,
            ambre_core::Px::<ambre_core::Surface>::new(1.5),
        );
    } else {
        let c = [
            place(Point::new(b.x0, b.y0)),
            place(Point::new(b.x1, b.y0)),
            place(Point::new(b.x1, b.y1)),
            place(Point::new(b.x0, b.y1)),
        ];
        for (a, d) in c.iter().zip(c.iter().cycle().skip(1)) {
            surface.stroke_line(
                ambre_draw::Line::new((a.x, a.y), (d.x, d.y)),
                palette.selection,
                ambre_core::Px::<ambre_core::Surface>::new(1.5),
            );
        }
    }

    // A lone group keeps its rotate handle: a short stem above the top edge,
    // then the knob. The context panel offers no angle for a group
    // (`TOILE-UI-391`).
    // A multi-selection wears its box alone (`TOILE-UI-230`).
    if single.is_some() {
        let stem_base = place(Point::new(b.center().x, b.y0));
        let knob = place(rotate_handle_point(b));
        surface.stroke_line(
            ambre_draw::Line::new((stem_base.x, stem_base.y), (knob.x, knob.y)),
            palette.selection,
            ambre_core::Px::<ambre_core::Surface>::new(1.0),
        );
        draw_handle(surface, knob, palette);
    }
}

/// The gap between a selected shape and its outline, in screen pixels: the
/// `outline-offset` of the mockup.
const OUTLINE_GAP: ambre_core::Px<ambre_core::View> = ambre_core::Px::<ambre_core::View>::new(4.0);

/// The width of the outline of a selected shape, in screen pixels.
const OUTLINE_WIDTH: ambre_core::Px<ambre_core::View> =
    ambre_core::Px::<ambre_core::View>::new(2.0);

/// The displayed element `id`, when the culled set holds it.
fn displayed_element<'a>(vp: &'a DisplayViewport, id: &Id<Element>) -> Option<&'a DisplayElement> {
    vp.nodes.iter().find_map(|n| match n {
        DisplayNode::Element(e) if &e.id == id => Some(e),
        _ => None,
    })
}

/// The outline of the lone selected shape `e` over its world box `wb`. It is
/// the box grown by [`OUTLINE_GAP`]. An ellipse takes an ellipse, and a
/// rounded card a rounded box whose radius grows by the same gap. The path is
/// built in world units and mapped to the screen. It then turns by `theta`
/// about the centre, so it follows the shape at every zoom and angle.
fn paint_shape_outline<S: DrawSurface>(
    surface: &mut S,
    e: &DisplayElement,
    wb: Rect,
    cam: &ViewportTransform,
    theta: ambre_core::Radians,
    palette: &Palette,
) {
    surface.stroke_path(
        &shape_outline(e, wb, cam, theta),
        &Brush::Solid(palette.selection),
        &Stroke::new(OUTLINE_WIDTH.surface_length().get()),
    );
}

/// The screen path of the outline [`paint_shape_outline`] strokes.
fn shape_outline(
    e: &DisplayElement,
    wb: Rect,
    cam: &ViewportTransform,
    theta: ambre_core::Radians,
) -> BezPath {
    let gap = cam.to_board(OUTLINE_GAP).get();
    let grown = wb.inflate(gap, gap);
    let world = match e.geom {
        DisplayGeom::Ellipse(_) => ellipse_path(grown),
        DisplayGeom::Rect(_) | DisplayGeom::Sticky(_) if e.style.corner.get() > 0.0 => {
            let half = wb.width().min(wb.height()) / 2.0;
            roundrect_path(grown, f64::from(e.style.corner.get()).min(half) + gap)
        }
        _ => rect_path(grown),
    };
    let screen_box = world_rect_to_screen(wb, cam);
    let turn = if theta == ambre_core::Radians::ZERO {
        Affine::IDENTITY
    } else {
        rotate_about(screen_box.center(), theta)
    };
    turn * cam.world_to_screen() * world
}

/// Paint an in-flight gesture preview. Marquee is a thin screen-space outline.
/// The shape / connector / pen / stroke previews are drawn in world space under
/// the camera transform with a zoom-compensated 1.5 px line. They track the
/// geometry they will commit to.
fn paint_preview<S: DrawSurface>(
    surface: &mut S,
    preview: &Preview,
    cam: &ViewportTransform,
    palette: &Palette,
) {
    if let Preview::Marquee(m) = preview {
        let s = world_rect_to_screen(*m, cam);
        surface.stroke_rect(
            s,
            palette.selection,
            ambre_core::Px::<ambre_core::Surface>::new(1.0),
        );
        return;
    }

    let brush = Brush::Solid(palette.selection);
    // A screen-constant width: `n` view pixels, in board units at this zoom.
    let px = |n: f32| {
        Stroke::new(
            cam.to_board(ambre_core::Px::<ambre_core::View>::new(n))
                .get(),
        )
    };
    surface.push_transform(cam.world_to_screen());
    match preview {
        Preview::Marquee(_) => {} // handled above
        Preview::Shape { kind, rect } => match kind {
            ShapeKind::Rect => surface.stroke_path(&rect_path(*rect), &brush, &px(1.5)),
            ShapeKind::Ellipse => surface.stroke_path(&ellipse_path(*rect), &brush, &px(1.5)),
            ShapeKind::Triangle => surface.stroke_path(&triangle_path(*rect), &brush, &px(1.5)),
            ShapeKind::Line => {
                let mut p = BezPath::new();
                p.move_to((rect.x0, rect.y0));
                p.line_to((rect.x1, rect.y1));
                surface.stroke_path(&p, &brush, &px(1.5));
            }
            ShapeKind::Path => {}
        },
        Preview::Connector { from, to } => {
            let mut p = BezPath::new();
            p.move_to(*from);
            p.line_to(*to);
            surface.stroke_path(&p, &brush, &px(1.5));
        }
        Preview::Pen(path) => surface.stroke_path(path, &brush, &px(1.5)),
        Preview::Stroke(pts) => surface.stroke_path(&polyline_path(pts), &brush, &px(2.0)),
    }
    surface.pop_transform();
}

/// The world-space AABB of a displayed element, or `None` when the id is not in
/// the culled set (an off-screen match).
fn element_bounds(vp: &DisplayViewport, id: &Id<Element>) -> Option<Rect> {
    vp.nodes.iter().find_map(|n| match n {
        DisplayNode::Element(e) if &e.id == id => Some(e.bounds),
        _ => None,
    })
}

/// World union AABB of the selection for the overlay box, honoring any in-flight
/// gesture override. A selected id present in `gesture` contributes its live
/// preview bounds, otherwise its committed display bounds. `None` when nothing
/// selected is in the culled set.
fn selection_preview_bounds(
    selection: &[Id<Element>],
    vp: &DisplayViewport,
    gesture: &HashMap<Id<Element>, AnimatedElement>,
) -> Option<Rect> {
    if gesture.is_empty() {
        return selection_bounds(selection, vp);
    }
    let mut acc: Option<Rect> = None;
    for id in selection {
        let b = gesture
            .get(id)
            .map(|a| a.bounds)
            .or_else(|| element_bounds(vp, id));
        if let Some(b) = b {
            acc = Some(match acc {
                Some(r) => r.union(b),
                None => b,
            });
        }
    }
    acc
}

/// Outline the find matches present in the culled set. Every hit gets
/// a light box; the focused hit gets a heavier one in the selection accent so it
/// stands out as the current match.
fn paint_find_highlights<S: DrawSurface>(
    surface: &mut S,
    hits: &[Id<Element>],
    focus: Option<&Id<Element>>,
    vp: &DisplayViewport,
    cam: &ViewportTransform,
    palette: &Palette,
) {
    for id in hits {
        let Some(wb) = element_bounds(vp, id) else {
            continue;
        };
        let sb = world_rect_to_screen(wb, cam);
        let is_focus = focus == Some(id);
        // The focused match reads as "current" in the selection accent; the rest
        // use the header-active amber as a softer match tint.
        let (color, width) = if is_focus {
            (palette.selection, 2.5)
        } else {
            (palette.header_active, 1.5)
        };
        surface.stroke_rect(sb, color, ambre_core::Px::<ambre_core::Surface>::new(width));
    }
}

/// Trace a selected arrow and put a handle on each end. The arrow has no box.
/// A rectangle around a diagonal line would cover half the diagram and say
/// nothing about which end a drag would move. The line itself is the
/// selection feedback (`toile-connectors`).
fn paint_arrow_selection<S: DrawSurface>(
    surface: &mut S,
    id: &Id<Connector>,
    vp: &DisplayViewport,
    cam: &ViewportTransform,
    palette: &Palette,
) {
    let Some(path) = super::arrow::path_of(vp, id) else {
        return; // the arrow left the culled set, or an endpoint is gone
    };
    let Some((from, to)) = super::arrow::endpoints(path) else {
        return;
    };
    surface.push_transform(cam.world_to_screen());
    surface.stroke_path(
        path,
        &Brush::Solid(palette.selection),
        &Stroke::new(cam.to_board(ARROW_SELECT_W).get()),
    );
    surface.pop_transform();
    let w2s = cam.world_to_screen();
    draw_handle(surface, w2s * from, palette);
    draw_handle(surface, w2s * to, palette);
}

/// Draw the badge of every linked element in the culled frame. Each is a
/// small filled square outside the top-right corner, with a chain-link notch
/// cut as two short strokes. The notch makes it read as a link and not as a
/// resize handle (`toile-links`).
fn paint_link_badges<S: DrawSurface>(
    surface: &mut S,
    vp: &DisplayViewport,
    cam: &ViewportTransform,
    palette: &Palette,
) {
    for e in super::link::linked(vp) {
        let b = super::link::badge_rect(world_rect_to_screen(e.bounds, cam));
        surface.fill_path(&roundrect_path(b, 3.0), &Brush::Solid(palette.selection));
        // Two short bars on the diagonal: the smallest mark that reads as a
        // chain at this size.
        let (cx, cy) = (b.center().x, b.center().y);
        let r = b.width() * 0.22;
        surface.stroke_line(
            ambre_draw::Line::new((cx - r * 1.6, cy + r), (cx + r * 0.4, cy - r)),
            palette.content_bg,
            ambre_core::Px::<ambre_core::Surface>::new(1.5),
        );
        surface.stroke_line(
            ambre_draw::Line::new((cx - r * 0.4, cy + r), (cx + r * 1.6, cy - r)),
            palette.content_bg,
            ambre_core::Px::<ambre_core::Surface>::new(1.5),
        );
    }
}

/// Height of a frame's title band in screen pixels, and the font size inside
/// it (`TOILE-253`). Screen space, so a title reads the same at every zoom,
/// like the link badges and the comment pins.
pub const FRAME_TITLE_HEIGHT: ambre_core::Px<ambre_core::View> =
    ambre_core::Px::<ambre_core::View>::new(14.0);

/// Gap between the title's baseline band and the frame's own top edge.
const FRAME_TITLE_GAP: ambre_core::Px<ambre_core::View> =
    ambre_core::Px::<ambre_core::View>::new(4.0);

/// What a frame's band shows, and whether it is the frame's own title
/// (`TOILE-253`).
///
/// A frame nobody named shows a placeholder instead of nothing, so there is
/// always something to read and something to double-click. The placeholder
/// names no rank. The deck panel numbers a frame by its place in the deck, and
/// a second numbering here would call one frame two different things.
pub fn frame_title_label(title: &str) -> FrameTitle<'_> {
    let title = title.trim();
    if title.is_empty() {
        FrameTitle::Untitled
    } else {
        FrameTitle::Named(title)
    }
}

/// What a frame's band shows: the title somebody typed, or the placeholder
/// of a frame nobody named.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FrameTitle<'a> {
    /// The frame's own title, trimmed.
    Named(&'a str),
    /// No title: the band shows [`FrameTitle::PLACEHOLDER`].
    Untitled,
}

impl<'a> FrameTitle<'a> {
    /// What the band of an unnamed frame reads.
    pub const PLACEHOLDER: &'static str = "Untitled frame";

    /// The text the band draws.
    pub fn label(self) -> &'a str {
        match self {
            Self::Named(title) => title,
            Self::Untitled => ambre_commands::tr!("Untitled frame", "Cadre sans titre"),
        }
    }
}

/// A typed title prints as its length alone (`ZK-006`).
impl std::fmt::Debug for FrameTitle<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let len = match self {
            Self::Named(title) => Some(ambre_core::Redacted::new(title)),
            Self::Untitled => None,
        };
        f.debug_tuple("FrameTitle").field(&len).finish()
    }
}

/// Every frame of the visible set, with the band it draws and what is in it, in
/// paint order (`TOILE-253`). One source for the painter, the hit test and the
/// editor, so the three cannot disagree on where a title is.
pub fn frame_bands<'a>(
    vp: &'a DisplayViewport,
    cam: &'a ViewportTransform,
) -> impl Iterator<Item = (&'a DisplayElement, Rect, FrameTitle<'a>)> {
    vp.nodes.iter().filter_map(move |node| {
        let DisplayNode::Element(e) = node else {
            return None;
        };
        let DisplayGeom::Frame(title) = &e.geom else {
            return None;
        };
        let shown = frame_title_label(title);
        let band = frame_band(vp, e, cam, shown)?;
        Some((e, band, shown))
    })
}

/// The band of one frame's title: after its slide number when the show plays
/// it (`TOILE-UI-492`), at its left edge otherwise.
pub fn frame_band(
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

/// The screen-space box a frame's title occupies, above its top-left corner
/// (`TOILE-253`), or `None` when there is nothing to draw.
///
/// `screen` is the frame's box already projected. The band sits outside the
/// frame, so it never covers the content a user put inside it. Its width is an
/// estimate of the glyphs. The exact advance is known only once the text is
/// shaped, and the hit target has to exist without a font at all
/// (`TOILE-254`).
pub fn frame_title_box(screen: Rect, title: FrameTitle<'_>) -> Option<Rect> {
    let title = title.label().trim();
    if title.is_empty() {
        return None;
    }
    // ~0.6 em per character, the same estimate the SVG import seeds a text box
    // with. A title is one short line, so the error is a few pixels of hit
    // target rather than a layout.
    let tall = f64::from(FRAME_TITLE_HEIGHT.get());
    let w = (title.chars().count() as f64) * tall * 0.6;
    let bottom = screen.y0 - f64::from(FRAME_TITLE_GAP.get());
    Some(Rect::new(screen.x0, bottom - tall, screen.x0 + w, bottom))
}

/// Paint each visible frame's title above it, in screen space (`TOILE-253`).
///
/// Skipped in presentation mode: a slide shows the board's content, not the
/// board's structure (`TOILE-255`).
fn paint_frame_titles<S: DrawSurface>(
    surface: &mut S,
    vp: &DisplayViewport,
    cam: &ViewportTransform,
    palette: &Palette,
    font_cx: &mut FontContext,
    text_cache: &mut TextCache,
    editing: Option<&super::edit::EditTarget>,
) {
    let editing = editing.and_then(|t| t.frame_title());
    paint_slide_badges(surface, vp, cam, palette, font_cx, text_cache);
    for (e, band, shown) in frame_bands(vp, cam) {
        // The title under edit is painted by the editor overlay instead, as an
        // element's body is (`TOILE-261`).
        if editing == Some(&e.id) {
            continue;
        }
        let layout = text_cache.get_or_build(
            font_cx,
            shown.label(),
            ambre_canvas::Look::body(
                FRAME_TITLE_HEIGHT,
                ambre_core::Px::<ambre_core::View>::new(f32::MAX),
            ),
        );
        // A placeholder reads as the absence it is: the secondary ink, not the
        // ink of a title somebody typed.
        let brush = Brush::Solid(match shown {
            FrameTitle::Named(_) => palette.cell_text,
            FrameTitle::Untitled => palette.header_text,
        });
        for line in layout.lines() {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(run) = item else {
                    continue;
                };
                let tx = band.x0 + run.offset() as f64;
                let ty = band.y0 + run.baseline() as f64;
                surface.draw_glyphs(
                    &run,
                    ambre_draw::LayoutText::whole(shown.label()),
                    &brush,
                    Affine::translate((tx, ty)),
                );
            }
        }
    }
}

/// Paint the slide number of each visible frame the show plays, a disc in the
/// accent before the title (`TOILE-UI-492`). The number is the frame's place in
/// the show, so a user reads the deck order on the board itself.
fn paint_slide_badges<S: DrawSurface>(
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
        let layout = text_cache.get_or_build(
            font_cx,
            &label,
            ambre_canvas::Look::body(
                ambre_core::Px::<ambre_core::View>::new(FRAME_TITLE_HEIGHT.get() * 0.85),
                ambre_core::Px::<ambre_core::View>::new(f32::MAX),
            ),
        );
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
                    ambre_draw::LayoutText::whole(&label),
                    &Brush::Solid(palette.content_bg),
                    Affine::translate((tx, ty)),
                );
            }
        }
    }
}

/// A small filled square handle centered on `p`.
fn draw_handle<S: DrawSurface>(surface: &mut S, p: Point, palette: &Palette) {
    let h = f64::from(HANDLE_SIZE.get()) / 2.0;
    surface.fill_rect(
        Rect::new(p.x - h, p.y - h, p.x + h, p.y + h),
        palette.selection,
    );
}

/// A hollow corner square of a selected shape, centred on `p`: the ground of
/// the board inside an accent border, as the mockup draws it.
fn draw_hollow_handle<S: DrawSurface>(surface: &mut S, p: Point, palette: &Palette) {
    let h = f64::from(HANDLE_SIZE.get()) / 2.0;
    let square = Rect::new(p.x - h, p.y - h, p.x + h, p.y + h);
    surface.fill_rect(square, palette.content_bg);
    surface.stroke_rect(
        square,
        palette.selection,
        ambre_core::Px::<ambre_core::Surface>::new(1.5),
    );
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;
