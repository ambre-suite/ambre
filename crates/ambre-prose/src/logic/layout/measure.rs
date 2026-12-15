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

pub use super::effective::EffectiveStyle;
pub use super::marked::{MarkedSpan, marked_text};
use crate::logic::document;
use crate::logic::layout::fonts;
use crate::logic::layout::run::{LocalLine, ParleyRunData, Resume, RunLine, RunSegment, ShapedRun};
use crate::logic::layout::tabs;
use crate::message::{Align, DocChar, LineHeight as StoredLineHeight, ParagraphStyle};
use ambre_bus::app::grid::Row;
use ambre_core::{Byte, Weight, char_to_byte};
use ambre_core::{Doc, Flags, Px};
use ambre_draw::{BundledFamily, LazyScripts, ParleyBrush};
use loro::{LoroDoc, TreeID};

/// How many shaped stretches a run may hold before an edit shapes it whole
/// again (`PROSE-128`). Typing at the end of a paragraph adds one per line,
/// and an edit inside it at most two. Each holds a layout alive, so the cap
/// bounds the memory a run keeps.
const MAX_SEGMENTS: Len<RunSegment> = Len::<RunSegment>::new(16);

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
///
/// A paragraph that holds a tab is shaped again until each tab ends on its
/// stop (`PROSE-FEAT-340`).
fn build(
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<ParleyBrush>,
    (text, marks): (&str, &[MarkedSpan]),
    style: &EffectiveStyle,
    family: BundledFamily,
    line_height: LineHeight,
    width: Option<Px<Doc>>,
) -> Layout<ParleyBrush> {
    let first_box = if width.is_some() {
        style.indent_first.max(Px::<Doc>::ZERO)
    } else {
        Px::<Doc>::ZERO
    };
    let stops = tabs::LaidStop::of(&style.tab_stops, style.indent_left);
    let mut layout = tabs::shape(text, first_box, &stops, &mut |text, tabbed| {
        build_once(
            font_cx,
            layout_cx,
            (text, marks),
            style,
            family,
            line_height,
            width,
            tabbed,
        )
    });
    layout.align(alignment_of(style.align), AlignmentOptions::default());
    layout
}

/// One shaping of `text`, broken to `width` and not yet aligned.
#[expect(
    clippy::too_many_arguments,
    reason = "the seven inputs of one shaping, each a different concern of the paragraph"
)]
fn build_once(
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<ParleyBrush>,
    (text, marks): (&str, &[MarkedSpan]),
    style: &EffectiveStyle,
    family: BundledFamily,
    line_height: LineHeight,
    width: Option<Px<Doc>>,
    tabbed: &tabs::Tabbed<'_>,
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
    // Each tab, shaped as a space, takes the spacing that carries it to its
    // stop (`PROSE-FEAT-340`).
    for (&at, &spacing) in tabbed.tabs.iter().zip(tabbed.spacing) {
        if spacing != Px::<Doc>::ZERO {
            builder.push(
                StyleProperty::LetterSpacing(spacing.get()),
                Span::<Byte>::new(at, at + Len::<Byte>::ONE),
            );
        }
    }
    let mut layout: Layout<ParleyBrush> = builder.build();
    layout.break_all_lines(width.map(Px::<Doc>::get));
    layout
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
pub(super) fn right_to_left(c: char) -> bool {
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

/// The tests of the measure module.
#[cfg(test)]
#[path = "measure_tests.rs"]
mod tests;
