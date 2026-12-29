//! The editor around `parley::PlainEditor`. Input queues intents, and the
//! paint pass drains them under a font context, then reads the layout. With
//! spans, every geometry is read from the layout of the spans.

use super::kinds::{CARET_WIDTH, EditIntent, Extend, Stride, TextEditorStyle, TextSpan};
use ambre_core::index::{Pos, Span};
use ambre_core::{Byte, Doc, Px, Scale, View};
use ambre_draw::{
    Alignment, BoundingBox, Brush, FontContext, FontStyle, FontWeight, LayoutContext, PlainEditor,
    StyleProperty,
};
use parley::style::OverflowWrap;
use parley::{Cursor, Layout, Selection};

use crate::registered_face;
use crate::text_cache::{TextLength, hundredths};
use crate::text_shape::{ParagraphPlace, SpanShape, alignment, break_paragraphs, push_shape};

/// The buffer laid out with the spans, and the text it was laid out from.
pub(super) struct Styled {
    pub(super) text: String,
    pub(super) layout: Layout<Brush>,
}

/// The selection the last line move over the spans left, with the column it
/// aims at, and the text and geometry it was read from.
struct LineGoal {
    text: String,
    geometry: (Px<View>, Scale<Doc, View>),
    selection: Selection,
}

/// A shared inline text edit over one text unit (a Toile element body or a Trame
/// cell). App-specific concerns live in the host wrapper: which unit, how the
/// style / geometry is derived, how a commit is dispatched. This core owns only
/// the PlainEditor, its layout context, the intent queue and the pinned style.
pub struct TextEditor {
    pub(super) editor: PlainEditor<Brush>,
    /// The editor's own layout context (PlainEditor re-shapes through it). Kept
    /// here so the editor is self-contained and never borrows the shared
    /// `TextCache` layout context.
    layout_cx: LayoutContext<Brush>,
    /// Font-free actions awaiting a paint-time flush (`FontContext` needed).
    pub(super) intents: Vec<EditIntent>,
    /// The body at open time, to suppress a no-op commit on close.
    initial: String,
    /// Whether the caret has been seeded to the text end (done on first flush).
    seeded: bool,
    /// Pinned style, re-applied every frame in [`flush`](Self::flush).
    pub(super) style: TextEditorStyle,
    /// The spans the host pinned, laid out at each flush.
    pub(super) spans: Vec<TextSpan>,
    /// The layout of the spans, `None` with no span.
    pub(super) styled: Option<Styled>,
    /// The geometry of the last flush, which the layout of the spans reuses.
    wrap_w: Px<View>,
    zoom: Scale<Doc, View>,
    align: Alignment,
    /// Whether a word wider than the wrap width breaks inside.
    word_break: ambre_core::WordBreak,
    /// The column a run of line moves over the spans keeps (`CANVAS-080`).
    line_goal: Option<LineGoal>,
}

impl TextEditor {
    /// Open an editor seeded with `text` and the pinned `style`. The caret is
    /// placed at the end of the seeded body on the first flush (Trame parity).
    pub fn new(text: &str, style: TextEditorStyle) -> Self {
        let mut editor = PlainEditor::<Brush>::new(style.base_size.get());
        editor.set_text(text);
        editor.set_alignment(Alignment::Start);
        Self {
            editor,
            layout_cx: LayoutContext::new(),
            intents: Vec::new(),
            initial: text.to_owned(),
            seeded: false,
            style,
            spans: Vec::new(),
            styled: None,
            wrap_w: Px::<View>::new(1.0),
            zoom: Scale::<Doc, View>::ONE,
            align: Alignment::Start,
            word_break: ambre_core::WordBreak::Whole,
            line_goal: None,
        }
    }

    /// Range the lines differently inside the wrap width. The default is
    /// [`Alignment::Start`]; a Toile connector caption centres itself on the
    /// arrow, so it asks for [`Alignment::Center`]. Set once at open: the flush
    /// re-applies the style and the geometry, never the alignment.
    pub fn set_alignment(&mut self, align: Alignment) {
        self.editor.set_alignment(align);
        self.align = align;
    }

    /// Re-pin the style (the host may recompute it per frame, for example on a font /
    /// size change). Applied at the next [`flush`](Self::flush).
    pub fn set_style(&mut self, style: TextEditorStyle) {
        self.style = style;
    }

    /// Re-pin the base size alone, keeping the rest of the style. A host that
    /// fits a body to its box sets it per frame. Applied at the next
    /// [`flush`](Self::flush).
    pub fn set_base_size(&mut self, size: ambre_core::Px<ambre_core::Doc>) {
        self.style.base_size = size;
    }

    /// Break a word wider than the wrap width, or leave it whole, which is the
    /// default. Applied at the next [`flush`](Self::flush).
    pub fn set_word_break(&mut self, word_break: ambre_core::WordBreak) {
        self.word_break = word_break;
    }

    /// The pinned style, for the host and for tests.
    pub fn style(&self) -> &TextEditorStyle {
        &self.style
    }

    /// Pin the spans the buffer is drawn with, in place of those pinned
    /// before, and lay them out at the geometry of the last flush. A range
    /// past the buffer or off a char boundary draws nothing (`CANVAS-078`).
    pub fn set_spans(&mut self, font_cx: &mut FontContext, spans: Vec<TextSpan>) {
        self.spans = spans;
        self.lay_out_spans(font_cx);
    }

    /// The pinned spans, for the host and for tests.
    pub fn spans(&self) -> &[TextSpan] {
        &self.spans
    }

    /// Record an action to apply at the next paint-time flush.
    pub fn push(&mut self, intent: EditIntent) {
        self.intents.push(intent);
    }

    // -- Named intent constructors -------------------------------------------
    // Readable one-liners for the common editing operations; each just queues
    // the matching `EditIntent`, applied at the next `flush`. Callers that need
    // an uncovered variant still use `push` directly.

    /// Insert literal text at the caret (typing / paste).
    pub fn insert(&mut self, s: &str) {
        self.push(EditIntent::Insert(s.to_owned()));
    }
    /// Insert a line break at the caret.
    pub fn newline(&mut self) {
        self.push(EditIntent::Newline);
    }
    /// Delete the selection, else the char before the caret.
    pub fn backspace(&mut self) {
        self.push(EditIntent::Backspace);
    }
    /// Delete the selection, else the char after the caret.
    pub fn delete_forward(&mut self) {
        self.push(EditIntent::Delete);
    }
    /// Delete the current selection only (no-op when empty).
    pub fn delete_selection(&mut self) {
        self.push(EditIntent::DeleteSelection);
    }
    /// Move the caret left, collapsing any selection.
    pub fn move_left(&mut self) {
        self.push(EditIntent::Left {
            select: Extend::Move,
            word: Stride::Char,
        });
    }
    /// Move the caret right, collapsing any selection.
    pub fn move_right(&mut self) {
        self.push(EditIntent::Right {
            select: Extend::Move,
            word: Stride::Char,
        });
    }
    /// Extend the selection one place left.
    pub fn extend_left(&mut self) {
        self.push(EditIntent::Left {
            select: Extend::Select,
            word: Stride::Char,
        });
    }
    /// Extend the selection one place right.
    pub fn extend_right(&mut self) {
        self.push(EditIntent::Right {
            select: Extend::Select,
            word: Stride::Char,
        });
    }
    /// Move the caret to the start of the line.
    pub fn move_home(&mut self) {
        self.push(EditIntent::LineStart {
            select: Extend::Move,
        });
    }
    /// Move the caret to the end of the line.
    pub fn move_end(&mut self) {
        self.push(EditIntent::LineEnd {
            select: Extend::Move,
        });
    }
    /// Extend the selection to the start of the line.
    pub fn extend_home(&mut self) {
        self.push(EditIntent::LineStart {
            select: Extend::Select,
        });
    }
    /// Extend the selection to the end of the line.
    pub fn extend_end(&mut self) {
        self.push(EditIntent::LineEnd {
            select: Extend::Select,
        });
    }
    /// Move the caret up one line.
    pub fn move_up(&mut self) {
        self.push(EditIntent::Up {
            select: Extend::Move,
        });
    }
    /// Move the caret down one line.
    pub fn move_down(&mut self) {
        self.push(EditIntent::Down {
            select: Extend::Move,
        });
    }
    /// Extend the selection up one line.
    pub fn extend_up(&mut self) {
        self.push(EditIntent::Up {
            select: Extend::Select,
        });
    }
    /// Extend the selection down one line.
    pub fn extend_down(&mut self) {
        self.push(EditIntent::Down {
            select: Extend::Select,
        });
    }
    /// Select the whole buffer.
    pub fn select_all(&mut self) {
        self.push(EditIntent::SelectAll);
    }
    /// Put `s` in front of the buffer, unless it already opens on it. The
    /// caret stays on its letter.
    pub fn lead_with(&mut self, s: &str) {
        self.push(EditIntent::Lead(s.to_owned()));
    }
    /// Run `change` over the buffer and its selection, at the next flush.
    pub fn rewrite(&mut self, change: super::Rewrite) {
        self.push(EditIntent::Rewrite(change));
    }
    /// Set the live IME composition preview (CompositionUpdate).
    pub fn set_compose(&mut self, text: &str) {
        self.push(EditIntent::Compose(text.to_owned()));
    }
    /// Finalize the IME composition into committed text (CompositionEnd).
    pub fn commit_compose(&mut self, text: &str) {
        self.push(EditIntent::ComposeEnd(text.to_owned()));
    }
    /// Place the caret at a local-space (text-relative) point (click / drag start).
    pub fn point_down(&mut self, at: ambre_core::Point<Px<Doc>>) {
        self.push(EditIntent::PointerDown(at));
    }
    /// Extend the selection to a local-space point (drag / shift-click).
    pub fn point_drag(&mut self, at: ambre_core::Point<Px<Doc>>) {
        self.push(EditIntent::PointerDrag(at));
    }
    /// Select the word at a local-space point (double click).
    pub fn word_at(&mut self, at: ambre_core::Point<Px<Doc>>) {
        self.push(EditIntent::WordAt(at));
    }

    /// Replace the whole buffer synchronously (no font context needed), caret
    /// re-seeded to the end at the next flush. For a host that owns the text
    /// elsewhere and pushes it in wholesale. Trame's formula bar does this: it
    /// holds DOM focus and caret while the in-cell editor is only the render /
    /// commit vehicle. `initial` is left untouched, so
    /// [`committed_text`](Self::committed_text) still compares against the
    /// open-time value.
    pub fn set_text(&mut self, text: &str) {
        if self.text() != text {
            self.editor.set_text(text);
            self.seeded = false;
        }
    }

    /// Whether an intent waits for the next flush, so [`Self::text`] may not
    /// hold it yet.
    pub fn queued(&self) -> bool {
        !self.intents.is_empty()
    }

    /// The current buffer text (IME preedit excluded). Font-free.
    pub fn text(&self) -> String {
        self.editor.text().chars().collect()
    }

    /// The committed body, or `None` when it is unchanged from open (no-op
    /// commit). IME preedit is excluded. Requires no font context.
    pub fn committed_text(&self) -> Option<String> {
        let text = self.text();
        (text != self.initial).then_some(text)
    }

    /// The body the editor was opened on. A host that merges the commit into a
    /// shared body names it as the common ancestor of the two edits.
    pub fn initial_text(&self) -> &str {
        &self.initial
    }

    /// The currently selected text, or `None` when the selection is collapsed
    /// (or an IME composition is active). Font-free: reads the buffer over the
    /// selection byte range, so it can be called synchronously inside a native
    /// clipboard `copy` / `cut` event.
    pub fn selected_text(&self) -> Option<String> {
        self.editor.selected_text().map(str::to_owned)
    }

    /// The bytes the selection covers, or `None` while it is collapsed or a
    /// composition holds. Font-free, and as of the last flush.
    pub fn selection(&self) -> Option<Span<Byte>> {
        let selection = self.editor.raw_selection();
        let held = !selection.is_collapsed() && self.editor.raw_compose().is_none();
        held.then(|| Span::<Byte>::from_usize_range(selection.text_range()))
    }

    /// The bytes of the buffer the composition covers, `None` while nothing
    /// is composed. A host that states a look per letter shifts it past them.
    pub fn composition(&self) -> Option<Span<Byte>> {
        let compose = self.editor.raw_compose().clone()?;
        Some(Span::<Byte>::from_usize_range(compose))
    }

    /// The buffer with the letters of the composition.
    pub fn composed_text(&self) -> &str {
        self.editor.raw_text()
    }

    /// Pin the slant of the letters no span covers. A host whose spans state
    /// the slant of every run pins the upright one.
    pub fn set_slant(&mut self, slant: ambre_core::Slant) {
        self.style.italic = slant;
    }

    /// The byte offset of the caret, or `None` while a selection or a
    /// composition holds. Font-free, and as of the last flush.
    pub fn caret(&self) -> Option<Pos<Byte>> {
        let selection = self.editor.raw_selection();
        let collapsed = selection.is_collapsed() && self.editor.raw_compose().is_none();
        collapsed.then(|| Pos::<Byte>::from_usize(selection.focus().index()))
    }

    /// Push the pinned style + geometry onto the editor for this paint, then apply
    /// every queued intent through the driver. Must run before rendering so the
    /// layout reflects the latest edits. `wrap_w` is the wrap width in screen
    /// pixels; `zoom` bakes into the font size.
    pub fn flush(&mut self, font_cx: &mut FontContext, wrap_w: Px<View>, zoom: Scale<Doc, View>) {
        // Re-apply style + geometry each frame: zoom (hence font size + wrap
        // width) can change mid-edit, and PlainEditor holds no camera.
        let base = self.base_styles(zoom);
        let styles = self.editor.edit_styles();
        for property in base {
            styles.insert(property);
        }
        let wrap_w = wrap_w.max(Px::<View>::new(1.0));
        self.editor.set_width(Some(wrap_w.get()));
        (self.wrap_w, self.zoom) = (wrap_w, zoom);
        // The geometry may have moved, so the layout of the spans waits for
        // the next intent that reads it.
        self.styled = None;

        // Scope the driver so its borrow of `font_cx` / `layout_cx` ends before the
        // layout refresh below.
        {
            let intents = std::mem::take(&mut self.intents);
            if !self.seeded {
                // Open with the caret at the end of the seeded body (Trame parity).
                self.editor
                    .driver(font_cx, &mut self.layout_cx)
                    .move_to_text_end();
                self.seeded = true;
            }
            for intent in intents {
                if matches!(intent, EditIntent::EraseLine)
                    && self.editor.raw_selection().is_collapsed()
                {
                    self.select_line_start(font_cx);
                }
                if self.laid_apart() && reads_geometry(&intent) {
                    self.apply_by_spans(font_cx, &intent);
                    continue;
                }
                let mut drv = self.editor.driver(font_cx, &mut self.layout_cx);
                match intent {
                    EditIntent::Insert(s) => drv.insert_or_replace_selection(&s),
                    EditIntent::Newline => drv.insert_or_replace_selection("\n"),
                    // The line to erase is selected above.
                    EditIntent::Backspace | EditIntent::EraseLine => drv.backdelete(),
                    EditIntent::Delete => drv.delete(),
                    EditIntent::EraseWord(direction) => super::erase::word(&mut drv, direction),
                    EditIntent::DeleteSelection => drv.delete_selection(),
                    EditIntent::Left { select, word } => match (select, word) {
                        (Extend::Move, Stride::Char) => drv.move_left(),
                        (Extend::Select, Stride::Char) => drv.select_left(),
                        (Extend::Move, Stride::Word) => drv.move_word_left(),
                        (Extend::Select, Stride::Word) => drv.select_word_left(),
                    },
                    EditIntent::Right { select, word } => match (select, word) {
                        (Extend::Move, Stride::Char) => drv.move_right(),
                        (Extend::Select, Stride::Char) => drv.select_right(),
                        (Extend::Move, Stride::Word) => drv.move_word_right(),
                        (Extend::Select, Stride::Word) => drv.select_word_right(),
                    },
                    EditIntent::Up { select } => {
                        if select == Extend::Select {
                            drv.select_up()
                        } else {
                            drv.move_up()
                        }
                    }
                    EditIntent::Down { select } => {
                        if select == Extend::Select {
                            drv.select_down()
                        } else {
                            drv.move_down()
                        }
                    }
                    EditIntent::LineStart { select } => {
                        if select == Extend::Select {
                            drv.select_to_line_start()
                        } else {
                            drv.move_to_line_start()
                        }
                    }
                    EditIntent::LineEnd { select } => {
                        if select == Extend::Select {
                            drv.select_to_line_end()
                        } else {
                            drv.move_to_line_end()
                        }
                    }
                    EditIntent::TextStart { select } => match select {
                        Extend::Select => drv.select_to_text_start(),
                        Extend::Move => drv.move_to_text_start(),
                    },
                    EditIntent::TextEnd { select } => match select {
                        Extend::Select => drv.select_to_text_end(),
                        Extend::Move => drv.move_to_text_end(),
                    },
                    EditIntent::SelectAll => drv.select_all(),
                    EditIntent::PointerDown(at) => drv.move_to_point(at.x.get(), at.y.get()),
                    EditIntent::PointerDrag(at) => {
                        drv.extend_selection_to_point(at.x.get(), at.y.get());
                    }
                    EditIntent::WordAt(at) => drv.select_word_at_point(at.x.get(), at.y.get()),
                    EditIntent::Compose(s) => {
                        if s.is_empty() {
                            drv.clear_compose();
                        } else {
                            drv.set_compose(&s, None);
                        }
                    }
                    EditIntent::ComposeEnd(s) => {
                        // Finalize: drop the preedit, then insert the committed text.
                        drv.clear_compose();
                        if !s.is_empty() {
                            drv.insert_or_replace_selection(&s);
                        }
                    }
                    EditIntent::Lead(s) => {
                        if drv.editor.raw_text().starts_with(&s) {
                            continue;
                        }
                        // The preview goes out and comes back: its range
                        // cannot be moved.
                        let compose = drv.editor.raw_compose().clone();
                        let compose = compose
                            .and_then(|range| drv.editor.raw_text().get(range).map(str::to_owned));
                        if compose.is_some() {
                            drv.clear_compose();
                        }
                        let selection = drv.editor.raw_selection();
                        let (anchor, focus) =
                            (selection.anchor().index(), selection.focus().index());
                        drv.move_to_byte(0);
                        drv.insert_or_replace_selection(&s);
                        drv.select_byte_range(anchor + s.len(), focus + s.len());
                        if let Some(preview) = compose {
                            drv.set_compose(&preview, None);
                        }
                    }
                    EditIntent::Rewrite(change) => {
                        if drv.editor.raw_compose().is_some() {
                            continue;
                        }
                        let held = drv.editor.raw_selection().text_range();
                        let held = Span::<Byte>::from_usize_range(held);
                        if let Some((text, at)) = change(drv.editor.raw_text(), held) {
                            drv.select_all();
                            drv.insert_or_replace_selection(&text);
                            drv.select_byte_range(at.start.to_usize(), at.end.to_usize());
                        }
                    }
                    EditIntent::Replace { start, end, text } => {
                        // The driver selects nothing off a char boundary, so
                        // only a selection of the exact range is replaced.
                        drv.select_byte_range(start.to_usize(), end.to_usize());
                        if drv.editor.raw_selection().text_range()
                            == (start.to_usize()..end.to_usize())
                        {
                            drv.insert_or_replace_selection(&text);
                        }
                    }
                }
            }
        }

        // Rebuild the layout before the caller renders. `edit_styles()` and
        // `set_width()` above mark the layout dirty every frame, but only a driver
        // operation refreshes it. On a frame with no intents (the common
        // steady-caret case) the layout would stay dirty. `try_layout()` /
        // `cursor_geometry()` would then return `None`, painting neither glyphs
        // nor caret. Refreshing here keeps both live every frame.
        self.editor.refresh_layout(font_cx, &mut self.layout_cx);
        self.lay_out_spans(font_cx);
    }

    /// The pinned style as layout properties, with the zoom baked into the
    /// size. The family resolves to the registered face the static render
    /// uses, so the in-edit body matches its committed look.
    fn base_styles(&self, zoom: Scale<Doc, View>) -> [StyleProperty<'static, Brush>; 7] {
        let face = registered_face(Some(&self.style.family));
        [
            StyleProperty::FontSize(self.style.base_size.get() * zoom.get() as f32),
            StyleProperty::FontWeight(FontWeight::new(f32::from(self.style.weight.get()))),
            StyleProperty::FontStyle(if self.style.italic == ambre_core::Slant::Italic {
                FontStyle::Italic
            } else {
                FontStyle::Normal
            }),
            StyleProperty::FontFamily(ambre_draw::family_stack(face)),
            StyleProperty::Brush(Brush::Solid(self.style.color)),
            StyleProperty::LineHeight(self.style.line_height.parley()),
            StyleProperty::OverflowWrap(match self.word_break {
                ambre_core::WordBreak::Whole => OverflowWrap::Normal,
                ambre_core::WordBreak::Anywhere => OverflowWrap::BreakWord,
            }),
        ]
    }

    /// Whether the buffer is laid out apart from the parley editor. It is
    /// when it holds pinned spans or an emoji sequence. The editor's one
    /// family would draw that sequence from a base face (`CANVAS-090`).
    fn laid_apart(&self) -> bool {
        !self.spans.is_empty() || ambre_draw::holds_emoji_sequence(self.editor.raw_text())
    }

    /// Lay the buffer out again with the pinned spans, or drop that layout
    /// when the buffer is not laid out apart. The composition keeps its underline (`CANVAS-040`).
    fn lay_out_spans(&mut self, font_cx: &mut FontContext) {
        self.styled = None;
        if !self.laid_apart() {
            return;
        }
        let text = self.editor.raw_text().to_owned();
        let base = self.base_styles(self.zoom);
        let compose = self.editor.raw_compose().clone();
        let family = registered_face(Some(&self.style.family));
        let mut builder = ambre_draw::text_builder(&mut self.layout_cx, font_cx, &text, family);
        for property in base {
            builder.push_default(property);
        }
        let mut places = Vec::new();
        for span in &self.spans {
            let shape = SpanShape {
                range: span.range,
                weight: span.weight,
                italic: span.italic,
                family: span.family.clone(),
                underline: span.underline,
                strikethrough: span.strikethrough,
                size: span.size.map(|size| hundredths(size.zoomed(self.zoom))),
                ..SpanShape::default()
            };
            let placed = push_shape(&mut builder, &text, &shape);
            if let Some(color) = span.color.filter(|_| placed) {
                builder.push(StyleProperty::Brush(Brush::Solid(color)), shape.range);
            }
            if placed || span.range.is_empty() {
                places.push(ParagraphPlace {
                    range: span.range,
                    indent: span.indent.zoomed(self.zoom).layout_units(),
                    align: span.align.map(alignment),
                });
            }
        }
        if let Some(compose) = compose {
            builder.push(
                StyleProperty::Underline(true),
                Span::<Byte>::from_usize_range(compose),
            );
        }
        let mut layout = builder.build();
        let width = self.wrap_w.layout_units();
        break_paragraphs(&mut layout, &text, width, self.align, &places);
        self.styled = Some(Styled { text, layout });
    }

    /// Extend the selection to the start of the line drawn.
    fn select_line_start(&mut self, font_cx: &mut FontContext) {
        let select = Extend::Select;
        if self.laid_apart() {
            self.apply_by_spans(font_cx, &EditIntent::LineStart { select });
        } else {
            let mut drv = self.editor.driver(font_cx, &mut self.layout_cx);
            drv.select_to_line_start();
        }
    }

    /// Apply an intent whose outcome hangs on the geometry through the layout
    /// of the spans. A click then lands on the char drawn under it, and a line
    /// move follows the lines drawn (`CANVAS-078`).
    fn apply_by_spans(&mut self, font_cx: &mut FontContext, intent: &EditIntent) {
        let stale = self
            .styled
            .as_ref()
            .is_none_or(|styled| styled.text != self.editor.raw_text());
        if stale {
            self.lay_out_spans(font_cx);
        }
        let Some(styled) = &self.styled else {
            return;
        };
        let layout = &styled.layout;
        let held = laid_on(self.editor.raw_selection(), layout);
        // A line move from where the last one left keeps its column. Any other
        // move, an edit or a new geometry starts a fresh one (`CANVAS-080`).
        let geometry = (self.wrap_w, self.zoom);
        let goal = self.line_goal.take().filter(|goal| {
            let ends = |s: &Selection| (s.anchor().index(), s.focus().index());
            goal.text == styled.text
                && goal.geometry == geometry
                && ends(&goal.selection) == ends(&held)
        });
        let from = goal.map_or(held, |goal| goal.selection);
        let next = match *intent {
            EditIntent::Up { select } => from.previous_line(layout, select == Extend::Select),
            EditIntent::Down { select } => from.next_line(layout, select == Extend::Select),
            EditIntent::LineStart { select } => held.line_start(layout, select == Extend::Select),
            EditIntent::LineEnd { select } => held.line_end(layout, select == Extend::Select),
            EditIntent::PointerDown(at) => Selection::from_point(layout, at.x.get(), at.y.get()),
            EditIntent::PointerDrag(at) => held.extend_to_point(layout, at.x.get(), at.y.get()),
            EditIntent::WordAt(at) => Selection::word_from_point(layout, at.x.get(), at.y.get()),
            _ => return,
        };
        if matches!(intent, EditIntent::Up { .. } | EditIntent::Down { .. }) {
            self.line_goal = Some(LineGoal {
                text: styled.text.clone(),
                geometry,
                selection: next,
            });
        }
        let (anchor, focus) = (next.anchor().index(), next.focus().index());
        let mut drv = self.editor.driver(font_cx, &mut self.layout_cx);
        if anchor == focus {
            drv.move_to_byte(focus);
        } else {
            drv.select_byte_range(anchor, focus);
        }
    }

    /// The caret rectangle in local editor coordinates, for the transparent
    /// textarea pipe / IME anchor. Call after [`flush`](Self::flush).
    pub fn caret_local(&mut self) -> Option<BoundingBox> {
        let plain = self.editor.cursor_geometry(CARET_WIDTH.get())?;
        let Some(styled) = &self.styled else {
            return Some(plain);
        };
        let layout = &styled.layout;
        let focus = laid_on(self.editor.raw_selection(), layout).focus();
        Some(on_its_line(
            layout,
            focus.geometry(layout, CARET_WIDTH.get()),
        ))
    }

    /// The bytes of the line drawn around the caret: a wrapped line, not the
    /// text between two breaks. `None` while a selection or a composition
    /// holds, or before the first layout. Call after [`flush`](Self::flush).
    pub fn caret_line(&mut self) -> Option<Span<Byte>> {
        self.caret()?;
        // The caret's own box, so a caret at a wrap reads the line it is
        // drawn on, whichever side of the wrap its affinity holds.
        let caret = self.caret_local()?;
        let mid = ((caret.y0 + caret.y1) / 2.0) as f32;
        let layout = self.layout()?;
        let line = layout
            .lines()
            .find(|line| mid < line.metrics().block_max_coord)
            .or_else(|| layout.lines().last())?;
        Some(Span::<Byte>::from_usize_range(line.text_range()))
    }

    /// The total laid-out text height in local (screen) pixels, or `None` before
    /// the first layout. Lets a host grow its box to fit wrapped lines. Call after
    /// [`flush`](Self::flush).
    pub fn layout_height(&self) -> Option<Px<View>> {
        let height = match &self.styled {
            Some(styled) => styled.layout.height(),
            None => self.editor.try_layout()?.height(),
        };
        Some(Px::<View>::new(height))
    }

    /// The layout the editor draws: the spans' own while it holds spans, the
    /// plain one otherwise (`CANVAS-082`). A host draws beside the text from
    /// it. `None` before the first layout. Call after [`flush`](Self::flush).
    pub fn layout(&self) -> Option<&Layout<Brush>> {
        match &self.styled {
            Some(styled) => Some(&styled.layout),
            None => self.editor.try_layout(),
        }
    }
}

/// Whether an intent's outcome hangs on where the text is drawn, so that with
/// spans it is read from their layout (`CANVAS-078`).
fn reads_geometry(intent: &EditIntent) -> bool {
    matches!(
        intent,
        EditIntent::Up { .. }
            | EditIntent::Down { .. }
            | EditIntent::LineStart { .. }
            | EditIntent::LineEnd { .. }
            | EditIntent::PointerDown(_)
            | EditIntent::PointerDrag(_)
            | EditIntent::WordAt(_)
    )
}

/// `selection`, held by the editor's own layout, laid on `layout`, a layout
/// of the same text.
pub(super) fn laid_on(selection: &Selection, layout: &Layout<Brush>) -> Selection {
    let at = |cursor: Cursor| Cursor::from_byte_index(layout, cursor.index(), cursor.affinity());
    Selection::new(at(selection.anchor()), at(selection.focus()))
}

/// `caret`, a box `layout` gives a cursor, moved right by the start of the
/// line it is drawn on. Parley 0.10 leaves a line's start out of a caret,
/// though it draws, hits and selects the glyphs past it. An indented line
/// would draw its caret left of its text (`CANVAS-085`).
fn on_its_line(layout: &Layout<Brush>, caret: BoundingBox) -> BoundingBox {
    let mid = ((caret.y0 + caret.y1) / 2.0) as f32;
    let start = layout
        .lines()
        .find(|line| mid < line.metrics().block_max_coord)
        .or_else(|| layout.lines().last())
        .map_or(0.0, |line| f64::from(line.metrics().inline_min_coord));
    BoundingBox::new(caret.x0 + start, caret.y0, caret.x1 + start, caret.y1)
}
