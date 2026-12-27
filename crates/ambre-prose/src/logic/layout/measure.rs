//! Measuring one block: the effective style it is set in, and the height its
//! shaped lines take (`features/ambre-spec-prose-pagination.md section 2`).
//!
//! Placement reads heights and never text, so this is the one module that
//! holds a shaper. It measures and returns; it writes nothing back to the
//! document it read (`PROSE-079`).

use ambre_core::Count;
use ambre_core::index::{Axis, Len, MeasuresAs, Pos};
use parley::{FontContext, Layout, LayoutContext, LineHeight};

use super::drawn_refs::Drawn;
use super::drop_cap;
use super::edit_window::reshape_window;
pub use super::effective::EffectiveStyle;
pub use super::marked::{MarkedSpan, TextKind, marked_text};
use super::paragraph_build::build;
use crate::logic::document;
use crate::logic::layout::fonts;
use crate::logic::layout::run::{ParleyRunData, RunChar, ShapedRun};
use crate::message::{DocChar, LineHeight as StoredLineHeight, ParagraphStyle};
use ambre_bus::app::grid::Row;
use ambre_core::Weight;
use ambre_core::{Doc, Flags, Px};
use ambre_draw::{BundledFamily, LazyScripts, ParleyBrush};
use loro::{LoroDoc, TreeID};

/// A block of the document in reading order, as the paginator measures
/// and places it. The first is zero.
#[derive(PartialEq, Eq)]
pub enum Block {}

impl Axis for Block {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Block");
}

/// A line of one block as the paginator cuts it: a text's line, or a
/// table's row. The first is zero.
#[derive(PartialEq, Eq)]
pub enum BlockLine {}

impl Axis for BlockLine {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("BlockLine");
}

/// The paginator cuts a table block at its rows, so a row of the table is a
/// line of the block.
impl MeasuresAs<BlockLine> for Row {}

/// What one block's text measures, once broken to a width.
#[derive(Clone, Debug, PartialEq)]
pub struct TextMetrics {
    /// The shaped text alone, with neither margin included.
    pub text_height: Px<Doc>,
    pub line_count: Len<BlockLine>,
    /// The top of each line, relative to the top of the text. A break is only
    /// ever taken at one of these (`PROSE-071`).
    pub line_tops: Vec<Px<Doc>>,
    /// What a cut before the end adds under the fragment it ends: a table's
    /// bottom edge, which the page draws under its last row (`PROSE-IO-171`).
    /// Zero for text.
    pub cut_foot: Px<Doc>,
}

impl TextMetrics {
    /// The height the first `lines` lines take. Zero for none, the whole text
    /// for every line, and the top of the next line in between.
    #[must_use]
    pub fn height_of_first(&self, lines: Len<BlockLine>) -> Px<Doc> {
        if lines.is_zero() {
            return Px::<Doc>::ZERO;
        }
        if lines >= self.line_count {
            return self.text_height;
        }
        match self.line_tops.get(lines.to_usize()) {
            Some(top) => *top + self.cut_foot,
            None => self.text_height,
        }
    }

    /// Where line `lines` starts, from the top of the text: the height of the
    /// lines above it with nothing under them.
    #[must_use]
    pub fn top_of(&self, lines: Len<BlockLine>) -> Px<Doc> {
        if lines.is_zero() {
            return Px::<Doc>::ZERO;
        }
        match self.line_tops.get(lines.to_usize()) {
            Some(top) if lines < self.line_count => *top,
            _ => self.text_height,
        }
    }

    /// How many whole lines fit in a height. Never more than the text has.
    #[must_use]
    pub fn lines_fitting_in(&self, height: Px<Doc>) -> Len<BlockLine> {
        let mut fitting = Len::<BlockLine>::ZERO;
        for line in 1..=self.line_count.get() {
            let lines = Len::<BlockLine>::new(line);
            if self.height_of_first(lines) > height {
                break;
            }
            fitting = lines;
        }
        fitting
    }
}

/// A measurer holding the faces the application ships.
///
/// Tests only: it stands in for the `LoadFonts` delivery a running peer gets.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn shipped_measurer() -> Measurer {
    let mut measurer = Measurer::new();
    for bytes in fonts::shipped_faces() {
        measurer.register_faces(&bytes);
    }
    measurer
}

/// How many runs a measurer shaped.
pub enum ShapedRuns {}

impl ambre_core::NarrowCount for ShapedRuns {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ShapedCount");
}

/// The shaper, and the two contexts parley reuses between blocks.
///
/// One per layout pass. Holding it across a pass is what keeps a font from
/// being parsed once per paragraph.
pub struct Measurer {
    font_cx: FontContext,
    layout_cx: LayoutContext<ParleyBrush>,
    /// How many runs have been shaped. It is what makes a reflow that
    /// re-shapes an untouched block observable (`PROSE-083`).
    shaped: Count<ShapedRuns>,
    /// The scripts met since the last full run that no loaded face covers
    /// (`PROSE-110`). A layout carries it so a consumer can tell a settled
    /// measurement from one still waiting for a face.
    missing: Flags<LazyScripts>,
}

impl Default for Measurer {
    fn default() -> Self {
        Self::new()
    }
}

impl Measurer {
    /// A measurer over a sealed context: no face is in it until one is
    /// registered (`PROSE-114`).
    ///
    /// This is the only way to build one, so no caller can hand in a context
    /// that reads the device.
    #[must_use]
    pub fn new() -> Self {
        Self {
            font_cx: ambre_draw::sealed_font_context(),
            layout_cx: LayoutContext::new(),
            shaped: Count::<ShapedRuns>::ZERO,
            missing: Flags::<LazyScripts>::EMPTY,
        }
    }

    /// How many runs this measurer has shaped since it was built.
    #[must_use]
    pub fn shaped(&self) -> Count<ShapedRuns> {
        self.shaped
    }

    /// The scripts this measurer met and had no face for (`PROSE-110`).
    ///
    /// It accumulates over every run shaped since the last [`forget_missing`]
    /// call. Empty means every measurement had the faces it asked for.
    ///
    /// [`forget_missing`]: Self::forget_missing
    #[must_use]
    pub fn missing(&self) -> Flags<LazyScripts> {
        self.missing
    }

    /// Drop what the measurer recorded as missing, before a full run.
    pub fn forget_missing(&mut self) {
        self.missing = Flags::<LazyScripts>::EMPTY;
    }

    /// The two contexts the measurer shapes on, for a text the layout does
    /// not measure: the marker a print draws beside its list item.
    pub(crate) fn contexts(&mut self) -> (&mut FontContext, &mut LayoutContext<ParleyBrush>) {
        (&mut self.font_cx, &mut self.layout_cx)
    }

    /// Load a face into the measurer, from the bytes of a font file.
    ///
    /// The path a lazily fetched script face takes to the paginator
    /// (`CANVAS-006`). The layout measured before it arrived is stale, and
    /// the next reflow recomputes in full (`PROSE-111`).
    pub fn register_faces(&mut self, bytes: &ambre_draw::FontFace) {
        fonts::register_faces(&mut self.font_cx, bytes);
    }

    /// Every copy of a face the measuring context reads, one handle each
    /// (`CANVAS-097`).
    pub fn face_copies(&mut self) -> Vec<ambre_draw::FontFace> {
        ambre_draw::faces_of(&mut self.font_cx)
    }

    /// Whether a face has arrived for a script a past run was missing.
    ///
    /// The layout it produced is stale the moment one does (`PROSE-111`).
    pub fn coverage_grew(&mut self, missing: Flags<LazyScripts>) -> bool {
        fonts::coverage_grew(&mut self.font_cx, missing)
    }

    /// Shape one run to a width, and hand back the layout.
    ///
    /// The family is resolved to a shipped face before the text reaches the
    /// shaper (`PROSE-034`, `PROSE-108`). A label no shipped face carries is
    /// replaced by one that has glyphs, rather than shaped into nothing.
    ///
    /// A script no loaded face covers is recorded rather than hidden: the run
    /// still shapes, into tofu, and [`missing`](Self::missing) names it.
    pub fn shape(
        &mut self,
        text: &str,
        marks: &[MarkedSpan],
        style: &EffectiveStyle,
        width: Px<Doc>,
    ) -> Layout<ParleyBrush> {
        self.shaped = self.shaped.incremented();
        let absent = fonts::missing_scripts(&mut self.font_cx, text);
        self.missing.insert(absent);
        self.missing.insert(fonts::missing_family(
            &mut self.font_cx,
            families_of(style, marks),
        ));
        shape_paragraph(
            &mut self.font_cx,
            &mut self.layout_cx,
            (text, marks),
            style,
            width,
        )
    }

    /// Shape one run and keep its heights alone.
    ///
    /// For a caller that needs no glyphs. A block the view draws is measured
    /// with its run instead (`PROSE-036`).
    pub fn measure(&mut self, text: &str, style: &EffectiveStyle, width: Px<Doc>) -> TextMetrics {
        metrics_of(&self.shape(text, &[], style, width))
    }

    /// Shape one run, keep its heights and the shaped run itself.
    ///
    /// The run is what the view draws and hit-tests, so the text is shaped
    /// once, here, and never again on the thread that paints
    /// (`PROSE-UI-006`).
    pub fn measure_run(
        &mut self,
        text: &str,
        style: &EffectiveStyle,
        width: Px<Doc>,
    ) -> (TextMetrics, ShapedRun) {
        let layout = self.shape(text, &[], style, width);
        (metrics_of(&layout), ShapedRun::styled(text, layout, style))
    }

    /// Shape one run, keep its heights and the run, and name the line each
    /// code-point offset of `offsets` falls on.
    ///
    /// One shape serves both, so a block that calls a note pays nothing more
    /// than one that does not. An offset past the text is on the last line.
    /// The spans of `marks` are shaped bold or italic (`PROSE-UI-207`).
    ///
    /// `previous` is the run the block had before an edit. When it was shaped
    /// alike, only a window of lines from the one before the edit is shaped
    /// again (`PROSE-128`, `PROSE-UI-215`).
    pub fn measure_with_lines(
        &mut self,
        (text, marks): (&str, &[MarkedSpan]),
        style: &EffectiveStyle,
        width: Px<Doc>,
        offsets: &[Pos<DocChar>],
        previous: Option<&ShapedRun>,
    ) -> (TextMetrics, Vec<Pos<BlockLine>>, ShapedRun) {
        let drawn = Drawn::of(text, marks);
        let (text, marks) = drawn
            .as_ref()
            .map_or((text, marks), |drawn| (&drawn.text, &drawn.marks));
        let mut data = previous
            .and_then(|old| self.shape_window(old.data(), (text, marks), style, width))
            .unwrap_or_else(|| {
                let mut data = self
                    .shape_capped(text, marks, style, width)
                    .unwrap_or_else(|| {
                        ParleyRunData::new(
                            text,
                            self.shape(text, marks, style, width),
                            style.indent_left,
                        )
                    });
                data.shaped_in(style, marks, width);
                data
            });
        if let Some(drawn) = drawn {
            drawn.count(&mut data);
        }
        let run = ShapedRun::from_data(data.with_numbers(&mut self.font_cx, &mut self.layout_cx));
        let lines = offsets
            .iter()
            .map(|offset| {
                let byte = run.data().byte_of(offset.as_axis::<RunChar>());
                run.data().line_at_byte(byte).as_axis::<BlockLine>()
            })
            .collect();
        (run_metrics(run.data()), lines, run)
    }

    /// Shape a paragraph that carries a drop cap, its letter apart
    /// (`PROSE-FEAT-386`). `None` when it carries none.
    fn shape_capped(
        &mut self,
        text: &str,
        marks: &[MarkedSpan],
        style: &EffectiveStyle,
        width: Px<Doc>,
    ) -> Option<ParleyRunData> {
        let cap = style.drop_cap.as_ref()?;
        let data = drop_cap::shape_with_cap(
            &mut self.font_cx,
            &mut self.layout_cx,
            (text, marks),
            style,
            width,
        )?;
        self.shaped = self.shaped.incremented();
        self.missing
            .insert(fonts::missing_scripts(&mut self.font_cx, text));
        let letter = cap.font.iter().map(|family| {
            (
                fonts::resolve(family),
                ambre_draw::MetricStyle::of(style.weight, style.slant),
            )
        });
        self.missing.insert(fonts::missing_family(
            &mut self.font_cx,
            families_of(style, marks).chain(letter),
        ));
        Some(data)
    }

    /// Shape a window of `text` around an edit, keeping the lines of
    /// `previous` on both sides of it (`PROSE-128`, `PROSE-UI-215`). Counted
    /// as one run shaped, however many windows it tried.
    fn shape_window(
        &mut self,
        previous: &ParleyRunData,
        (text, marks): (&str, &[MarkedSpan]),
        style: &EffectiveStyle,
        width: Px<Doc>,
    ) -> Option<ParleyRunData> {
        let Self {
            font_cx,
            layout_cx,
            missing,
            ..
        } = self;
        let data = reshape_window(
            previous,
            (text, marks),
            style,
            width,
            &mut |part, spans, style| {
                missing.insert(fonts::missing_scripts(font_cx, part));
                missing.insert(fonts::missing_family(font_cx, families_of(style, spans)));
                shape_paragraph(font_cx, layout_cx, (part, spans), style, width)
            },
        )?;
        self.shaped = self.shaped.incremented();
        Some(data)
    }

    /// Measure one block of the document, reading its text and its style.
    pub fn measure_block(
        &mut self,
        document: &LoroDoc,
        defaults: &document::DocDefaults,
        id: &TreeID,
        content_width: Px<Doc>,
        weight: Weight,
    ) -> (EffectiveStyle, TextMetrics) {
        let tree = document::blocks(document);
        let style = EffectiveStyle::resolve(defaults, &tree, id, weight);
        let text = document::get_block_text(document, id).to_string();
        let metrics = self.measure(&text, &style, style.text_width(content_width));
        (style, metrics)
    }
}

/// The text as the shaper draws it: each letter of a span, or of a block,
/// in capitals drawn as its capital (`PROSE-IO-164`).
#[must_use]
pub(crate) fn drawn_text<'a>(
    text: &'a str,
    marks: &[MarkedSpan],
    block: ambre_core::Casing,
) -> std::borrow::Cow<'a, str> {
    use ambre_core::Casing::Capitals;
    let capitals = |at: usize| {
        block == Capitals
            || marks.iter().any(|span| {
                span.casing == Capitals && span.start.to_usize() <= at && at < span.end.to_usize()
            })
    };
    if block != Capitals && !marks.iter().any(|span| span.casing == Capitals) {
        return std::borrow::Cow::Borrowed(text);
    }
    // A letter is drawn as its capital when that capital is one character of
    // the same byte length. Each byte offset of the layout stays the caret's. A
    // letter whose capital is longer (ß) is drawn as typed.
    let mut out = String::with_capacity(text.len());
    for (at, letter) in text.char_indices() {
        let mut upper = letter.to_uppercase();
        match (upper.next(), upper.next()) {
            (Some(capital), None) if capitals(at) && capital.len_utf8() == letter.len_utf8() => {
                out.push(capital);
            }
            _ => out.push(letter),
        }
    }
    std::borrow::Cow::Owned(out)
}

/// The weight a span is set in: its own, or its block's (`PROSE-IO-161`).
#[must_use]
pub(crate) fn span_weight(block: Weight, span: &MarkedSpan) -> Weight {
    span.bold.unwrap_or(block)
}

/// The faces a run asks for: its own family in its own style, and each span
/// in its family and style. A span inherits what it does not set, as the
/// shaper applies it.
fn families_of<'a>(
    style: &EffectiveStyle,
    marks: &'a [MarkedSpan],
) -> impl Iterator<Item = (BundledFamily, ambre_draw::MetricStyle)> + 'a {
    let family = fonts::resolve(&style.font_family);
    let (weight, slant) = (style.weight, style.slant);
    let spans = marks.iter().map(move |span| {
        let bold = span_weight(weight, span);
        let italic = if span.italic == ambre_core::Slant::Italic {
            ambre_core::Slant::Italic
        } else {
            slant
        };
        let face = span.family.unwrap_or(family);
        (face, ambre_draw::MetricStyle::of(bold, italic))
    });
    std::iter::once((family, ambre_draw::MetricStyle::of(weight, slant))).chain(spans)
}

/// Shape a paragraph broken to `width`, as the Logic thread lays it out
/// (`PROSE-UI-201`).
///
/// The one path both threads take, so a paragraph the view shapes itself
/// breaks where the pagination will.
pub fn shape_paragraph(
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<ParleyBrush>,
    (text, marks): (&str, &[MarkedSpan]),
    style: &EffectiveStyle,
    width: Px<Doc>,
) -> Layout<ParleyBrush> {
    let family = fonts::resolve(&style.font_family);
    let shaped = |font_cx: &mut FontContext, layout_cx: &mut _, height| {
        build(
            font_cx,
            layout_cx,
            (text, marks),
            style,
            family,
            height,
            Some(width),
        )
    };
    let layout = shaped(font_cx, layout_cx, style.line_height);
    // `AtLeast` is a floor on the height the font asked for, so it takes a
    // measured line to apply. One re-shape, and only for that one mode.
    if let Some(floor) = style.at_least_floor
        && layout.height() > 0.0
        && let lines = layout.len().max(1) as f32
        && layout.height() / lines < floor.get()
    {
        return shaped(font_cx, layout_cx, LineHeight::Absolute(floor.get()));
    }
    layout
}

/// Shape a paragraph again after an edit, where `previous` is its run
/// before it (`PROSE-UI-215`). The view takes this path while the layout
/// that carries the edit is on its way, so a key costs a window of lines.
///
/// A window when `previous` allows one, and the whole paragraph otherwise.
pub fn reshape_paragraph(
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<ParleyBrush>,
    previous: &ParleyRunData,
    (text, marks): (&str, &[MarkedSpan]),
    style: &EffectiveStyle,
    width: Px<Doc>,
) -> ShapedRun {
    let drawn = Drawn::of(text, marks);
    let (shown, spans) = drawn
        .as_ref()
        .map_or((text, marks), |drawn| (&drawn.text, &drawn.marks));
    let windowed = reshape_window(
        previous,
        (shown, spans),
        style,
        width,
        &mut |part, spans, style| shape_paragraph(font_cx, layout_cx, (part, spans), style, width),
    );
    match windowed {
        Some(mut data) => {
            if let Some(drawn) = drawn {
                drawn.count(&mut data);
            }
            ShapedRun::from_data(data.with_numbers(font_cx, layout_cx))
        }
        None => shape_block(font_cx, layout_cx, (text, marks), style, width),
    }
}

/// Shape a whole paragraph into its run, its drop cap apart when it has one
/// (`PROSE-FEAT-386`). The view shapes so while the layout is on its way.
pub fn shape_block(
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<ParleyBrush>,
    (text, marks): (&str, &[MarkedSpan]),
    style: &EffectiveStyle,
    width: Px<Doc>,
) -> ShapedRun {
    let drawn = Drawn::of(text, marks);
    let (text, marks) = drawn
        .as_ref()
        .map_or((text, marks), |drawn| (&drawn.text, &drawn.marks));
    let mut data = drop_cap::shape_with_cap(font_cx, layout_cx, (text, marks), style, width)
        .unwrap_or_else(|| {
            let layout = shape_paragraph(font_cx, layout_cx, (text, marks), style, width);
            ParleyRunData::new(text, layout, style.indent_left)
        });
    data.shaped_as(style, marks);
    if let Some(drawn) = drawn {
        drawn.count(&mut data);
    }
    ShapedRun::from_data(data.with_numbers(font_cx, layout_cx))
}

/// Shape a draft the way the block it is typed into was shaped
/// (`PROSE-UI-134`), on the contexts the thread that paints holds.
///
/// It is not broken into lines, since a draft is a few keystrokes long. It is
/// drawn under the caret until the layout that carries it arrives.
pub fn shape_draft(
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<ParleyBrush>,
    (text, marks): (&str, &[MarkedSpan]),
    style: &EffectiveStyle,
) -> Layout<ParleyBrush> {
    let family = fonts::resolve(&style.font_family);
    build(
        font_cx,
        layout_cx,
        (text, marks),
        style,
        family,
        style.line_height,
        None,
    )
}

/// The floor an `AtLeast` line height sets, in pixels.
pub(super) fn at_least_floor_of(paragraph: &ParagraphStyle) -> Option<Px<Doc>> {
    match paragraph.line_height? {
        StoredLineHeight::AtLeast(floor) => Some(floor.to_doc_px()),
        StoredLineHeight::Multiple(_) | StoredLineHeight::Exact(_) => None,
    }
}

/// The line tops and the height a shaped layout carries.
fn metrics_of(layout: &Layout<ParleyBrush>) -> TextMetrics {
    let mut line_tops = Vec::with_capacity(layout.len() + 1);
    let mut top = Px::<Doc>::ZERO;
    for line in layout.lines() {
        line_tops.push(top);
        top += Px::<Doc>::new(line.metrics().line_height);
    }
    line_tops.push(Px::<Doc>::new(layout.height()));
    TextMetrics {
        text_height: Px::<Doc>::new(layout.height()),

        line_count: Len::<BlockLine>::of(layout.len()),
        line_tops,
        cut_foot: Px::<Doc>::ZERO,
    }
}

/// The heights of a run that may hold several shaped stretches.
fn run_metrics(run: &ParleyRunData) -> TextMetrics {
    let line_tops = run.line_tops();
    TextMetrics {
        text_height: run.height(),
        line_count: Len::<BlockLine>::of(line_tops.len().saturating_sub(1)),
        line_tops,
        cut_foot: Px::<Doc>::ZERO,
    }
}

/// Whether a character belongs to a right-to-left script. Such text is
/// reordered across the whole paragraph, so it is never shaped in part.
pub(crate) fn right_to_left(c: char) -> bool {
    matches!(
        u32::from(c),
        0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x1_0800..=0x1_0FFF | 0x1_E800..=0x1_EFFF
    ) || matches!(c, '\u{200F}' | '\u{202B}' | '\u{202E}' | '\u{2067}')
}
/// The tests of the measure module.
#[cfg(test)]
#[path = "measure_tests.rs"]
mod tests;
