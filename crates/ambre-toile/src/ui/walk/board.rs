//! The board walk, its pictures and its ink.

use super::super::label::{LABEL_FONT_SIZE, label_rect};
use super::body::paint_text;
use super::chart::{ChartLayouts, paint_chart};
use super::ink::{SHAPE_LABEL_SIZE, shape_ink, sticky_ink};
use super::paths::{
    arrow_head, ellipse_path, polyline_path, rect_path, roundrect_into, roundrect_path,
};
use crate::logic::animate::AnimatedElement;
use crate::logic::fit::refit;
use crate::message::{
    DisplayConnector, DisplayElement, DisplayGeom, DisplayNode, DisplayViewport, ElementStyle,
    FlowShape,
};
use ambre_canvas::{Palette, TextCache};
use ambre_core::Flag as _;
use ambre_core::hash::HashMap;
use ambre_core::id::{Connector, Element, Id};
use ambre_core::{Board, Doc, Px, Rgba, StoredBoard};
use ambre_draw::{
    Affine, Alignment, BezPath, Brush, Color, DocumentWalk, DrawSurface, EncodedImage, FontContext,
    ImageKey, ImageSource, Point, PositionedLayoutItem, Rect, Size, Stroke,
};

/// A decoded raster image ready to paint: non-premultiplied RGBA8 pixels
/// (row-major, `width * height * 4` bytes) plus native dimensions.
///
/// Keyed by the element's blake2b media hash (`DisplayGeom::Image`). A hash
/// absent from the map means the pixels have not arrived. The element paints a
/// placeholder box instead until a later frame carries them.
///
/// The screen holds the thumbnail first, then the stored file decoded at the
/// sharp edge while the frame wants it (`TOILE-IO-035`, `TOILE-IO-208`).
pub struct DecodedImage {
    pub pixels: ambre_core::Payload<ambre_core::RgbaPixels>,
    pub size: ambre_core::Size<ambre_core::Px<ambre_core::Image>>,
}

/// A picture as its file stores it, at the resolution it was stored at
/// (`TOILE-IO-100`). Only a print back end draws it
/// ([`DrawSurface::draw_encoded_image`]): the walk never decodes it, so a
/// full-size photograph costs this thread no pixel.
#[derive(Debug, Clone)]
pub struct StoredPicture {
    pub format: ambre_draw::EncodedFormat,
    /// The whole file, as the Sync worker opened it.
    pub bytes: ambre_core::Payload<ambre_core::MediaBytes>,
    /// The pixel size its header declares.
    pub size: ambre_core::Size<ambre_core::Px<ambre_core::Image>>,
}

/// The stored files an export draws, keyed by media hash. The screen holds
/// none: a screen back end draws nothing for an encoded picture.
pub type StoredPictures = HashMap<ambre_core::Validated<ambre_core::ContentHash>, StoredPicture>;

/// Inner padding, in board units, between an element's border and its body,
/// and between a caption's plate and its words. The inline editor applies the
/// same inset, so a body does not move when an edit opens or closes.
pub(crate) const TEXT_PAD: Px<Board> = Px::<Board>::new(4.0);

/// The inset of a note body, in board units: the 12 px padding of the
/// mockup's note at its board zoom of 75 percent (`TOILE-UI-457`).
pub(crate) const NOTE_PAD: Px<Board> = Px::<Board>::new(16.0);

/// The board as the walk reads it.
pub struct BoardView<'v> {
    /// The culled, z-ordered nodes, already derived for the region drawn.
    pub viewport: &'v DisplayViewport,
    /// The theme the board paints in.
    pub palette: &'v Palette,
    /// Decoded image pixels, keyed by media hash (`toile-media`).
    pub images: &'v HashMap<ambre_core::Validated<ambre_core::ContentHash>, DecodedImage>,
    /// Stored files, which win over `images` for the same hash. Empty on the
    /// screen.
    pub files: &'v StoredPictures,
    /// The charts of `viewport`, laid out already. One that is missing draws
    /// nothing.
    pub charts: &'v ChartLayouts,
    /// Smart Animate or gesture overrides, keyed by element id. Each replaces
    /// the element's transform, bounds, opacity and fill. Empty at rest.
    pub anim: &'v HashMap<Id<Element>, AnimatedElement>,
    /// The body this view leaves out, because the inline editor paints it.
    pub muted_body: Option<&'v Id<Element>>,
    /// The caption this view leaves out, for the same reason.
    pub muted_caption: Option<&'v Id<Connector>>,
}

/// The board walk, holding the shaping context and the layout cache it lays
/// the bodies out with.
pub struct BoardWalk<'t> {
    pub font_cx: &'t mut FontContext,
    pub text_cache: &'t mut TextCache,
}

impl DocumentWalk for BoardWalk<'_> {
    type View<'v> = BoardView<'v>;

    /// Draw the board inside `region`, clipped to it. The page passes its
    /// frame, so neighbouring content never bleeds onto a slide; the screen
    /// passes what it shows.
    fn walk<S: DrawSurface>(&mut self, view: &BoardView<'_>, region: Rect, surface: &mut S) {
        self.draw(view, region, surface);
    }
}

impl BoardWalk<'_> {
    /// The walk itself, compiled once for the screen and the PDF.
    fn draw(&mut self, view: &BoardView<'_>, region: Rect, surface: &mut dyn DrawSurface) {
        surface.push_clip(region);
        let nodes = &view.viewport.nodes;
        let ink = super::ground::ground_ink(view.palette, view.viewport.ground);
        // 1. Shapes, paths, strokes and connectors, in z-order.
        for node in nodes {
            match node {
                DisplayNode::Element(e) => {
                    paint_element(surface, e, view, view.anim.get(&e.id), ink);
                }
                DisplayNode::Connector(c) => paint_connector(surface, c, ink),
            }
        }
        // 2. Sticky and text bodies, and shape labels. A sticky or a shape
        // draws its text in an ink chosen for its fill; a text element draws
        // in its `fill`.
        for node in nodes {
            let DisplayNode::Element(e) = node else {
                continue;
            };
            let (Some(text), Some(host)) = (e.geom.body(), TextHost::of(e.kind)) else {
                continue;
            };
            if view.muted_body == Some(&e.id) {
                continue;
            }
            paint_text(
                surface,
                e,
                text,
                host,
                view.palette,
                self,
                view.anim.get(&e.id),
            );
        }
        // 3. Connector captions, after the bodies, so a caption stays readable
        // over whatever the arrow crosses (`toile-connectors`).
        for node in nodes {
            let DisplayNode::Connector(c) = node else {
                continue;
            };
            if c.label.is_empty() || view.muted_caption == Some(&c.id) {
                continue;
            }
            paint_label(surface, c, view.palette, self);
        }
        surface.pop_clip();
    }
}

/// The smallest size a note body takes, in world units: the floor of the
/// legible range its automatic size keeps to (`TOILE-UI-263`, `TOILE-UI-448`).
pub(crate) const STICKY_FONT_FLOOR: Px<Doc> = Px::<Doc>::new(8.0);

/// The body font size (world units) for a sticky of the given bounds. It scales
/// with the note so the text "adapts to the size of the note" (feedback). A
/// fraction of the shorter side, clamped to a legible range. Shared with the
/// inline editor so the in-edit size matches the committed one (`edit.rs`).
pub(crate) fn sticky_font_size(bounds: Rect) -> Px<Doc> {
    let shorter = bounds.width().min(bounds.height()) as f32;
    Px::<Doc>::new((shorter * 0.16).clamp(STICKY_FONT_FLOOR.get(), 48.0))
}

/// The element a body of text belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextHost {
    /// A free text element: its `fill` is its glyph colour.
    Text,
    /// A sticky note: its `fill` is the card, and the body auto-sizes.
    Sticky,
    /// A shape with an area: its `fill` is the shape. Its label sits centred
    /// in its box (`TOILE-310`), in the ink of its fill (`TOILE-311`).
    Shape,
}

impl TextHost {
    /// The host an element of `kind` gives its body, or `None` for a kind
    /// that carries no body.
    #[must_use]
    pub fn of(kind: crate::message::ElementKind) -> Option<Self> {
        match kind {
            crate::message::ElementKind::Sticky => Some(Self::Sticky),
            crate::message::ElementKind::Text => Some(Self::Text),
            k if k.carries_body() => Some(Self::Shape),
            _ => None,
        }
    }

    /// The space between the edge of the element and its body. A note takes
    /// the padding of the mockup, and every other body the narrow one
    /// (`TOILE-UI-457`).
    #[must_use]
    pub fn inset(self) -> Px<Board> {
        match self {
            Self::Sticky => NOTE_PAD,
            Self::Text | Self::Shape => TEXT_PAD,
        }
    }

    /// The face a body draws in (`TOILE-315`). A label draws at the medium
    /// weight of the mockup, and a note and a text at the regular one. A
    /// bold body takes the bold face whatever its host.
    #[must_use]
    pub fn face_weight(
        self,
        weight: ambre_core::Bounded<ambre_core::FontWeight>,
    ) -> ambre_canvas::FaceWeight {
        match self {
            _ if weight.is_bold() => ambre_canvas::FaceWeight::Bold,
            Self::Shape => ambre_canvas::FaceWeight::Medium,
            Self::Text | Self::Sticky => ambre_canvas::FaceWeight::Regular,
        }
    }

    /// The weight on the CSS scale the inline editor pins for a body of
    /// `weight`. It is the weight of [`Self::face_weight`], so a body keeps
    /// its face when an edit opens (`TOILE-315`).
    #[must_use]
    pub fn editor_weight(
        self,
        weight: ambre_core::Bounded<ambre_core::FontWeight>,
    ) -> ambre_core::Bounded<ambre_core::FontWeight> {
        match self.face_weight(weight) {
            ambre_canvas::FaceWeight::Medium => {
                ambre_core::Bounded::<ambre_core::FontWeight>::MEDIUM
            }
            ambre_canvas::FaceWeight::Regular | ambre_canvas::FaceWeight::Bold => weight,
        }
    }

    /// How far apart the lines of the body are set (`TOILE-UI-458`). A note
    /// sets them 1.45 times its size apart, as the mockup's note inherits
    /// from the shell. A label or a text keeps the metrics of its face.
    #[must_use]
    pub fn line_height(self) -> ambre_canvas::LineHeight {
        match self {
            Self::Sticky => ambre_canvas::LineHeight::Shell,
            Self::Text | Self::Shape => ambre_canvas::LineHeight::Metrics,
        }
    }

    /// How the lines of the body align across its box: a label is centred,
    /// a note and a text start at the left edge.
    #[must_use]
    pub fn alignment(self) -> Alignment {
        match self {
            Self::Shape => Alignment::Center,
            Self::Text | Self::Sticky => Alignment::Start,
        }
    }

    /// The side and the place in height a body takes when its style names
    /// neither (`TOILE-UI-503`, `TOILE-UI-504`), as a file format spells them.
    #[must_use]
    pub fn seat(self) -> (ambre_core::TextAlign, ambre_core::cell::CellVAlign) {
        use ambre_core::TextAlign;
        use ambre_core::cell::CellVAlign;
        match self {
            Self::Shape => (TextAlign::Center, CellVAlign::Middle),
            Self::Text | Self::Sticky => (TextAlign::Left, CellVAlign::Top),
        }
    }
}

/// The effective body font size (world units) for a sticky / text element. A size
/// the style names wins. An automatic one sizes a sticky from its bounds. A text
/// element has no card to track, so it draws at the default size, which the
/// export also writes (`TOILE-IO-088`). The style holds points, and a world unit is a
/// CSS pixel at zoom 1, so the size goes through
/// [`FontSize::to_px`](ambre_core::FontSize::to_px).
pub(crate) fn sticky_or_style_font_size(
    host: TextHost,
    style: &ElementStyle,
    bounds: Rect,
) -> Px<Doc> {
    match (host, style.font.size.as_fixed()) {
        (TextHost::Sticky, None) => sticky_font_size(bounds),
        (TextHost::Shape, None) => SHAPE_LABEL_SIZE,
        (TextHost::Text, _) | (TextHost::Sticky | TextHost::Shape, Some(_)) => {
            style.font.size.or_default().to_px()
        }
    }
}

/// Resolve a sticky / text body's ink (RGBA), or `None` to fall back to the theme
/// text colour. An explicit `text_color` always wins. Otherwise a sticky uses the
/// ink chosen for its card (its `fill` is the card background, not the text). A free text element
/// falls back to its `fill` (legacy: a text element's fill was its glyph colour)
/// then, if unset, the theme colour. Pure and host-tested; shared with the inline
/// editor via the same precedence in `edit.rs`.
pub(crate) fn resolved_text_ink(
    host: TextHost,
    text_color: Option<Rgba>,
    fill: Option<Rgba>,
) -> Option<Rgba> {
    match (text_color, host) {
        (Some(tc), _) => Some(tc),
        (None, TextHost::Sticky) => Some(sticky_ink(fill)),
        (None, TextHost::Shape) => Some(shape_ink(fill)),
        (None, TextHost::Text) => fill,
    }
}

/// Convert a Toile style colour to a `peniko::Color`, pre-multiplying the
/// element `opacity` into the alpha channel.
pub(crate) fn style_color(v: Rgba, opacity: ambre_core::Bounded<ambre_core::Opacity>) -> Color {
    let [r, g, b, a] = v.channels();
    let alpha = opacity.fade(ambre_core::Alpha::new(a));
    Color::from_rgba8(r, g, b, alpha.get())
}

/// The Phase-0 triangle inscribed in `bounds`: apex at the top-center, base along
/// the bottom edge. The hit-test reads the same path, so a click lands where the
/// paint is (`hit.rs`).
pub fn triangle_path(bounds: Rect) -> BezPath {
    let mut p = BezPath::with_capacity(4);
    p.move_to((bounds.center().x, bounds.y0));
    p.line_to((bounds.x1, bounds.y1));
    p.line_to((bounds.x0, bounds.y1));
    p.close_path();
    p
}

/// Fill then stroke a path from an element's style.
fn fill_and_stroke(surface: &mut dyn DrawSurface, path: &BezPath, style: &ElementStyle) {
    if let Some(fill) = style.fill {
        surface.fill_path(path, &Brush::Solid(style_color(fill, style.opacity)));
    }
    stroke_outline(surface, path, style);
}

/// Stroke `path` in the line of `style`.
pub(super) fn stroke_outline(surface: &mut dyn DrawSurface, path: &BezPath, style: &ElementStyle) {
    if let Some(stroke) = style.stroke
        && style.stroke_w > Px::<StoredBoard>::ZERO
    {
        surface.stroke_path(
            path,
            &Brush::Solid(style_color(stroke, style.opacity)),
            &Stroke::new(f64::from(style.stroke_w.get())),
        );
    }
}

/// The board-coloured plate a caption sits on, so the words are readable where
/// they cross the arrow. Shared by the walk and the inline editor, which is why
/// it is not inlined into either.
pub(crate) fn paint_label_plate(surface: &mut dyn DrawSurface, plate: Rect, palette: &Palette) {
    surface.fill_path(
        &roundrect_path(plate, 3.0),
        &Brush::Solid(palette.content_bg),
    );
}

/// Draw a connector's caption, centred on the arrow's mid-arc point, in board
/// units. A plate in the board colour keeps the words readable where they
/// cross the line they belong to (`toile-connectors`).
fn paint_label(
    surface: &mut dyn DrawSurface,
    c: &DisplayConnector,
    palette: &Palette,
    walk: &mut BoardWalk<'_>,
) {
    let Some(world) = label_rect(&c.path) else {
        return;
    };
    let pad = TEXT_PAD.get();
    let wrap_w = Px::<Doc>::new((world.width() - 2.0 * pad).max(1.0) as f32);
    let style = ElementStyle::default();
    let layout = walk.text_cache.get_or_build(
        walk.font_cx,
        &c.label,
        ambre_canvas::Look {
            align: Alignment::Center,
            family: Some(style.font.face()),
            ..ambre_canvas::Look::body(LABEL_FONT_SIZE, wrap_w)
        },
    );
    // The plate hugs the laid-out text rather than the (fixed) caption box, so a
    // short caption does not punch a wide hole in the board.
    let (tw, th) = (layout.width() as f64, layout.height() as f64);
    paint_label_plate(
        surface,
        Rect::from_center_size(world.center(), Size::new(tw + 2.0 * pad, th + 2.0 * pad)),
        palette,
    );
    let brush = Brush::Solid(palette.cell_text);
    for line in layout.lines() {
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let tx = world.x0 + pad + run.offset() as f64;
            let ty = world.y0 + pad + run.baseline() as f64;
            surface.draw_glyphs(
                &run,
                ambre_draw::LayoutText::whole(&c.label),
                &brush,
                Affine::translate((tx, ty)),
            );
        }
    }
}

/// The world transform of an element whose geometry an animation override
/// replaces: rotation about the (interpolated) AABB center. This mirrors
/// [`display_element`](crate::logic::state), so the tween matches the static
/// pass.
pub(crate) fn anim_transform(a: &AnimatedElement) -> Affine {
    let c = a.bounds.center();
    Affine::translate(c.to_vec2())
        * Affine::rotate(a.rotation.get())
        * Affine::translate(-c.to_vec2())
}

/// A rotation of `theta` about `center`. The camera carries no
/// rotation (pan + zoom only), so an element's world rotation is also its
/// screen rotation. A pass in either space rotates about the element's center
/// in that space with this affine.
pub(crate) fn rotate_about(center: Point, theta: ambre_core::Radians) -> Affine {
    Affine::translate(center.to_vec2())
        * Affine::rotate(theta.get())
        * Affine::translate(-center.to_vec2())
}

/// The rotation (radians) of an element's text: the live gesture / animation
/// angle when overridden, else the angle baked into its display transform.
/// That transform is a pure rotation about the AABB center, so `atan2(b, a)`
/// recovers it.
pub(crate) fn text_rotation(
    e: &DisplayElement,
    anim: Option<&AnimatedElement>,
) -> ambre_core::Radians {
    match anim {
        Some(a) => a.rotation,
        None => {
            let c = e.transform.as_coeffs();
            ambre_core::Radians::new(c[1].atan2(c[0]))
        }
    }
}

/// The style an element paints with mid-transition: the base overlaid with
/// the override's opacity / fill. Only those visual attributes interpolate;
/// the rest of the register is held.
fn anim_style(base: &ElementStyle, a: &AnimatedElement) -> ElementStyle {
    ElementStyle {
        opacity: a.opacity,
        fill: a.fill,
        ..base.clone()
    }
}

/// The outline or the line of `e` in the box an override gives it
/// (`TOILE-UI-574`). `None` for what is drawn from its box, and for a box that
/// did not change. Never inlined, as [`paint_flow_shape`].
#[inline(never)]
fn moved_ink(e: &DisplayElement, to: Rect) -> Option<DisplayGeom> {
    match &e.geom {
        DisplayGeom::Path(path) => {
            refit(e.bounds, to).map(|fit| DisplayGeom::Path(fit * path.clone()))
        }
        DisplayGeom::Stroke(line) => refit(e.bounds, to)
            .map(|fit| DisplayGeom::Stroke(line.iter().map(|point| fit * *point).collect())),
        _ => None,
    }
}

/// Paint a shape of a flow chart. Never inlined: its outline would take the
/// registers of the walk, and every other element would pay for it.
#[inline(never)]
fn paint_flow_shape(
    surface: &mut dyn DrawSurface,
    shape: FlowShape,
    bounds: Rect,
    style: &ElementStyle,
) {
    fill_and_stroke(surface, &shape.drawing(bounds), style);
}

/// Paint one element in board units. Rotation is applied by pushing the
/// element's own transform, so geometry is expressed in the unrotated world
/// frame (matching hit-testing, `hit.rs`). When `anim` is `Some`, the element
/// is mid-transition. Its transform, bounds and opacity / fill come from the
/// Smart Animate override instead of the static display.
fn paint_element(
    surface: &mut dyn DrawSurface,
    e: &DisplayElement,
    view: &BoardView<'_>,
    anim: Option<&AnimatedElement>,
    ink: Rgba,
) {
    let transform = anim.map(anim_transform).unwrap_or(e.transform);
    let bounds = anim.map(|a| a.bounds).unwrap_or(e.bounds);
    let moving = anim.map(|a| anim_style(&e.style, a));
    let style = moving.as_ref().unwrap_or(&e.style);
    let moved = anim.and_then(|a| moved_ink(e, a.bounds));
    surface.push_transform(transform);
    match moved.as_ref().unwrap_or(&e.geom) {
        // A rectangle rounds the corners its style stores (`TOILE-UI-454`).
        DisplayGeom::Rect(_) => fill_and_stroke(
            surface,
            &roundrect_path(bounds, f64::from(style.corner.get())),
            style,
        ),
        DisplayGeom::Frame(_) => fill_and_stroke(surface, &rect_path(bounds), style),
        DisplayGeom::Ellipse(_) => fill_and_stroke(surface, &ellipse_path(bounds), style),
        DisplayGeom::Triangle(_) => fill_and_stroke(surface, &triangle_path(bounds), style),
        DisplayGeom::Flow(shape, _) => paint_flow_shape(surface, *shape, bounds, style),
        DisplayGeom::Path(p) => fill_and_stroke(surface, p, style),
        DisplayGeom::Stroke(pts) => {
            // A stroke has no fill; paint the smoothed polyline outline only,
            // in the ink of the ground unless a colour was picked
            // (`TOILE-UI-446`).
            surface.stroke_path(
                &polyline_path(pts),
                &Brush::Solid(style_color(style.stroke.unwrap_or(ink), style.opacity)),
                &Stroke::new(f64::from(style.stroke_w.get().max(1.0))),
            );
        }
        // An image paints its stored file first, so a page carries the picture
        // at the resolution it was stored at (`TOILE-IO-100`). Its decoded
        // pixels come next, then a placeholder box until a later frame carries
        // the media. Both draws map through the active element transform and
        // scale to the element AABB, so a rotated image rotates with its box.
        DisplayGeom::Image(hash) => {
            let hash = hash.as_ref();
            if let Some((hash, file)) = hash.and_then(|hash| Some((hash, view.files.get(hash)?))) {
                surface.draw_encoded_image(
                    &EncodedImage {
                        key: ImageKey::from_address(hash),
                        format: file.format,
                        bytes: &file.bytes,
                        size: file.size,
                    },
                    bounds,
                );
            } else if let Some((hash, img)) =
                hash.and_then(|hash| Some((hash, view.images.get(hash)?)))
            {
                surface.draw_image(
                    &ImageSource {
                        // The media address already identifies these pixels,
                        // so the back end recognises the texture it uploaded
                        // on an earlier frame without hashing the buffer again.
                        key: ImageKey::from_address(hash),
                        pixels: &img.pixels,
                        size: img.size,
                    },
                    bounds,
                );
            } else {
                fill_and_stroke(surface, &rect_path(bounds), style);
            }
        }
        // Embeds (iframe) and doc-embeds paint a placeholder box; their content
        // is composited outside the canvas walk.
        DisplayGeom::Embed(_) | DisplayGeom::DocEmbed { .. } => {
            fill_and_stroke(surface, &rect_path(bounds), style);
        }
        // A sticky note paints a small drop shadow, then its coloured card here;
        // the body string is drawn on top in the body pass. A free `Text`
        // element has no card, so it paints nothing in the geometry pass.
        // `style.corner` is 0 (Miro-style rectangle), so `roundrect_path`
        // degenerates to a plain rectangle.
        DisplayGeom::Sticky(_) => {
            // The soft shadow of the mockup, as stacked layers
            // (`TOILE-UI-447`). A layer grown past the card rounds its corner
            // by its growth, as a blur rounds it.
            let corner = f64::from(style.corner.get());
            let shade = Brush::Solid(style_color(super::note::SHADOW_LAYER, style.opacity));
            // One path serves every layer and the card: six allocations fewer per note.
            let mut path = BezPath::with_capacity(10);
            for layer in super::note::sticky_shadow_layers(bounds) {
                let grown = (layer.width() - bounds.width()) / 2.0;
                roundrect_into(&mut path, layer, (corner + grown).max(0.0));
                surface.fill_path(&path, &shade);
            }
            roundrect_into(&mut path, bounds, corner);
            fill_and_stroke(surface, &path, style);
        }
        DisplayGeom::Chart(_) => {
            if let Some(laid) = view.charts.laid(&e.id) {
                paint_chart(surface, laid, bounds, style, view.palette);
            }
        }
        DisplayGeom::Text(_) => {}
        DisplayGeom::Group => {} // paints nothing
    }
    surface.pop_transform();
}

/// Stroke an arrow's routed path, then fill a head at each end its caps mark
/// (`TOILE-UI-455`). An arrow with no colour of its own takes `ink`, the ink
/// of the ground (`TOILE-UI-452`).
fn paint_connector(surface: &mut dyn DrawSurface, c: &DisplayConnector, ink: Rgba) {
    let brush = Brush::Solid(style_color(c.style.stroke.unwrap_or(ink), c.style.opacity));
    let width = f64::from(c.style.stroke_w.get().max(1.0));
    surface.stroke_path(&c.path, &brush, &Stroke::new(width));
    let mut segs = c.path.segments();
    let Some(first) = segs.next() else {
        return;
    };
    let last = segs.last().unwrap_or(first);
    for (cap, seg) in [(c.arrows.start, first.reverse()), (c.arrows.end, last)] {
        if cap.as_bool()
            && let Some(head) = arrow_head(seg, Px::<Board>::new(width))
        {
            surface.fill_path(&head, &brush);
        }
    }
}
