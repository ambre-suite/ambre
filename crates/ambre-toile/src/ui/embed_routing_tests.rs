use ambre_canvas::InputEvent;
use ambre_commands::{Key, ModifierKeys};
use ambre_draw::{Point, Rect};

use super::routes_to_child;

/// The focused embed's quad: a 100x50 box at the origin, in screen space.
fn quad() -> impl Fn(Point) -> bool {
    |p: Point| Rect::new(0.0, 0.0, 100.0, 50.0).contains(p)
}

fn wheel_notch() -> InputEvent {
    InputEvent::Wheel {
        delta: ambre_canvas::WheelDelta::pixels(ambre_core::Vector::new(
            ambre_canvas::WheelAmount::new(0.0),
            ambre_canvas::WheelAmount::new(10.0),
        )),
        mods: ModifierKeys::NONE,
    }
}

/// `TOILE-UI-329`: a wheel with the pointer outside the embed is the board's,
/// so a focused embed no longer freezes the board's own pan and zoom.
#[test]
fn a_wheel_outside_the_embed_stays_with_the_board() {
    let outside = Point::new(400.0, 400.0);
    assert!(!routes_to_child(&wheel_notch(), outside, quad()));
}

/// And inside it is the child's: scrolling an embedded document works
/// exactly where the user is pointing.
#[test]
fn a_wheel_inside_the_embed_is_the_childs() {
    let inside = Point::new(50.0, 25.0);
    assert!(routes_to_child(&wheel_notch(), inside, quad()));
}

/// `TOILE-UI-331`: `Escape` stays the board's, whatever the pointer is
/// doing. It is the only way out of an embed, so a child that swallowed it
/// would trap the user inside.
#[test]
fn escape_never_reaches_the_child() {
    let ev = InputEvent::Key {
        key: Key::Escape,
        mods: ModifierKeys::NONE,
    };
    for at in [Point::new(50.0, 25.0), Point::new(400.0, 400.0)] {
        assert!(!routes_to_child(&ev, at, quad()));
    }
}

/// Typing follows focus and not the pointer: a caret has a position, a
/// keystroke does not.
#[test]
fn typing_follows_focus_not_the_pointer() {
    let outside = Point::new(400.0, 400.0);
    for ev in [
        InputEvent::Text {
            text: "a".to_owned(),
        },
        InputEvent::Key {
            key: Key::Enter,
            mods: ModifierKeys::NONE,
        },
    ] {
        assert!(routes_to_child(&ev, outside, quad()));
    }
}

/// A pointer event is bound by its own position, which is what lets a click
/// outside return focus to the board (`TOILE-UI-330`).
#[test]
fn a_pointer_event_is_bound_by_its_own_position() {
    let far = Point::new(400.0, 400.0);
    let down = |x, y| InputEvent::PointerDown {
        at: ambre_core::Point::new(
            ambre_core::Px::<ambre_core::View>::new(x),
            ambre_core::Px::<ambre_core::View>::new(y),
        ),
        button: ambre_canvas::PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    // The pointer's own coordinates decide, not `last_pointer`.
    assert!(routes_to_child(&down(50.0, 25.0), far, quad()));
    assert!(!routes_to_child(
        &down(400.0, 400.0),
        Point::new(50.0, 25.0),
        quad()
    ));
}
