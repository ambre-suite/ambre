//! The painting of the video region: the tiles, their chips and marks, the
//! pager dots and the arrows.

use super::{
    Axis2, Band, CallStage, Face, Layout, NameOf, Paging, Said, Turn, Voice, Who, Words, place,
    words,
};
use crate::ui::call_controls::Microphone;
use crate::ui::paint::{
    draw, fill_rounded, painter_px, rounded, shape, surface_px, text_height, text_width, view_rect,
};
use ambre_canvas::TextCache;
use ambre_core::{Px, Surface, View};
use ambre_draw::{
    Affine, BezPath, Brush, Color, DrawSurface, FontContext, Point, Rect, Stroke, peer_color,
};

/// The radius of the corners of a tile.
const TILE_CORNER: Px<View> = Px::<View>::new(14.0);

/// The radius of the corners of the frame of a screen.
const SCREEN_CORNER: Px<View> = Px::<View>::new(12.0);

/// The distance of the name chip of a tile from its corner.
const CHIP_INSET: Px<View> = Px::<View>::new(8.0);

/// The height of the name chip of a tile.
const CHIP_TALL: Px<View> = Px::<View>::new(20.0);

/// The space at each end of the words of a chip.
const CHIP_PAD: Px<View> = Px::<View>::new(8.0);

/// The width a chip lays its words in: wider than any tile, so a name never wraps.
const CHIP_LINE: Px<View> = Px::<View>::new(4096.0);

/// The radius of the corners of a chip.
const CHIP_CORNER: Px<View> = Px::<View>::new(7.0);

/// The width of the ring of a tile whose member speaks.
const SPEAKER_OUTLINE: Px<View> = Px::<View>::new(2.5);

/// How far the halo of a speaker reaches past its tile.
const SPEAKER_HALO: Px<View> = Px::<View>::new(6.0);

/// The side of the mark of a mute on the member's own tile.
const MUTE_SIDE: Px<View> = Px::<View>::new(22.0);

/// The distance of the mark of a mute from the corner of the tile.
pub(super) const MUTE_INSET: Px<View> = Px::<View>::new(7.0);
/// The side of the pin button a hovered tile shows at its top right (`MURMURE-668`).
pub(super) const PIN_SIDE: Px<View> = Px::<View>::new(28.0);

/// The side of the round face of a tile without video, in the band.
pub(super) const FACE_BAND: Px<View> = Px::<View>::new(64.0);

/// The side of the round face of a tile without video, in the fill grid.
pub(super) const FACE_GRID: Px<View> = Px::<View>::new(96.0);

/// The side of the round face of a small tile without video: the own tile and the strip.
pub(super) const FACE_SMALL: Px<View> = Px::<View>::new(40.0);

/// The side of a dot of the page indicator.
const DOT: Px<View> = Px::<View>::new(6.0);

/// The height of the page indicator.
pub(super) const INDICATOR_TALL: Px<View> = Px::<View>::new(20.0);

/// The paint context of the region: the shaped text and the palettes.
pub struct Pen<'p> {
    /// The fonts the text shapes with.
    pub font_cx: &'p mut FontContext,
    /// The shaped texts, kept across paints.
    pub cache: &'p mut TextCache,
    /// The colours of the content of the theme.
    pub palette: &'p ambre_canvas::Palette,
    /// The colours of the chrome of the theme: the stage, the tiles, the chips and the marks.
    pub chrome: &'p ambre_canvas::theme::ChromePalette,
    /// The faces of the avatars: a tile without video draws the picture of its member in place
    /// of the initials (`PROFILE-003`).
    pub faces: Option<&'p crate::ui::faces::Faces>,
}

/// The ground of a chip over a picture: the ink of the shadow, mostly opaque.
pub(super) const CHIP_OPACITY: ambre_core::Bounded<ambre_core::Opacity> =
    ambre_core::Bounded::<ambre_core::Opacity>::clamped(0.72);

/// The share of the success ink in the halo of a speaker.
pub(super) const HALO_OPACITY: ambre_core::Bounded<ambre_core::Opacity> =
    ambre_core::Bounded::<ambre_core::Opacity>::clamped(0.22);

/// An icon the region strokes, in the 24 px box of the icon set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Icon {
    /// A microphone the member muted.
    MicOff,
    /// A screen.
    Screen,
    /// A pin.
    Pin,
    /// The chevron of the arrow to the page before, across a row.
    Left,
    /// The chevron of the arrow to the page after, across a row.
    Right,
    /// The chevron of the arrow to the page before, down a strip.
    Up,
    /// The chevron of the arrow to the page after, down a strip.
    Down,
}

impl Icon {
    /// The SVG path data of the icon.
    const fn svg(self) -> &'static str {
        match self {
            Self::MicOff => concat!(
                "M2 2l20 20M18.9 13.2A7 7 0 0 0 19 12v-2M5 10v2a7 7 0 0 0 12 5",
                "M15 9.3V5a3 3 0 0 0-5.7-1.3M9 9v3a3 3 0 0 0 5.1 2.1M12 19v3"
            ),
            Self::Screen => "M4 4h16v11H4zM8 20h8M12 15v5",
            Self::Pin => "M12 17v5M9 4h6M10 4v6l-3 4v3h10v-3l-3-4V4",
            Self::Left => "M15 18l-6-6 6-6",
            Self::Right => "M9 18l6-6-6-6",
            Self::Up => "M18 15l-6-6-6 6",
            Self::Down => "M6 9l6 6 6-6",
        }
    }
}

impl Turn {
    /// The chevron of the arrow that turns this way, across a row or down a strip.
    const fn chevron(self, axis: Axis2) -> Icon {
        match (self, axis) {
            (Self::Previous, Axis2::Across) => Icon::Left,
            (Self::Next, Axis2::Across) => Icon::Right,
            (Self::Previous, Axis2::Down) => Icon::Up,
            (Self::Next, Axis2::Down) => Icon::Down,
        }
    }
}

/// Strokes `icon`, `side` wide, centred on `centre`.
fn glyph<S: DrawSurface>(surface: &mut S, icon: Icon, centre: Point, side: Px<View>, ink: Color) {
    let Ok(mut path) = BezPath::from_svg(icon.svg()) else {
        return;
    };
    let side = surface_px(side).get();
    let scale = side / 24.0;
    path.apply_affine(
        Affine::translate((centre.x - side / 2.0, centre.y - side / 2.0)) * Affine::scale(scale),
    );
    // The icon set strokes 2 units of its 24 px box.
    surface.stroke_path(&path, &Brush::Solid(ink), &Stroke::new(2.0 * scale));
}

/// Paints the region `at` of `stage` under the pictures. It paints the stage, the frame of a
/// screen, the ground of each tile and the face of each tile without video. The render runtime
/// then draws each picture over its tile (`CALL-015`), and [`paint_marks`] the marks over them.
/// A video is screen state, which no primitive of the drawing surface takes (`CANVAS-056`).
pub fn paint<S: DrawSurface>(
    surface: &mut S,
    pen: &mut Pen<'_>,
    stage: Option<&CallStage>,
    at: Band,
    name_of: NameOf<'_>,
) {
    let Some(stage) = stage else {
        return;
    };
    if at.height <= Px::<View>::ZERO {
        return;
    }
    let chrome = pen.chrome;
    let region = view_rect(Px::<View>::ZERO, at.top, at.width, at.top + at.height);
    surface.fill_rect(region, chrome.stage);
    let placed = place(at, stage);
    if placed.layout == Layout::Band {
        let foot = at.top + at.height - Px::<View>::new(1.0);
        surface.fill_rect(
            view_rect(
                Px::<View>::ZERO,
                foot,
                at.width,
                foot + Px::<View>::new(1.0),
            ),
            chrome.border,
        );
    }
    if let Some((_, frame)) = placed.screen {
        fill_rounded(
            surface,
            frame,
            surface_px(SCREEN_CORNER),
            chrome.surface,
            Some(chrome.border),
        );
    }
    let mut faces: Vec<(Rect, Color)> = Vec::new();
    let mut pictured: Vec<Rect> = Vec::new();
    for tile in &placed.tiles {
        // The own tile of the fill grid takes a stronger line, so it reads apart.
        let line = match (tile.who, placed.layout) {
            (Who::Own, Layout::Grid) => chrome.border_strong,
            _ => chrome.border,
        };
        fill_rounded(
            surface,
            tile.frame,
            surface_px(TILE_CORNER),
            chrome.surface_2,
            Some(line),
        );
        if tile.video.is_some() {
            continue;
        }
        let face = Face::of(tile, placed.layout, stage.width).in_tile(tile.picture);
        let member = match tile.who {
            Who::Member(member) => Some(member),
            Who::Own => stage.own.member,
        };
        // A member with a picture shows it, and no initials (`PROFILE-003`).
        let image = member
            .zip(pen.faces)
            .and_then(|(m, faces)| faces.image_of(m));
        if let Some(image) = image {
            surface.draw_image(&image, face);
            pictured.push(face);
            continue;
        }
        let ground = member.map_or(chrome.accent, |m| peer_color(&m));
        faces.push((face, ground));
        fill_rounded(
            surface,
            face,
            Px::<Surface>::new(face.width() / 2.0),
            ground,
            None,
        );
    }
    // Each face writes its initials in the ink that reads on its colour
    // (`PROFILE-010`).
    let ink_on = |ground: Color| {
        let [r, g, b, _] = ground.to_rgba8().to_u8_array();
        let [r, g, b] = ambre_core::Rgb::from_channels(r, g, b)
            .initials_ink()
            .channels();
        Color::from_rgba8(r, g, b, 255)
    };
    for words in words(stage, &placed, name_of)
        .iter()
        .filter(|w| w.said == Said::Initials)
        .filter(|w| !pictured.iter().any(|face| face.contains(w.inside.center())))
    {
        let ground = faces
            .iter()
            .find(|(face, _)| face.contains(words.inside.center()))
            .map_or(chrome.accent, |(_, ground)| *ground);
        centred(surface, pen, words, ink_on(ground));
    }
}

/// Paints the marks of the region over the pictures. It paints the chip of each name and of the
/// screen, the mark of a mute and the ring of a speaker (`MURMURE-651`, `MURMURE-653`,
/// `MURMURE-685`). The arrows and the dots of the pages come last (`MURMURE-654`,
/// `MURMURE-688`).
pub fn paint_marks<S: DrawSurface>(
    surface: &mut S,
    pen: &mut Pen<'_>,
    stage: Option<&CallStage>,
    at: Band,
    name_of: NameOf<'_>,
    hover: Option<Point>,
) {
    let Some(stage) = stage else {
        return;
    };
    if at.height <= Px::<View>::ZERO {
        return;
    }
    let chrome = pen.chrome;
    let placed = place(at, stage);
    let white = Color::from_rgba8(255, 255, 255, 255);
    let chip_ground = pen.palette.shadow.with_alpha(CHIP_OPACITY.get());
    for words in words(stage, &placed, name_of) {
        match words.said {
            Said::Initials => {}
            Said::Name | Said::Own | Said::Screen => {
                let icon = (words.said == Said::Screen).then_some(Icon::Screen);
                chip(surface, pen, &words, icon, chip_ground, white);
            }
            Said::Pages => dots(surface, pen, &words, &stage.grid().paging),
        }
    }
    for tile in &placed.tiles {
        if tile.who == Who::Own && stage.own.microphone == Microphone::Muted {
            let inset = surface_px(MUTE_INSET).get();
            let side = surface_px(MUTE_SIDE).get();
            let (x, y) = (tile.frame.x0 + inset, tile.frame.y0 + inset);
            let badge = Rect::new(x, y, x + side, y + side);
            fill_rounded(surface, badge, surface_px(CHIP_CORNER), chrome.error, None);
            glyph(
                surface,
                Icon::MicOff,
                badge.center(),
                Px::<View>::new(13.0),
                white,
            );
        }
        if tile.voice == Voice::Speaks {
            let halo = surface_px(SPEAKER_HALO).get();
            let ring = surface_px(SPEAKER_OUTLINE).get();
            let corner = surface_px(TILE_CORNER);
            let outer = tile.frame.inflate(halo / 2.0, halo / 2.0);
            let path = rounded(outer, corner + surface_px(SPEAKER_HALO / 2.0));
            let soft = chrome.success.with_alpha(HALO_OPACITY.get());
            surface.stroke_path(&path, &Brush::Solid(soft), &Stroke::new(halo));
            let path = rounded(tile.frame, corner);
            surface.stroke_path(&path, &Brush::Solid(chrome.success), &Stroke::new(ring));
        }
    }
    // The tile under the pointer shows its pin button (`MURMURE-668`).
    let hovered = placed.hovered(hover);
    for tile in &placed.tiles {
        let Who::Member(member) = tile.who else {
            continue;
        };
        if Some(member) != hovered {
            continue;
        }
        if let Some(button) = tile.pin_button() {
            fill_rounded(surface, button, surface_px(CHIP_CORNER), chip_ground, None);
            glyph(
                surface,
                Icon::Pin,
                button.center(),
                Px::<View>::new(16.0),
                white,
            );
        }
    }
    let axis = placed.pager.axis;
    for (turn, arrow) in placed.pager.arrows() {
        let corner = match axis {
            Axis2::Across => Px::<Surface>::new(arrow.frame.height() / 2.0),
            Axis2::Down => surface_px(CHIP_CORNER),
        };
        fill_rounded(
            surface,
            arrow.frame,
            corner,
            chrome.surface,
            Some(chrome.border),
        );
        // An arrow toward a speaker on another page takes the ring of a speaker
        // (`MURMURE-688`).
        if arrow.voice == Voice::Speaks {
            let path = rounded(arrow.frame, corner);
            let ring = surface_px(SPEAKER_OUTLINE).get();
            surface.stroke_path(&path, &Brush::Solid(chrome.success), &Stroke::new(ring));
        }
        glyph(
            surface,
            turn.chevron(axis),
            arrow.frame.center(),
            Px::<View>::new(16.0),
            chrome.text,
        );
    }
}

/// Draws `words` on a chip at the foot of their box, at its left or at its right. The `icon`,
/// when one is given, comes before them.
fn chip<S: DrawSurface>(
    surface: &mut S,
    pen: &mut Pen<'_>,
    words: &Words,
    icon: Option<Icon>,
    ground: Color,
    ink: Color,
) {
    let inside = words.inside;
    let inset = surface_px(CHIP_INSET).get();
    let room = painter_px(Px::<Surface>::new(inside.width() - inset * 2.0));
    if room <= CHIP_PAD * 2.0 {
        return;
    }
    let icon_room = icon.map_or(Px::<View>::ZERO, |_| Px::<View>::new(18.0));
    // A name keeps one line, and the chip clips what its tile has no room for, as the mockup
    // clips it (`MURMURE-837`).
    let layout = shape(
        pen.font_cx,
        pen.cache,
        &words.text,
        words.size,
        CHIP_LINE,
        ambre_canvas::Weight::Bold,
    );
    let (wide, tall) = (text_width(layout), text_height(layout));
    let chip_wide = surface_px((wide + icon_room + CHIP_PAD * 2.0).min(room)).get();
    let chip_tall = surface_px(CHIP_TALL).get();
    let bottom = inside.y1 - inset;
    let left = match words.said {
        Said::Own => inside.x1 - inset - chip_wide,
        _ => inside.x0 + inset,
    };
    let frame = Rect::new(left, bottom - chip_tall, left + chip_wide, bottom);
    fill_rounded(surface, frame, surface_px(CHIP_CORNER), ground, None);
    let x = painter_px(Px::<Surface>::new(frame.x0)) + CHIP_PAD;
    if let Some(icon) = icon {
        let centre = Point::new(surface_px(x + Px::<View>::new(7.0)).get(), frame.center().y);
        glyph(surface, icon, centre, Px::<View>::new(14.0), ink);
    }
    let y = painter_px(Px::<Surface>::new(frame.y0)) + (CHIP_TALL - tall) / 2.0;
    surface.push_clip(frame);
    draw(
        surface,
        layout,
        &words.text,
        ambre_core::Point::new(x + icon_room, y),
        ink,
    );
    surface.pop_clip();
}

/// Draws the dots of the pages, the page shown in the accent, then `words` beside them, on a pill
/// of the surface (`MURMURE-654`).
fn dots<S: DrawSurface>(surface: &mut S, pen: &mut Pen<'_>, words: &Words, paging: &Paging) {
    let chrome = pen.chrome;
    let count = paging.pages.to_usize();
    let layout = shape(
        pen.font_cx,
        pen.cache,
        &words.text,
        words.size,
        Px::<View>::new(400.0),
        ambre_canvas::Weight::Regular,
    );
    let (wide, tall) = (text_width(layout), text_height(layout));
    let dot = surface_px(DOT).get();
    let step = dot + 5.0;
    let pad = surface_px(CHIP_PAD).get();
    let text_wide = surface_px(wide).get();
    #[expect(clippy::cast_precision_loss, reason = "a count of pages is small")]
    let dots_wide = count as f64 * step;
    let pill_wide = pad + dots_wide + 3.0 + text_wide + pad;
    let centre = words.inside.center();
    let half_tall = surface_px(INDICATOR_TALL).get() / 2.0;
    let pill = Rect::new(
        centre.x - pill_wide / 2.0,
        centre.y - half_tall,
        centre.x + pill_wide / 2.0,
        centre.y + half_tall,
    );
    fill_rounded(
        surface,
        pill,
        Px::<Surface>::new(half_tall),
        chrome.surface,
        Some(chrome.border),
    );
    let shown = paging.page.to_usize();
    for i in 0..count {
        #[expect(clippy::cast_precision_loss, reason = "a count of pages is small")]
        let x = pill.x0 + pad + i as f64 * step;
        let at = Rect::new(x, centre.y - dot / 2.0, x + dot, centre.y + dot / 2.0);
        let ink = if i == shown {
            chrome.accent
        } else {
            chrome.border_strong
        };
        fill_rounded(surface, at, Px::<Surface>::new(dot / 2.0), ink, None);
    }
    let x = painter_px(Px::<Surface>::new(pill.x0 + pad + dots_wide + 3.0));
    let y = painter_px(Px::<Surface>::new(centre.y)) - tall / 2.0;
    draw(
        surface,
        layout,
        &words.text,
        ambre_core::Point::new(x, y),
        chrome.text_dim,
    );
}

/// Draws `words` centred in their box, in `ink`.
fn centred<S: DrawSurface>(surface: &mut S, pen: &mut Pen<'_>, words: &Words, ink: Color) {
    let inside = words.inside;
    let width = painter_px(Px::<Surface>::new(inside.width())).max(Px::<View>::new(1.0));
    let layout = shape(
        pen.font_cx,
        pen.cache,
        &words.text,
        words.size,
        width,
        ambre_canvas::Weight::Bold,
    );
    let (wide, tall) = (text_width(layout), text_height(layout));
    let x =
        painter_px(Px::<Surface>::new(inside.x0)) + ((width - wide) / 2.0).max(Px::<View>::ZERO);
    let y = painter_px(Px::<Surface>::new(inside.y0))
        + (painter_px(Px::<Surface>::new(inside.height())) - tall) / 2.0;
    draw(
        surface,
        layout,
        &words.text,
        ambre_core::Point::new(x, y),
        ink,
    );
}
