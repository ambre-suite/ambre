use ambre_core::{Px, View};
use parley::FontContext;

use super::{FitRange, search};
use crate::space::Parley;
use crate::{Look, TextCache};

/// A context holding the shipped Noto Sans face, read from the tree.
fn font_cx() -> FontContext {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ambre-app/fonts/NotoSans-Regular.ttf"
    );
    let face = std::fs::read(path).unwrap_or_default();
    crate::fonts::font_context_from_bytes([ambre_core::Payload::new(face)])
}

/// The floor and the precision of a note body.
const RANGE: FitRange<Px<View>> = FitRange {
    floor: Px::<View>::new(8.0),
    precision: Px::<View>::new(0.25),
};

/// A body long enough to outgrow the boxes below at their start size.
const BODY: &str = "Ambre records each slide of the deck through the screen walk, one page \
    per pass of the Logic thread, so an edit typed meanwhile lands at once. The recording \
    owns the pages it derived at the request and the pictures it decoded.";

/// The size the search finds on layouts shaped at each size it probes.
fn shaped_fit(text: &str, look: Look<'_, Px<View>>, room: Px<View>) -> Px<View> {
    let (mut cache, mut cx) = (TextCache::new(), font_cx());
    let range = FitRange {
        floor: Px::<Parley>::new(RANGE.floor.get()),
        precision: Px::<Parley>::new(RANGE.precision.get()),
    };
    let size = search(Px::<Parley>::new(look.font_size.get()), range, |size| {
        let at = Look {
            font_size: Px::<View>::new(size.get()),
            ..look
        };
        cache.get_or_build(&mut cx, text, at).height() <= room.get()
    });
    Px::<View>::new(size.get())
}

/// The fit that breaks copies of one shaped layout settles on the size a
/// search on shaped layouts settles on. It does so for a box the text fits,
/// overflows, or overflows even at the floor.
#[test]
fn a_fit_on_broken_copies_finds_the_size_a_fit_on_shaped_layouts_finds() {
    let texts = [BODY, "A short body", &BODY.repeat(12)];
    let boxes = [
        (48.0, 496.0, 396.0),
        (19.2, 104.0, 104.0),
        (30.0, 300.0, 90.0),
    ];
    for text in texts {
        for (start, width, room) in boxes {
            let look = Look::body(Px::<View>::new(start), Px::<View>::new(width));
            let room = Px::<View>::new(room);
            let (mut cache, mut cx) = (TextCache::new(), font_cx());
            let fit = cache.fit_font_size(&mut cx, text, look, &|_| Vec::new(), room, RANGE);
            assert_eq!(
                fit,
                shaped_fit(text, look, room),
                "{} characters at {start} in {width} by {}",
                text.len(),
                room.get()
            );
        }
    }
}

/// A fit shapes the text twice: at the start size, and at the size it picks.
/// A fit asked again shapes nothing and finds the same size.
#[test]
fn a_fit_shapes_the_start_and_the_size_it_picks_and_a_second_fit_nothing() {
    let (mut cache, mut cx) = (TextCache::new(), font_cx());
    let look = Look::body(Px::<View>::new(48.0), Px::<View>::new(496.0));
    let room = Px::<View>::new(396.0);
    let first = cache.fit_font_size(&mut cx, BODY, look, &|_| Vec::new(), room, RANGE);
    assert!(
        first < look.font_size,
        "the body outgrows the box at the start"
    );
    assert_eq!(cache.frame_misses.get(), 2, "two layouts shaped");
    let at = Look {
        font_size: first,
        ..look
    };
    assert!(
        cache.get_or_build(&mut cx, BODY, at).height() <= room.get(),
        "the size picked fits"
    );
    cache.reset_frame_stats();
    let second = cache.fit_font_size(&mut cx, BODY, look, &|_| Vec::new(), room, RANGE);
    assert_eq!(second, first, "the same size");
    assert_eq!(cache.frame_misses.get(), 0, "nothing shaped again");
}

/// `CANVAS-112`: a span that sets a size of its own keeps it while the text
/// around it shrinks. The fit still finds a size that fits.
#[test]
fn a_run_with_its_own_size_keeps_it_through_a_fit() {
    let mut cx = font_cx();
    let mut cache = TextCache::new();
    let look = Look::body(Px::<View>::new(40.0), Px::<View>::new(200.0));
    let title = |_: Px<View>| {
        vec![crate::SpanShape {
            range: ambre_core::index::Span::<ambre_core::Byte>::from_usize_range(0..4),
            size: Some(Px::new(3000)),
            ..crate::SpanShape::default()
        }]
    };
    let room = Px::<View>::new(150.0);
    let size = cache.fit_font_size(&mut cx, BODY, look, &title, room, RANGE);
    assert!(size < look.font_size, "the text shrinks");
    let look = Look {
        font_size: size,
        ..look
    };
    let layout = cache.get_or_build_look(&mut cx, BODY, look, &title(size));
    assert!(layout.height() <= room.get());
    let first = layout.lines().next().and_then(|line| line.runs().next());
    assert_eq!(first.map(|run| run.font_size()), Some(30.0));
}
