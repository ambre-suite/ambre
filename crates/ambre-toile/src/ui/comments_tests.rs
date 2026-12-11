use super::*;
use crate::message::Viewport;
use ambre_canvas::PointerButton;
use ambre_canvas::theme::LIGHT;
use ambre_core::index::Len;
use ambre_core::{Board, Px};
use ambre_draw::testing::{DrawOp, RecordingSurface};

/// `TOILE-289`: an intent's debug form prints a body's length, none of it.
#[test]
fn an_intent_debug_form_prints_no_body() {
    let thread = Id::<Thread>::from_text("t".to_owned());
    let post = format!("{:?}", CommentIntent::Post("secret plan".to_owned()));
    let reply = format!(
        "{:?}",
        CommentIntent::Reply {
            thread,
            body: "secret plan".to_owned(),
        }
    );
    for form in [post, reply] {
        assert!(!form.contains("secret"), "{form}");
        assert!(
            form.contains("Post(11 chars)") || form.contains("body: 11 chars"),
            "{form}"
        );
    }
}

fn pin(id: &str, at: Point, messages: u32, resolved: ambre_core::ThreadState) -> CommentPin {
    CommentPin {
        thread: Id::<Thread>::from_text(id.to_owned()),
        at,
        messages: Len::<crate::message::ThreadMessage>::new(messages),
        resolved,
    }
}

fn viewport(pins: Vec<CommentPin>) -> DisplayViewport {
    DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: Px::<Board>::new(20.0),
        snap: crate::message::GridSnap::Free,
        ground: crate::message::BoardGround::Theme,
        viewport: Viewport::default(),
        nodes: Vec::new(),
        reactions: Default::default(),
        pins,
    }
}

/// A pin is the same size at every zoom: the camera moves where it sits, not
/// how big it is (`TOILE-UI-022`).
#[test]
fn a_pin_keeps_one_screen_size_through_the_zoom_range() {
    let at = Point::new(40.0, 40.0);
    let mut widths = Vec::new();
    for zoom in [0.1, 1.0, 4.0, 10.0] {
        let w2s = Affine::scale(zoom);
        widths.push(pin_rect(at, &w2s).width());
    }
    for w in &widths {
        assert_eq!(*w, widths[0], "pin width must not follow the zoom");
    }
    assert_eq!(widths[0], 2.0 * f64::from(PIN_RADIUS.get()));
}

/// The pick answers the pin under the click, and nothing when the click
/// misses it: the caller then falls through to the elements
/// (`TOILE-UI-308`).
#[test]
fn a_click_on_a_pin_names_its_thread_and_a_miss_names_none() {
    let w2s = Affine::IDENTITY;
    let pins = vec![pin(
        "t1",
        Point::new(100.0, 100.0),
        2,
        ambre_core::ThreadState::Open,
    )];
    let centre = pin_circle(pins[0].at, &w2s).center;
    assert_eq!(
        hit_pin(&pins, &w2s, centre),
        Some(Id::<Thread>::from_text("t1".to_owned()))
    );
    let outside = Point::new(centre.x + f64::from(PIN_RADIUS.get()) + 2.0, centre.y);
    assert_eq!(hit_pin(&pins, &w2s, outside), None);
}

/// `TOILE-UI-411`: two overlapping pins: the click reaches the one painted
/// last, so the pick matches what the user sees on top.
#[test]
fn overlapping_pins_pick_the_topmost() {
    let w2s = Affine::IDENTITY;
    let at = Point::new(10.0, 10.0);
    let pins = vec![
        pin("under", at, 1, ambre_core::ThreadState::Open),
        pin("over", at, 1, ambre_core::ThreadState::Open),
    ];
    assert_eq!(
        hit_pin(&pins, &w2s, pin_circle(at, &w2s).center),
        Some(Id::<Thread>::from_text("over".to_owned()))
    );
}

/// The badge reads the thread's state from the board alone. It shows the
/// count while the thread is open, a mark once it closes, and never three
/// digits (`TOILE-UI-024`).
#[test]
fn the_badge_reads_the_count_and_the_resolved_state() {
    assert_eq!(
        pin_badge(&pin("t", Point::ZERO, 3, ambre_core::ThreadState::Open)),
        "3"
    );
    assert_eq!(
        pin_badge(&pin("t", Point::ZERO, 42, ambre_core::ThreadState::Open)),
        "9+"
    );
    assert_eq!(
        pin_badge(&pin(
            "t",
            Point::ZERO,
            42,
            ambre_core::ThreadState::Resolved
        )),
        "v"
    );
}

/// `TOILE-UI-024`: every pin of the frame paints a disc and its badge glyphs.
#[test]
fn every_pin_paints_a_marker_and_a_badge() {
    let mut font_cx = FontContext::new();
    let mut text_cache = TextCache::new();
    let mut surface = RecordingSurface::new();
    let vp = viewport(vec![
        pin("t1", Point::new(0.0, 0.0), 1, ambre_core::ThreadState::Open),
        pin(
            "t2",
            Point::new(60.0, 0.0),
            2,
            ambre_core::ThreadState::Resolved,
        ),
    ]);
    paint_pins(
        &mut surface,
        &vp,
        &Affine::IDENTITY,
        &mut font_cx,
        &mut text_cache,
        &LIGHT,
    );
    let fills = surface
        .ops()
        .iter()
        .filter(|op| matches!(op, DrawOp::FillPath { .. }))
        .count();
    assert_eq!(fills, 2, "one disc per pin");
    assert!(
        surface
            .ops()
            .iter()
            .any(|op| matches!(op, DrawOp::Glyphs { .. })),
        "the badge paints glyphs"
    );
}

/// A press on a pin resolves to its thread, and never reaches the element
/// under the pin. Only the board's own press selects (`TOILE-UI-308`).
#[test]
fn a_pin_takes_the_press_before_the_board_does() {
    let w2s = Affine::IDENTITY;
    let at = Point::new(50.0, 50.0);
    let pins = vec![pin("t1", at, 1, ambre_core::ThreadState::Open)];
    let on_pin = pin_circle(at, &w2s).center;
    assert_eq!(
        press_target(Tool::Select, PointerButton::Primary, &pins, &w2s, on_pin),
        BoardPress::Thread(Id::<Thread>::from_text("t1".to_owned()))
    );
    // Off the pin, with another button, or with a creation tool armed: the
    // press is the board's.
    assert_eq!(
        press_target(
            Tool::Select,
            PointerButton::Primary,
            &pins,
            &w2s,
            Point::new(400.0, 400.0)
        ),
        BoardPress::Board
    );
    assert_eq!(
        press_target(Tool::Select, PointerButton::Secondary, &pins, &w2s, on_pin),
        BoardPress::Board
    );
    assert_eq!(
        press_target(Tool::Pen, PointerButton::Primary, &pins, &w2s, on_pin),
        BoardPress::Board
    );
}

/// `TOILE-UI-412`: the panel's filter is the only thing that hides a
/// thread from the list, and it hides nothing by default.
#[test]
fn the_filter_keeps_what_it_names() {
    let (open, resolved) = (ThreadState::Open, ThreadState::Resolved);
    assert!(ThreadFilter::All.keeps(resolved) && ThreadFilter::All.keeps(open));
    assert!(ThreadFilter::Open.keeps(open) && !ThreadFilter::Open.keeps(resolved));
    assert!(ThreadFilter::Resolved.keeps(resolved) && !ThreadFilter::Resolved.keeps(open));
}
