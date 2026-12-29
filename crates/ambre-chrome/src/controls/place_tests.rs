use super::{Stretch, hang};
use ambre_core::{Css, Px};

fn stretch(top: f32, bottom: f32) -> Stretch {
    Stretch {
        top: Px::<Css>::new(top),
        bottom: Px::<Css>::new(bottom),
    }
}

/// A list of 200 px under a button of 28 px at `top`, 4 px away, seen from
/// `from` to `to`.
fn list_at(top: f32, from: f32, to: f32) -> Stretch {
    let (tall, gap) = (Px::<Css>::new(200.0), Px::<Css>::new(4.0));
    hang(stretch(top, top + 28.0), tall, gap, stretch(from, to))
}

/// `CHROME-740`: a list opens downward while it fits there.
#[test]
fn a_list_opens_downward_when_it_fits() {
    assert_eq!(list_at(100.0, 0.0, 800.0), stretch(132.0, 332.0));
    assert_eq!(list_at(560.0, 0.0, 800.0), stretch(592.0, 792.0));
}

/// `CHROME-740`: a list with no room below opens upward.
#[test]
fn a_list_with_no_room_below_opens_upward() {
    assert_eq!(list_at(561.0, 0.0, 800.0), stretch(357.0, 557.0));
    assert_eq!(list_at(770.0, 0.0, 800.0), stretch(566.0, 766.0));
}

/// `CHROME-740`: a list no side holds takes the larger one, cut to its room.
#[test]
fn a_list_no_side_holds_takes_the_larger_one() {
    assert_eq!(list_at(100.0, 0.0, 300.0), stretch(132.0, 292.0));
    assert_eq!(list_at(150.0, 0.0, 300.0), stretch(8.0, 146.0));
}

/// `CHROME-740`: what a keyboard covers is no room, above or below.
#[test]
fn a_list_keeps_to_what_the_keyboard_leaves() {
    assert_eq!(list_at(400.0, 0.0, 470.0), stretch(196.0, 396.0));
    assert_eq!(list_at(400.0, 300.0, 770.0), stretch(432.0, 632.0));
}
