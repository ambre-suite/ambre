//! The child views a board draws inside its embeds: which ones live, and
//! where each one paints.

use super::*;

/// Reconcile the child views against the visible `doc_embed`s, then pump each
/// one. A child is made when its embed enters the set, resized when its box
/// changes, and dropped when it leaves. Children are keyed by the board
/// element, so two embeds of one document are two children.
/// `pump` answers whether the child changed on its own. Returns whether the
/// board must recomposite: a new child, a resize, or a pumped change.
pub(super) fn reconcile_children<C>(
    children: &mut HashMap<Id<Element>, C>,
    sizes: &mut HashMap<Id<Element>, ambre_core::Size<Px<CanvasCss>>>,
    embeds: &[VisibleEmbed],
    mut make: impl FnMut(&VisibleEmbed) -> C,
    mut resize: impl FnMut(&mut C, ambre_core::Size<Px<CanvasCss>>),
    mut pump: impl FnMut(&mut C) -> bool,
) -> bool {
    let live: HashSet<Id<Element>> = embeds.iter().map(|e| e.element.clone()).collect();
    children.retain(|id, _| live.contains(id));
    sizes.retain(|id, _| live.contains(id));

    let mut dirty = false;
    for e in embeds {
        let size = ambre_core::Size::new(
            Px::new(e.child_size.width.round().max(0.0) as u32),
            Px::new(e.child_size.height.round().max(0.0) as u32),
        );
        if size.width == Px::ZERO || size.height == Px::ZERO {
            continue;
        }
        if sizes.get(&e.element) == Some(&size) && children.contains_key(&e.element) {
            continue;
        }
        let child = children.entry(e.element.clone()).or_insert_with(|| make(e));
        resize(child, size);
        sizes.insert(e.element.clone(), size);
        dirty = true;
    }
    // Every child is pumped, so none skips a frame of its own events.
    for child in children.values_mut() {
        dirty |= pump(child);
    }
    dirty
}

/// Rewrite an input event for the focused child ("Input focus"). Pointer
/// coordinates are mapped from the canvas into the child's pixel space through
/// the camera and the embed's transform. Every other event forwards unchanged: a
/// wheel delta and a keystroke are frame-agnostic, since a child pixel is a
/// screen pixel at the same zoom.
///
/// `None` when a positional event cannot be mapped -- the focused embed left the
/// culled frame between the event and this call. The event is then dropped rather
/// than handed over with a coordinate from the board's own space
/// (`TOILE-UI-328`). That would land a click at whatever the raw screen point
/// happens to address inside the child.
pub(super) fn remap_for_child(view: &AppView, ev: &InputEvent) -> Option<InputEvent> {
    remap_with(ev, |p| view.embed_to_child_space(p))
}

/// [`remap_for_child`] with the board's mapping supplied, so the rewrite is
/// tested without a live view.
pub(super) fn remap_with(
    ev: &InputEvent,
    to_child: impl Fn(Point) -> Option<Point>,
) -> Option<InputEvent> {
    let map = |at: &ambre_core::Point<Px<View>>| {
        to_child(Point::new(f64::from(at.x.get()), f64::from(at.y.get()))).map(|p| {
            ambre_core::Point::new(Px::<View>::new(p.x as f32), Px::<View>::new(p.y as f32))
        })
    };
    Some(match ev {
        InputEvent::PointerDown { at, button, mods } => InputEvent::PointerDown {
            at: map(at)?,
            button: *button,
            mods: *mods,
        },
        InputEvent::PointerMove { at } => InputEvent::PointerMove { at: map(at)? },
        InputEvent::PointerUp { at, button, mods } => InputEvent::PointerUp {
            at: map(at)?,
            button: *button,
            mods: *mods,
        },
        InputEvent::DoubleClick { at } => InputEvent::DoubleClick { at: map(at)? },
        // Non-positional events carry no coordinates to rewrite.
        other => other.clone(),
    })
}

/// A child whose view hears the pointer.
pub(super) trait Pointed {
    fn hear(&mut self, ev: &InputEvent);
}

impl Pointed for AppView {
    fn hear(&mut self, ev: &InputEvent) {
        let _ = self.handle_input(ev);
    }
}

/// Tell the child `pointed` that the pointer left it, once a move goes to
/// `route` (`CANVAS-120`).
pub(super) fn leave_child<C: Pointed>(
    children: &mut HashMap<Id<Element>, C>,
    pointed: &mut Option<Id<Element>>,
    route: Option<&Id<Element>>,
    ev: &InputEvent,
) {
    if !matches!(ev, InputEvent::PointerMove { .. }) || pointed.as_ref() == route {
        return;
    }
    let left = std::mem::replace(pointed, route.cloned());
    if let Some(child) = left.and_then(|id| children.get_mut(&id)) {
        child.hear(&InputEvent::PointerLeave);
    }
}

/// Paint each visible child into its embed: clip to the embed's box, push the
/// child-to-screen transform, paint, pop both. The content pass and the
/// overlay pass both call it. So a child's two halves land in one place, and a
/// rotated embed paints its child rotated. A box under one pixel paints
/// nothing.
pub(super) fn paint_children<S: DrawSurface + ?Sized, C>(
    surface: &mut S,
    embeds: &[VisibleEmbed],
    children: &mut HashMap<Id<Element>, C>,
    mut paint: impl FnMut(&mut C, &mut S),
) {
    for e in embeds {
        let Some(child) = children.get_mut(&e.element) else {
            continue;
        };
        let r = e.screen_rect;
        if r.width() < 1.0 || r.height() < 1.0 {
            continue;
        }
        surface.push_clip(r);
        surface.push_transform(e.to_screen);
        paint(child, surface);
        surface.pop_transform();
        surface.pop_clip();
    }
}
