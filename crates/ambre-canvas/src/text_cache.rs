// ambre-canvas/src/text_cache.rs
// ============================================================================
// Cached Parley text layouts for UI rendering.
//
// Re-shaping text every frame is expensive. On a typical viewport with ~200
// visible cells at 60 FPS that would be 12 000 Parley shape calls per second.
//
// This cache stores Parley `Layout<Brush>` objects keyed by
// `(text, font_size_x100, max_width_x10, align)`. After the first frame,
// header labels and repeated cell values are served from the cache with zero
// shaping cost. Only new or changed strings trigger a shape call.
// ============================================================================

use ambre_core::index::Span;
use ambre_core::{Byte, Count, Doc, NarrowCount, Px, Seq, SeqKind, View};

use ambre_draw::{Brush, BundledFamily, Color, TextBuilder, text_builder};
use parley::style::{FontStyle, FontWeight, OverflowWrap, StyleProperty};
use parley::{
    Alignment, AlignmentOptions, BreakReason, FontContext, Layout, LayoutContext, YieldData,
};
use rustc_hash::FxHashMap;

use crate::fonts::LazyFontLoader;

/// Where a face comes from for a codepoint the faces of the context miss.
enum LazyFaces {
    /// The UI thread fetches the face of its script, same origin, and drains
    /// it on a later frame (`CANVAS-053`).
    Fetch(LazyFontLoader),
    /// The context already holds every face the cache may use. The Logic
    /// thread has no window to fetch through, so a codepoint no held face
    /// covers draws the missing glyph (`PDF-019`).
    Held,
}
use crate::GlyphMisses;
use crate::space::{Parley, ParleyHundredths, ParleyTenths, WholeParley};
use crate::text_fit::Fitted;

/// Map a font family to the face the application ships. `None` names the
/// default family.
///
/// A thin wrapper over [`ambre_draw::resolve_family`], which is where the
/// mapping lives. The canvas renderers, the inline editors and the Prose
/// paginator all reach the same face for one family (`CANVAS-017`). The
/// caller spells the face through [`BundledFamily::face_name`] at the shaper
/// call alone, since the shaper matches that name back.
pub fn registered_face(family: Option<&ambre_core::FontFamily>) -> BundledFamily {
    match family {
        Some(family) => ambre_draw::resolve_family(family),
        None => ambre_draw::resolve_family(&ambre_core::FontFamily::Sans),
    }
}

// -----------------------------------------------------------------------------
// Cache key
// -----------------------------------------------------------------------------

#[derive(Clone, PartialEq, Eq)]
struct CacheKey {
    text: Box<str>,
    font_size: Px<ParleyHundredths>,
    max_width: Px<ParleyTenths>,
    /// Each of the six alignments is its own entry: `Left` and `Start`
    /// differ in a right-to-left text, and `Justify` spreads its lines.
    align: Alignment,
    weight: FaceWeight,
    slant: Slant,
    /// Whether a long unbreakable token wraps onto more lines instead of
    /// overflowing (`trame-cell-rendering`).
    word_break: WordBreak,
    line_height: LineHeight,
    /// The bundled face the family resolves to. Part of the key so each
    /// face of the same string is cached separately. Two families on one
    /// face shape the same layout, so they share the entry.
    face: BundledFamily,
    /// The ranges shaped in a face of their own, empty for a plain text.
    spans: Box<[SpanShape]>,
}

/// Parley's `Alignment` derives no `Hash`, so the key hashes its
/// discriminant; `Eq` still compares the alignment itself.
impl std::hash::Hash for CacheKey {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.text.hash(state);
        self.font_size.hash(state);
        self.max_width.hash(state);
        std::mem::discriminant(&self.align).hash(state);
        self.weight.hash(state);
        self.slant.hash(state);
        self.word_break.hash(state);
        self.line_height.hash(state);
        self.face.hash(state);
        self.spans.hash(state);
    }
}

pub use ambre_core::{Slant, Weight, WordBreak};

/// The face of its family a whole text draws in: the regular, the medium or
/// the bold face, each a real face. A stored record keeps a [`Weight`]; the
/// medium face is a look of the canvas alone, which a shape label draws in
/// (`CANVAS-106`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FaceWeight {
    /// The regular face, 400 on the CSS scale.
    Regular,
    /// The medium face, 500 on the CSS scale. The sans fetches it on first
    /// use, and a text draws in the regular face until it arrives.
    Medium,
    /// The bold face, 700 on the CSS scale.
    Bold,
}

impl FaceWeight {
    /// The weight of the style a metric face is fetched in. A metric face
    /// ships no medium file, so a medium text asks for the regular one.
    #[must_use]
    pub const fn metric(self) -> Weight {
        match self {
            FaceWeight::Regular | FaceWeight::Medium => Weight::Regular,
            FaceWeight::Bold => Weight::Bold,
        }
    }
}

impl From<Weight> for FaceWeight {
    fn from(weight: Weight) -> Self {
        match weight {
            Weight::Regular => FaceWeight::Regular,
            Weight::Bold => FaceWeight::Bold,
        }
    }
}

/// How far apart the lines of a text are set, baseline to baseline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LineHeight {
    /// The height the metrics of the face give: its ascent, its descent and
    /// its line gap.
    Metrics,
    /// 1.45 times the font size: the `line-height` the shell sets on its
    /// body, which a note of the mockup inherits.
    Shell,
}

impl LineHeight {
    /// The line height as the shaper reads it.
    pub(crate) fn parley(self) -> parley::LineHeight {
        match self {
            LineHeight::Metrics => parley::LineHeight::MetricsRelative(1.0),
            LineHeight::Shell => parley::LineHeight::FontSizeRelative(1.45),
        }
    }
}

/// What a span shapes over its byte range: a weight, a slant, a family, an
/// underline, a strikethrough, an indent. Its ink and its tint are drawn over the layout, so
/// they stay out of the cache key (`CANVAS-081`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SpanShape {
    pub range: Span<Byte>,
    pub weight: Option<ambre_core::Bounded<ambre_core::FontWeight>>,
    pub italic: Slant,
    pub family: Option<ambre_core::FontFamily>,
    pub underline: ambre_core::Underline,
    pub strikethrough: ambre_core::Strikethrough,
    /// How far right each paragraph holding bytes of the range starts, in
    /// the units of the width the text breaks to (`CANVAS-084`).
    pub indent: Px<WholeParley>,
}

/// Break `layout`, laid out from `text`, to `width`. Each paragraph holding
/// bytes of one of `indents` starts that far right, the largest one if
/// several hold it. Its lines narrow by as much, so a wrapped line keeps the
/// paragraph's edge (`CANVAS-084`). With no indent, the plain break. The
/// inline editor breaks its spans through it too.
pub(crate) fn break_indented<B: parley::Brush>(
    layout: &mut Layout<B>,
    text: &str,
    width: Px<Parley>,
    indents: &[(Span<Byte>, Px<Parley>)],
) {
    let width = width.get();
    if !indents.iter().any(|(_, indent)| indent.get() > 0.0) {
        layout.break_all_lines(Some(width));
        return;
    }
    let shifts: Vec<f32> = paragraphs(text)
        .map(|held| {
            indents
                .iter()
                .filter(|(range, _)| !range.is_empty())
                .filter(|(range, _)| range.start <= held.end && held.start < range.end)
                .map(|(_, indent)| indent.get())
                .fold(0.0, f32::max)
                .min(width)
        })
        .collect();
    let mut lines = layout.break_lines();
    lines.state_mut().set_layout_max_advance(width);
    let mut paragraph = 0;
    loop {
        // The state set before a break is the one the line it commits takes.
        let shift = shifts.get(paragraph).copied().unwrap_or(0.0);
        let state = lines.state_mut();
        state.set_line_x(shift);
        state.set_line_max_advance(width - shift);
        match lines.break_next() {
            Some(YieldData::LineBreak(line)) => {
                if line.reason == BreakReason::Explicit {
                    paragraph += 1;
                }
            }
            // No max height is set, and no box of the canvas is out of flow.
            // Another yield ends the break rather than loop on it.
            Some(_) | None => break,
        }
    }
    lines.finish();
}

/// The byte ranges of the paragraphs of `text`, each break left out. A break
/// is a mandatory one of UAX #14, the set parley ends a paragraph on. Parley
/// 0.10 breaks a CR LF twice, so a CR and its LF end a paragraph each. The
/// empty paragraph between them starts at the edge.
fn paragraphs(text: &str) -> impl Iterator<Item = Span<Byte>> + '_ {
    let mut start = 0;
    let mut chars = text.char_indices();
    std::iter::from_fn(move || {
        if start > text.len() {
            return None;
        }
        for (at, c) in chars.by_ref() {
            let mandatory = matches!(
                c,
                '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}'
            );
            if mandatory {
                let held = Span::<Byte>::from_usize_range(start..at);
                start = at + c.len_utf8();
                return Some(held);
            }
        }
        let held = Span::<Byte>::from_usize_range(start..text.len());
        start = text.len() + 1;
        Some(held)
    })
}

/// Push the look of `shape` over its range, and say whether it was pushed.
/// A range that is empty or off a char boundary of `text` is not. The
/// inline editor shapes its spans through it too.
pub(crate) fn push_shape(builder: &mut TextBuilder<'_>, text: &str, shape: &SpanShape) -> bool {
    let range = shape.range.to_usize_range();
    let placed =
        !range.is_empty() && text.is_char_boundary(range.start) && text.is_char_boundary(range.end);
    if !placed {
        return false;
    }
    let span = shape.range;
    if let Some(weight) = shape.weight {
        let weight = FontWeight::new(f32::from(weight.get()));
        builder.push(StyleProperty::FontWeight(weight), span);
    }
    if shape.italic == Slant::Italic {
        builder.push(StyleProperty::FontStyle(FontStyle::Italic), span);
    }
    if let Some(family) = &shape.family {
        builder.push_family(registered_face(Some(family)), span);
    }
    if shape.underline == ambre_core::Underline::Underlined {
        builder.push(StyleProperty::Underline(true), span);
    }
    if shape.strikethrough == ambre_core::Strikethrough::Struck {
        builder.push(StyleProperty::Strikethrough(true), span);
    }
    true
}

/// The family and the style of each run of a cached text. The text comes
/// first, then each span, which keeps what it does not set from the text.
fn lazy_runs(key: &CacheKey) -> impl Iterator<Item = (BundledFamily, ambre_draw::MetricStyle)> {
    let body = (
        key.face,
        ambre_draw::MetricStyle::of(key.weight.metric(), key.slant),
    );
    let spans = key.spans.iter().map(|span| {
        let family = span
            .family
            .as_ref()
            .map_or(key.face, |family| registered_face(Some(family)));
        let weight = span.weight.map_or(key.weight.metric(), |weight| {
            if weight.is_bold() {
                Weight::Bold
            } else {
                Weight::Regular
            }
        });
        let slant = if span.italic == Slant::Italic {
            Slant::Italic
        } else {
            key.slant
        };
        (family, ambre_draw::MetricStyle::of(weight, slant))
    });
    std::iter::once(body).chain(spans)
}

// -----------------------------------------------------------------------------
// TextCache
// -----------------------------------------------------------------------------

/// An indent in the units of the width a layout breaks to: one whole unit
/// is one layout unit.
fn indent_units(indent: Px<WholeParley>) -> Px<Parley> {
    Px::new(f32::from(indent.get()))
}

/// A length a text is laid out in: a font size or a wrap width.
///
/// Parley lays out in the units of its caller, so a screen text passes
/// [`Px<View>`] and a board text passes [`Px<Doc>`]. Both lengths of one layout
/// share the space, so a font size in one space never meets a width in the
/// other. The length enters the layout as a [`Px<Parley>`].
pub trait TextLength: Copy {
    /// The length in the units parley lays out in.
    fn layout_units(self) -> Px<Parley>;
    /// The length of `units` in the units parley lays out in: the way back
    /// for a size a fit found.
    fn from_layout_units(units: Px<Parley>) -> Self;
}

impl TextLength for Px<View> {
    fn layout_units(self) -> Px<Parley> {
        Px::new(self.get())
    }

    fn from_layout_units(units: Px<Parley>) -> Self {
        Px::new(units.get())
    }
}

impl TextLength for Px<Doc> {
    fn layout_units(self) -> Px<Parley> {
        Px::new(self.get())
    }

    fn from_layout_units(units: Px<Parley>) -> Self {
        Px::new(units.get())
    }
}

/// The look of a whole text: everything a layout is shaped with but the
/// text and its spans. Its two lengths share one [`TextLength`], unwrapped at
/// the parley call and the cache key only. Each field is one axis of the
/// cache key, so two looks that differ on one axis cache apart.
#[derive(Clone, Copy)]
pub struct Look<'a, L> {
    pub font_size: L,
    pub max_width: L,
    pub align: Alignment,
    pub weight: FaceWeight,
    pub slant: Slant,
    /// The font family, `None` for the grid default.
    pub family: Option<&'a ambre_core::FontFamily>,
    pub word_break: WordBreak,
    pub line_height: LineHeight,
}

impl<'a, L: TextLength> Look<'a, L> {
    /// The look with its two lengths in layout units. The cache and the
    /// shaper read this one form, so their code is compiled once.
    fn in_layout_units(self) -> Look<'a, Px<Parley>> {
        Look {
            font_size: self.font_size.layout_units(),
            max_width: self.max_width.layout_units(),
            align: self.align,
            weight: self.weight,
            slant: self.slant,
            family: self.family,
            word_break: self.word_break,
            line_height: self.line_height,
        }
    }
}

impl<L> Look<'_, L> {
    /// A body text at `font_size` within `max_width`: start-aligned,
    /// regular, upright, in the default family, broken on whole words. Its
    /// lines stand as far apart as the metrics of the face set them. A
    /// caller sets any other axis with the struct update syntax.
    pub fn body(font_size: L, max_width: L) -> Self {
        Self {
            font_size,
            max_width,
            align: Alignment::Start,
            weight: FaceWeight::Regular,
            slant: Slant::Upright,
            family: None,
            word_break: WordBreak::Whole,
            line_height: LineHeight::Metrics,
        }
    }
}

/// A cached layout plus the monotonic tick of its last access, used to drive
/// least-recently-used eviction instead of clearing the whole cache.
struct CachedLayout {
    layout: Layout<Brush>,
    last_used: Seq<LayoutReads>,
    /// The last fit read off this layout, so a later frame reads it rather
    /// than searching again. It leaves the cache with the layout.
    fit: Option<Fitted>,
}

/// The reads of the text cache, one number each: the clock the cache steps on
/// every `get_or_build`, and the read that last touched a layout.
enum LayoutReads {}

impl SeqKind for LayoutReads {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("LayoutRead");
}

/// The layouts the text cache holds.
pub enum CachedLayouts {}

impl NarrowCount for CachedLayouts {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("CachedLayouts");
}

/// The layouts one frame read from the cache rather than shaped afresh.
pub enum GlyphHits {}

impl NarrowCount for GlyphHits {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("GlyphHits");
}

pub struct TextCache {
    layouts: FxHashMap<CacheKey, CachedLayout>,
    layout_cx: LayoutContext<Brush>,
    /// Monotonic access clock; bumped on every `get_or_build` so eviction can
    /// rank entries by recency. Saturates only after 2^64 accesses (never in
    /// practice).
    tick: Seq<LayoutReads>,
    /// On-demand loader for scripts outside the base fonts (CJK, Arabic,
    /// Devanagari). Fed every string this cache shapes (on a miss); it fetches a
    /// face the first time it sees a codepoint the base fonts cannot cover.
    /// A cache over held faces has none.
    lazy_fonts: LazyFaces,
    // Per-frame diagnostics.
    pub frame_hits: Count<GlyphHits>,
    pub frame_misses: Count<GlyphMisses>,
}

impl Default for TextCache {
    fn default() -> Self {
        Self::new()
    }
}

impl TextCache {
    /// An empty cache. It shapes in logical pixels, at a display scale of 1.
    /// A layout reasons in logical coordinates, and the frame applies the
    /// density when it draws (`CANVAS-032`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            layouts: FxHashMap::default(),
            layout_cx: LayoutContext::new(),
            tick: Seq::ZERO,
            lazy_fonts: LazyFaces::Fetch(LazyFontLoader::new()),
            frame_hits: Count::ZERO,
            frame_misses: Count::ZERO,
        }
    }

    /// An empty cache that shapes on the faces its context holds and arms no
    /// fetch (`PDF-019`). The Logic thread builds one for an export: it holds
    /// the faces the UI thread delivered, and has no window to fetch through.
    /// A codepoint no held face covers draws the missing glyph of the face.
    #[must_use]
    pub fn over_held_faces() -> Self {
        Self {
            lazy_fonts: LazyFaces::Held,
            ..Self::new()
        }
    }

    /// Register any lazily-fetched font faces that arrived since the last frame
    /// into `font_cx`. If any did, clear the layout cache. Strings that shaped
    /// before the face was available (as tofu) then re-shape with real glyphs.
    ///
    /// Returns the faces registered, empty when coverage did not change. A
    /// non-empty return means the caller must force a full repaint: the cached
    /// GPU layers still hold the tofu pixels. It must also hand the same bytes
    /// to the threads that keep a context of their own (`CANVAS-068`).
    #[must_use]
    pub fn poll_lazy_fonts(
        &mut self,
        font_cx: &mut FontContext,
    ) -> Vec<ambre_core::Payload<ambre_core::FontBytes>> {
        let faces = match &mut self.lazy_fonts {
            LazyFaces::Fetch(loader) => loader.drain_into(font_cx),
            LazyFaces::Held => Vec::new(),
        };
        if !faces.is_empty() {
            self.layouts.clear();
        }
        faces
    }

    /// Start the fetch of a lazy face no codepoint asks for, once: the page
    /// serif, on the first open of a Prose page. A cache over held faces
    /// fetches nothing.
    pub fn require_lazy(&mut self, font: crate::fonts::LazyFont) {
        if let LazyFaces::Fetch(loader) = &mut self.lazy_fonts {
            loader.require(font);
        }
    }

    /// Start the fetch of each lazy face of `missing`, once: the faces a
    /// layout of another thread measured without (`CANVAS-102`). A Prose page
    /// is shaped on the Logic thread, so its families never reach this
    /// cache's own shaping. A cache over held faces fetches nothing.
    pub fn require_missing(&mut self, missing: ambre_core::Flags<ambre_draw::LazyScripts>) {
        for face in ambre_draw::LazyScripts::iter(missing) {
            self.require_lazy(face);
        }
    }

    /// Number of lazy scripts a fetch has been started for, over every string
    /// shaped so far (test/diagnostic hook).
    #[cfg(any(test, not(target_arch = "wasm32")))]
    pub fn lazy_fonts_requested(&self) -> Count<crate::fonts::LazyFonts> {
        match &self.lazy_fonts {
            LazyFaces::Fetch(loader) => loader.requested_count(),
            LazyFaces::Held => Count::ZERO,
        }
    }

    pub fn reset_frame_stats(&mut self) {
        self.frame_hits = Count::ZERO;
        self.frame_misses = Count::ZERO;
    }

    /// The layouts the cache holds.
    pub fn cache_size(&self) -> Count<CachedLayouts> {
        Count::of(self.layouts.len())
    }

    /// The share of this frame's reads the cache answered, from 0 to 1.
    pub fn hit_rate(&self) -> f32 {
        let (hits, misses) = (self.frame_hits.get() as f32, self.frame_misses.get() as f32);
        let total = hits + misses;
        if total == 0.0 { 0.0 } else { hits / total }
    }

    /// Evict the least-recently-used entries when the cache exceeds
    /// `max_entries`, keeping the hottest layouts warm across frames.
    ///
    /// The previous implementation `clear()`ed the entire map on overflow. That
    /// threw away every still-visible cell's layout. The next frame paid a full
    /// re-shape, a visible stall right when the sheet is busiest. Instead we
    /// drop entries in ascending `last_used` order down to a low-water mark
    /// (75% of the cap). A single overflow frame then reshapes only the coldest
    /// quarter rather than everything.
    pub fn evict_if_oversized(&mut self, max_entries: Count<CachedLayouts>) {
        let max_entries = max_entries.get() as usize;
        if self.layouts.len() <= max_entries {
            return;
        }
        // Low-water mark: retain the hottest 75% so we do not re-run eviction
        // every frame once we hover near the cap.
        let target = max_entries - max_entries / 4;
        let to_remove = self.layouts.len() - target;
        // Partial selection of the `to_remove` smallest `last_used` ticks. A
        // full sort of the keys is O(n log n). Collecting the ticks and picking
        // a threshold is O(n), and enough here since caps are a few thousand.
        let mut ticks: Vec<Seq<LayoutReads>> = self.layouts.values().map(|c| c.last_used).collect();
        // `select_nth_unstable` partitions so everything left of `to_remove`
        // is <= the pivot: that pivot is the eviction threshold.
        let threshold = *ticks.select_nth_unstable(to_remove - 1).1;
        // Retain entries strictly hotter than the threshold. Ties on the
        // threshold tick are kept, so we may retain slightly more than `target`
        // (harmless: the next overflow trims again).
        self.layouts.retain(|_, c| c.last_used > threshold);
    }

    /// Return a shaped `Layout` for `text` in `look`, building it on first
    /// access.
    ///
    /// The weight and the slant of `look` select the matching real face of
    /// the family, not faux bold or oblique. The family resolves to a
    /// bundled face through [`registered_face`], and a family no face
    /// is named for falls back to the default one. Every axis of `look` is
    /// part of the cache key, so each look of the same string is stored apart.
    pub fn get_or_build<L: TextLength>(
        &mut self,
        font_cx: &mut FontContext,
        text: &str,
        look: Look<'_, L>,
    ) -> &Layout<Brush> {
        &self
            .cached_look(font_cx, text, look.in_layout_units(), &[])
            .layout
    }

    /// A body text at `font_size` within `max_width`, start-aligned, with
    /// each of `spans` shaped in its own look. Each set of spans of one text
    /// is cached apart (`CANVAS-081`).
    pub fn get_or_build_spans<L: TextLength>(
        &mut self,
        font_cx: &mut FontContext,
        text: &str,
        font_size: L,
        max_width: L,
        spans: &[SpanShape],
    ) -> &Layout<Brush> {
        let look = Look::body(font_size, max_width).in_layout_units();
        &self.cached_look(font_cx, text, look, spans).layout
    }

    /// The layout of `text` in `look`, built on first access, and the slot of
    /// the fit last read off it. A fit reads the one and writes the other.
    pub(crate) fn fit_slot<L: TextLength>(
        &mut self,
        font_cx: &mut FontContext,
        text: &str,
        look: Look<'_, L>,
    ) -> (&Layout<Brush>, &mut Option<Fitted>) {
        let cached = self.cached_look(font_cx, text, look.in_layout_units(), &[]);
        (&cached.layout, &mut cached.fit)
    }

    fn cached_look(
        &mut self,
        font_cx: &mut FontContext,
        text: &str,
        look: Look<'_, Px<Parley>>,
        spans: &[SpanShape],
    ) -> &mut CachedLayout {
        let Look {
            font_size,
            max_width,
            align,
            weight,
            slant,
            family,
            word_break,
            line_height,
        } = look;
        let key = CacheKey {
            text: text.into(),
            font_size: Px::new((font_size.get() * 100.0) as u32),
            max_width: Px::new((max_width.get() * 10.0) as u32),
            align,
            weight,
            slant,
            word_break,
            line_height,
            face: registered_face(family),
            spans: spans.into(),
        };

        self.tick = self.tick.next();
        let tick = self.tick;

        use std::collections::hash_map::Entry;
        match self.layouts.entry(key) {
            Entry::Occupied(e) => {
                self.frame_hits = self.frame_hits.incremented();
                let cached = e.into_mut();
                cached.last_used = tick;
                cached
            }
            Entry::Vacant(e) => {
                self.frame_misses = self.frame_misses.incremented();
                // First shaping of this string: check it for codepoints outside
                // the base fonts and kick off a lazy fetch if needed. Only on a
                // miss -- a cache hit means we already scanned this text.
                if let LazyFaces::Fetch(loader) = &mut self.lazy_fonts {
                    loader.observe(&e.key().text);
                    // A run in a lazy family asks for its face in its style,
                    // as a codepoint asks for its script (`CANVAS-102`).
                    for (family, style) in lazy_runs(e.key()) {
                        if let Some(face) = family.lazy_face(style) {
                            loader.require(face);
                        }
                    }
                    // A text at the medium weight in the sans asks for the
                    // medium face, which no boot fetch carries (`CANVAS-106`).
                    if e.key().weight == FaceWeight::Medium && e.key().face == BundledFamily::Sans {
                        loader.require(ambre_draw::LazyFont::SansMedium);
                    }
                }
                let layout = Self::build_layout(
                    &mut self.layout_cx,
                    font_cx,
                    &e.key().text,
                    look,
                    &e.key().spans,
                );
                e.insert(CachedLayout {
                    layout,
                    last_used: tick,
                    fit: None,
                })
            }
        }
    }

    fn build_layout(
        layout_cx: &mut LayoutContext<Brush>,
        font_cx: &mut FontContext,
        text: &str,
        look: Look<'_, Px<Parley>>,
        spans: &[SpanShape],
    ) -> Layout<Brush> {
        let Look {
            font_size,
            max_width,
            align,
            weight,
            slant,
            family,
            word_break,
            line_height,
        } = look;
        // Resolve every requested family to an actually-loaded face through the
        // single family authority. A family is a toolbar label
        // ("Sans"/"Serif"/...), the CSS-generic default ("sans-serif"), or an
        // unknown name. The authority is host.rs, which loads Noto Sans + DejaVu
        // Serif + DejaVu Sans Mono. Passing a non-label name straight to `Named`
        // (the old behaviour) matched no loaded face and shaped zero glyphs. A
        // sticky whose family was the generic default then rendered invisible text.
        // Edit mode -- which already routed through here -- showed it fine.
        let mut builder = text_builder(layout_cx, font_cx, text, registered_face(family));
        builder.push_default(StyleProperty::FontSize(font_size.get()));
        builder.push_default(StyleProperty::LineHeight(line_height.parley()));
        match weight {
            FaceWeight::Regular => {}
            FaceWeight::Medium => {
                builder.push_default(StyleProperty::FontWeight(FontWeight::MEDIUM));
            }
            FaceWeight::Bold => builder.push_default(StyleProperty::FontWeight(FontWeight::BOLD)),
        }
        if slant == Slant::Italic {
            builder.push_default(StyleProperty::FontStyle(FontStyle::Italic));
        }
        // Cell "wrap text": let an overlong unbreakable token break within the
        // word so it flows onto the next line (`trame-cell-rendering`).
        if word_break == WordBreak::Anywhere {
            builder.push_default(StyleProperty::OverflowWrap(OverflowWrap::BreakWord));
        }
        builder.push_default(StyleProperty::Brush(Brush::Solid(Color::BLACK)));
        let mut indents = Vec::new();
        for shape in spans {
            if push_shape(&mut builder, text, shape) && shape.indent > Px::<WholeParley>::ZERO {
                indents.push((shape.range, indent_units(shape.indent)));
            }
        }
        let mut layout = builder.build();
        break_indented(&mut layout, text, max_width, &indents);
        layout.align(align, AlignmentOptions::default());
        layout
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "text_cache_tests.rs"]
mod tests;
