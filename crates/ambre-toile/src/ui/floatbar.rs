// ambre-toile/src/ui/floatbar.rs
// ============================================================================
// Command surface + placement for the content-anchored floating selection toolbar
// (`toile-styles`). The host-visible half: the pure model the canvas view publishes
// to the DOM bar each frame. That is the bar's screen anchor plus the applicability
// flags that gate its buttons. The anchor is recomputed from the
// `ViewportTransform`, so it follows the selection as the board pans / zooms.
//
// Kept in the always-compiled `ui` module (not the wasm-only `chrome`) so the
// geometry + flags are host-unit-tested, exactly like `ui::menu`, `ui::style` and
// `ui::status`. The wasm-only Leptos component that renders it
// (`chrome::SelectionToolbar`) consumes this model. Its command buttons route
// through the shared `on_command` path with `ui::menu` `StaticKey<Commands>`s. So the bar is
// a strict subset of the context menu and the two never diverge (`toile-menus`).
//
// The bar's transient hiding is decided by the view at publish time (`None` ==
// hidden), not here. It hides during a move/resize/rotate gesture, a pan, an open
// inline editor, or an empty selection. This module only turns a resolved, visible
// selection into an anchored [`FloatBar`].
// ============================================================================

use crate::message::{
    DisplayElement, ElementKind, ElementStyle, Elements, FontFamily, FontSizeChoice,
};
use ambre_core::id::{Element, Id};
use ambre_core::{Count, Css, Px, Rgba, StoredBoard, View};
use ambre_draw::{Point, Rect};

use super::menu::{GroupHeld, LockMix};
use super::style::{Mix, MixedFlags};
use super::viewport::ViewportTransform;

/// The floating selection toolbar's published model (`toile-styles`): `at` is
/// the client CSS-pixel position of the selection's top-edge midpoint. The
/// bar is `position: fixed` there and lifted above the selection with a CSS gap
/// ("air", like Miro). The flags gate the applicable buttons, mirroring the
/// context-menu scope (`ui::menu::CtxScope`). `fill` is the selection's common
/// fill for the quick-colour swatch (`None` when unset or mixed). `mixed` marks
/// every field the bar edits that differs across the selection (`TOILE-UI-164`).
/// Published only for a resolved, visible selection (`None` == hidden).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FloatBar {
    /// The selection's top-edge midpoint on the page.
    pub at: ambre_core::Point<Px<Css>>,
    /// Number of selected elements. Two or more -> Group applies.
    pub count: Count<Elements>,
    /// A selected element is a group node -> Ungroup applies.
    pub groups: GroupHeld,
    /// The lock states the selection holds: Unlock applies to a locked one,
    /// Lock to an unlocked one.
    pub locks: LockMix,
    /// The selection's common fill (`ElementStyle` RGBA), or `None` when unset or
    /// diverging across the selection -- the quick-colour swatch seed.
    pub fill: Option<Rgba>,
    /// The fields the bar edits that differ across the selection. A set flag
    /// means the bar shows a mixed state for that control, not a value.
    pub mixed: MixedFlags,
}

impl FloatBar {
    /// At least two elements selected -> Group applies.
    pub fn multi(&self) -> bool {
        self.count >= Count::<Elements>::new(2)
    }
}

/// A single-field style edit the floating bar emits back (`toile-styles`). Unlike the
/// inspector's `restyle`, which carries a whole `ElementStyle` built on an accumulating
/// working copy, each bar control emits exactly ONE changed field. The view re-derives
/// the selection's common style LIVE at apply time and sets only that field. Successive
/// quick edits then never clobber one another (a stale working copy hazard). The view
/// folds the result into a whole-register `RestyleElements` over the live selection
/// (`TOILE-018`), attaching the ids the DOM bar cannot name.
///
/// Colours are `Option<Rgba>` (`None` == unset / no fill). The font
/// family is `None` for the picker's "Default" reset, which names no family.
#[derive(Clone, PartialEq, Debug)]
pub enum StyleEdit {
    /// Fill colour (`None` == no fill).
    Fill(Option<Rgba>),
    /// Stroke colour (`None` == no stroke). The panel alone emits it.
    Stroke(Option<Rgba>),
    /// Stroke width in world px, floored at zero. The panel alone emits it.
    StrokeWidth(Px<StoredBoard>),
    /// Opacity. The panel alone emits it.
    Opacity(ambre_core::Bounded<ambre_core::Opacity>),
    /// Text (foreground ink) colour (`None` == the kind default ink).
    TextColor(Option<Rgba>),
    /// Font family. The picker's "Default" reset is `None`, so the element
    /// names no family and draws in the default face.
    Font(Option<FontFamily>),
    /// Font size, or automatic: a note's body then tracks its card.
    Size(FontSizeChoice),
    /// Bold toggle (maps to `font.weight` 700 / 400).
    Bold(ambre_core::Weight),
    /// Italic toggle.
    Italic(ambre_core::Slant),
    /// Underline toggle.
    Underline(ambre_core::Underline),
    /// Strikethrough toggle.
    Strikethrough(ambre_core::Strikethrough),
    /// The corner radius of a rectangle or a sticky, floored at zero. The
    /// panel alone emits it (`CHROME-335`).
    Corner(Px<StoredBoard>),
}

impl StyleEdit {
    /// Overwrite exactly the one field this edit carries, leaving every other
    /// attribute of `style` untouched. The view calls this on the selection's
    /// freshly-derived common style so back-to-back bar edits never clobber one
    /// another. The inspector applies it to its working copy for the same reason
    /// (`TOILE-UI-172`). Kept in the always-compiled `ui` module so it is
    /// host-tested: both callers are wasm-only.
    pub fn apply_to(self, style: &mut ElementStyle) {
        match self {
            StyleEdit::Fill(c) => style.fill = c,
            StyleEdit::Stroke(c) => style.stroke = c,
            StyleEdit::StrokeWidth(w) => style.stroke_w = w.max(Px::<StoredBoard>::ZERO),
            StyleEdit::Opacity(o) => style.opacity = o,
            StyleEdit::TextColor(c) => style.text_color = c,
            StyleEdit::Font(f) => style.font.family = f,
            // The choice holds no negative size, so none reaches the style
            // (`TOILE-UI-180`).
            StyleEdit::Size(s) => style.font.size = s,
            StyleEdit::Bold(b) => {
                style.font.weight = ambre_core::Bounded::<ambre_core::FontWeight>::of(b)
            }
            StyleEdit::Italic(i) => style.font.italic = i,
            StyleEdit::Underline(u) => style.font.underline = u,
            StyleEdit::Strikethrough(s) => style.font.strikethrough = s,
            StyleEdit::Corner(r) => style.corner = r.max(Px::<StoredBoard>::ZERO),
        }
    }
}

/// The client CSS-pixel anchor for the bar: the selection's top-edge midpoint.
/// It is mapped through the camera into screen pixels, which are CSS pixels
/// (`CANVAS-032`). A final shift by the canvas's client offset lands the
/// `position: fixed` bar in viewport coordinates. Pure; `canvas_origin` is the
/// page's corner in host tests.
pub fn top_center_anchor(
    world_bounds: Rect,
    cam: &ViewportTransform,
    canvas_origin: ambre_core::Point<Px<Css>>,
) -> ambre_core::Point<Px<Css>> {
    let mid_top = Point::new((world_bounds.x0 + world_bounds.x1) / 2.0, world_bounds.y0);
    let screen = cam.world_to_screen() * mid_top;
    ambre_core::Point::new(
        Px::<View>::new(screen.x as f32),
        Px::<View>::new(screen.y as f32),
    )
    .on_page(canvas_origin)
}

/// Build the floating-bar model from the UI selection and the culled viewport, or
/// `None` when nothing selectable resolves (the bar hides). Pure: reads only the
/// `DisplayViewport`, the selection ids and the camera. The union of the selected
/// elements' bounds anchors the bar. The per-element kind / lock state set the
/// button flags, and the common fill seeds the quick-colour swatch. Connectors are
/// not addressed by the bar, so only `DisplayElement`s contribute.
pub fn build_floatbar(
    selection: &[Id<Element>],
    selected: &[DisplayElement],
    cam: &ViewportTransform,
    canvas_origin: ambre_core::Point<Px<Css>>,
) -> Option<FloatBar> {
    if selection.is_empty() {
        return None;
    }

    let mut union: Option<Rect> = None;
    let mut count = Count::<Elements>::ZERO;
    let mut groups = GroupHeld::NoGroup;
    let mut locks = LockMix::Empty;
    // The bar's own fold: a base style plus one difference flag per field it
    // edits (`TOILE-UI-164`).
    let mut base: Option<&ElementStyle> = None;
    let mut mixed = MixedFlags::default();

    for id in selection {
        let Some(e) = find_element(selected, id) else {
            continue;
        };
        count = count.incremented();
        if e.kind == ElementKind::Group {
            groups = GroupHeld::Group;
        }
        locks = locks.with(e.locked);
        union = Some(match union {
            Some(u) => u.union(e.bounds),
            None => e.bounds,
        });
        let s = &e.style;
        match base {
            None => base = Some(s),
            Some(b) => {
                mixed.fill |= Mix::when(s.fill != b.fill);
                mixed.stroke |= Mix::when(s.stroke != b.stroke);
                mixed.text_color |= Mix::when(s.text_color != b.text_color);
                mixed.font_family |= Mix::when(s.font.family != b.font.family);
                mixed.font_size |= Mix::when(s.font.size != b.font.size);
                mixed.bold |= Mix::when(s.font.weight.is_bold() != b.font.weight.is_bold());
                mixed.italic |= Mix::when(s.font.italic != b.font.italic);
                mixed.underline |= Mix::when(s.font.underline != b.font.underline);
                mixed.strikethrough |= Mix::when(s.font.strikethrough != b.font.strikethrough);
            }
        }
    }

    // Nothing in the selection is present in the culled set: hide the bar.
    let union = union?;
    let at = top_center_anchor(union, cam, canvas_origin);
    let fill = base.and_then(|b| if mixed.fill.is_mixed() { None } else { b.fill });
    Some(FloatBar {
        at,
        count,
        groups,
        locks,
        fill,
        mixed,
    })
}

/// Find a selected element by id (linear over the selection's data from Logic).
fn find_element<'a>(
    elements: &'a [DisplayElement],
    id: &Id<Element>,
) -> Option<&'a DisplayElement> {
    elements.iter().find(|e| &e.id == id)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "floatbar_tests.rs"]
mod tests;
