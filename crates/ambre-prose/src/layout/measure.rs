//! Measuring one block: the effective style it is set in, and the height its
//! shaped lines take (`features/ambre-spec-prose-pagination.md section 2`).
//!
//! Placement reads heights and never text, so this is the one module that
//! holds a shaper. It measures and returns; it writes nothing back to the
//! document it read (`PROSE-079`).

use ambre_core::Count;
use ambre_core::index::{Axis, Delta, Len, MeasuresAs, Pos, Span};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontStyle, FontWeight, Layout, LayoutContext,
    LineHeight, StyleProperty,
};

use crate::message::{
    Align, DocChar, KeepTogether, KeepWithNext, LineHeight as StoredLineHeight, ParagraphStyle,
};
use ambre_core::{Byte, PrintLength, Pt, Weight, char_to_byte};
use ambre_core::{Doc, Flags, Px};

use ambre_draw::{BundledFamily, LazyScripts, ParleyBrush};
use loro::{LoroDoc, LoroText, LoroTree, LoroValue, TextDelta, TreeID};

use crate::doc;
use crate::events::grid::Row;
use crate::layout::fonts;
use crate::layout::run::{LocalLine, ParleyRunData, Resume, RunLine, RunSegment, ShapedRun};
use crate::mark::{self, MarkRoot};
use ambre_core::Flag as _;
use ambre_core::crdt::CrdtName as _;

/// How many shaped stretches a run may hold before an edit shapes it whole
/// again (`PROSE-128`). Typing at the end of a paragraph adds one per line,
/// and an edit inside it at most two. Each holds a layout alive, so the cap
/// bounds the memory a run keeps.
const MAX_SEGMENTS: Len<RunSegment> = Len::<RunSegment>::new(16);

/// A byte range of a block's text and the inline marks the shaper reads on
/// it. A mark changes the glyphs (`PROSE-UI-207`, `PROSE-UI-210`), draws a
/// line across them (`PROSE-UI-209`), or fills the box under them
/// (`PROSE-UI-280`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarkedSpan {
    pub start: Pos<Byte>,
    pub end: Pos<Byte>,
    pub bold: Weight,
    pub italic: ambre_core::Slant,
    pub underline: ambre_core::Underline,
    pub strike: ambre_core::Strikethrough,
    /// The size the span is set in, over the size of its block.
    pub size: Option<ambre_core::FontSize>,
    /// The shipped face the family of the span resolves to (`PROSE-108`).
    pub family: Option<BundledFamily>,
    /// The colour of the glyphs, over the ink of the page.
    pub ink: Option<ambre_core::Rgba>,
    /// The colour of the box under the glyphs.
    pub highlight: Option<ambre_core::Rgba>,
}

impl MarkedSpan {
    /// Whether the span carries any mark the shaper reads.
    #[must_use]
    pub fn is_marked(&self) -> bool {
        self.bold.as_bool()
            || self.italic.as_bool()
            || self.underline.as_bool()
            || self.strike.as_bool()
            || self.size.is_some()
            || self.family.is_some()
            || self.ink.is_some()
            || self.highlight.is_some()
    }
}

/// The text of a block and the spans of it that carry a mark the shaper
/// reads, in one walk over its runs.
///
/// A value that fails its grammar is dropped: the write path refused it
/// already (`PROSE-FEAT-022`), so it came from a build that wrote it wrong.
#[must_use]
pub fn marked_text(text: &LoroText) -> (String, Vec<MarkedSpan>) {
    let mut out = String::new();
    let mut spans = Vec::new();
    for delta in text.to_delta() {
        let TextDelta::Insert { insert, attributes } = delta else {
            continue;
        };
        // A flag mark is on when present with a value: an unmarked range may
        // keep the key with a null (`ambre-spec-prose-schema.md section 3`).
        let on = |key: &str| {
            attributes
                .as_ref()
                .and_then(|marks| marks.get(key))
                .is_some_and(|value| !matches!(value, LoroValue::Null))
        };
        let text_of = |root: MarkRoot| match attributes.as_ref()?.get(root.as_str())? {
            LoroValue::String(value) => Some(value.to_string()),
            _ => None,
        };
        let span = MarkedSpan {
            start: Pos::<Byte>::from_usize(out.len()),
            end: Pos::<Byte>::from_usize(out.len() + insert.len()),
            bold: Weight::from_bool(on("b")),
            italic: ambre_core::Slant::from_bool(on("i")),
            underline: ambre_core::Underline::from_bool(on("u")),
            strike: ambre_core::Strikethrough::from_bool(on("s")),
            size: text_of(MarkRoot::FontSize).and_then(|raw| mark::read_font_size(&raw)),
            family: text_of(MarkRoot::FontFamily)
                .filter(|label| !label.is_empty())
                .map(|label| fonts::resolve(&ambre_core::FontFamily::from_label(&label))),
            ink: text_of(MarkRoot::Ink).and_then(|raw| mark::parse_color(&raw).ok()),
            highlight: text_of(MarkRoot::Highlight).and_then(|raw| mark::parse_color(&raw).ok()),
        };
        out.push_str(&insert);
        if span.is_marked() {
            spans.push(span);
        }
    }
    (out, spans)
}

/// The style one block is measured in.
///
/// It resolves the document defaults against the block's own paragraph
/// settings. That is the bottom of the four-level cascade, and all of the
/// cascade that exists today. The named built-in styles land with the
/// "Styles, lists and headings" Story (`ambre-roadmap.md` E5), and this is
/// where their sizes will arrive.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectiveStyle {
    pub font_family: ambre_core::FontFamily,
    pub font_size: Px<Doc>,
    pub line_height: LineHeight,
    /// The floor an `AtLeast` line height sets, in pixels. `None` for the two
    /// modes parley expresses on its own.
    pub at_least_floor: Option<Px<Doc>>,
    /// The face the block's text is set in, before its marks.
    pub weight: Weight,
    /// The slant the block's text is set in, before its marks.
    pub slant: ambre_core::Slant,
    pub align: Align,
    pub indent_first: Px<Doc>,
    pub indent_left: Px<Doc>,
    pub indent_right: Px<Doc>,
    pub space_before: Px<Doc>,
    pub space_after: Px<Doc>,
    pub keep_together: KeepTogether,
    pub keep_with_next: KeepWithNext,
}

impl EffectiveStyle {
    /// The style a block is measured in: the document defaults, with every
    /// paragraph property the block sets written over them.
    #[must_use]
    pub fn resolve(
        defaults: &doc::DocDefaults,
        tree: &LoroTree,
        id: &impl doc::BlockRef,
        weight: Weight,
    ) -> Self {
        let paragraph = doc::read_paragraph_style(tree, id);
        let mut style = Self::from_parts(defaults, &paragraph, weight);
        // A heading takes the heading font, and the body font while the
        // document names none: the version 1 rule (`PROSE-UI-266`).
        if let Some(family) = defaults.heading_font_family.as_ref()
            && doc::block_type_of(tree, id) == Some(crate::events::BlockType::Heading)
        {
            style.font_family = family.clone();
        }
        // A heading is measured at the size of its level, as the cascade
        // draws it (`PROSE-UI-287`).
        if let Some(level) = doc::heading_level_of(tree, id) {
            style.font_size = crate::style::heading_size(level.clamped(), defaults).to_px();
        }
        // The built-in quote: italic, and set in from the left unless the
        // paragraph names its own indent (`PROSE-UI-263`).
        if doc::style_of(tree, id).and_then(|s| doc::BuiltInStyle::of(&s))
            == Some(doc::BuiltInStyle::Quote)
        {
            style.slant = ambre_core::Slant::Italic;
            if paragraph.indent_left.is_none() {
                style.indent_left = doc::QUOTE_INDENT.to_doc_px();
            }
        }
        style
    }

    /// The same resolution, from parts a caller already holds.
    #[must_use]
    pub fn from_parts(
        defaults: &doc::DocDefaults,
        paragraph: &ParagraphStyle,
        weight: Weight,
    ) -> Self {
        // A stored size outside the range of a font size lays out at zero
        // rather than at a negative height.
        let font_size = defaults.font_size.to_px();
        Self {
            font_family: defaults.font_family.clone(),
            font_size,
            line_height: line_height_of(paragraph, defaults),
            at_least_floor: at_least_floor_of(paragraph),
            weight,
            slant: ambre_core::Slant::Upright,
            align: paragraph.align.unwrap_or(Align::Left),
            indent_first: paragraph
                .indent_first
                .unwrap_or(PrintLength::<Pt>::ZERO)
                .to_doc_px(),
            indent_left: paragraph
                .indent_left
                .unwrap_or(PrintLength::<Pt>::ZERO)
                .to_doc_px(),
            indent_right: paragraph
                .indent_right
                .unwrap_or(PrintLength::<Pt>::ZERO)
                .to_doc_px(),
            space_before: paragraph
                .space_before
                .unwrap_or(PrintLength::<Pt>::ZERO)
                .to_doc_px(),
            space_after: paragraph
                .space_after
                .unwrap_or(PrintLength::<Pt>::ZERO)
                .to_doc_px(),
            keep_together: paragraph.keep_together.unwrap_or_default(),
            keep_with_next: paragraph.keep_with_next.unwrap_or_default(),
        }
    }

    /// The width the text is broken against: the content width, less the two
    /// side indents. Never below zero, so a pair of indents wider than the page
    /// still breaks one word per line rather than looping.
    #[must_use]
    pub fn text_width(&self, content_width: Px<Doc>) -> Px<Doc> {
        (content_width - self.indent_left - self.indent_right).max(Px::<Doc>::ZERO)
    }
}

/// The line-height parley is asked for, from the three modes the document has.
///
/// `AtLeast` has no parley equivalent: it is a floor on a height only shaping
/// knows. It is handed over as the font's own height here, and the floor is
/// applied by [`Measurer::shape`], which has the measured line to compare.
fn line_height_of(paragraph: &ParagraphStyle, defaults: &doc::DocDefaults) -> LineHeight {
    match paragraph.line_height {
        None => LineHeight::FontSizeRelative(defaults.line_height.get()),
        Some(height) => match height {
            StoredLineHeight::Multiple(factor) => LineHeight::FontSizeRelative(factor.get()),
            StoredLineHeight::Exact(points) => LineHeight::Absolute(points.to_doc_px().get()),
            StoredLineHeight::AtLeast(_) => LineHeight::MetricsRelative(1.0),
        },
    }
}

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
}

impl TextMetrics {
    /// The height the first `lines` lines take. Zero for none, the whole text
    /// for every line, and the top of the next line in between.
    #[must_use]
    pub fn height_of_first(&self, lines: Len<BlockLine>) -> Px<Doc> {
        if lines.is_zero() {
            return Px::<Doc>::ZERO;
        }
        match self.line_tops.get(lines.to_usize()) {
            Some(top) => *top,
            None => self.text_height,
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
        let run = previous
            .and_then(|old| self.shape_window(old.data(), (text, marks), style, width))
            .unwrap_or_else(|| {
                let layout = self.shape(text, marks, style, width);
                let mut data = ParleyRunData::new(text, layout, style.indent_left);
                data.shaped_in(style, marks, width);
                ShapedRun::from_data(data)
            });
        let lines = offsets
            .iter()
            .map(|offset| {
                let byte = char_to_byte(text, offset.as_axis::<ambre_core::Char>());
                run.data().line_at_byte(byte).as_axis::<BlockLine>()
            })
            .collect();
        (run_metrics(run.data()), lines, run)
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
    ) -> Option<ShapedRun> {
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
        Some(ShapedRun::from_data(data))
    }

    /// Measure one block of the document, reading its text and its style.
    pub fn measure_block(
        &mut self,
        document: &LoroDoc,
        defaults: &doc::DocDefaults,
        id: &TreeID,
        content_width: Px<Doc>,
        weight: Weight,
    ) -> (EffectiveStyle, TextMetrics) {
        let tree = doc::blocks(document);
        let style = EffectiveStyle::resolve(defaults, &tree, id, weight);
        let text = doc::get_block_text(document, id).to_string();
        let metrics = self.measure(&text, &style, style.text_width(content_width));
        (style, metrics)
    }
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
        let bold = if span.bold == Weight::Bold {
            Weight::Bold
        } else {
            weight
        };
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
    let windowed = reshape_window(
        previous,
        (text, marks),
        style,
        width,
        &mut |part, spans, style| shape_paragraph(font_cx, layout_cx, (part, spans), style, width),
    );
    match windowed {
        Some(data) => ShapedRun::from_data(data),
        None => {
            let layout = shape_paragraph(font_cx, layout_cx, (text, marks), style, width);
            ShapedRun::marked(text, layout, style, marks)
        }
    }
}

/// How far the window an edit is shaped in reaches, as an index into the
/// lines after the edit that it may meet again. A key moves a word or two,
/// which one of the next three lines most often takes back. A window that
/// meets none is followed by the rest of the text, shaped once. A second,
/// longer window would cost more than it saves when it misses too.
const REACH: usize = 3;

/// The share of the text after the edit a window may cover, as a divisor.
/// A window that misses is shaped for nothing, so a wider one is not tried.
/// The rest is shaped at once, and a miss costs a quarter more at most.
const WINDOW_SHARE: usize = 4;

/// What shapes one stretch of text with its marks, in a style, at the width
/// of the paragraph. The Logic thread counts what it shapes, and the view
/// does not.
type ShapeFn<'a> = dyn FnMut(&str, &[MarkedSpan], &EffectiveStyle) -> Layout<ParleyBrush> + 'a;

/// Shape a window of `text` from the line before an edit, and keep the
/// lines of `previous` on both sides of it (`PROSE-128`, `PROSE-UI-215`).
///
/// Lines are broken greedily, so a line ends where it would have ended
/// whatever follows the next one. Above the window, the lines of
/// `previous` stand. Once a line of the window starts where a line of
/// `previous` started after the edit, every line after it breaks as before.
/// The window stops there, and the old lines follow, moved by the bytes
/// the edit added. A window that meets none is followed by the rest of the
/// text, shaped once.
///
/// `None` when the shortcut does not hold. A new width, style or mark ahead
/// of the edit breaks it. So do a floor on the line height, justified or
/// right-to-left text, and too many segments already. A mark changed after
/// the edit only keeps the window from stopping early.
pub(crate) fn reshape_window(
    previous: &ParleyRunData,
    (text, marks): (&str, &[MarkedSpan]),
    style: &EffectiveStyle,
    width: Px<Doc>,
    shape: &mut ShapeFn<'_>,
) -> Option<ParleyRunData> {
    let alike = previous.width() == Some(width)
        && previous.style() == Some(style)
        && style.at_least_floor.is_none()
        && style.align != Align::Justify
        && previous.segment_count() < MAX_SEGMENTS;
    if !alike || text.chars().any(right_to_left) {
        return None;
    }
    let old = previous.text();
    let prefix: usize = old
        .chars()
        .zip(text.chars())
        .take_while(|(old, new)| old == new)
        .map(|(c, _)| c.len_utf8())
        .sum();
    // Counted in whole characters from the end, and never into the prefix,
    // so both ends fall on a character boundary of both texts.
    let suffix = old
        .chars()
        .rev()
        .zip(text.chars().rev())
        .take_while(|(old, new)| old == new)
        .map(|(c, _)| c.len_utf8())
        .sum::<usize>()
        .min(old.len() - prefix)
        .min(text.len() - prefix);
    let delta =
        Delta::<Byte>::new(i64::try_from(text.len()).ok()? - i64::try_from(old.len()).ok()?);
    let (old_suffix, new_suffix) = (old.len() - suffix, text.len() - suffix);
    let cut = previous
        .line_at_byte(Pos::<Byte>::from_usize(prefix.saturating_sub(1)))
        .saturating_sub(Len::<RunLine>::ONE);
    let start = previous.line_start(cut)?.to_usize();
    if start > prefix || !text.is_char_boundary(start) {
        return None;
    }
    if clip(previous.marks(), Span::<Byte>::from_usize_range(0..start))
        != clip(marks, Span::<Byte>::from_usize_range(0..start))
    {
        return None;
    }
    // The lines of `previous` a window may meet again: past the edit, and
    // with the same marks after it. Each with where it starts now.
    let same_after = clip(
        previous.marks(),
        Span::<Byte>::from_usize_range(old_suffix..old.len()),
    ) == clip(
        marks,
        Span::<Byte>::from_usize_range(new_suffix..text.len()),
    );
    let meets: Vec<(Pos<RunLine>, usize)> = if same_after {
        Span::<RunLine>::new(cut.next(), previous.line_count().as_end())
            .into_iter()
            .filter_map(|line| {
                let at = previous
                    .line_start(line)
                    .filter(|at| at.to_usize() >= old_suffix)?;
                Some((line, at.checked_offset(delta)?.to_usize()))
            })
            .collect()
    } else {
        Vec::new()
    };
    // Only the paragraph's first line is indented, and it is kept unless
    // the window starts there.
    let mut window_style = style.clone();
    if cut > Pos::<RunLine>::ZERO {
        window_style.indent_first = Px::<Doc>::ZERO;
    }
    if let Some(&(_, end)) = meets
        .get(REACH)
        .filter(|&&(_, end)| (end - start) * WINDOW_SHARE <= text.len() - start)
    {
        let window = shape(
            text.get(start..end)?,
            &clip(marks, Span::<Byte>::from_usize_range(start..end)),
            &window_style,
        );
        // The window's last line ends where its text ends, not where the
        // paragraph would break it, so it never answers.
        let met = (1..window.len().saturating_sub(1)).find_map(|local| {
            let at = start + window.get(local)?.text_range().start;
            let found = meets.binary_search_by_key(&at, |&(_, now)| now).ok()?;
            let &(line, _) = meets.get(found)?;
            Some(Resume {
                kept: Len::<LocalLine>::of(local),
                line,
                delta,
            })
        });
        if met.is_some() {
            return ParleyRunData::with_window(previous, cut, (text, marks), window, met);
        }
    }
    let window = shape(
        text.get(start..)?,
        &clip(marks, Span::<Byte>::from_usize_range(start..text.len())),
        &window_style,
    );
    ParleyRunData::with_window(previous, cut, (text, marks), window, None)
}

/// The spans of `spans` over `bytes`, cut to them and counted from its
/// start.
fn clip(spans: &[MarkedSpan], bytes: Span<Byte>) -> Vec<MarkedSpan> {
    spans
        .iter()
        .filter(|span| span.start < bytes.end && span.end > bytes.start)
        .map(|span| MarkedSpan {
            start: Pos::<Byte>::ZERO + span.start.max(bytes.start).len_from(bytes.start),
            end: Pos::<Byte>::ZERO + span.end.min(bytes.end).len_from(bytes.start),
            ..*span
        })
        .collect()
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

/// `text` comes with the spans of it that carry a mark (`PROSE-UI-207`).
fn build(
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<ParleyBrush>,
    (text, marks): (&str, &[MarkedSpan]),
    style: &EffectiveStyle,
    family: BundledFamily,
    line_height: LineHeight,
    width: Option<Px<Doc>>,
) -> Layout<ParleyBrush> {
    let mut builder = ambre_draw::text_builder(layout_cx, font_cx, text, family);
    builder.push_default(StyleProperty::FontSize(style.font_size.get()));
    builder.push_default(StyleProperty::LineHeight(line_height));
    if style.weight == Weight::Bold {
        builder.push_default(StyleProperty::FontWeight(FontWeight::BOLD));
    }
    if style.slant == ambre_core::Slant::Italic {
        builder.push_default(StyleProperty::FontStyle(FontStyle::Italic));
    }
    for span in marks {
        let range = Span::<Byte>::new(span.start, span.end);
        if span.bold == Weight::Bold {
            builder.push(StyleProperty::FontWeight(FontWeight::BOLD), range);
        }
        if span.italic == ambre_core::Slant::Italic {
            builder.push(StyleProperty::FontStyle(FontStyle::Italic), range);
        }
        if span.underline == ambre_core::Underline::Underlined {
            builder.push(StyleProperty::Underline(true), range);
        }
        if span.strike == ambre_core::Strikethrough::Struck {
            builder.push(StyleProperty::Strikethrough(true), range);
        }
        if let Some(size) = span.size {
            builder.push(StyleProperty::FontSize(size.to_px().get()), range);
        }
        if let Some(family) = span.family {
            builder.push_family(family, range);
        }
        // The glyph run carries its ink as its brush, and the painter draws
        // it in that colour (`PROSE-UI-210`).
        if let Some(ink) = span.ink {
            builder.push(
                StyleProperty::Brush(ambre_draw::Brush::Solid(ambre_draw::list::color_of(ink))),
                range,
            );
        }
    }
    // The first-line indent is an empty box ahead of the text, so the line
    // breaks, aligns and hit-tests around it (`PROSE-FEAT-309`). Only a whole
    // paragraph takes it: a draft is a piece typed inside one. A hanging
    // indent has no box that could express it (`PROSE-FEAT-310`).
    if width.is_some() && style.indent_first > Px::<Doc>::ZERO {
        builder.push_inline_box(parley::InlineBox {
            id: 0,
            kind: parley::InlineBoxKind::InFlow,
            index: 0,
            width: style.indent_first.get(),
            height: 0.0,
        });
    }
    let mut layout: Layout<ParleyBrush> = builder.build();
    layout.break_all_lines(width.map(Px::<Doc>::get));
    layout.align(alignment_of(style.align), AlignmentOptions::default());
    layout
}

/// The floor an `AtLeast` line height sets, in pixels.
fn at_least_floor_of(paragraph: &ParagraphStyle) -> Option<Px<Doc>> {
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
    }
}

/// The heights of a run that may hold several shaped stretches.
fn run_metrics(run: &ParleyRunData) -> TextMetrics {
    let line_tops = run.line_tops();
    TextMetrics {
        text_height: run.height(),
        line_count: Len::<BlockLine>::of(line_tops.len().saturating_sub(1)),
        line_tops,
    }
}

/// Whether a character belongs to a right-to-left script. Such text is
/// reordered across the whole paragraph, so it is never shaped in part.
fn right_to_left(c: char) -> bool {
    matches!(
        u32::from(c),
        0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x1_0800..=0x1_0FFF | 0x1_E800..=0x1_EFFF
    ) || matches!(c, '\u{200F}' | '\u{202B}' | '\u{202E}' | '\u{2067}')
}

/// The parley alignment one document alignment asks for.
fn alignment_of(align: Align) -> Alignment {
    match align {
        Align::Left => Alignment::Left,
        Align::Center => Alignment::Center,
        Align::Right => Alignment::Right,
        Align::Justify => Alignment::Justify,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::run::RunChar;
    use parley::BoundingBox;

    fn style() -> EffectiveStyle {
        EffectiveStyle::from_parts(
            &doc::DocDefaults::default(),
            &ParagraphStyle::default(),
            Weight::Regular,
        )
    }

    /// Enough words that no reasonable width holds them on one line.
    const LONG: &str = "The quick brown fox jumps over the lazy dog, and then \
                        it jumps over another one, and over a third after that.";

    /// What `picture` reads of a run, compared whole between two runs.
    #[derive(Debug, PartialEq)]
    struct Picture {
        /// Where each line starts.
        starts: Vec<usize>,
        /// The top of each line.
        tops: Vec<f32>,
        /// The baseline of each line, in the run.
        baselines: Vec<f32>,
        /// Each caret offset, its rounded box, and the offset its center hits.
        carets: Vec<(u32, [i64; 4], u32)>,
        /// The rounded boxes of an inner range.
        boxes: Vec<[i64; 4]>,
    }

    /// Every line of `run`: where it starts, its top, its baseline in the
    /// run, and every caret box.
    fn picture(run: &ShapedRun) -> Picture {
        let data = run.data();
        let starts = (0..data.line_count().get())
            .filter_map(|line| data.line_start(Pos::<crate::layout::run::RunLine>::new(line)))
            .map(Pos::<Byte>::to_usize)
            .collect();
        let baselines = data
            .lines()
            .map(|(line, shift)| line.metrics().baseline + shift.get())
            .collect();
        let carets = (0..=data.len().get())
            .map(|offset| {
                let caret = data.caret_box_at(
                    Pos::<RunChar>::new(offset),
                    if offset % 2 == 0 {
                        crate::layout::run::Affinity::Upstream
                    } else {
                        crate::layout::run::Affinity::Downstream
                    },
                );
                let back = data.offset_at(ambre_core::Point::new(
                    ambre_core::Px::<ambre_core::Doc>::new(caret.x0 as f32 + 0.1),
                    ambre_core::Px::<ambre_core::Doc>::new(((caret.y0 + caret.y1) / 2.0) as f32),
                ));
                (offset, rounded(caret), back.get())
            })
            .collect();
        let boxes = data
            .range_boxes(Span::<RunChar>::new(
                Pos::<RunChar>::new(1),
                data.len().saturating_sub(Len::<RunChar>::ONE).as_end(),
            ))
            .into_iter()
            .map(rounded)
            .collect();
        let tops = data.line_tops().into_iter().map(Px::<Doc>::get).collect();
        Picture {
            starts,
            tops,
            baselines,
            carets,
            boxes,
        }
    }

    fn rounded(rect: BoundingBox) -> [i64; 4] {
        let round = |v: f64| (v * 100.0).round() as i64;
        [
            round(rect.x0),
            round(rect.y0),
            round(rect.x1),
            round(rect.y1),
        ]
    }

    /// `PROSE-128`: a run shaped again from the line before an edit breaks,
    /// draws and places its caret as a run shaped whole would.
    #[test]
    fn a_run_shaped_from_the_edit_on_matches_one_shaped_whole() {
        let mut indented = style();
        indented.indent_first = Px::<Doc>::new(40.0);
        let mut centered = style();
        centered.align = Align::Center;
        let bold = |text: &str| {
            vec![MarkedSpan {
                start: Pos::<Byte>::new(20),
                end: Pos::<Byte>::from_usize(text.len() / 2),
                bold: Weight::Bold,
                ..MarkedSpan::default()
            }]
        };
        let plain = |_: &str| Vec::new();
        shaped_in_part_as_whole(&style(), &plain);
        shaped_in_part_as_whole(&indented, &bold);
        shaped_in_part_as_whole(&centered, &bold);
    }

    /// The words of `run`, drawn by the page walk's own glyph path and
    /// written as a PDF, as an extractor reads them back (`PDF-005`).
    #[cfg(not(target_arch = "wasm32"))]
    fn read_back(run: &ShapedRun) -> String {
        use ambre_draw::list::{ListRecorder, PrintDocument, PrintPage, RecorderTables};
        let mut document = PrintDocument::new(PrintPage {
            width: ambre_core::PrintLength::new(400.0),
            height: ambre_core::PrintLength::new(2000.0),
        });
        let mut tables = RecorderTables::default();
        let mut recorder = ListRecorder::new(&mut document, &mut tables);
        crate::view::walk::draw_shape(
            &mut recorder,
            run,
            ambre_draw::Point::new(10.0, 10.0),
            ambre_draw::Color::from_rgba8(0, 0, 0, 255),
        );
        recorder.finish();
        let converter = ambre_convert::Converter::load(
            ambre_core::ConverterFamily::Pdf,
            &ambre_core::Payload::new(Vec::new()),
        )
        .expect("the host links the engine");
        let Ok(ambre_convert::Converted::File(bytes)) =
            converter.convert(&ambre_convert::Conversion::WritePdf { document })
        else {
            panic!("the page writes");
        };
        pdf_extract::extract_text_from_mem(bytes.as_bytes()).expect("the file reads")
    }

    /// A paragraph re-shaped in part after each edit still reads back as its
    /// text (`PDF-005`). A kept segment counts its bytes in an
    /// older text, so each line must read its characters at its own offset.
    /// The edits insert and erase, so a segment lands both before and after
    /// the bytes of the text it reads. A ligature and a combining mark ride
    /// along.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_paragraph_shaped_in_part_reads_back_as_its_text() {
        let compact = |t: &str| t.split_whitespace().collect::<String>();
        let mut measurer = super::shipped_measurer();
        let style = style();
        let width = Px::<Doc>::new(300.0);
        let mut text = format!("{} office cafe\u{301}", LONG.repeat(3));
        let (_, _, mut run) = measurer.measure_with_lines((&text, &[]), &style, width, &[], None);
        assert_eq!(compact(&read_back(&run)), compact(&text));
        let edits = [
            (text.len() * 2 / 3, "inserted ", 0),
            (40, "", 12),
            (text.len() / 2, "more words here ", 0),
            (20, "", 30),
        ];
        let mut partial = 0;
        for (at, insert, erase) in edits {
            let mut at = at.min(text.len());
            while !text.is_char_boundary(at) {
                at -= 1;
            }
            let end = (at + erase).min(text.len());
            text.replace_range(at..end, insert);
            let (_, _, next) =
                measurer.measure_with_lines((&text, &[]), &style, width, &[], Some(&run));
            if next.data().segment_count() > Len::<RunSegment>::ONE {
                partial += 1;
            }
            assert_eq!(
                compact(&read_back(&next)),
                compact(&text),
                "after {insert:?}"
            );
            run = next;
        }
        assert!(partial > 0, "an edit re-shaped a paragraph in part");
    }

    fn shaped_in_part_as_whole(style: &EffectiveStyle, marks_of: &dyn Fn(&str) -> Vec<MarkedSpan>) {
        let mut measurer = super::shipped_measurer();
        let style = style.clone();
        let width = 300.0;
        let mut text = LONG.repeat(12);
        let marks = marks_of(&text);
        let (_, _, mut run) =
            measurer.measure_with_lines((&text, &marks), &style, Px::<Doc>::new(width), &[], None);
        // Type at the end, in the middle, near the start; erase; paste a
        // long word; and keep going past the segment cap.
        let edits: Vec<(usize, &str, usize)> = (0..40)
            .map(|step| match step % 5 {
                0 => (text.len(), "a", 0),
                1 => (text.len() / 2, "b ", 0),
                2 => (90, "c", 0),
                3 => (text.len() / 3, "", 3),
                _ => (text.len() * 3 / 4, " unbreakablewordthatislong ", 0),
            })
            .collect();
        let mut partial = 0;
        for (at, insert, erase) in edits {
            let mut at = at.min(text.len());
            while !text.is_char_boundary(at) {
                at -= 1;
            }
            let end = (at + erase).min(text.len());
            text.replace_range(at..end, insert);
            let marks = marks_of(&text);
            let before = measurer.shaped();
            let (metrics, _, next) = measurer.measure_with_lines(
                (&text, &marks),
                &style,
                Px::<Doc>::new(width),
                &[],
                Some(&run),
            );
            let (whole_metrics, _, whole) = measurer.measure_with_lines(
                (&text, &marks),
                &style,
                Px::<Doc>::new(width),
                &[],
                None,
            );
            assert_eq!(measurer.shaped(), before.plus(Count::<ShapedRuns>::new(2)));
            if next.data().segment_count() > Len::<RunSegment>::ONE {
                partial += 1;
            }
            assert_eq!(metrics, whole_metrics, "heights after an edit at {at}");
            assert_eq!(
                picture(&next),
                picture(&whole),
                "lines after an edit at {at}"
            );
            run = next;
        }
        assert!(partial > 10, "the shortcut was taken {partial} times");
    }

    /// `PROSE-128`: an edit near the start of a long paragraph shapes a
    /// few lines around it and keeps the rest, moved by what it added. The
    /// run still breaks, draws and places its caret as a whole shape does.
    #[test]
    fn an_edit_near_the_start_shapes_a_few_lines_and_keeps_the_rest() {
        let mut measurer = super::shipped_measurer();
        let style = style();
        let width = 300.0;
        let base = LONG.repeat(12);
        let bold = |text: &str| {
            vec![MarkedSpan {
                start: Pos::<Byte>::from_usize(text.len() - 200),
                end: Pos::<Byte>::from_usize(text.len() - 100),
                bold: Weight::Bold,
                ..MarkedSpan::default()
            }]
        };
        let (_, _, run) = measurer.measure_with_lines(
            (&base, &bold(&base)),
            &style,
            Px::<Doc>::new(width),
            &[],
            None,
        );
        assert!(run.data().line_count().get() > 20);
        // A letter, one in the first line, and two accented ones. A key
        // moves a word or two, and a few lines take it back. An erased
        // word and a pasted phrase can move every break after them, and the
        // rest of the paragraph is shaped.
        let edits: [(usize, &str, usize, usize); 5] = [
            (30, "x", 0, 4),
            (45, "", 6, usize::MAX),
            (3, "q", 0, 4),
            (50, "\u{e9}\u{e8}", 0, 4),
            (60, " averyveryverylongwordindeed ", 0, usize::MAX),
        ];
        for (at, insert, erase, most) in edits {
            let mut text = base.clone();
            text.replace_range(at..at + erase, insert);
            let marks = bold(&text);
            let (metrics, _, windowed) = measurer.measure_with_lines(
                (&text, &marks),
                &style,
                Px::<Doc>::new(width),
                &[],
                Some(&run),
            );
            let (whole_metrics, _, whole) = measurer.measure_with_lines(
                (&text, &marks),
                &style,
                Px::<Doc>::new(width),
                &[],
                None,
            );
            let fresh = windowed.data().fresh_lines(run.data());
            assert!(fresh <= most, "{fresh} lines shaped for an edit at {at}");
            assert_eq!(metrics, whole_metrics, "heights after an edit at {at}");
            assert_eq!(
                picture(&windowed),
                picture(&whole),
                "lines after an edit at {at}"
            );
        }
    }

    /// `PROSE-128`: a mark changed after the edit is drawn: the window
    /// runs to the end rather than keep lines shaped without it.
    #[test]
    fn a_mark_changed_past_the_edit_is_shaped_again() {
        let mut measurer = super::shipped_measurer();
        let style = style();
        let text = LONG.repeat(12);
        let (_, _, run) =
            measurer.measure_with_lines((&text, &[]), &style, Px::<Doc>::new(300.0), &[], None);
        let edited = format!("x{text}");
        let marks = [MarkedSpan {
            start: Pos::<Byte>::from_usize(edited.len() - 300),
            end: Pos::<Byte>::from_usize(edited.len() - 10),
            bold: Weight::Bold,
            ..MarkedSpan::default()
        }];
        let (_, _, windowed) = measurer.measure_with_lines(
            (&edited, &marks),
            &style,
            Px::<Doc>::new(300.0),
            &[],
            Some(&run),
        );
        let (_, _, whole) = measurer.measure_with_lines(
            (&edited, &marks),
            &style,
            Px::<Doc>::new(300.0),
            &[],
            None,
        );
        assert_eq!(picture(&windowed), picture(&whole));
    }

    /// `PROSE-128`: a style or a width that changed shapes the run whole.
    #[test]
    fn a_new_width_shapes_the_run_whole() {
        let mut measurer = super::shipped_measurer();
        let style = style();
        let text = LONG.repeat(6);
        let (_, _, run) =
            measurer.measure_with_lines((&text, &[]), &style, Px::<Doc>::new(300.0), &[], None);
        let longer = format!("{text}x");
        let (_, _, wider) = measurer.measure_with_lines(
            (&longer, &[]),
            &style,
            Px::<Doc>::new(320.0),
            &[],
            Some(&run),
        );
        assert_eq!(wider.data().segment_count(), Len::<RunSegment>::ONE);
        let (_, _, same) = measurer.measure_with_lines(
            (&longer, &[]),
            &style,
            Px::<Doc>::new(300.0),
            &[],
            Some(&run),
        );
        assert_eq!(same.data().segment_count(), Len::<RunSegment>::new(2));
    }

    #[test]
    fn a_narrow_width_breaks_a_run_into_more_lines_than_a_wide_one() {
        let mut measurer = super::shipped_measurer();
        let style = style();
        let wide = measurer.measure(LONG, &style, Px::<Doc>::new(2000.0));
        let narrow = measurer.measure(LONG, &style, Px::<Doc>::new(120.0));
        assert!(narrow.line_count > wide.line_count);
        assert!(narrow.text_height > wide.text_height);
    }

    #[test]
    fn the_line_tops_climb_and_end_at_the_measured_height() {
        let mut measurer = super::shipped_measurer();
        let metrics = measurer.measure(LONG, &style(), Px::<Doc>::new(200.0));
        assert!(metrics.line_count.get() >= 2);
        for pair in metrics.line_tops.windows(2) {
            let [first, second] = pair else { continue };
            assert!(second >= first);
        }
        assert_eq!(metrics.line_tops.first(), Some(&Px::<Doc>::ZERO));
        assert_eq!(metrics.line_tops.last(), Some(&metrics.text_height));
    }

    #[test]
    fn a_height_holding_no_whole_line_fits_none_of_them() {
        let mut measurer = super::shipped_measurer();
        let metrics = measurer.measure(LONG, &style(), Px::<Doc>::new(200.0));
        assert_eq!(
            metrics.lines_fitting_in(Px::<Doc>::new(0.0)),
            Len::<BlockLine>::ZERO
        );
        assert_eq!(
            metrics.lines_fitting_in(metrics.text_height),
            metrics.line_count
        );
        let two = Len::<BlockLine>::new(2);
        let two_lines = metrics.height_of_first(two);
        assert_eq!(metrics.lines_fitting_in(two_lines), two);
    }

    #[test]
    fn a_font_size_in_points_is_measured_in_pixels() {
        // 96 DPI: twelve points is sixteen pixels, and nothing rounds on the
        // way (`features/ambre-spec-prose-pagination.md section 2`).
        assert!((PrintLength::<Pt>::new(12.0).to_doc_px().get() - 16.0).abs() < 0.001);
        assert!((PrintLength::<Pt>::new(72.0).to_doc_px().get() - 96.0).abs() < 0.001);
    }

    #[test]
    fn the_body_size_lays_out_as_every_view_lays_it_out() {
        // Trame and Toile read `FontSize::to_px` too, so twelve points draw at
        // one height in all three applications.
        let defaults = doc::DocDefaults {
            font_size: ambre_core::FontSize::from_whole_points(12),
            ..doc::DocDefaults::default()
        };
        let style =
            EffectiveStyle::from_parts(&defaults, &ParagraphStyle::default(), Weight::Regular);
        let twelve = ambre_core::FontSize::from_whole_points(12);
        assert_eq!(style.font_size, twelve.to_px());
        assert_eq!(style.font_size, Px::<Doc>::new(16.0));
    }

    #[test]
    fn two_indents_wider_than_the_page_still_leave_a_width_to_break_against() {
        let mut style = style();
        style.indent_left = Px::<Doc>::new(900.0);
        style.indent_right = Px::<Doc>::new(900.0);
        assert_eq!(style.text_width(Px::<Doc>::new(400.0)), Px::<Doc>::new(0.0));
    }

    #[test]
    fn an_exact_line_height_is_the_height_every_line_takes() {
        let mut measurer = super::shipped_measurer();
        let mut style = style();
        style.line_height = LineHeight::Absolute(30.0);
        style.at_least_floor = None;
        let metrics = measurer.measure(LONG, &style, Px::<Doc>::new(200.0));
        assert!(metrics.line_count.get() >= 2);
        let expected = 30.0 * metrics.line_count.get() as f32;
        assert!((metrics.text_height - Px::<Doc>::new(expected)).abs() < Px::<Doc>::new(0.5));
    }

    #[test]
    fn an_at_least_floor_taller_than_the_font_raises_every_line() {
        let mut measurer = super::shipped_measurer();
        let mut style = style();
        style.line_height = LineHeight::MetricsRelative(1.0);
        style.at_least_floor = None;
        let natural = measurer.measure(LONG, &style, Px::<Doc>::new(200.0));
        style.at_least_floor = Some(Px::<Doc>::new(60.0));
        let floored = measurer.measure(LONG, &style, Px::<Doc>::new(200.0));
        assert_eq!(floored.line_count, natural.line_count);
        assert!(floored.text_height > natural.text_height);
    }

    #[test]
    fn an_at_least_floor_below_the_font_leaves_the_lines_alone() {
        let mut measurer = super::shipped_measurer();
        let mut style = style();
        style.line_height = LineHeight::MetricsRelative(1.0);
        style.at_least_floor = None;
        let natural = measurer.measure(LONG, &style, Px::<Doc>::new(200.0));
        style.at_least_floor = Some(Px::<Doc>::new(1.0));
        let floored = measurer.measure(LONG, &style, Px::<Doc>::new(200.0));
        assert_eq!(floored, natural);
    }
}
