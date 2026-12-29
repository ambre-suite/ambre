use super::*;
use ambre_draw::testing::{DrawOp, RecordingSurface};

/// `TRAME-UI-402`: the parts of a mark no object covers fill it but for the
/// objects, and never overlap.
#[test]
fn a_mark_shows_where_no_object_stands() {
    let covers = Covers(vec![
        Rect::new(10.0, 10.0, 30.0, 30.0),
        Rect::new(20.0, 20.0, 50.0, 40.0),
    ]);
    let mut surface = RecordingSurface::new();
    let mark = Rect::new(0.0, 0.0, 40.0, 40.0);
    covers.show(&mut surface, mark, |s| s.fill_rect(mark, Color::BLACK));
    let parts = surface.clip_rects();
    let area: f64 = parts.iter().map(Rect::area).sum();
    // 1600, less 400 of the first object and 400 of the second one, whose
    // corners share 100.
    assert!((area - 900.0).abs() < 1e-9, "{area}");
    for (nth, part) in parts.iter().enumerate() {
        for other in parts.iter().skip(nth + 1) {
            assert!(part.intersect(*other).is_zero_area(), "{part} {other}");
        }
    }
}

/// A mark no object touches is drawn as it always was, with no clip.
#[test]
fn a_mark_away_from_the_objects_takes_no_clip() {
    let covers = Covers(vec![Rect::new(100.0, 100.0, 200.0, 200.0)]);
    let mut surface = RecordingSurface::new();
    let mark = Rect::new(0.0, 0.0, 40.0, 40.0);
    covers.show(&mut surface, mark, |s| s.fill_rect(mark, Color::BLACK));
    assert!(matches!(surface.ops(), [DrawOp::FillRect { .. }]));
}
