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
// editor of a caption or a title, or an empty selection. This module only turns a resolved, visible
// selection into an anchored [`FloatBar`].
// ============================================================================

use crate::message::{DisplayElement, DisplayViewport, ElementKind, ElementStyle, Elements};
use ambre_core::id::{Connector, Element, Id};
use ambre_core::{Commands, Count, Css, Px, Rgba, StaticKey, View};
use ambre_draw::{Point, Rect};

use super::menu::{GroupHeld, LockMix};
use super::style::MixedFlags;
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
    /// The command that leads the bar with its label, right after the paste it
    /// follows (`TOILE-UI-532`).
    pub lead: Option<StaticKey<Commands>>,
}

impl FloatBar {
    /// At least two elements selected -> Group applies.
    pub fn multi(&self) -> bool {
        self.count >= Count::<Elements>::new(2)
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

/// `world`, when the canvas shows a part of it (`TOILE-UI-597`). A line has a
/// box with no height, so an edge that touches counts.
fn on_canvas(world: Rect, cam: &ViewportTransform) -> Option<Rect> {
    let seen = cam.world_to_screen().transform_rect_bbox(world);
    let (wide, tall) = (cam.size.width, cam.size.height);
    let shown = seen.x1 >= 0.0 && seen.y1 >= 0.0 && seen.x0 <= wide && seen.y0 <= tall;
    shown.then_some(world)
}

/// Build the floating-bar model from the UI selection and the culled viewport, or
/// `None` when nothing selectable resolves (the bar hides). Pure: reads only the
/// `DisplayViewport`, the selection ids and the camera. The union of the selected
/// elements' bounds anchors the bar. The per-element kind / lock state set the
/// button flags, and the common fill seeds the quick-colour swatch. A selection of
/// arrows alone takes [`over_arrows`].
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
            Some(b) => mixed.differ(b, s),
        }
    }

    // Nothing of the selection shows: hide the bar.
    let union = union.and_then(|world| on_canvas(world, cam))?;
    let at = top_center_anchor(union, cam, canvas_origin);
    let fill = base.and_then(|b| if mixed.fill.is_mixed() { None } else { b.fill });
    Some(FloatBar {
        at,
        count,
        groups,
        locks,
        fill,
        mixed,
        lead: None,
    })
}

/// The bar over a selection of arrows alone: above the box of their lines
/// (`TOILE-UI-559`). `None` when the display holds none of them.
pub fn over_arrows(
    arrows: &[Id<Connector>],
    display: &DisplayViewport,
    cam: &ViewportTransform,
    canvas_origin: ambre_core::Point<Px<Css>>,
) -> Option<FloatBar> {
    let shown = || {
        arrows
            .iter()
            .filter_map(|id| super::arrow::shown(display, id))
    };
    let around = shown()
        .map(|c| kurbo::Shape::bounding_box(&c.path))
        .reduce(|a, b| a.union(b))
        .and_then(|world| on_canvas(world, cam))?;
    let mut fold = super::text_shown::StyleFold::default();
    for c in shown() {
        fold.add(std::borrow::Cow::Borrowed(&c.style));
    }
    Some(FloatBar {
        at: top_center_anchor(around, cam, canvas_origin),
        count: Count::<Elements>::ZERO,
        groups: GroupHeld::NoGroup,
        locks: LockMix::Empty,
        fill: None,
        mixed: fold.mixed,
        lead: None,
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
