// ambre-toile/src/ui/style.rs
// ============================================================================
// Command surface for the Toile style / property inspector
// (`toile-styles`). The host-visible half is the pure model the canvas view
// publishes to the DOM inspector. That model is the selection's common
// `ElementStyle`, plus a per-field "mixed" mask flagging attributes that differ
// across the selection.
//
// Kept in the always-compiled `ui` module (not the wasm-only `chrome`) so it is
// host-unit-tested, exactly like `ui::menu`, `ui::palette` and `ui::find`.
// The wasm-only Leptos component that renders it (`chrome::StyleInspector`)
// consumes this model and writes back one field at a time through the view.
//
// Selection is UI-only state living in `ToileView` (`toile-selection`), and the
// DOM inspector cannot read it. So the view derives this model from its
// selection x its last `DisplayViewport` and pushes it, mirroring how it
// publishes the context-menu `CtxScope` (`ui::menu`). The inspector shows `base`
// and writes the one field the user changed (`CHROME-688`).
// ============================================================================

use crate::message::{
    DisplayElement, DisplayNode, DisplayViewport, ElementStyle, LookEdit, TextEdit,
};
use ambre_core::id::{Connector, Element, Id};

use super::panel::PanelEdit;
use super::text_shown::{StyleFold, TextShown};
use super::walk::TextHost;

/// Which style attributes differ across the current selection. A set flag means
/// the inspector shows a mixed-state indicator for that field rather than a value.
/// Editing the field writes it to every selected element. Only the fields the inspector exposes are tracked.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct MixedFlags {
    pub fill: Mix,
    pub stroke: Mix,
    pub stroke_w: Mix,
    pub opacity: Mix,
    pub text_color: Mix,
    pub font_family: Mix,
    pub font_size: Mix,
    pub bold: Mix,
    pub italic: Mix,
    pub underline: Mix,
    pub strikethrough: Mix,
    pub corner: Mix,
}

impl MixedFlags {
    /// Raise the flag of each field in which `s` differs from `base`.
    pub(super) fn differ(&mut self, base: &ElementStyle, s: &ElementStyle) {
        let mixed = self;
        mixed.fill |= Mix::when(s.fill != base.fill);
        mixed.stroke |= Mix::when(s.stroke != base.stroke);
        mixed.stroke_w |= Mix::when(s.stroke_w != base.stroke_w);
        mixed.opacity |= Mix::when(s.opacity != base.opacity);
        mixed.text_color |= Mix::when(s.text_color != base.text_color);
        mixed.font_family |= Mix::when(s.font.family != base.font.family);
        mixed.font_size |= Mix::when(s.font.size != base.font.size);
        mixed.bold |= Mix::when(s.font.weight.is_bold() != base.font.weight.is_bold());
        mixed.italic |= Mix::when(s.font.italic != base.font.italic);
        mixed.underline |= Mix::when(s.font.underline != base.font.underline);
        mixed.strikethrough |= Mix::when(s.font.strikethrough != base.font.strikethrough);
        mixed.corner |= Mix::when(s.corner != base.corner);
    }

    /// True when at least one tracked field differs across the selection.
    pub fn any(self) -> bool {
        (self.fill
            | self.stroke
            | self.stroke_w
            | self.opacity
            | self.text_color
            | self.font_family
            | self.font_size
            | self.bold
            | self.italic
            | self.underline
            | self.strikethrough
            | self.corner)
            .is_mixed()
    }
}

/// Whether one style field agrees across the selection, or differs.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mix {
    /// Every selected element holds the same value.
    #[default]
    Uniform,
    /// Two selected elements hold different values.
    Mixed,
}

impl Mix {
    /// `Mixed` when the field `differs` between two selected elements.
    pub fn when(differs: bool) -> Self {
        if differs { Self::Mixed } else { Self::Uniform }
    }

    /// True for `Mixed`.
    pub fn is_mixed(self) -> bool {
        self == Self::Mixed
    }
}

/// A field is mixed across a selection when it is mixed across either part.
impl std::ops::BitOr for Mix {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        if self.is_mixed() { self } else { other }
    }
}

impl std::ops::BitOrAssign for Mix {
    fn bitor_assign(&mut self, other: Self) {
        *self = *self | other;
    }
}

/// The inspector's view model for the current selection (`toile-styles`). `base`
/// is a representative full style, the first selected element's. It is the
/// value the inspector shows where the fields agree, and no write carries it
/// (`CHROME-688`). `mixed` marks the diverging fields.
/// Published only for a non-empty selection (`None` otherwise).
#[derive(Clone, PartialEq, Debug)]
pub struct StyleModel {
    pub base: ElementStyle,
    pub mixed: MixedFlags,
    /// What the controls write to, which picks the sections of the context
    /// panel: a shape's, a text's or a connector's.
    pub on: Styled,
    /// The box and the rotation of a lone shape the user can move, which the
    /// position section edits (`CHROME-247`). `None` for a selection of
    /// several, a group, a locked element and an arrow.
    pub placement: Option<super::panel::Placement>,
    /// The kind and the text of a selection of one element, which the head
    /// of the panel names (`CHROME-333`). `None` for a selection of several
    /// and an arrow.
    pub lone: Option<super::panel::Lone>,
    /// The kind of each selected element, in the order of the selection,
    /// which the head of the panel names for two elements or more
    /// (`CHROME-435`). Empty for an arrow.
    pub kinds: Vec<crate::message::ElementKind>,
    /// The size the selection draws its text at, in points, which the font
    /// field shows when the size is automatic (`TOILE-UI-397`). `None` when
    /// two elements draw at different sizes, or none carries text.
    pub drawn_size: Option<ambre_core::FontSize>,
    /// What the paragraphs of the selection show (`TOILE-UI-513`). `None`
    /// when no selected element holds a text.
    pub text: Option<TextShown>,
    /// The lines of the selected arrows (`TOILE-UI-559`). `None` for elements.
    pub wire: Option<super::arrow::WireLook>,
    /// The link and the reactions of the selected elements (`TOILE-UI-563`).
    pub marks: super::marks::Marks,
    /// The lock states the selection holds. A locked element opens no text and
    /// takes no link (`TOILE-UI-564`).
    pub locks: super::menu::LockMix,
    /// The one selected frame and its rule (`TOILE-UI-572`). `None` for any
    /// other selection, and for a locked frame.
    pub layout: Option<super::layout::FrameLayout>,
    /// The one selected chart (`TOILE-UI-609`). `None` for any other
    /// selection, and for a locked chart.
    pub chart: Option<super::chart_panel::ShownChart>,
    /// The selection holds two shapes to combine (`TOILE-UI-573`).
    pub combines: super::combine::Combinable,
}

impl StyleModel {
    /// A write of the one field `edit` of the look, to what this model shows
    /// (`TOILE-UI-540`).
    #[must_use]
    pub fn look(&self, edit: LookEdit) -> PanelEdit {
        PanelEdit::Look(self.on.clone(), vec![edit])
    }

    /// As [`look`](Self::look), for the look of the text.
    #[must_use]
    pub fn text_look(&self, edit: TextEdit) -> PanelEdit {
        PanelEdit::Text(self.on.clone(), edit)
    }

    /// As [`text_look`](Self::text_look), for a press on the switch of `change`.
    #[must_use]
    pub fn text_switch(&self, change: TextEdit) -> PanelEdit {
        PanelEdit::Switch(self.on.clone(), change)
    }

    /// Show the look of the `texts` that the selected groups hold beside the
    /// texts selected (`TOILE-UI-589`). A group has no letter of its own, so
    /// its own style says nothing.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn hold_texts(&mut self, texts: &[DisplayElement]) {
        let mut fold = StyleFold::default();
        if self.text.is_some() {
            fold.base = Some(self.base.clone());
            fold.mixed = self.mixed;
        }
        for e in texts {
            fold.add_body(&e.style, e.geom.body());
            self.text = [self.text.take(), text_of(e)]
                .into_iter()
                .flatten()
                .reduce(TextShown::joined);
        }
        let Some(base) = fold.base.filter(|_| !texts.is_empty()) else {
            return;
        };
        (self.base.font, self.base.text_color) = (base.font, base.text_color);
        self.mixed = MixedFlags {
            fill: self.mixed.fill,
            stroke: self.mixed.stroke,
            stroke_w: self.mixed.stroke_w,
            opacity: self.mixed.opacity,
            corner: self.mixed.corner,
            ..fold.mixed
        };
    }
}

/// What the panel styles. In a selection of both kinds it styles the elements
/// alone (`TOILE-UI-525`). A write names it, so a selection that changes after
/// the press takes nothing (`TOILE-UI-540`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Styled {
    /// One or more elements.
    Elements(Vec<Id<Element>>),
    /// The letters selected in the text of one element under edit.
    Letters(Id<Element>),
    /// One or more arrows, and no element.
    Arrows(Vec<Id<Connector>>),
}

/// The inspector's model for selected arrows: the style they share, read off
/// the culled display (`toile-connectors`).
pub fn arrow_style_scope(ids: &[Id<Connector>], display: &DisplayViewport) -> Option<StyleModel> {
    let mut fold = StyleFold::default();
    for node in &display.nodes {
        if let DisplayNode::Connector(c) = node
            && ids.contains(&c.id)
        {
            fold.add(std::borrow::Cow::Borrowed(&c.style));
        }
    }
    Some(StyleModel {
        base: fold.base?,
        mixed: fold.mixed,
        on: Styled::Arrows(ids.to_vec()),
        placement: None,
        lone: None,
        kinds: Vec::new(),
        drawn_size: None,
        text: None,
        wire: super::arrow::WireLook::of(ids, display),
        marks: super::marks::Marks::default(),
        locks: super::menu::LockMix::Empty,
        layout: None,
        chart: None,
        combines: super::combine::Combinable::No,
    })
}

/// Derive the inspector model from the UI selection, or `None` when nothing
/// selectable is in the selection. Pure.
pub fn style_scope_for(
    selection: &[Id<Element>],
    selected: &[DisplayElement],
) -> Option<StyleModel> {
    // Each selected id that resolves, in selection order. `selected` is the
    // whole selection's data from Logic, off-screen included (`TOILE-UI-070`).
    let found = || {
        selection
            .iter()
            .filter_map(|id| selected.iter().find(|e| &e.id == id))
    };
    // The first one seeds the base, and each later one raises the flag of a
    // field it differs in. A text counts run by run (`TOILE-UI-513`).
    let mut fold = StyleFold::default();
    for e in found() {
        fold.add_body(&e.style, e.geom.body());
    }
    // No element resolved: the inspector stays hidden.
    let base = fold.base?;
    let mixed = fold.mixed;
    let text = found().filter_map(text_of).reduce(TextShown::joined);

    Some(StyleModel {
        base,
        mixed,
        on: Styled::Elements(selection.to_vec()),
        placement: placement_of(selection, selected),
        lone: lone_of(selection, selected),
        kinds: found().map(|e| e.kind).collect(),
        drawn_size: drawn_size_of(selection, selected),
        text,
        wire: None,
        marks: super::marks::Marks::default(),
        locks: found().fold(super::menu::LockMix::Empty, |mix, e| mix.with(e.locked)),
        layout: super::layout::FrameLayout::of(selection, selected),
        chart: super::chart_panel::ShownChart::of(selection, selected),
        combines: super::combine::Combinable::of(selection, selected),
    })
}

/// What the paragraphs of `element` show, `None` for one with no text.
fn text_of(element: &DisplayElement) -> Option<TextShown> {
    let host = TextHost::of(element.kind)?;
    Some(TextShown::of(host, &element.style, element.geom.body()?))
}

/// The size in points every selected element with a body draws it at, or
/// `None` when two differ or none has a body. An automatic size is the one
/// its box gives it, before a note body shrinks to fit (`TOILE-UI-397`).
fn drawn_size_of(
    selection: &[Id<Element>],
    selected: &[DisplayElement],
) -> Option<ambre_core::FontSize> {
    let mut sizes = selection.iter().filter_map(|id| {
        let e = selected.iter().find(|e| &e.id == id)?;
        let host = super::walk::TextHost::of(e.kind)?;
        ambre_core::FontSize::from_px(super::walk::sticky_or_style_font_size(
            host, &e.style, e.bounds,
        ))
    });
    let first = sizes.next()?;
    sizes.all(|s| s == first).then_some(first)
}

/// The kind and the text of the lone selected element, locked or not.
fn lone_of(selection: &[Id<Element>], selected: &[DisplayElement]) -> Option<super::panel::Lone> {
    let [only] = selection else {
        return None;
    };
    let e = selected.iter().find(|e| &e.id == only)?;
    // A note's or a text's body, a shape's label (`TOILE-309`), or a
    // frame's title.
    let text = match &e.geom {
        crate::message::DisplayGeom::Frame(t) => t.trim().to_owned(),
        geom => geom
            .body()
            .map(|body| body.text().trim())
            .unwrap_or_default()
            .to_owned(),
    };
    Some(super::panel::Lone { kind: e.kind, text })
}

/// The box and the rotation of the lone selected shape, when the user can
/// move it. A group takes its box from its members, and a locked element
/// refuses the write (`TOILE-150`, `TOILE-234`), so neither has one.
fn placement_of(
    selection: &[Id<Element>],
    selected: &[DisplayElement],
) -> Option<super::panel::Placement> {
    let [only] = selection else {
        return None;
    };
    let e = selected.iter().find(|e| &e.id == only)?;
    let movable = e.locked == crate::message::LockState::Unlocked
        && !matches!(e.geom, crate::message::DisplayGeom::Group);
    movable.then(|| {
        let c = e.transform.as_coeffs();
        super::panel::Placement {
            id: e.id.clone(),
            frame: e.bounds,
            rotation: ambre_core::Radians::new(c[1].atan2(c[0])),
            placed_by: e.placed_by,
        }
    })
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "style_tests.rs"]
mod tests;
