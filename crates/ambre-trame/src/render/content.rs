// ambre-trame/src/render/content.rs.rs
//
// Part of the Trame software renderer, split out of render.rs by concern.
// Submodule of `render`; reaches sibling helpers, constants and imports through
// the `use super::*` glob (the parent re-exports every renderer item).

use super::*;
use ambre_core::Flag as _;
use ambre_core::Rgb;

// -----------------------------------------------------------------------------
// Cell content view
// -----------------------------------------------------------------------------

/// A borrowed view of one cell's renderable content. Both the screen cache
/// (`ui::grid::CellData`) and a future `DisplayViewport` map onto this, so the
/// primitives never depend on either concrete type.
#[derive(Clone, Copy)]
pub struct CellContent<'a> {
    pub text: &'a str,
    pub bold: Weight,
    pub italic: Slant,
    /// Underline run drawn under the glyphs (`trame-cell-styles`).
    pub underline: Underline,
    /// Strikethrough run drawn through the glyphs.
    pub strikethrough: Strikethrough,
    /// Horizontal alignment ([`CellHAlign::Auto`](crate::message::CellHAlign::Auto) resolves numbers right,
    /// text left).
    pub h_align: crate::message::CellHAlign,
    /// What the computed value is: what [`CellHAlign::Auto`](crate::message::CellHAlign::Auto) resolves on.
    pub numeric: CellValueKind,
    /// What the cell shows when its room cannot hold its text.
    pub overwide: Overwide,
    /// Vertical alignment within the cell (or the span rect for a merge master).
    pub v_align: crate::message::CellVAlign,
    /// Text colour, packed `0xRRGGBB` (`None` = the palette default).
    pub fg: Option<Rgb>,
    /// Fill colour, packed `0xRRGGBB` (`None` = the palette `content_bg`).
    pub bg: Option<Rgb>,
    /// What the cell stands on when `bg` names no colour.
    pub ground: crate::message::CellGround,
    /// The bar of a conditional format, behind the text (`TRAME-432`).
    pub bar: Option<crate::message::CellBar>,
    /// Font family (`None` = the grid default).
    pub font: Option<&'a ambre_core::FontFamily>,
    /// Font size (`None` = the grid default [`BODY_FONT`](super::BODY_FONT)).
    pub size: Option<ambre_core::FontSize>,
    /// Whether a line wider than the cell overflows, wraps or is clipped.
    pub wrap: Wrapping,
    /// Per-edge border (style + colour each); `None` edges are not drawn.
    pub borders: crate::message::Borders,
    /// The link the cell stores, unchecked (`trame-cell-links`).
    pub link: Option<&'a ambre_core::LinkUrl>,
}

impl<'a> CellContent<'a> {
    /// The content as a pass lays it out. A number breaks into no lines and
    /// spills over no neighbour, whatever its wrapping: it stays on one line
    /// in its own box (`TRAME-UI-266`).
    pub(super) fn laid_out(mut self) -> Self {
        if self.overwide != Overwide::Cut {
            self.wrap = Wrapping::Clip;
        }
        self
    }

    /// A plain cell view, with no style: the common case for tests. A caller
    /// that styles the text sets the fields over it.
    pub fn plain(text: &'a str) -> Self {
        let is_number = crate::logic::formula::types::finite_number(text).is_some();
        Self {
            text,
            bold: Weight::Regular,
            italic: Slant::Upright,
            underline: Underline::Plain,
            strikethrough: Strikethrough::Plain,
            h_align: crate::message::CellHAlign::Auto,
            numeric: CellValueKind::from_bool(is_number),
            overwide: if is_number {
                Overwide::Round
            } else {
                Overwide::Cut
            },
            v_align: crate::message::CellVAlign::Bottom,
            fg: None,
            bg: None,
            ground: CellGround::Sheet,
            bar: None,
            font: None,
            size: None,
            wrap: Wrapping::Overflow,
            borders: crate::message::Borders::default(),
            link: None,
        }
    }
}

/// The lines a run of cell text carries over its glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Decoration {
    pub underline: Underline,
    pub strikethrough: Strikethrough,
}

use crate::message::{CellGround, CellValueKind, Overwide};
use ambre_core::{Px, Surface};
use ambre_core::{Slant, Weight, Wrapping};
pub use ambre_core::{Strikethrough, Underline};

impl Decoration {
    /// The lines the style of `content` asks for. A cell that shows a web
    /// address, or stores one as its link, is a link and reads as one,
    /// underlined whatever its style (`TRAME-UI-216`). The screen and the
    /// printed page both ask here.
    pub fn of(content: &CellContent<'_>) -> Self {
        let stored = content
            .link
            .is_some_and(|link| ambre_core::link::is_web_address(link.as_str()));
        let underline = if stored || ambre_core::link::is_web_address(content.text.trim()) {
            Underline::Underlined
        } else {
            content.underline
        };
        Self {
            underline,
            strikethrough: content.strikethrough,
        }
    }
}

/// Unpack a `0xRRGGBB` colour into a [`Color`].
pub(super) fn rgb(packed: Rgb) -> Color {
    let [r, g, b] = packed.channels();
    Color::from_rgb8(r, g, b)
}

/// The packed form of an opaque [`Color`].
fn packed(color: Color) -> Rgb {
    let c = color.to_rgba8();
    Rgb::from_channels(c.r, c.g, c.b)
}

/// The contrast WCAG 2 asks of a text.
const READS: f64 = 4.5;

/// The fill of a cell and the colour of its text. The cells and the merged
/// blocks both ask here, so a text reads the same in either.
#[derive(Debug, Clone, Copy)]
pub(super) struct Under {
    pub(super) fill: Color,
    pub(super) ink: Color,
}

impl Under {
    /// The two colours `content` draws with. A text that names no colour takes
    /// the one of the theme. It takes black or white where that one does not
    /// read over a fill the cell names (`TRAME-UI-348`).
    pub(super) fn of(content: &CellContent<'_>, palette: &Palette) -> Self {
        let themed = palette.cell_text;
        let ink = match (content.fg, content.bg) {
            (Some(named), _) => rgb(named),
            (None, Some(fill)) if fill.contrast(packed(themed)) < READS => rgb(fill.initials_ink()),
            (None, _) => themed,
        };
        Self {
            fill: match (content.bg, content.ground) {
                (Some(named), _) => rgb(named),
                (None, CellGround::Sheet) => palette.content_bg,
                (None, CellGround::Header) => palette.header_bg,
            },
            ink,
        }
    }
}

/// `over` mixed into `ground`, at `share` percent.
fn mixed(over: Rgb, ground: Rgb, share: u16) -> Rgb {
    let ([r, g, b], [gr, gg, gb]) = (over.channels(), ground.channels());
    let mix = |a: u8, b: u8| {
        let sum = u16::from(a) * share + u16::from(b) * (100 - share);
        u8::try_from(sum / 100).unwrap_or(u8::MAX)
    };
    Rgb::from_channels(mix(r, gr), mix(g, gg), mix(b, gb))
}

/// `content` as an open tool shows it (`TRAME-UI-416`, `TRAME-UI-417`). A cell
/// that goes is struck through on the ground of the headers. A part a split
/// writes stands on a green ground, and on an orange one over a filled cell.
pub fn previewed<'a>(
    content: CellContent<'a>,
    look: crate::ui::tidy_preview::Look<'a>,
    palette: &Palette,
) -> CellContent<'a> {
    use crate::message::PartOver;
    use crate::ui::tidy_preview::Look;
    let sheet = packed(palette.content_bg);
    match look {
        Look::Gone => CellContent {
            strikethrough: Strikethrough::Struck,
            fg: Some(packed(palette.header_text)),
            bg: Some(packed(palette.header_bg)),
            bar: None,
            ..content
        },
        Look::Part(text, over) => CellContent {
            text,
            numeric: CellValueKind::Text,
            overwide: Overwide::Cut,
            fg: Some(packed(palette.cell_text)),
            bg: Some(match over {
                PartOver::Free => mixed(packed(palette.cell_new), sheet, 18),
                PartOver::Filled => mixed(packed(palette.selection), sheet, 24),
            }),
            bar: None,
            ..content
        },
    }
}

/// The colour a bar is drawn in: its own, mixed into the fill of the cell. The
/// share falls until the text reads over it (`TRAME-UI-350`).
///
/// A fill the text barely reads on has no room for a bar near the colour of
/// the text. The bar then goes the other way, to white or to black.
pub(super) fn bar_ground(bar: Rgb, under: Under) -> Color {
    /// The shares of the bar, in percent. The first is the one of the mockup.
    const SHARES: [u16; 4] = [55, 45, 35, 25];
    let (fill, ink) = (packed(under.fill), packed(under.ink));
    rgb(SHARES
        .into_iter()
        .map(|share| mixed(bar, fill, share))
        .find(|ground| ground.contrast(ink) >= READS)
        .unwrap_or_else(|| mixed(ink.initials_ink(), fill, 25)))
}

/// Draw the bar of a cell over its fill, inset so two rows of bars stay apart
/// (`TRAME-UI-347`).
pub(super) fn draw_bar<S: DrawSurface>(
    surface: &mut S,
    layout: &super::GridLayout<'_>,
    cell: Rect,
    bar: &crate::message::CellBar,
    under: Under,
) {
    let inset = super::BAR_INSET.zoomed_on_surface(layout.zoom).get();
    let room = cell.inset(-inset);
    let along = |t: ambre_core::Bounded<ambre_core::UnitFraction>| {
        room.x0 + room.width() * f64::from(t.get())
    };
    let bounds = Rect::new(along(bar.from), room.y0, along(bar.to), room.y1);
    if bounds.width() > 0.0 && room.height() > 0.0 {
        surface.fill_rect(bounds, bar_ground(bar.color, under));
    }
}

/// Resolve a cell's parley alignment from its [`CellHAlign`], deferring `Auto` to
/// whether the cell computes to a number. The formatted text is not asked: a
/// currency or a fraction no longer parses as one (`TRAME-UI-093`).
pub(super) fn cell_alignment(h: crate::message::CellHAlign, numeric: CellValueKind) -> Alignment {
    match (h, numeric) {
        // Trame never stores Justify, the alignment of a Prose paragraph: a
        // cell that carries one reads as Left.
        (crate::message::CellHAlign::Left | crate::message::CellHAlign::Justify, _)
        | (crate::message::CellHAlign::Auto, CellValueKind::Text) => Alignment::Start,
        (crate::message::CellHAlign::Centre, _) => Alignment::Center,
        (crate::message::CellHAlign::Right, _)
        | (crate::message::CellHAlign::Auto, CellValueKind::Number) => Alignment::End,
    }
}

/// The two heights a vertical alignment places a text block by. Named
/// fields, so the box and the text cannot trade places.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TextFit {
    /// The height of the box the text sits in.
    pub(super) box_height: Px<Surface>,
    /// The height of the laid-out text block.
    pub(super) text_height: Px<Surface>,
}

/// Vertical text offset of a text block inside its box, honouring the cell's
/// [`CellVAlign`](crate::message::CellVAlign). Clamped to `>= 0` so oversized text never
/// lifts above the box top.
pub(super) fn cell_v_offset(v: crate::message::CellVAlign, fit: TextFit) -> Px<Surface> {
    let room = fit.box_height - fit.text_height;
    match v {
        crate::message::CellVAlign::Top => Px::<Surface>::ZERO,
        crate::message::CellVAlign::Middle => (room / 2.0).max(Px::<Surface>::ZERO),
        crate::message::CellVAlign::Bottom => room.max(Px::<Surface>::ZERO),
    }
}

/// The stroke a [`BorderLine`] draws with. `Double` is handled by the
/// caller (two passes).
#[derive(Debug, Clone, Copy, PartialEq)]
struct BorderStroke {
    width: Px<Surface>,
    /// The length of one dash and its gap; zero draws a solid stroke.
    dash_period: Px<Surface>,
}

/// Resolve a [`BorderLine`] into the stroke it draws with.
fn border_stroke(style: crate::message::BorderLine) -> BorderStroke {
    use crate::message::BorderLine as Bs;
    let (width, dash_period) = match style {
        Bs::Solid | Bs::Double => (1.0, 0.0),
        Bs::Dashed => (1.0, 6.0),
        Bs::Dotted => (1.0, 2.5),
        Bs::Medium => (2.0, 0.0),
        Bs::Thick => (3.0, 0.0),
    };
    BorderStroke {
        width: Px::<Surface>::new(width),
        dash_period: Px::<Surface>::new(dash_period),
    }
}

/// Stroke a straight axis-aligned segment in the given border `style`. Dashed and
/// dotted patterns are drawn as a run of short segments, because [`DrawSurface`]
/// has no dash parameter. Solid, medium and thick are a single stroke. `Double`
/// draws two thin parallel lines straddling the edge.
fn styled_segment<S: DrawSurface>(
    surface: &mut S,
    segment: ambre_draw::Line,
    color: Color,
    style: crate::message::BorderLine,
) {
    use crate::message::BorderLine as Bs;
    let (x0, y0, x1, y1) = (segment.p0.x, segment.p0.y, segment.p1.x, segment.p1.y);
    let stroke = border_stroke(style);
    // The surface draws in bare f64: the period unwraps once, here.
    let period = stroke.dash_period.get();
    if style == Bs::Double {
        // Two 1px lines offset by 1px on each side of the edge.
        let (dx, dy) = if (y1 - y0).abs() < f64::EPSILON {
            (0.0, 1.0)
        } else {
            (1.0, 0.0)
        };
        surface.stroke_line(
            ambre_draw::Line::new((x0 - dx, y0 - dy), (x1 - dx, y1 - dy)),
            color,
            ambre_core::Px::<ambre_core::Surface>::new(1.0),
        );
        surface.stroke_line(
            ambre_draw::Line::new((x0 + dx, y0 + dy), (x1 + dx, y1 + dy)),
            color,
            ambre_core::Px::<ambre_core::Surface>::new(1.0),
        );
        return;
    }
    if period <= 0.0 {
        surface.stroke_line(
            ambre_draw::Line::new((x0, y0), (x1, y1)),
            color,
            stroke.width,
        );
        return;
    }
    // Dashed / dotted: step along the segment drawing `on` runs.
    let len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
    if len <= 0.0 {
        return;
    }
    let (ux, uy) = ((x1 - x0) / len, (y1 - y0) / len);
    let on = period * 0.6;
    let mut t = 0.0;
    while t < len {
        let s = t;
        let e = (t + on).min(len);
        surface.stroke_line(
            ambre_draw::Line::new((x0 + ux * s, y0 + uy * s), (x0 + ux * e, y0 + uy * e)),
            color,
            stroke.width,
        );
        t += period;
    }
}

/// Stroke a cell's set border edges, each in its own style/colour, over `rect`.
/// An edge the user did not colour takes `default_color`, the theme's
/// `cell_border` (`TRAME-101`).
fn draw_cell_border<S: DrawSurface>(
    surface: &mut S,
    rect: Rect,
    content: &CellContent<'_>,
    default_color: Color,
) {
    let b = &content.borders;
    let mut edge = |cb: Option<crate::message::BorderPen>, from: (f64, f64), to: (f64, f64)| {
        if let Some(cb) = cb {
            let color = cb.colour.map(rgb).unwrap_or(default_color);
            styled_segment(surface, ambre_draw::Line::new(from, to), color, cb.line);
        }
    };
    edge(b.top, (rect.x0, rect.y0), (rect.x1, rect.y0));
    edge(b.bottom, (rect.x0, rect.y1), (rect.x1, rect.y1));
    edge(b.left, (rect.x0, rect.y0), (rect.x0, rect.y1));
    edge(b.right, (rect.x1, rect.y0), (rect.x1, rect.y1));
}

/// Whether any of the four edges carries a border (drives the border pass).
fn has_border(b: &crate::message::Borders) -> bool {
    b.top.is_some() || b.right.is_some() || b.bottom.is_some() || b.left.is_some()
}

/// Draw the border layer for each supplied `(rect, content)`. Called **after** the
/// grid lines (and the merge repaint), so a deliberate border is never
/// overpainted. `rect` is the owning cell's rect, or the full span rect for a
/// merge master. An edge the user did not colour takes `default_color`, the
/// active theme's `cell_border` (`TRAME-101`).
pub fn draw_cell_borders_on<'a, S, I>(surface: &mut S, cells: I, default_color: Color)
where
    S: DrawSurface,
    I: IntoIterator<Item = (Rect, CellContent<'a>)>,
{
    for (rect, content) in cells {
        if has_border(&content.borders) {
            draw_cell_border(surface, rect, &content, default_color);
        }
    }
}
