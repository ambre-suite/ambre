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
