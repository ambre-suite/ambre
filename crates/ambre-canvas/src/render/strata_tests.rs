use super::*;

fn len(n: u32) -> Len<IndexSlots> {
    Len::new(n)
}

fn span(start: u32, end: u32) -> Span<IndexSlots> {
    Span::new(Pos::new(start), Pos::new(end))
}

/// `CANVAS-122`: the letters of the cells come before the shapes of the object
/// that covers them, and the letters of that object after its shapes.
#[test]
fn what_covers_a_text_is_drawn_after_it() {
    let mut strata = Strata::default();
    let cells = Reached {
        quads: len(6),
        glyphs: len(12),
        ..Reached::default()
    };
    strata.raise(cells);
    let object = Reached {
        quads: len(18),
        glyphs: len(30),
        ..cells
    };
    let all = strata.all(object);
    let read: Vec<_> = all.iter().map(|s| (s.quads_under, s.glyphs)).collect();
    assert_eq!(
        read,
        [(span(0, 6), span(0, 12)), (span(6, 18), span(12, 30))]
    );
}

/// Two raises with nothing between them make one stratum, and so does a layer
/// nobody raises: it costs the draws it always did.
#[test]
fn an_empty_stratum_leaves_no_trace() {
    let mut strata = Strata::default();
    strata.raise(Reached::default());
    let end = Reached {
        quads: len(6),
        ..Reached::default()
    };
    strata.raise(end);
    strata.raise(end);
    assert_eq!(strata.all(end).len(), 1);
    strata.clear();
    assert!(strata.all(Reached::default()).is_empty());
}

/// Quads drawn after a picture cover it in their own stratum alone: the next
/// one starts again with its quads under its pictures.
#[test]
fn each_stratum_orders_its_own_pictures() {
    let mut strata = Strata::default();
    strata.cover_pictures_from(len(6));
    strata.cover_pictures_from(len(12));
    strata.raise(Reached {
        quads: len(12),
        runs: Len::new(1),
        ..Reached::default()
    });
    assert_eq!(strata.runs_before(), Len::new(1));
    let all = strata.all(Reached {
        quads: len(24),
        runs: Len::new(2),
        ..Reached::default()
    });
    let read: Vec<_> = all
        .iter()
        .map(|s| (s.quads_under, s.runs.to_usize_range(), s.quads_over))
        .collect();
    assert_eq!(
        read,
        [
            (span(0, 6), 0..1, span(6, 12)),
            (span(12, 24), 1..2, span(24, 24)),
        ]
    );
}
