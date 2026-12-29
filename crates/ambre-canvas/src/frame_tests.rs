use super::*;
use ambre_draw::testing::{DrawOp, RecordingSurface};
use std::cell::Cell;

/// A paused loop runs the relay and no frame (`CANVAS-058`). It presents
/// nothing, so the surface keeps the last frame (`CANVAS-012`). Behind a modal
/// the view hears its answers (`CANVAS-119`), and behind the launcher it does
/// not.
#[test]
fn a_paused_loop_relays_and_does_no_frame_work() {
    let control = RafControl::new();
    let (relayed, heard, framed) = (Cell::new(0), Cell::new(0), Cell::new(0));
    let tick = |c: &RafControl| {
        drive_frame(
            c,
            || relayed.set(relayed.get() + 1),
            || heard.set(heard.get() + 1),
            || framed.set(framed.get() + 1),
        );
    };
    tick(&control);
    control.hold();
    tick(&control);
    tick(&control);
    let counts = || (relayed.get(), heard.get(), framed.get());
    assert_eq!(counts(), (3, 2, 1), "held: no frame");
    control.release();
    tick(&control);
    assert_eq!(
        counts(),
        (4, 2, 2),
        "a release takes effect on the next tick"
    );
    control.hold();
    control.set_cover(Cover::Launcher);
    tick(&control);
    assert_eq!(counts(), (5, 2, 2), "away: the relay alone");
}

/// Each tick drains the Logic to Sync queue once, before the draw
/// (`ARCH-007`). The relay is the host's drain, so its order is the
/// drain's order.
#[test]
fn each_tick_relays_once_before_it_draws() {
    let control = RafControl::new();
    let order = std::cell::RefCell::new(Vec::new());
    for _ in 0..3 {
        drive_frame(
            &control,
            || order.borrow_mut().push("relay"),
            || order.borrow_mut().push("hear"),
            || order.borrow_mut().push("draw"),
        );
    }
    assert_eq!(
        order.into_inner(),
        ["relay", "draw", "relay", "draw", "relay", "draw"]
    );
}

/// A hidden page relays on its timer, and a shown one does not, so the
/// relay never runs twice in one frame (`CANVAS-075`).
#[test]
fn a_hidden_page_relays_on_its_timer_and_a_shown_one_does_not() {
    let relayed = Cell::new(0);
    for hidden in [true, false, true] {
        drive_hidden(hidden, || relayed.set(relayed.get() + 1));
    }
    assert_eq!(relayed.get(), 2);
}

/// An open modal suspends the loop and its close resumes it (`CHROME-089`).
///
/// Closing it at home leaves the loop suspended, since the launcher still
/// covers the canvas (`CHROME-042`). With one shared flag, the close would
/// resume a loop the route had paused.
#[test]
fn a_closed_modal_resumes_only_what_it_suspended() {
    let control = RafControl::new();
    control.hold();
    assert_eq!(
        control.state(),
        LoopState::Held,
        "a modal suspends the loop"
    );
    control.release();
    assert_eq!(
        control.state(),
        LoopState::Running,
        "its close resumes the loop"
    );

    control.set_cover(Cover::Launcher);
    assert_eq!(
        control.state(),
        LoopState::Away,
        "the launcher suspends the loop"
    );
    control.hold();
    control.release();
    assert_eq!(control.state(), LoopState::Away, "a modal closed at home");
    control.set_cover(Cover::Document);
    assert_eq!(control.state(), LoopState::Running, "back in a document");

    control.hold();
    control.hold();
    control.release();
    assert_eq!(
        control.state(),
        LoopState::Held,
        "one of two modals still open"
    );
    control.release();
    control.release();
    assert_eq!(
        control.state(),
        LoopState::Running,
        "an extra release stays at zero"
    );
}

/// Once fatal, the frame paints the terminal screen once, then idles
/// (`CANVAS-014`).
#[test]
fn a_fatal_process_paints_its_screen_once_then_idles() {
    assert_eq!(
        Tick::of(Health::Running, FatalScreen::Unpainted),
        Tick::Render
    );
    assert_eq!(
        Tick::of(Health::Fatal, FatalScreen::Unpainted),
        Tick::PaintFatal
    );
    assert_eq!(Tick::of(Health::Fatal, FatalScreen::Painted), Tick::Idle);
}

/// The terminal screen covers the whole surface and draws its title and
/// the message over it (`CANVAS-014`).
///
/// Holding the last good frame instead is the failure that looks like
/// nothing is wrong.
#[test]
fn the_fatal_screen_covers_the_surface_and_names_the_error() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");
    let face = std::fs::read(format!("{dir}NotoSans-Regular.ttf")).unwrap_or_default();
    let mut font_cx = crate::fonts::font_context_from_bytes([ambre_core::Payload::new(face)]);
    let mut cache = TextCache::new();
    let mut surface = RecordingSurface::new();
    paint_fatal(
        &mut surface,
        &mut font_cx,
        &mut cache,
        ambre_core::Size::new(Px::<View>::new(800.0), Px::<View>::new(600.0)),
        "Logic panicked",
    );

    let Some(DrawOp::FillRect { rect, .. }) = surface.ops().first() else {
        panic!("the backdrop comes first");
    };
    assert_eq!(*rect, Rect::new(0.0, 0.0, 800.0, 600.0));
    let runs = surface
        .count(|op| matches!(op, DrawOp::Glyphs { glyph_count, .. } if glyph_count.get() > 0));
    assert!(runs.get() >= 2, "the title and the message are drawn");
}

/// The three plans a content layer takes.
fn contents() -> [ContentRepaint<ambre_core::Px<ambre_core::View>>; 3] {
    [
        ContentRepaint::Full,
        ContentRepaint::Scroll {
            dx: ambre_core::Px::<ambre_core::View>::ZERO,
            dy: ambre_core::Px::<ambre_core::View>::new(4.0),
        },
        ContentRepaint::Reuse,
    ]
}

/// A layer planned `Reuse` is not built, and so not uploaded
/// (`CANVAS-003`).
#[test]
fn a_reused_layer_is_skipped() {
    for content in contents() {
        for overlay in [LayerRepaint::Redraw, LayerRepaint::Reuse] {
            for shown in [Shown::Current, Shown::Stale] {
                let phases = Phases::of(content, overlay, shown);
                let reused = matches!(content, ContentRepaint::Reuse);
                assert_eq!(phases.content == LayerRepaint::Reuse, reused);
                assert_eq!(phases.overlay, overlay);
            }
        }
    }
    let idle = Phases::of(
        ContentRepaint::<ambre_core::Px<ambre_core::View>>::Reuse,
        LayerRepaint::Reuse,
        Shown::Current,
    );
    assert!(!idle.any_build(), "an idle frame builds no batch");
}

/// A frame presents when it rebuilds a layer, whatever the canvas shows,
/// and when the canvas is stale, whatever the plan (`CANVAS-010`).
///
/// A resize clears the drawing buffer with no layer rebuilt. A frame
/// that skipped its present there would leave the canvas blank.
#[test]
fn a_frame_presents_when_it_rebuilds_a_layer_or_the_canvas_is_stale() {
    for content in contents() {
        for overlay in [LayerRepaint::Redraw, LayerRepaint::Reuse] {
            let built = Phases::of(content, overlay, Shown::Current);
            if built.any_build() {
                assert_eq!(
                    built.present,
                    Present::Run,
                    "{content:?} / {overlay:?} rebuilt a layer and skipped the present"
                );
            }
            assert_eq!(
                Phases::of(content, overlay, Shown::Stale).present,
                Present::Run,
                "{content:?} / {overlay:?} left a stale canvas unpresented"
            );
        }
    }
}

/// A frame that rebuilds no layer, on a canvas that shows its last
/// present, neither encodes nor presents (`CANVAS-093`).
#[test]
fn an_idle_frame_on_a_current_canvas_presents_nothing() {
    let idle = Phases::of(
        ContentRepaint::<ambre_core::Px<ambre_core::View>>::Reuse,
        LayerRepaint::Reuse,
        Shown::Current,
    );
    assert_eq!(idle.present, Present::Skip);
}
