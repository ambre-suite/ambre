use super::*;
use ambre_core::{Px, StoredBoard};

fn sp(x: f32, y: f32) -> StrokePoint {
    StrokePoint::full_pressure(Px::<StoredBoard>::new(x), Px::<StoredBoard>::new(y))
}

#[test]
fn empty_and_single_point() {
    let mut out = Vec::new();
    smooth_stroke(&[], &mut out);
    assert!(out.is_empty());
    smooth_stroke(&[sp(3.0, 4.0)], &mut out);
    assert_eq!(out, vec![Point::new(3.0, 4.0)]);
}

#[test]
fn passes_through_samples_and_is_denser() {
    let pts = [sp(0.0, 0.0), sp(10.0, 0.0), sp(20.0, 0.0)];
    let mut out = Vec::new();
    smooth_stroke(&pts, &mut out);
    // First and last output points coincide with the first and last samples.
    assert_eq!(out.first().copied(), Some(Point::new(0.0, 0.0)));
    assert_eq!(out.last().copied(), Some(Point::new(20.0, 0.0)));
    // Denser than the raw samples.
    assert!(out.len() > pts.len());
}
/// `TOILE-039`: the outline passes through every sample, the interior
/// ones included. Each span ends exactly on its sample.
#[test]
fn the_outline_passes_through_every_sample() {
    let pts = [
        sp(0.0, 0.0),
        sp(10.0, 30.0),
        sp(25.0, -5.0),
        sp(40.0, 20.0),
        sp(45.0, 0.0),
    ];
    let mut out = Vec::new();
    smooth_stroke(&pts, &mut out);
    assert_eq!(out.len(), 1 + (pts.len() - 1) * SEGMENTS_PER_SPAN);
    for (i, s) in pts.iter().enumerate() {
        let at = out[i * SEGMENTS_PER_SPAN];
        let want = Point::new(s.x.widened().get(), s.y.widened().get());
        assert!(
            at.distance(want) < 1e-9,
            "sample {i}: {at:?} is not {want:?}"
        );
    }
}
