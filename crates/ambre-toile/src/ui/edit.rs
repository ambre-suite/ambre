// ambre-toile/src/ui/edit.rs
// ============================================================================
// Inline text editor for sticky / text elements (toile-text-editing). A thin Toile
// wrapper over the shared `ambre_canvas::TextEditor` core (parley `PlainEditor`
// + font-free `EditIntent` queue, driven at paint time when a `FontContext` is
// live). Trame's cell editor wraps the same core.
//
// This wrapper owns only the Toile-specific concerns. Those are which element is
// under edit (`Id<Element>`), and how the pinned style / size is derived from the
// element. The derivation is sticky ink + auto-size, matching the static render
// in `render.rs`. Every editing operation delegates to the core.
// ============================================================================

use crate::message::{Body, DisplayElement, ElementStyle, TextEdit, TextPaste};
use ambre_bus::Token;
use ambre_canvas::{Palette, TextEditor, TextEditorStyle, TextSpan};
#[cfg(any(test, target_arch = "wasm32"))]
use ambre_commands::Reading;
use ambre_core::id::{Connector, Element, Id};
use ambre_core::index::{Pos, Span};
use ambre_core::{Char, Px, Rgba, StepDirection, View, char_len};
use ambre_draw::{Alignment, BoundingBox, Color, DrawSurface, FontContext, Point};

// Re-export the shared intent type so the view keeps its `super::edit::EditIntent`
// import path (the enum lives in the shared core now).
pub use ambre_canvas::EditIntent;

use super::edit_body::{BodyEdit, Followed, ItemKey};
#[cfg(any(test, target_arch = "wasm32"))]
use super::panel::Lone;
#[cfg(any(test, target_arch = "wasm32"))]
use super::style::{StyleModel, Styled};
use super::walk::TextHost;

/// What an inline edit is writing into: an element's body, or the caption of a
/// connector (`toile-connectors`). The two differ in where the box comes from
/// and which command the commit sends; everything between open and close is the
/// same editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditTarget {
    Element(Id<Element>),
    ConnectorLabel(Id<Connector>),
    /// A frame's title, edited on the board itself (`TOILE-261`). Distinct from
    /// `Element`: a frame has no body, and what commits is a rename.
    FrameTitle(Id<Element>),
}

impl EditTarget {
    /// The element whose body is under edit, or `None` for a caption and for a
    /// frame's title. Neither is a body the content pass paints.
    pub fn element(&self) -> Option<&Id<Element>> {
        match self {
            Self::Element(id) => Some(id),
            Self::ConnectorLabel(_) | Self::FrameTitle(_) => None,
        }
    }

    /// The connector whose caption is under edit, or `None` when an element is.
    pub fn connector(&self) -> Option<&Id<Connector>> {
        match self {
            Self::ConnectorLabel(id) => Some(id),
            Self::Element(_) | Self::FrameTitle(_) => None,
        }
    }

    /// The frame whose title is under edit, or `None` otherwise. The title pass
    /// reads it, so the band is not painted twice while it is edited.
    pub fn frame_title(&self) -> Option<&Id<Element>> {
        match self {
            Self::FrameTitle(id) => Some(id),
            Self::Element(_) | Self::ConnectorLabel(_) => None,
        }
    }
}

/// Whether a pin changed the size the editor lays its buffer out at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Repin {
    /// The size was already the one pinned: the layout stands.
    Same,
    /// The size changed: the buffer needs a new layout.
    Changed,
}

/// An in-progress inline edit of one sticky / text element, or of one connector
/// caption.
pub struct InlineEditor {
    /// What is being edited (its body is authoritative here until close).
    target: EditTarget,
    /// The shared editor core (PlainEditor + intent queue + pinned style).
    core: TextEditor,
    /// The letters with their looks, which follow the buffer of the core.
    text: BodyEdit,
    /// The host and the style of an element under edit. A caption and a title
    /// carry no look, so they have none.
    dressed: Option<(TextHost, ElementStyle)>,
    /// What the next flush applies, in the order it came.
    steps: Vec<Step>,
}

/// One action on the text under edit.
enum Step {
    /// An action on the letters.
    Letters(EditIntent),
    /// A change of a look.
    Look(TextEdit),
    /// A press on the switch of a look: on or off, as the letters then stand.
    Switch(TextEdit),
    /// A text with its looks, over the selection.
    Paste(Body),
    /// A plain text over the selection, whose looks the token answers.
    PlainPaste(String, Token<TextPaste>),
    /// The looks of an earlier paste.
    PastedLooks(Token<TextPaste>, Body),
}

impl InlineEditor {
    /// Open an editor on `elem`, seeded with its current `body`. A `Sticky`
    /// host switches to the sticky presentation, and a `Shape` host centres the
    /// label. The body then uses the fixed readable
    /// ink: its `fill` is the card colour, not the text. The font size tracks the
    /// note size, matching the static render (`render.rs`).
    pub fn open(elem: &DisplayElement, body: Body, palette: &Palette, host: TextHost) -> Self {
        let font = &elem.style.font;
        // Text colour: same precedence as the static render so the in-edit
        // body matches its committed look. The element opacity is baked into
        // the alpha, as the committed pass does (`TOILE-UI-186`).
        let color = super::walk::resolved_text_ink(host, elem.style.text_color, elem.style.fill)
            .map(|c| ink_color(c, elem.style.opacity))
            .unwrap_or(palette.cell_text);
        // Size: the one the board draws, sticky auto-size and the free text
        // default included, so the body keeps its height under edit
        // (`TOILE-UI-188`).
        let base_size = super::walk::sticky_or_style_font_size(host, &elem.style, elem.bounds);
        let style = TextEditorStyle {
            weight: host.editor_weight(font.weight),
            italic: font.italic,
            family: font.face().clone(),
            base_size,
            color,
            underline: font.underline,
            strikethrough: font.strikethrough,
            line_height: host.line_height(),
        };
        let mut core = TextEditor::new(body.text(), style);
        // The text is aligned across its box as the board draws it, so
        // entering edit does not move it (`TOILE-UI-443`).
        core.set_alignment(super::walk::body_alignment(host, &elem.style));
        Self {
            target: EditTarget::Element(elem.id.clone()),
            core,
            text: BodyEdit::open(body),
            dressed: Some((host, elem.style.clone())),
            steps: Vec::new(),
        }
    }

    /// Open an editor on a connector's caption, seeded with `text`. A caption
    /// has no element to take a style from. It uses the default body font at a
    /// fixed world size and the theme's text ink. The words are centred in its
    /// box, so they sit on the arrow rather than beside it
    /// (`toile-connectors`).
    pub fn open_label(id: Id<Connector>, text: &str, palette: &Palette) -> Self {
        let font = ElementStyle::default().font;
        let style = TextEditorStyle {
            weight: font.weight,
            italic: font.italic,
            family: font.face().clone(),
            base_size: super::label::LABEL_FONT_SIZE,
            color: palette.cell_text,
            underline: ambre_core::Underline::Plain,
            strikethrough: ambre_core::Strikethrough::Plain,
            line_height: ambre_canvas::LineHeight::Metrics,
        };
        let mut core = TextEditor::new(text, style);
        core.set_alignment(Alignment::Center);
        Self {
            target: EditTarget::ConnectorLabel(id),
            core,
            text: BodyEdit::open(text.into()),
            dressed: None,
            steps: Vec::new(),
        }
    }

    /// Open the editor on a frame's title (`TOILE-261`). `base_size` is world
    /// units and the paint applies the zoom, so the caller hands the size the
    /// band reads at the current camera.
    pub fn open_frame_title(
        id: Id<Element>,
        title: &str,
        base_size: ambre_core::Px<ambre_core::Doc>,
        palette: &Palette,
    ) -> Self {
        let font = ElementStyle::default().font;
        let style = TextEditorStyle {
            weight: font.weight,
            italic: font.italic,
            family: font.face().clone(),
            base_size,
            color: palette.cell_text,
            underline: ambre_core::Underline::Plain,
            strikethrough: ambre_core::Strikethrough::Plain,
            line_height: ambre_canvas::LineHeight::Metrics,
        };
        Self {
            target: EditTarget::FrameTitle(id),
            core: TextEditor::new(title, style),
            text: BodyEdit::open(title.into()),
            dressed: None,
            steps: Vec::new(),
        }
    }

    /// What is currently under edit.
    pub fn target(&self) -> &EditTarget {
        &self.target
    }

    /// The pinned style the editor applies, for tests.
    pub fn style(&self) -> &TextEditorStyle {
        self.core.style()
    }

    /// Pin the body size the board would draw the buffer at (`TOILE-UI-449`).
    /// A note with an automatic size shrinks as its body grows, so the size
    /// under edit follows the buffer, frame by frame. Applied at the next
    /// [`flush`](Self::flush), which the caller runs again on `Changed`.
    pub fn pin_base_size(&mut self, size: Px<ambre_core::Doc>) -> Repin {
        if self.core.style().base_size == size {
            return Repin::Same;
        }
        self.core.set_base_size(size);
        Repin::Changed
    }

    /// The body as it stands, IME preedit excluded.
    pub fn body(&self) -> &Body {
        self.text.body()
    }

    /// What the controls show for the letters selected, or for the next one
    /// typed (`TOILE-UI-513`). `shown` is the element under edit as the board
    /// holds it. `None` for a caption and a title, which carry no look.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn style_model(&self, shown: &DisplayElement) -> Option<StyleModel> {
        let (host, style) = self.dressed.as_ref()?;
        let (fold, mut text) = self.text.shown(self.held(), *host, style);
        // The place is a field of the element, so a control writes it at once.
        let (_, height) = host.seat();
        text.place = Reading::Uniform(shown.style.place.unwrap_or(height));
        Some(StyleModel {
            base: fold.base?,
            mixed: fold.mixed,
            on: Styled::Letters(shown.id.clone()),
            placement: None,
            lone: Some(Lone {
                kind: shown.kind,
                text: String::new(),
            }),
            kinds: vec![shown.kind],
            drawn_size: ambre_core::FontSize::from_px(self.core.style().base_size),
            text: Some(text),
            wire: None,
            marks: super::marks::Marks::default(),
            locks: super::menu::LockMix::default(),
            layout: None,
            chart: None,
            combines: super::combine::Combinable::No,
        })
    }

    /// Whether the caret stands in an item of a list, so `Tab` moves its
    /// level (`TOILE-UI-507`).
    pub fn in_list(&self) -> bool {
        self.text.in_list(self.held())
    }

    /// The letters selected, or the empty span of the caret.
    fn held(&self) -> Span<Char> {
        let text = self.core.text();
        match (self.core.selection(), self.core.caret()) {
            (Some(bytes), _) => ambre_core::byte_span_to_chars(&text, bytes),
            (None, Some(at)) => {
                let at = ambre_core::byte_to_char(&text, at);
                Span::new(at, at)
            }
            (None, None) => Span::default(),
        }
    }

    /// Inner padding in screen pixels at the given zoom: the walk's board-unit
    /// `inset` under the camera, which a note widens (`TOILE-UI-457`). The editor
    /// lays out in screen pixels, so its caret keeps one width at every zoom,
    /// and lands where the walk's body does.
    pub fn pad(
        zoom: ambre_core::Scale<ambre_core::Board, ambre_core::View>,
        inset: ambre_core::Px<ambre_core::Board>,
    ) -> ambre_core::Px<ambre_core::Surface> {
        super::viewport::ViewportTransform::to_surface(inset, zoom)
    }

    /// Record an action to apply at the next paint-time flush.
    pub fn push(&mut self, intent: EditIntent) {
        self.steps.push(Step::Letters(intent));
    }

    /// Record a change of the look of the selection, or of the next letter
    /// typed, to apply at the next paint-time flush (`TOILE-UI-065`).
    pub fn format(&mut self, edit: TextEdit) {
        self.steps.push(Step::Look(edit));
    }

    /// Record a press on the switch of `change`. The flush decides whether it
    /// goes on or off, after each step before it (`TOILE-UI-608`).
    pub(super) fn switch(&mut self, change: TextEdit) {
        self.steps.push(Step::Switch(change));
    }

    /// Paste a text with its looks over the selection (`TOILE-UI-509`).
    pub(super) fn paste(&mut self, body: Body) {
        self.steps.push(Step::Paste(body));
    }

    /// Paste a plain text whose looks come later, under `token`
    /// (`TOILE-UI-510`).
    pub(super) fn paste_plain(&mut self, text: String, token: Token<TextPaste>) {
        self.steps.push(Step::PlainPaste(text, token));
    }

    /// Give the paste of `token` its looks.
    pub(super) fn pasted_looks(&mut self, token: Token<TextPaste>, body: Body) {
        self.steps.push(Step::PastedLooks(token, body));
    }

    /// The selected text with its looks, `None` when nothing is selected. A
    /// caption and a title hold no look, so they answer none either.
    pub(super) fn selected_body(&self) -> Option<Body> {
        self.dressed.as_ref()?;
        self.core.selection()?;
        Some(self.text.body().slice(self.held()))
    }

    /// The committed body, or `None` when it is unchanged from open (no-op
    /// commit). IME preedit is excluded. Requires no font context.
    pub fn committed(&self) -> Option<Body> {
        self.text.committed()
    }

    /// The body the editor opened on, which a body commit names as its base
    /// (`TOILE-UI-381`).
    pub fn opened(&self) -> &Body {
        self.text.opened()
    }

    /// The currently selected text, or `None` when the selection is collapsed
    /// (or an IME composition is active). Font-free: safe inside a native
    /// clipboard `copy` / `cut` event.
    pub fn selected_text(&self) -> Option<String> {
        self.core.selected_text()
    }

    /// Push the pinned style + geometry onto the editor for this paint, then
    /// apply every queued intent. Must run before rendering. `wrap_w` is the wrap
    /// width in screen pixels; `zoom` bakes into the font size.
    pub fn flush(
        &mut self,
        font_cx: &mut FontContext,
        wrap_w: Px<View>,
        zoom: ambre_core::Scale<ambre_core::Board, ambre_core::View>,
    ) {
        let zoom = zoom.text_zoom();
        for step in std::mem::take(&mut self.steps) {
            match step {
                Step::Letters(intent) => self.apply(font_cx, intent, wrap_w, zoom),
                Step::Look(edit) => {
                    let held = self.held();
                    if let Some((_, style)) = &self.dressed {
                        self.text.format(held, &edit, &style.font);
                    }
                }
                Step::Switch(change) => {
                    let held = self.held();
                    if let Some((host, style)) = &self.dressed {
                        let (fold, shown) = self.text.shown(held, *host, style);
                        let edit = super::text_press::press_over(&fold, Some(&shown), &change);
                        self.text.format(held, &edit, &style.font);
                    }
                }
                Step::Paste(body) => {
                    let at = self.held().start;
                    let text = body.text().to_owned();
                    self.apply(font_cx, EditIntent::Insert(text), wrap_w, zoom);
                    self.land(at, &body);
                }
                Step::PlainPaste(text, token) => {
                    let span = Span::<Char>::from_len(self.held().start, char_len(&text));
                    self.apply(font_cx, EditIntent::Insert(text), wrap_w, zoom);
                    self.text.await_looks(token, span);
                }
                Step::PastedLooks(token, body) => {
                    let Some(span) = self.text.awaited(token) else {
                        continue;
                    };
                    // The mirror of a word processor spells its bullets out,
                    // so its letters are not those of the formatted half. They
                    // are replaced while the caret still stands after them.
                    if self.caret() == Some(span.end) && !body.text().is_empty() {
                        let bytes = ambre_core::char_span_to_bytes(&self.core.text(), span);
                        let replace = EditIntent::Replace {
                            start: bytes.start,
                            end: bytes.end,
                            text: body.text().to_owned(),
                        };
                        self.apply(font_cx, replace, wrap_w, zoom);
                    }
                    self.land(span.start, &body);
                }
            }
        }
        self.core.flush(font_cx, wrap_w, zoom);
        self.dress(font_cx);
    }

    /// Give the letters pasted at `at` their looks.
    fn land(&mut self, at: Pos<Char>, body: &Body) {
        if let Some((_, style)) = &self.dressed {
            self.text.land(at, body, &style.font);
        }
    }

    /// Apply one action on the letters, and move the looks with them.
    fn apply(
        &mut self,
        font_cx: &mut FontContext,
        intent: EditIntent,
        wrap_w: Px<View>,
        zoom: ambre_core::Scale<ambre_core::Doc, View>,
    ) {
        // A geometry read needs the lines the last frame drew.
        self.dress(font_cx);
        let key = match intent {
            EditIntent::Newline => Some(ItemKey::Enter),
            EditIntent::Backspace
            | EditIntent::EraseWord(StepDirection::Backward)
            | EditIntent::EraseLine => Some(ItemKey::Backspace),
            _ => None,
        };
        if let Some(key) = key {
            let caret = self.caret();
            if self.text.leaves_item(caret, key) {
                return;
            }
        }
        self.core.push(intent);
        self.core.flush(font_cx, wrap_w, zoom);
        let followed = self.text.follow(&self.core.text(), self.caret());
        if let (Followed::Marker(typed), true) = (followed, self.dressed.is_some()) {
            let bytes = ambre_core::char_span_to_bytes(&self.core.text(), typed);
            self.core.push(EditIntent::Replace {
                start: bytes.start,
                end: bytes.end,
                text: String::new(),
            });
            self.core.flush(font_cx, wrap_w, zoom);
            self.text.follow(&self.core.text(), self.caret());
        }
    }

    /// The letter the caret stands before, `None` under a selection or a
    /// composition.
    fn caret(&self) -> Option<Pos<Char>> {
        let at = self.core.caret()?;
        Some(ambre_core::byte_to_char(&self.core.text(), at))
    }

    /// Pin the looks of the body on the letters of the buffer, as the board
    /// draws them (`TOILE-UI-501`).
    fn dress(&mut self, font_cx: &mut FontContext) {
        let Some((host, style)) = &self.dressed else {
            return;
        };
        let size = self.core.style().base_size;
        let composed = self.composed();
        let body = composed.as_ref().unwrap_or(self.text.body());
        let shapes = super::walk::body_spans(*host, body, style, size);
        if shapes.is_empty() && self.core.spans().is_empty() {
            return;
        }
        let spans: Vec<TextSpan> = shapes
            .into_iter()
            .map(|shape| TextSpan {
                range: shape.range,
                weight: shape.weight,
                italic: shape.italic,
                family: shape.family,
                color: shape.ink.map(|ink| ink_color(ink, style.opacity)),
                underline: shape.underline,
                strikethrough: shape.strikethrough,
                background: None,
                indent: Px::new(f32::from(shape.indent.get())),
                size: shape.size.map(ambre_canvas::from_hundredths),
                align: shape.align,
            })
            .collect();
        // Each run states its slant, so the pinned one steps back.
        self.core.set_slant(if spans.is_empty() {
            style.font.italic
        } else {
            ambre_core::Slant::Upright
        });
        self.core.set_spans(font_cx, spans);
    }

    /// The body with the letters a composition shows, `None` while nothing is
    /// composed.
    pub(super) fn composed(&self) -> Option<Body> {
        let bytes = self.core.composition()?;
        let text = self.core.composed_text();
        let preedit = text.get(bytes.to_usize_range())?;
        Some(
            self.text
                .composed(ambre_core::byte_to_char(text, bytes.start), preedit),
        )
    }

    /// The markers of the lists under edit, beside the lines as they are laid
    /// out. Call after [`flush`](Self::flush).
    pub(super) fn markers(&self) -> Vec<super::walk::PlacedMarker> {
        let (Some(_), Some(layout)) = (&self.dressed, self.core.layout()) else {
            return Vec::new();
        };
        let composed = self.composed();
        super::walk::placed_markers(composed.as_ref().unwrap_or(self.text.body()), layout)
    }

    /// The host and the style the body under edit is drawn in, `None` for a
    /// caption and a title.
    pub(super) fn dressed(&self) -> Option<&(TextHost, ElementStyle)> {
        self.dressed.as_ref()
    }

    /// The height of the laid-out body in screen pixels, or `None` before the
    /// first [`flush`](Self::flush). A label centred down its box reads it to
    /// drop its origin as the board drops the committed one (`TOILE-UI-443`).
    pub fn layout_height(&self) -> Option<Px<View>> {
        self.core.layout_height()
    }

    /// The caret rectangle in local editor coordinates, for the transparent
    /// textarea pipe / IME anchor. Call after [`flush`](Self::flush).
    pub fn caret_local(&mut self) -> Option<BoundingBox> {
        self.core.caret_local()
    }

    /// Draw the selection band, glyphs and caret over the element (screen space).
    /// `origin` is the element's top-left screen corner + padding; the editor's
    /// local coordinates are offset by it. `caret` gates the blinking caret
    /// bar (the caller toggles it on a timer,). Call after [`flush`](Self::flush).
    pub fn render<S: DrawSurface>(
        &mut self,
        surface: &mut S,
        origin: Point,
        palette: &Palette,
        caret: ambre_canvas::Caret,
    ) {
        self.core.render(surface, origin, palette.selection, caret);
    }
}

/// A text colour to a `Color`, pre-multiplying the element `opacity` into the
/// alpha channel (`TOILE-UI-186`), as the committed pass does.
fn ink_color(v: Rgba, opacity: ambre_core::Bounded<ambre_core::Opacity>) -> Color {
    super::walk::style_color(v, opacity)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "edit_tests.rs"]
mod tests;
