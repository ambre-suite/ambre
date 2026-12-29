//! The formatting marks: a sign over each character the text holds and shows
//! nothing of (`features/ambre-spec-prose-formatting-marks.md`).
//!
//! A mark is read off the layout and drawn over it, so it moves no line
//! (`PROSE-UI-435`). It is strokes and boxes, never a glyph of a font, so no
//! face can lack it. Only the screen draws it: a print walks the pages with no
//! call into this module (`PROSE-UI-437`).

use ambre_core::Byte;
use ambre_core::index::{Len, Pos};
use ambre_core::{Px, Surface};
use ambre_draw::{Affine, BoundingBox, Color, DrawSurface, Line, Rect};

use crate::logic::layout::measure::{EffectiveStyle, shape_draft};
use crate::logic::layout::run::{Affinity, ParleyRunData, RunChar, ShapedRun};
use crate::message::{BlockType, BreakKind};
use crate::ui::cache::RunKey;
use crate::ui::paint::{Frame, PagePalette};
use crate::ui::state::ProseUiState;
use crate::ui::walk::{Placed, to_rect};

/// What one mark answers: a character of the run, or the end of the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MarkKind {
    /// The end of the paragraph, drawn as a pilcrow (`PROSE-UI-430`).
    ParagraphEnd,
    /// A space, drawn as a centred dot (`PROSE-UI-431`).
    Space,
    /// A no-break space, drawn as a small ring (`PROSE-UI-431`).
    NoBreakSpace,
    /// A tab, drawn as an arrow across its advance (`PROSE-UI-432`).
    Tab,
    /// A line break, drawn as a return arrow (`PROSE-UI-433`).
    LineBreak,
}

impl MarkKind {
    /// The mark of `c`, if the text shows nothing of it.
    const fn of(c: char) -> Option<Self> {
        match c {
            ' ' => Some(Self::Space),
            '\u{a0}' => Some(Self::NoBreakSpace),
            '\t' => Some(Self::Tab),
            '\n' => Some(Self::LineBreak),
            _ => None,
        }
    }
}

/// One mark, in the coordinates of its run. Its box is the box of its
/// character, or the room after the last character for the paragraph end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FormattingMark {
    pub kind: MarkKind,
    pub rect: BoundingBox,
}

/// How wide a mark that holds no character is, against the height of its
/// line: the pilcrow and the return arrow.
const SIGN_WIDTH: f64 = 0.5;

/// The marks of one shaped run, in the order of its text, the end of the
/// paragraph last. Built once per run and kept in the run cache
/// (`PROSE-UI-487`).
pub(crate) fn marks_of(data: &ParleyRunData) -> Vec<FormattingMark> {
    let mut marks = Vec::new();
    for (index, c) in data.text().chars().enumerate() {
        let Some(kind) = MarkKind::of(c) else {
            continue;
        };
        let at = Pos::<RunChar>::from_usize(index);
        let rect = if kind == MarkKind::LineBreak {
            // The break ends its line: its sign stands where the caret before
            // it stands, at the end of that line.
            sign_after(data.caret_box_at(at, Affinity::Upstream))
        } else {
            let start = data.caret_box_at(at, Affinity::Downstream);
            let end = data.caret_box_at(Pos::<RunChar>::from_usize(index + 1), Affinity::Upstream);
            // A space the line hangs past its end may take no advance: it
            // keeps the width of a thin space, so its dot still shows.
            let x1 = if (end.y0 - start.y0).abs() < 0.5 && end.x0 > start.x0 {
                end.x0
            } else {
                start.x0 + (start.y1 - start.y0) / 4.0
            };
            BoundingBox::new(start.x0, start.y0, x1, start.y1)
        };
        marks.push(FormattingMark { kind, rect });
    }
    // The pilcrow sits after the last character, or at the start of an empty
    // paragraph, past its first-line indent (`PROSE-UI-430`).
    marks.push(FormattingMark {
        kind: MarkKind::ParagraphEnd,
        rect: sign_after(data.caret_box(data.len().as_end())),
    });
    marks
}

/// The room a sign takes right of a caret box, as tall as its line.
fn sign_after(caret: BoundingBox) -> BoundingBox {
    let height = caret.y1 - caret.y0;
    BoundingBox::new(caret.x0, caret.y0, caret.x0 + height * SIGN_WIDTH, caret.y1)
}

/// The stroke of a mark at the height of its line: a hairline on body text,
/// thicker on a large heading.
fn stroke_of(rect: &Rect) -> Px<Surface> {
    Px::<Surface>::new((rect.height() / 16.0).clamp(1.0, 3.0))
}

/// Draw the marks of a run placed at `placed`, in `ink`, each in four
/// primitives at most (`PROSE-UI-439`). The caller clips to the fragment.
pub(crate) fn paint_marks<S: DrawSurface>(
    surface: &mut S,
    ink: Color,
    marks: &[FormattingMark],
    placed: &Placed,
) {
    for mark in marks {
        let rect = to_rect(placed, &mark.rect);
        if rect.y1 < placed.clip.y0 || rect.y0 > placed.clip.y1 {
            continue;
        }
        paint_mark(surface, ink, mark.kind, rect);
    }
}

/// Draw one mark into `rect`, on the surface.
pub(crate) fn paint_mark<S: DrawSurface>(surface: &mut S, ink: Color, kind: MarkKind, rect: Rect) {
    let height = rect.height();
    let width = stroke_of(&rect);
    let middle = rect.y0 + height * 0.55;
    let centre = (rect.x0 + rect.x1) / 2.0;
    let line = |surface: &mut S, from: (f64, f64), to: (f64, f64)| {
        surface.stroke_line(Line::new(from, to), ink, width);
    };
    match kind {
        MarkKind::Space => {
            let side = (height * 0.1).clamp(1.5, 4.0);
            surface.fill_rect(
                Rect::new(
                    centre - side / 2.0,
                    middle - side / 2.0,
                    centre + side / 2.0,
                    middle + side / 2.0,
                ),
                ink,
            );
        }
        MarkKind::NoBreakSpace => {
            let side = (height * 0.16).clamp(2.5, 6.0);
            let top = rect.y0 + height * 0.25;
            surface.stroke_rect(
                Rect::new(centre - side / 2.0, top, centre + side / 2.0, top + side),
                ink,
                width,
            );
        }
        MarkKind::Tab => {
            let (from, to) = (rect.x0 + 1.0, (rect.x1 - 1.0).max(rect.x0 + 2.0));
            let head = (height * 0.15).min((to - from) / 2.0);
            line(surface, (from, middle), (to, middle));
            line(surface, (to, middle), (to - head, middle - head));
            line(surface, (to, middle), (to - head, middle + head));
        }
        MarkKind::LineBreak => {
            let (left, right) = (rect.x0 + 1.0, rect.x1);
            let top = rect.y0 + height * 0.3;
            let head = height * 0.12;
            line(surface, (right, top), (right, middle));
            line(surface, (right, middle), (left, middle));
            line(surface, (left, middle), (left + head, middle - head));
            line(surface, (left, middle), (left + head, middle + head));
        }
        MarkKind::ParagraphEnd => {
            let left = rect.x0 + 1.0;
            let top = rect.y0 + height * 0.2;
            let bottom = rect.y0 + height * 0.8;
            let stem = left + (rect.width() - 1.0) * 0.5;
            let back = left + (rect.width() - 1.0) * 0.85;
            surface.fill_rect(Rect::new(left, top, stem, top + height * 0.3), ink);
            line(surface, (left, top), (back, top));
            line(surface, (stem, top), (stem, bottom));
            line(surface, (back, top), (back, bottom));
        }
    }
}

/// The length of one dot of a page break, and of the gap after it.
const BREAK_DOT: f64 = 2.0;
const BREAK_GAP: f64 = 3.0;
/// The room kept on each side of the label of a page break.
const LABEL_ROOM: f64 = 6.0;

/// A page break as the screen draws it: across the column, at `y` down its
/// page, its label in the middle (`PROSE-UI-434`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BreakLine {
    /// From its page to the column.
    pub onto: Affine,
    /// The two ends of the column, and the height on the page.
    pub x0: f64,
    pub x1: f64,
    pub y: f64,
    /// Which break it is, which its label says.
    pub kind: BreakKind,
}

/// Which break a block of this type is.
pub(crate) fn kind_of(block_type: BlockType) -> BreakKind {
    if block_type == BlockType::SectionBreak {
        BreakKind::Section
    } else {
        BreakKind::Page
    }
}

/// The labels of the two breaks, shaped in the interface language.
#[derive(Clone, Debug)]
pub(crate) struct BreakLabels {
    /// The words of a page break and of a section break.
    pub words: [&'static str; 2],
    page: ShapedRun,
    section: ShapedRun,
}

impl BreakLabels {
    /// The label of a break.
    pub(crate) fn of(&self, kind: BreakKind) -> &ShapedRun {
        match kind {
            BreakKind::Page => &self.page,
            BreakKind::Section => &self.section,
        }
    }
}

/// The caret of the paragraph a split opens, before the document names its
/// block. The clip and the bar are two rects side by side, so each is named.
#[derive(Clone, Copy)]
pub(super) struct GhostCaret {
    /// From its page to the column.
    pub(super) onto: Affine,
    /// The fragment it is clipped to.
    pub(super) clip: Rect,
    /// The caret bar itself.
    pub(super) bar: Rect,
}

/// Draw a page break: a dotted line across the column, broken in the middle
/// by `label`, a text shaped in the interface language.
pub(crate) fn paint_break<S: DrawSurface>(
    surface: &mut S,
    ink: Color,
    at: BreakLine,
    label: Option<&ShapedRun>,
) {
    let width = Px::<Surface>::new(1.0);
    let middle = (at.x0 + at.x1) / 2.0;
    let half = label.map_or(0.0, |run| {
        f64::from(run.data().full_width().get()) / 2.0 + LABEL_ROOM
    });
    surface.push_transform(at.onto);
    for (from, to) in [(at.x0, middle - half), (middle + half, at.x1)] {
        let mut x = from;
        while x + BREAK_DOT <= to {
            surface.stroke_line(Line::new((x, at.y), (x + BREAK_DOT, at.y)), ink, width);
            x += BREAK_DOT + BREAK_GAP;
        }
    }
    if let Some(run) = label {
        let data = run.data();
        let left = middle - f64::from(data.full_width().get()) / 2.0;
        let top = at.y - f64::from(data.height().get()) / 2.0;
        crate::ui::walk_run::draw_shape(surface, run, ambre_draw::Point::new(left, top), ink);
    }
    surface.pop_transform();
}

/// The unit tests of the `paint_marks` module.
impl ProseUiState {
    /// Draw the formatting marks of each block the frame built, clipped to
    /// its fragment, then each page break (`PROSE-UI-430` to
    /// `PROSE-UI-434`). The marks of a run are built once and kept with its
    /// drawing state (`PROSE-UI-439`).
    pub(super) fn paint_formatting_marks<S: DrawSurface>(
        &mut self,
        surface: &mut S,
        palette: &PagePalette,
        frame: &Frame,
    ) {
        for block in &frame.blocks {
            let key = RunKey::Block(crate::logic::outcome::tree_id(block.id));
            let marks = self.runs.marks(key, &block.run);
            surface.push_transform(block.onto);
            surface.push_clip(block.placed.clip);
            paint_marks(surface, palette.muted, marks, &block.placed);
            surface.pop_clip();
            surface.pop_transform();
        }
        for at in &frame.breaks {
            let label = self.break_label.as_ref().map(|labels| labels.of(at.kind));
            paint_break(surface, palette.muted, *at, label);
        }
    }

    /// Whether a break draws a plain line. A flow has no page to turn, so a
    /// line says where a section starts (`PROSE-UI-768`).
    pub(super) fn draws_section_line(&self, kind: BreakKind) -> bool {
        kind == BreakKind::Section
            && self.shaped.layout.flow.is_some()
            && self.formatting_marks == ambre_client_core::FormattingMarks::Hidden
    }

    /// Shape the labels of the breaks in the interface language, while the
    /// marks show, or while a break is selected (`PROSE-UI-434`). A shape made
    /// for the same words is kept.
    pub(super) fn shape_break_label(
        &mut self,
        font_cx: &mut parley::FontContext,
        layout_cx: &mut parley::LayoutContext<ambre_draw::ParleyBrush>,
    ) {
        if !self.names_break() {
            self.break_label = None;
            return;
        }
        let words = [
            ambre_commands::tr!("Page break"),
            ambre_commands::tr!("Section break"),
        ];
        if self
            .break_label
            .as_ref()
            .is_some_and(|kept| kept.words == words)
        {
            return;
        }
        let style = EffectiveStyle::from_parts(
            &crate::logic::document::DocDefaults::default(),
            &crate::message::ParagraphStyle::default(),
            ambre_core::Weight::Regular,
        );
        let [page, section] = words.map(|words| {
            let marks = [crate::logic::layout::measure::MarkedSpan {
                start: Pos::<Byte>::ZERO,
                end: Len::<Byte>::of(words.len()).as_end(),
                ..Default::default()
            }];
            let layout = shape_draft(font_cx, layout_cx, (words, &marks), &style);
            ShapedRun::marked(words, layout, &style, &marks)
        });
        self.break_label = Some(BreakLabels {
            words,
            page,
            section,
        });
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "paint_marks_tests.rs"]
mod tests;
