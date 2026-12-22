//! The inks of the list, and the rounded shapes and faces it draws with them.
use super::{draw, painter_px, shape, text_height, text_width};
use crate::ui::list::Face;
use ambre_canvas::{TextCache, Theme};
use ambre_core::{Px, Surface, View};
use ambre_draw::{BezPath, Brush, Color, DrawSurface, FontContext, Rect, peer_color};

/// How strongly a selection tints the text under it: faint, so the text
/// stays legible.
const SELECTION_OPACITY: ambre_core::Bounded<ambre_core::Opacity> =
    ambre_core::Bounded::<ambre_core::Opacity>::clamped(0.3);

/// The ink `selection` tints the text under a selection with.
pub(super) fn selection_tint(selection: Color) -> Color {
    selection.with_alpha(SELECTION_OPACITY.get())
}

/// The chrome colours of the decorations, mixed as the mockup mixes them.
pub(super) struct Inks {
    pub(super) text: Color,
    pub(super) faint: Color,
    pub(super) dim: Color,
    pub(super) line: Color,
    pub(super) sunken: Color,
    pub(super) surface: Color,
    pub(super) accent: Color,
    pub(super) accent_soft: Color,
    pub(super) mention: Color,
    pub(super) ok: Color,
}

impl Inks {
    pub(super) fn of(theme: Theme) -> Self {
        let chrome = theme.chrome_palette();
        Self {
            text: chrome.text,
            faint: chrome.text_faint,
            dim: chrome.text_dim,
            line: chrome.border,
            sunken: chrome.surface_2,
            surface: chrome.surface,
            accent: chrome.accent,
            accent_soft: chrome.accent_soft,
            mention: chrome.mention,
            ok: chrome.success,
        }
    }
}

/// `ink` over `ground`, as CSS mixes `color-mix(ink share, ground)`.
pub(super) fn mix(
    ink: Color,
    ground: Color,
    share: ambre_core::Bounded<ambre_core::Opacity>,
) -> Color {
    let (a, b) = (ink.to_rgba8(), ground.to_rgba8());
    let t = share.get();
    let channel = |x: u8, y: u8| (f32::from(x) * t + f32::from(y) * (1.0 - t)).round() as u8;
    Color::from_rgba8(channel(a.r, b.r), channel(a.g, b.g), channel(a.b, b.b), 255)
}

/// The share of the success ink in the ground of a live call card.
pub(super) const CARD_GROUND: ambre_core::Bounded<ambre_core::Opacity> =
    ambre_core::Bounded::<ambre_core::Opacity>::clamped(0.1);

/// The share of the success ink in the border of a live call card.
pub(super) const CARD_BORDER: ambre_core::Bounded<ambre_core::Opacity> =
    ambre_core::Bounded::<ambre_core::Opacity>::clamped(0.4);

/// The share of the mention ink in the ground of a mention chip.
pub(super) const MENTION_GROUND: ambre_core::Bounded<ambre_core::Opacity> =
    ambre_core::Bounded::<ambre_core::Opacity>::clamped(0.12);

/// The outline of `rect` with corners of `corner`, as four arcs and four
/// sides. A corner wider than half a side is clamped to it, so a square
/// with half its side for a corner is a circle.
pub(crate) fn rounded(rect: Rect, corner: Px<Surface>) -> BezPath {
    let r = corner
        .get()
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0)
        .max(0.0);
    // The cubic that draws a quarter circle best.
    let k = r * 0.552_284_8;
    let (x0, y0, x1, y1) = (rect.x0, rect.y0, rect.x1, rect.y1);
    let mut path = BezPath::new();
    path.move_to((x0 + r, y0));
    path.line_to((x1 - r, y0));
    path.curve_to((x1 - r + k, y0), (x1, y0 + r - k), (x1, y0 + r));
    path.line_to((x1, y1 - r));
    path.curve_to((x1, y1 - r + k), (x1 - r + k, y1), (x1 - r, y1));
    path.line_to((x0 + r, y1));
    path.curve_to((x0 + r - k, y1), (x0, y1 - r + k), (x0, y1 - r));
    path.line_to((x0, y0 + r));
    path.curve_to((x0, y0 + r - k), (x0 + r - k, y0), (x0 + r, y0));
    path.close_path();
    path
}

/// Fill `rect` with corners of `corner` in `ground`, and draw its border in
/// `border` when given.
pub(crate) fn fill_rounded<S: DrawSurface>(
    surface: &mut S,
    rect: Rect,
    corner: Px<Surface>,
    ground: Color,
    border: Option<Color>,
) {
    let path = rounded(rect, corner);
    surface.fill_path(&path, &Brush::Solid(ground));
    if let Some(border) = border {
        surface.stroke_path(&path, &Brush::Solid(border), &ambre_draw::Stroke::new(1.0));
    }
}

/// Paint the face of `face` in `rect`: the picture of its user, masked to a
/// circle (`PROFILE-003`). A user with none shows their initials on their
/// peer colour (`MURMURE-748`).
pub(super) fn draw_face<S: DrawSurface>(
    surface: &mut S,
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    (face, faces): (&Face, Option<&crate::ui::faces::Faces>),
    rect: Rect,
    (corner, size): (Px<Surface>, Px<View>),
) {
    if let Some(image) = faces.and_then(|faces| faces.image_of(face.who)) {
        surface.draw_image(&image, rect);
        return;
    }
    fill_rounded(surface, rect, corner, peer_color(&face.who), None);
    let layout = shape(
        font_cx,
        cache,
        &face.initials,
        size,
        Px::<View>::new(rect.width() as f32),
        ambre_canvas::Weight::Bold,
    );
    let (wide, tall) = (text_width(layout), text_height(layout));
    let left = painter_px(Px::<Surface>::new(rect.x0))
        + (Px::<View>::new(rect.width() as f32) - wide) / 2.0;
    let top = painter_px(Px::<Surface>::new(rect.y0))
        + (Px::<View>::new(rect.height() as f32) - tall) / 2.0;
    // The ink that reads on the face colour (`PROFILE-010`).
    let [r, g, b] = ambre_draw::peer_rgb(&face.who).initials_ink().channels();
    draw(
        surface,
        layout,
        &face.initials,
        ambre_core::Point::new(left, top),
        Color::from_rgba8(r, g, b, 255),
    );
}
