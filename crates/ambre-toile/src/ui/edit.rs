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

use crate::message::{DisplayElement, ElementStyle};
use ambre_canvas::{Palette, TextEditor, TextEditorStyle};
use ambre_core::id::{Connector, Element, Id};
use ambre_core::{Px, Rgba, View};
use ambre_draw::{Alignment, BoundingBox, Color, DrawSurface, FontContext, Point};

// Re-export the shared intent type so the view keeps its `super::edit::EditIntent`
// import path (the enum lives in the shared core now).
pub use ambre_canvas::EditIntent;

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
}

impl InlineEditor {
    /// Open an editor on `elem`, seeded with its current body `text`. A `Sticky`
    /// host switches to the sticky presentation, and a `Shape` host centres the
    /// label. The body then uses the fixed readable
    /// ink: its `fill` is the card colour, not the text. The font size tracks the
    /// note size, matching the static render (`render.rs`).
    pub fn open(elem: &DisplayElement, text: &str, palette: &Palette, host: TextHost) -> Self {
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
        let mut core = TextEditor::new(text, style);
        // A label is centred across its box as the board draws it, so entering
        // edit does not move it (`TOILE-UI-443`).
        core.set_alignment(host.alignment());
        Self {
            target: EditTarget::Element(elem.id.clone()),
            core,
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

    /// The buffer as it stands, IME preedit excluded.
    pub fn text(&self) -> String {
        self.core.text()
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
        self.core.push(intent);
    }

    /// The committed body, or `None` when it is unchanged from open (no-op
    /// commit). IME preedit is excluded. Requires no font context.
    pub fn committed_text(&self) -> Option<String> {
        self.core.committed_text()
    }

    /// The body the editor opened on, which a body commit names as its base
    /// (`TOILE-UI-381`).
    pub fn opened_text(&self) -> &str {
        self.core.initial_text()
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
        self.core.flush(font_cx, wrap_w, zoom.text_zoom());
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
