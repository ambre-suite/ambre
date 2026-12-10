use super::*;
// `Size` only feeds the `Viewport` fixtures below; the production code paths
// in this module need just `Point` / `Rect`.
use kurbo::Size;

fn bounds(id: &str, x: f64, y: f64, w: f64, h: f64) -> ElementBounds {
    ElementBounds::from_rect(
        Id::<Element>::from_text(id.to_owned()),
        Rect::new(x, y, x + w, y + h),
    )
}

#[test]
fn query_visible_culls_offscreen() {
    let idx = SpatialIndex::build(
        [
            bounds("a", 0.0, 0.0, 10.0, 10.0),
            bounds("b", 10_000.0, 10_000.0, 10.0, 10.0),
        ]
        .into_iter(),
    );
    let vp = Viewport {
        center: Point::new(5.0, 5.0),
        zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(1.0),
        size: Size::new(100.0, 100.0),
    };
    let visible: Vec<_> = idx.query_visible(&vp).collect();
    assert_eq!(visible, vec![Id::<Element>::from_text("a".to_owned())]);
}

#[test]
fn remove_then_query_is_empty() {
    let mut idx = SpatialIndex::default();
    idx.insert(bounds("a", 0.0, 0.0, 10.0, 10.0));
    idx.remove(&Id::<Element>::from_text("a".to_owned()));
    assert!(idx.is_empty());
}

/// `TOILE-091`: a drag step and a deletion find their leaf by its own
/// envelope. Over a board of 5 000 leaves, neither walks the index, and the
/// tree still holds exactly what the moves left.
#[test]
fn a_drag_and_a_delete_walk_no_index() {
    let grid = |i: usize, dx: f64| {
        bounds(
            &format!("e{i}"),
            (i % 100) as f64 * 20.0 + dx,
            (i / 100) as f64 * 20.0,
            10.0,
            10.0,
        )
    };
    let mut idx = SpatialIndex::build((0..5_000).map(|i| grid(i, 0.0)));
    for i in (0..5_000).step_by(50) {
        idx.update(grid(i, 3.0));
    }
    for i in (25..5_000).step_by(50) {
        idx.remove(&Id::<Element>::from_text(format!("e{i}")));
    }
    assert_eq!(idx.walks(), 0, "no call walked the index");
    assert_eq!(
        idx.len(),
        ambre_core::Count::<ambre_core::Elements>::new(4_900)
    );
    let moved = Viewport {
        center: Point::new(8.0, 5.0),
        zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(1.0),
        size: Size::new(2.0, 2.0),
    };
    let hit: Vec<_> = idx.query_visible(&moved).collect();
    assert_eq!(
        hit,
        vec![Id::<Element>::from_text("e0".to_owned())],
        "the leaf moved"
    );
}

/// `TOILE-220`: a leaf with corners that are not numbers still leaves the
/// index on its removal, through the one walk kept for it.
#[test]
fn a_leaf_that_is_not_a_number_still_leaves() {
    let mut idx = SpatialIndex::default();
    idx.insert(bounds("a", 0.0, 0.0, 10.0, 10.0));
    idx.insert(bounds("nan", f64::NAN, 0.0, 10.0, 10.0));
    idx.remove(&Id::<Element>::from_text("nan".to_owned()));
    assert_eq!(idx.len(), ambre_core::Count::<ambre_core::Elements>::new(1));
    assert_eq!(idx.walks(), 1);
}
