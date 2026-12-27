//! The pages' document walk (`CANVAS-074`).
//!
//! The walk draws what a page shows of the document: the glyphs, the inline
//! highlights, the tables, the bands, the footnotes and their separator. It
//! reads a [`PageView`] the screen resolves before the call, in column
//! coordinates: the pages stacked down the column at zoom 1. It knows no
//! scroll position, no zoom, no caret and no selection. The screen draws the
//! sheets and the selections before the walk, and the carets and the
//! composition after it.

use ambre_core::index::{Pos, Span};
use ambre_core::{Count, Doc, Px, Surface};
use ambre_draw::list::color_of;
use ambre_draw::{Affine, Color, DocumentWalk, DrawSurface, Point, Rect};

use crate::logic::layout::run::{CellStyle, RunLine, ShapedRun};
use crate::ui::cache::{RunCache, RunKey};
use crate::ui::walk_run::{draw_once, draw_run, draw_shape};
use crate::ui::{Highlight, HighlightKind};

/// The colours a page is painted with, filled by the host from the generated
/// theme tokens (`ambre-spec-design-tokens.md`). The painter holds no colour
/// of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PagePalette {
    /// The sheet: the `surfaces` group.
    pub sheet: Color,
    /// The paper's rule: a table border or a footnote separator with no
    /// colour of its own.
    pub rule: Color,
    /// The line around a sheet on screen (`PROSE-UI-425`).
    pub sheet_border: Color,
    /// The surface's foreground: body text, bands and footnotes.
    pub text: Color,
    /// The caret, and the local selection at a fifth.
    pub accent: Color,
    /// A comment highlight, at two fifths.
    pub warning: Color,
    /// A suggested insertion, at three tenths.
    pub success: Color,
    /// A suggested deletion, at three tenths and struck through.
    pub error: Color,
    /// The formatting marks: the muted ink of the light theme, which reads
    /// on the paper in either theme (`PROSE-UI-436`).
    pub muted: Color,
}

/// The colours of the page itself: the paper, the ink and the rules.
///
/// They belong to the document, not to the theme. A page is the same paper
/// in either theme, and the print lays down the same ink. A theme switch
/// then reaches neither a page nor an export (`PROSE-UI-255`). The ink is
/// black, which a press lays on one plate (`PROSE-UI-289`); on this paper it
/// reads at more than 19 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    pub sheet: Color,
    pub ink: Color,
    pub rule: Color,
}

/// The paper every page is drawn on, on screen and in print.
pub const PAPER: Paper = Paper {
    sheet: Color::from_rgba8(0xff, 0xfd, 0xf9, 0xff),
    ink: Color::from_rgba8(0x00, 0x00, 0x00, 0xff),
    rule: Color::from_rgba8(0xa0, 0xa0, 0xa0, 0xff),
};

/// The ground of a code block, a shade under the sheet, on screen and in print
/// (`PROSE-UI-681`).
pub const CODE_GROUND: Color = Color::from_rgba8(0xf1, 0xec, 0xe3, 0xff);

/// The sheet a page shows on the dark ground: the cream the chrome mockup
/// draws there, a shade under [`PAPER`]. The screen alone shows it: a print
/// and an export read [`PAPER`] whatever the theme (`PROSE-UI-302`).
pub const DARK_GROUND_SHEET: Color = Color::from_rgba8(0xfb, 0xf8, 0xf2, 0xff);

/// The ground a page lies on, on screen. It picks the shade of the sheet,
/// never its ink or its rules (`PROSE-UI-302`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// The light chrome: the sheet is [`PAPER`].
    Light,
    /// The dark chrome: the sheet is [`DARK_GROUND_SHEET`].
    Dark,
}

/// The colours a page takes from the theme. The line around the sheet sets
/// it off the ground; the accent and the statuses are the chrome's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeInks {
    pub sheet_border: Color,
    pub accent: Color,
    pub warning: Color,
    pub success: Color,
    pub error: Color,
    pub muted: Color,
}

impl PagePalette {
    /// A page on [`PAPER`], with what the theme lends it. The paper takes no
    /// argument, so no theme can reach the sheet, its ink or its rules
    /// (`PROSE-UI-255`).
    #[must_use]
    pub const fn on_paper(inks: ThemeInks) -> Self {
        Self {
            sheet: PAPER.sheet,
            rule: PAPER.rule,
            text: PAPER.ink,
            sheet_border: inks.sheet_border,
            accent: inks.accent,
            warning: inks.warning,
            success: inks.success,
            error: inks.error,
            muted: inks.muted,
        }
    }

    /// A page on screen, on `ground`: the paper of [`Self::on_paper`], its
    /// sheet a shade darker on the dark ground (`PROSE-UI-302`). The ink and
    /// the rules stay the paper's.
    #[must_use]
    pub const fn on_screen(inks: ThemeInks, ground: Ground) -> Self {
        let paper = Self::on_paper(inks);
        match ground {
            Ground::Light => paper,
            Ground::Dark => Self {
                sheet: DARK_GROUND_SHEET,
                ..paper
            },
        }
    }

    pub(crate) fn highlight(&self, kind: HighlightKind) -> Color {
        match kind {
            HighlightKind::Comment => self.warning.multiply_alpha(0.4),
            HighlightKind::Insertion => self.success.multiply_alpha(0.3),
            HighlightKind::Deletion => self.error.multiply_alpha(0.3),
            HighlightKind::Find | HighlightKind::FindCurrent | HighlightKind::NoteCall => {
                self.accent.multiply_alpha(0.3)
            }
            HighlightKind::Misspelled => self.error,
            HighlightKind::Reference | HighlightKind::BrokenReference => self.accent,
        }
    }
}

/// Where a run is drawn on its page: its origin on the surface, and the clip
/// of the part the page shows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placed {
    pub origin: Point,
    pub clip: Rect,
}

/// How much of a line its page shows before the line belongs to it. The clip
/// of a table reaches a pixel past its page's part (`PROSE-UI-411`), and so
/// may touch a line of the next page.
const SHOWN_LEAST: Px<Surface> = Px::<Surface>::new(1.5);

impl Placed {
    /// Whether the page shows some of the line from `top` to `bottom` of the
    /// run. A line of a broken block that stands on another page shows
    /// nothing here (`PROSE-IO-131`).
    pub(crate) fn shows_line(&self, top: Px<Doc>, bottom: Px<Doc>) -> bool {
        let top = self.origin.y + f64::from(top.get());
        let bottom = self.origin.y + f64::from(bottom.get());
        // A line lower than the least shows as soon as the clip holds it.
        let least = SHOWN_LEAST.get().min((bottom - top) / 2.0);
        bottom.min(self.clip.y1) - top.max(self.clip.y0) >= least
    }
}

/// A box of a run, moved to where the run is drawn.
pub(crate) fn to_rect(placed: &Placed, rect: &ambre_draw::BoundingBox) -> Rect {
    Rect::new(
        placed.origin.x + rect.x0,
        placed.origin.y + rect.y0,
        placed.origin.x + rect.x1,
        placed.origin.y + rect.y1,
    )
}

/// A text the view draws on a line ahead of the layout: the composition.
/// The glyphs after its point move right by its width.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Insertion {
    pub line: Pos<RunLine>,
    /// Where the text goes in, from the start of the run.
    pub x: Px<Surface>,
    /// How far the glyphs after it move right.
    pub width: Px<Surface>,
}

/// One block of text a page shows.
#[derive(Clone, Debug)]
pub(crate) struct BlockPaint {
    /// The key its drawing state is cached under.
    pub key: RunKey,
    pub run: ShapedRun,
    pub placed: Placed,
    /// The composition the glyphs after it make room for.
    pub insertion: Option<Insertion>,
    /// Its inline highlights: comments, suggestions, find matches.
    pub highlights: Vec<Highlight>,
}

/// One table cell: its box, then the blocks it holds.
#[derive(Clone, Debug)]
pub(crate) struct CellPaint {
    pub style: CellStyle,
    pub bounds: Rect,
    pub blocks: Vec<BlockPaint>,
    /// Whether the cell is in the selection of cells.
    pub tint: CellTint,
}

ambre_core::define_flag! {
    /// Whether a cell is in the selection of cells, which the screen tints.
    pub(crate) enum CellTint {
        /// Out of it, or a print.
        Plain,
        /// In it.
        Tinted,
    }
}

/// One thing a page draws, in page coordinates.
#[derive(Clone, Debug)]
pub(crate) enum PageItem {
    /// The ground of a code block, under its name and its text
    /// (`PROSE-UI-681`).
    CodeGround(Rect),
    /// A block of text.
    Block(BlockPaint),
    /// A table, clipped to the part of it the page shows.
    Table { clip: Rect, cells: Vec<CellPaint> },
    /// A text shaped ahead of the layout and owned by no block yet: the
    /// paragraph a split opens.
    Shape { run: ShapedRun, placed: Placed },
    /// A picture: its box, then the texts drawn over the placeholder and
    /// under the box (`features/ambre-spec-prose-images.md section 4`).
    Picture(PicturePaint),
    /// The separator above the footnotes.
    Rule {
        x0: Px<Surface>,
        x1: Px<Surface>,
        y: Px<Surface>,
    },
}

/// One picture as a page draws it.
#[derive(Clone, Debug)]
pub(crate) struct PicturePaint {
    /// The address its samples are looked up by.
    pub address: Option<ambre_core::Validated<ambre_core::ContentHash>>,
    /// The box, in page coordinates.
    pub frame: Rect,
    /// The alternative text, drawn inside the placeholder and the broken mark.
    pub alt: Option<(ShapedRun, Placed)>,
    /// The caption, drawn under the box.
    pub caption: Option<(ShapedRun, Placed)>,
}

/// One page as the walk draws it.
#[derive(Clone, Debug)]
pub(crate) struct PagePaint {
    /// The top of the page down the column.
    pub top: Px<Surface>,
    /// What it shows, in the order it is drawn.
    pub items: Vec<PageItem>,
}

/// The pages as the walk reads them.
pub struct PageView<'v> {
    pub(crate) palette: &'v PagePalette,
    /// The size of a page.
    pub(crate) width: Px<Surface>,
    pub(crate) height: Px<Surface>,
    pub(crate) pages: &'v [PagePaint],
    /// What each picture address shows now.
    pub(crate) pictures: &'v PictureStore,
    /// Who draws the fills under the glyphs: the highlight marks and the
    /// table cells.
    pub(crate) underlays: Underlays,
}

/// Who draws the opaque fills under the glyphs. They are the box of each
/// highlight mark (`PROSE-UI-280`), the fill of each table cell
/// (`PROSE-UI-283`) and the ground of each code block.
///
/// The screen draws its selections before the walk, so an opaque fill the
/// walk drew would hide them. The screen therefore draws the fills itself,
/// under its selections, and the walk leaves them out. A print has no
/// selection, and its walk draws them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Underlays {
    /// The walk draws them, each under the glyphs it sits behind.
    Walked,
    /// The caller drew them before the walk, through [`fill_marks`] and
    /// [`fill_cells`].
    Underlaid,
}

/// Fill the box under each highlight mark of a run drawn at `placed`.
pub(crate) fn fill_marks(surface: &mut dyn DrawSurface, run: &ShapedRun, placed: &Placed) {
    let data = run.data();
    for span in data.drawn_marks() {
        let Some(highlight) = span.highlight else {
            continue;
        };
        let chars = Span::new(
            data.offset_of_byte(span.start),
            data.offset_of_byte(span.end),
        );
        for rect in data.range_boxes(chars) {
            surface.fill_rect(to_rect(placed, &rect), color_of(highlight));
        }
    }
}

/// Fill each table cell of `page` that carries a fill, in page coordinates,
/// clipped to the part of its table the page shows.
pub(crate) fn fill_cells(surface: &mut dyn DrawSurface, page: &PagePaint) {
    for item in &page.items {
        let PageItem::Table { clip, cells } = item else {
            continue;
        };
        surface.push_clip(*clip);
        for cell in cells {
            if let Some(fill) = cell.style.fill {
                surface.fill_rect(cell.bounds, color_of(fill));
            }
        }
        surface.pop_clip();
    }
}

/// Tint the whole box of each cell of `page` in the selection of cells,
/// over its fill and under its text (`PROSE-UI-477`).
pub(crate) fn tint_cells(surface: &mut dyn DrawSurface, page: &PagePaint, tint: Color) {
    for item in &page.items {
        let PageItem::Table { clip, cells } = item else {
            continue;
        };
        surface.push_clip(*clip);
        for cell in cells.iter().filter(|cell| cell.tint == CellTint::Tinted) {
            surface.fill_rect(cell.bounds, tint);
        }
        surface.pop_clip();
    }
}

/// What each picture address shows, as the view or a print holds it.
pub(crate) type PictureStore = std::collections::HashMap<
    ambre_core::Validated<ambre_core::ContentHash>,
    crate::message::PictureShown,
>;

/// The pages' walk: the drawing state of the runs it keeps between calls.
pub struct PageWalk<'t> {
    /// `None` for a print, which draws each page once.
    pub(crate) runs: Option<&'t mut RunCache>,
    /// The highlights the last call drew.
    pub(crate) highlights_walked: Count<Highlights>,
}

/// How many highlights a paint read.
pub enum Highlights {}

impl ambre_core::NarrowCount for Highlights {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("HighlightCount");
}

impl DocumentWalk for PageWalk<'_> {
    type View<'v> = PageView<'v>;

    fn walk<S: DrawSurface>(&mut self, view: &PageView<'_>, region: Rect, surface: &mut S) {
        self.draw(view, region, surface);
    }
}

impl PageWalk<'_> {
    /// The walk itself, compiled once for the screen and the PDF.
    fn draw(&mut self, view: &PageView<'_>, region: Rect, surface: &mut dyn DrawSurface) {
        self.highlights_walked = Count::<Highlights>::ZERO;
        surface.push_clip(region);
        for page in view.pages {
            let bounds = Rect::new(
                0.0,
                page.top.get(),
                view.width.get(),
                (page.top + view.height).get(),
            );
            let hit = bounds.intersect(region);
            if hit.width() <= 0.0 || hit.height() <= 0.0 {
                continue;
            }
            surface.push_transform(Affine::translate((0.0, page.top.get())));
            for item in &page.items {
                self.item(surface, view, item);
            }
            surface.pop_transform();
        }
        surface.pop_clip();
    }
}

impl PageWalk<'_> {
    fn item(&mut self, surface: &mut dyn DrawSurface, view: &PageView<'_>, item: &PageItem) {
        let palette = view.palette;
        match item {
            PageItem::CodeGround(ground) => {
                if view.underlays == Underlays::Walked {
                    surface.fill_rect(*ground, CODE_GROUND);
                }
            }
            PageItem::Picture(picture) => draw_picture(surface, palette, view.pictures, picture),
            PageItem::Block(block) => self.block(surface, view, block),
            PageItem::Table { clip, cells } => {
                surface.push_clip(*clip);
                for cell in cells {
                    paint_cell_box(surface, view, &cell.style, cell.bounds);
                    for block in &cell.blocks {
                        self.block(surface, view, block);
                    }
                }
                surface.pop_clip();
            }
            PageItem::Shape { run, placed } => {
                surface.push_clip(placed.clip);
                draw_shape(surface, run, placed.origin, palette.text);
                surface.pop_clip();
            }
            PageItem::Rule { x0, x1, y } => {
                surface.stroke_line(
                    ambre_draw::Line::new((x0.get(), y.get()), (x1.get(), y.get())),
                    palette.rule,
                    ambre_core::Px::<ambre_core::Surface>::new(1.0),
                );
            }
        }
    }

    /// A block's highlight marks, its glyphs, then its inline highlights
    /// over them.
    fn block(&mut self, surface: &mut dyn DrawSurface, view: &PageView<'_>, block: &BlockPaint) {
        let palette = view.palette;
        let data = block.run.data();
        let placed = &block.placed;
        surface.push_clip(placed.clip);
        if view.underlays == Underlays::Walked {
            fill_marks(surface, &block.run, placed);
        }
        match self.runs.as_deref_mut() {
            Some(runs) => draw_run(
                surface,
                runs,
                block.key,
                &block.run,
                placed,
                palette.text,
                block.insertion.as_slice(),
            ),
            None => draw_once(surface, &block.run, placed, palette.text),
        }
        for mark in &block.highlights {
            self.highlights_walked = self.highlights_walked.incremented();
            for rect in data.range_boxes(mark.span) {
                let rect = to_rect(placed, &rect);
                // A misspelled word keeps its text bare: the wave alone
                // marks it (`PROSE-UI-247`).
                let ink = palette.highlight(mark.kind);
                if mark.kind == HighlightKind::Misspelled {
                    wave(surface, ink, &rect);
                    continue;
                }
                // So does a reference: one line, or dashes once its target is
                // gone (`PROSE-UI-695`).
                let dash = match mark.kind {
                    HighlightKind::Reference => Some(Px::<Surface>::new(rect.width())),
                    HighlightKind::BrokenReference => Some(BROKEN_DASH),
                    _ => None,
                };
                if let Some(dash) = dash {
                    dashes(surface, ink, &rect, dash);
                    continue;
                }
                surface.fill_rect(rect, palette.highlight(mark.kind));
                // A suggestion reads in the text itself: an insertion is
                // underlined, a deletion struck through (`PROSE-UI-051`).
                match mark.kind {
                    HighlightKind::Deletion => {
                        let middle = (rect.y0 + rect.y1) / 2.0;
                        surface.stroke_line(
                            ambre_draw::Line::new((rect.x0, middle), (rect.x1, middle)),
                            palette.error,
                            ambre_core::Px::<ambre_core::Surface>::new(1.0),
                        );
                    }
                    HighlightKind::Insertion => {
                        let base = rect.y1 - 1.0;
                        surface.stroke_line(
                            ambre_draw::Line::new((rect.x0, base), (rect.x1, base)),
                            palette.success,
                            ambre_core::Px::<ambre_core::Surface>::new(1.0),
                        );
                    }
                    // The fill lies over the letters, so the current match
                    // stands out by its outline (`PROSE-UI-593`). The clip ends
                    // at the last line, so the outline stays inside it.
                    HighlightKind::FindCurrent => {
                        let (top, bottom) = (rect.y0 + 1.0, rect.y1 - 1.0);
                        for (from, to) in [
                            ((rect.x0, top), (rect.x1, top)),
                            ((rect.x1, top), (rect.x1, bottom)),
                            ((rect.x1, bottom), (rect.x0, bottom)),
                            ((rect.x0, bottom), (rect.x0, top)),
                        ] {
                            surface.stroke_line(
                                ambre_draw::Line::new(from, to),
                                palette.accent,
                                ambre_core::Px::<ambre_core::Surface>::new(2.0),
                            );
                        }
                    }
                    HighlightKind::Comment
                    | HighlightKind::Find
                    | HighlightKind::NoteCall
                    | HighlightKind::Misspelled
                    | HighlightKind::Reference
                    | HighlightKind::BrokenReference => {}
                }
            }
        }
        surface.pop_clip();
    }
}

/// The pitch of the wave under a misspelled word: half a period, in pixels
/// of the surface, and its height.
const WAVE_STEP: Px<Surface> = Px::<Surface>::new(2.0);

/// The dash of the line under a broken reference, and the gap after it.
const BROKEN_DASH: Px<Surface> = Px::<Surface>::new(3.0);

/// Draw dashes along the bottom of `rect`, each `dash` long. A dash as long as
/// the rectangle is a whole line.
fn dashes(surface: &mut dyn DrawSurface, color: Color, rect: &Rect, dash: Px<Surface>) {
    let (step, base) = (dash.get().max(1.0), rect.y1 - 1.0);
    let mut x = rect.x0;
    while x < rect.x1 {
        let line = ambre_draw::Line::new((x, base), ((x + step).min(rect.x1), base));
        surface.stroke_line(line, color, Px::<Surface>::new(1.0));
        x += step * 2.0;
    }
}

/// Draw a wavy line along the bottom of `rect`, one stroke per half period,
/// so a misspelled word reads apart from an underlined one.
fn wave(surface: &mut dyn DrawSurface, color: Color, rect: &Rect) {
    let step = WAVE_STEP.get();
    let base = rect.y1 - 1.0;
    let mut x = rect.x0;
    let mut up = true;
    while x < rect.x1 {
        let next = (x + step).min(rect.x1);
        let (from, to) = if up {
            (base, base - step)
        } else {
            (base - step, base)
        };
        surface.stroke_line(
            ambre_draw::Line::new((x, from), (next, to)),
            color,
            ambre_core::Px::<ambre_core::Surface>::new(1.0),
        );
        x = next;
        up = !up;
    }
}

/// Draw one picture: its samples once decoded, a neutral placeholder while it
/// waits, or a broken mark once it failed for good (`PROSE-UI-046`,
/// `PROSE-UI-146`). The placeholder and the mark carry the alternative text,
/// and the caption sits under the box in every state.
fn draw_picture(
    surface: &mut dyn DrawSurface,
    palette: &PagePalette,
    pictures: &PictureStore,
    picture: &PicturePaint,
) {
    let frame = picture.frame;
    let shown = picture
        .address
        .as_ref()
        .and_then(|address| pictures.get(address).map(|shown| (address, shown)));
    match shown {
        Some((address, crate::message::PictureShown::Ready(decoded))) => {
            surface.draw_image(
                &ambre_draw::ImageSource {
                    key: ambre_draw::ImageKey::from_address(address),
                    pixels: &decoded.pixels,
                    size: decoded.size,
                },
                frame,
            );
        }
        Some((address, crate::message::PictureShown::Printed(file))) => {
            let image = ambre_draw::EncodedImage {
                key: ambre_draw::ImageKey::from_address(address),
                format: file.format,
                bytes: &file.bytes,
                size: file.size,
            };
            // The file is drawn upright: its unit square goes to the box
            // through the turn its orientation states (`PROSE-FEAT-326`).
            surface.push_transform(oriented(frame, file.orientation));
            surface.draw_encoded_image(&image, Rect::new(0.0, 0.0, 1.0, 1.0));
            surface.pop_transform();
        }
        Some((_, crate::message::PictureShown::Failed(_))) => {
            surface.fill_rect(frame, palette.error.multiply_alpha(0.08));
            surface.stroke_rect(frame, palette.error, Px::<Surface>::new(1.0));
            // The broken mark: a cross over the box, which no loading
            // placeholder draws (`PROSE-UI-046`).
            for (from, to) in [
                ((frame.x0, frame.y0), (frame.x1, frame.y1)),
                ((frame.x0, frame.y1), (frame.x1, frame.y0)),
            ] {
                surface.stroke_line(
                    ambre_draw::Line::new(from, to),
                    palette.error,
                    Px::<Surface>::new(1.0),
                );
            }
            draw_alt(surface, palette, picture);
        }
        Some((_, crate::message::PictureShown::Waiting)) | None => {
            surface.fill_rect(frame, palette.text.multiply_alpha(0.06));
            surface.stroke_rect(frame, palette.rule, Px::<Surface>::new(1.0));
            draw_alt(surface, palette, picture);
        }
    }
    if let Some((run, placed)) = &picture.caption {
        surface.push_clip(placed.clip);
        draw_shape(surface, run, placed.origin, palette.text);
        surface.pop_clip();
    }
}

/// The map from the unit square of a stored picture to `frame`, the
/// picture turned as `turn` states. A stored point `(u, v)`, both in
/// `0..=1`, lands where the shown picture puts it.
fn oriented(frame: Rect, turn: crate::message::Orientation) -> Affine {
    use crate::message::Orientation;
    let (x, y, w, h) = (frame.x0, frame.y0, frame.width(), frame.height());
    Affine::new(match turn {
        Orientation::Upright => [w, 0.0, 0.0, h, x, y],
        Orientation::FlipHorizontal => [-w, 0.0, 0.0, h, x + w, y],
        Orientation::Rotate180 => [-w, 0.0, 0.0, -h, x + w, y + h],
        Orientation::FlipVertical => [w, 0.0, 0.0, -h, x, y + h],
        Orientation::Rotate90 => [0.0, h, -w, 0.0, x + w, y],
        Orientation::Rotate270 => [0.0, -h, w, 0.0, x, y + h],
        Orientation::Transpose => [0.0, h, w, 0.0, x, y],
        Orientation::Transverse => [0.0, -h, -w, 0.0, x + w, y + h],
    })
}

/// The alternative text inside a box that shows no samples.
fn draw_alt(surface: &mut dyn DrawSurface, palette: &PagePalette, picture: &PicturePaint) {
    if let Some((run, placed)) = &picture.alt {
        surface.push_clip(placed.clip.intersect(picture.frame));
        draw_shape(surface, run, placed.origin, palette.text);
        surface.pop_clip();
    }
}

/// A cell's fill, unless the caller drew it under its selections, then its
/// border. A stored border draws each edge at its own width, inside the
/// cell; none draws the theme's hairline (`PROSE-UI-179`, `PROSE-UI-181`).
fn paint_cell_box(
    surface: &mut dyn DrawSurface,
    view: &PageView<'_>,
    style: &CellStyle,
    bounds: Rect,
) {
    let palette = view.palette;
    if let (Some(fill), Underlays::Walked) = (style.fill, view.underlays) {
        surface.fill_rect(bounds, color_of(fill));
    }
    let Some(border) = style.border else {
        surface.stroke_rect(
            bounds,
            palette.rule,
            ambre_core::Px::<ambre_core::Surface>::new(1.0),
        );
        return;
    };
    let colour = border.color.map_or(palette.rule, color_of);
    let (top, bottom) = (f64::from(border.top.get()), f64::from(border.bottom.get()));
    let (left, right) = (f64::from(border.left.get()), f64::from(border.right.get()));

    let edges = [
        (
            Rect::new(bounds.x0, bounds.y0, bounds.x1, bounds.y0 + top),
            Axis::Across,
        ),
        (
            Rect::new(bounds.x0, bounds.y1 - bottom, bounds.x1, bounds.y1),
            Axis::Across,
        ),
        (
            Rect::new(bounds.x0, bounds.y0, bounds.x0 + left, bounds.y1),
            Axis::Down,
        ),
        (
            Rect::new(bounds.x1 - right, bounds.y0, bounds.x1, bounds.y1),
            Axis::Down,
        ),
    ];
    for ((edge, axis), pen) in edges.into_iter().zip(border.pens) {
        if edge.width() > 0.0 && edge.height() > 0.0 {
            let ink = pen.colour.map_or(colour, color_of);
            paint_edge(surface, edge, axis, (pen.line, ink));
        }
    }
}

/// The way an edge runs: across the cell, or down it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Across,
    Down,
}

/// Fill one edge in its line (`PROSE-UI-484`). A double line fills the outer
/// thirds of its width; a dashed or a dotted one fills a run of pieces.
fn paint_edge(
    surface: &mut dyn DrawSurface,
    edge: Rect,
    axis: Axis,
    (line, ink): (ambre_core::BorderLine, Color),
) {
    use ambre_core::BorderLine;
    let thick = match axis {
        Axis::Across => edge.height(),
        Axis::Down => edge.width(),
    };
    let (on, off) = match line {
        BorderLine::Solid | BorderLine::Medium | BorderLine::Thick => {
            surface.fill_rect(edge, ink);
            return;
        }
        BorderLine::Double => {
            let third = thick / 3.0;
            let (near, far) = match axis {
                Axis::Across => (
                    Rect::new(edge.x0, edge.y0, edge.x1, edge.y0 + third),
                    Rect::new(edge.x0, edge.y1 - third, edge.x1, edge.y1),
                ),
                Axis::Down => (
                    Rect::new(edge.x0, edge.y0, edge.x0 + third, edge.y1),
                    Rect::new(edge.x1 - third, edge.y0, edge.x1, edge.y1),
                ),
            };
            surface.fill_rect(near, ink);
            surface.fill_rect(far, ink);
            return;
        }
        // A piece never falls under a pixel, so a hairline still shows.
        BorderLine::Dashed => ((thick * 3.0).max(3.0), (thick * 2.0).max(2.0)),
        BorderLine::Dotted => (thick.max(1.0), thick.max(1.0)),
    };
    let (start, end) = match axis {
        Axis::Across => (edge.x0, edge.x1),
        Axis::Down => (edge.y0, edge.y1),
    };
    let mut at = start;
    while at < end {
        let stop = (at + on).min(end);
        surface.fill_rect(
            match axis {
                Axis::Across => Rect::new(at, edge.y0, stop, edge.y1),
                Axis::Down => Rect::new(edge.x0, at, edge.x1, stop),
            },
            ink,
        );
        at = stop + off;
    }
}

/// The unit tests of the `walk` module.
#[cfg(test)]
#[path = "walk_tests.rs"]
mod tests;
