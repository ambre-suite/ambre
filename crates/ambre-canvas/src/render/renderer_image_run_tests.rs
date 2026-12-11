use super::*;
use crate::render::media::extend_runs;
use ambre_draw::ImageKey;

fn runs_of(spec: &[(u64, u32, u32)]) -> Vec<(u64, u32, u32)> {
    let mut runs = Vec::new();
    for (k, s, e) in spec {
        let indices = Span::new(Pos::new(*s), Pos::new(*e));
        extend_runs(&mut runs, Binding::Picture(ImageKey::new(*k)), indices);
    }
    runs.iter()
        .map(|r| {
            let (start, end) = (r.indices.start.get(), r.indices.end.get());
            match r.key {
                Binding::Picture(key) => (key.get(), start, end),
                Binding::Video(slot) => (u64::from(slot.get()), start, end),
            }
        })
        .collect()
}

/// Consecutive quads of one picture collapse into a single draw
/// (`CANVAS-066`). A board showing ten copies of one logo costs one bind
/// and one `draw_indexed`, not ten.
#[test]
fn consecutive_quads_of_one_picture_are_one_run() {
    assert_eq!(
        runs_of(&[(7, 0, 6), (7, 6, 12), (7, 12, 18)]),
        vec![(7, 0, 18)]
    );
}

/// Two pictures keep the walk's order, and coming back to the first opens a
/// third run rather than reopening the first. Merging across the second
/// would draw the first picture's later quads underneath it.
#[test]
fn a_different_picture_opens_a_run_and_order_is_kept() {
    assert_eq!(
        runs_of(&[(1, 0, 6), (2, 6, 12), (1, 12, 18)]),
        vec![(1, 0, 6), (2, 6, 12), (1, 12, 18)]
    );
}

/// A gap in the index range opens a run even for the same picture. The
/// merged draw would otherwise cover indices no quad of this run wrote.
#[test]
fn a_discontinuous_range_opens_a_run() {
    assert_eq!(
        runs_of(&[(1, 0, 6), (1, 12, 18)]),
        vec![(1, 0, 6), (1, 12, 18)]
    );
}
