//! Index-equivalence property test (mandatory): for a random op sequence,
//! the incrementally maintained tree must return the same visible set as a
//! from-scratch bulk rebuild. Host-only (proptest does not build on wasm32).

use super::*;
use kurbo::Size;
use proptest::prelude::*;
use std::collections::BTreeMap;

/// A single mutation over a small element set keyed 0..8.
#[derive(Clone, Debug)]
enum Op {
    Upsert {
        key: u8,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    },
    Remove {
        key: u8,
    },
}

fn op_strategy() -> impl Strategy<Value = Op> {
    prop_oneof![
        (
            0u8..8,
            -500.0f64..500.0,
            -500.0f64..500.0,
            1.0f64..200.0,
            1.0f64..200.0
        )
            .prop_map(|(key, x, y, w, h)| Op::Upsert { key, x, y, w, h }),
        (0u8..8).prop_map(|key| Op::Remove { key }),
    ]
}

fn eid(key: u8) -> Id<Element> {
    Id::<Element>::from_text(format!("k{key}"))
}

/// A camera small enough to cull part of the populated area.
fn culling_camera() -> impl Strategy<Value = Viewport> {
    (
        -500.0f64..500.0,
        -500.0f64..500.0,
        0.5f64..4.0,
        20.0f64..400.0,
        20.0f64..400.0,
    )
        .prop_map(|(x, y, zoom, w, h)| Viewport {
            center: Point::new(x, y),
            zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(zoom),
            size: Size::new(w, h),
        })
}

proptest! {
    /// `TOILE-206`: at a camera that culls, the incremental index answers
    /// the visible set a rebuild answers. A brute-force filter of the
    /// model answers the same set.
    #[test]
    fn a_culling_camera_sees_what_a_rebuild_sees(
        ops in proptest::collection::vec(op_strategy(), 0..64),
        cams in proptest::collection::vec(culling_camera(), 1..6),
    ) {
        let mut incremental = SpatialIndex::default();
        let mut model: BTreeMap<u8, ElementBounds> = BTreeMap::new();
        for op in ops {
            match op {
                Op::Upsert { key, x, y, w, h } => {
                    let b = ElementBounds::from_rect(eid(key), Rect::new(x, y, x + w, y + h));
                    model.insert(key, b.clone());
                    incremental.update(b);
                }
                Op::Remove { key } => {
                    model.remove(&key);
                    incremental.remove(&eid(key));
                }
            }
        }
        let rebuilt = SpatialIndex::build(model.values().cloned());
        for vp in &cams {
            let world = vp.to_world_rect();
            let mut expected: Vec<Id<Element>> = model
                .values()
                .filter(|b| {
                    let r = b.rect();
                    r.x0 <= world.x1 && r.x1 >= world.x0
                        && r.y0 <= world.y1 && r.y1 >= world.y0
                })
                .map(|b| b.id.clone())
                .collect();
            let mut va: Vec<_> = incremental.query_visible(vp).collect();
            let mut vb: Vec<_> = rebuilt.query_visible(vp).collect();
            expected.sort();
            va.sort();
            vb.sort();
            prop_assert_eq!(&va, &vb);
            prop_assert_eq!(&va, &expected);
        }
    }

    #[test]
    fn incremental_matches_rebuild(ops in proptest::collection::vec(op_strategy(), 0..64)) {
        let mut incremental = SpatialIndex::default();
        // The authoritative model the tree is supposed to mirror.
        let mut model: BTreeMap<u8, ElementBounds> = BTreeMap::new();

        for op in ops {
            match op {
                Op::Upsert { key, x, y, w, h } => {
                    let b = ElementBounds::from_rect(eid(key), Rect::new(x, y, x + w, y + h));
                    model.insert(key, b.clone());
                    incremental.update(b);
                }
                Op::Remove { key } => {
                    model.remove(&key);
                    incremental.remove(&eid(key));
                }
            }
        }

        let rebuilt = SpatialIndex::build(model.values().cloned());

        // Same population.
        let mut a: Vec<_> = incremental.ids().collect();
        let mut b: Vec<_> = rebuilt.ids().collect();
        a.sort();
        b.sort();
        prop_assert_eq!(&a, &b);

        // Same visible set on a probe viewport that covers the populated area.
        let vp = Viewport {
            center: Point::ZERO,
            zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(1.0),
            size: Size::new(2000.0, 2000.0),
        };
        let mut va: Vec<_> = incremental.query_visible(&vp).collect();
        let mut vb: Vec<_> = rebuilt.query_visible(&vp).collect();
        va.sort();
        vb.sort();
        prop_assert_eq!(va, vb);
    }
}
