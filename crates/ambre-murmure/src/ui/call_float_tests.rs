use super::*;
use crate::ui::call_controls::Microphone;

/// `MURMURE-696`, `MURMURE-697`: the call floats while the page is in a call and shows
/// another channel, a thread of another channel or the list. Its own channel in view, or no
/// call, floats nothing.
#[test]
fn the_call_floats_away_from_its_channel_alone() {
    let (call, other) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let live = CallPhase::InCall(Microphone::Live);
    assert_eq!(Float::of(live, Some(call), Some(other)), Float::Shown);
    assert_eq!(Float::of(live, Some(call), None), Float::Shown);
    assert_eq!(Float::of(live, Some(call), Some(call)), Float::Hidden);
    assert_eq!(Float::of(CallPhase::Idle, Some(call), None), Float::Hidden);
    assert_eq!(Float::of(live, None, None), Float::Hidden);
}

/// `MURMURE-703`: a released bubble rests in the corner nearest its centre.
#[test]
fn a_released_bubble_rests_in_the_nearest_corner() {
    let area = Size::new(Px::<View>::new(1000.0), Px::<View>::new(600.0));
    let at = |x: f32, y: f32| (Px::<View>::new(x), Px::<View>::new(y));
    assert_eq!(Corner::nearest(at(100.0, 80.0), area), Corner::TopLeft);
    assert_eq!(Corner::nearest(at(900.0, 80.0), area), Corner::TopRight);
    assert_eq!(Corner::nearest(at(100.0, 500.0), area), Corner::BottomLeft);
    assert_eq!(Corner::nearest(at(700.0, 400.0), area), Corner::BottomRight);
    assert_eq!(Corner::default(), Corner::BottomRight);
    assert_eq!(Corner::TopLeft.word(), "top-left");
}

/// `MURMURE-851`: the bubble first rests at the bottom right. A member who follows a
/// presenter finds it at the bottom corner on the other side of the context panel.
#[test]
fn a_followed_presenter_rests_the_bubble_opposite_the_panel() {
    let presenter = Following::Presenter(Id::<User>::mint());
    assert_eq!(
        Corner::first(Following::Free, PanelSide::Right),
        Corner::BottomRight
    );
    assert_eq!(
        Corner::first(Following::Free, PanelSide::Left),
        Corner::BottomRight
    );
    assert_eq!(
        Corner::first(presenter, PanelSide::Right),
        Corner::BottomLeft
    );
    assert_eq!(
        Corner::first(presenter, PanelSide::Left),
        Corner::BottomRight
    );
}

/// `MURMURE-699`: the mini video draws a received screen first, then the camera of the member
/// who spoke last, and nothing while neither arrives.
#[test]
fn the_mini_video_draws_the_screen_then_the_speaker() {
    let slot = Pos::<VideoSlots>::new;
    let both = Received {
        screen: Some(slot(9)),
        speaker: Some(slot(2)),
    };
    assert_eq!(both.mini(), Some(slot(9)));
    let speaker = Received {
        screen: None,
        speaker: Some(slot(2)),
    };
    assert_eq!(speaker.mini(), Some(slot(2)));
    assert_eq!(Received::default().mini(), None);
    assert_eq!(Mini::default(), Mini::Folded);
    assert_eq!(Mini::Folded.toggled(), Mini::Open);
    assert_eq!(Mini::Open.toggled(), Mini::Folded);
}

/// `MURMURE-699`: the mini video lands on the canvas at its box on the page, less the corner
/// of the canvas. A box of no size holds no picture.
#[test]
fn the_mini_video_lands_at_its_box_less_the_corner_of_the_canvas() {
    let origin = Point::new(Px::<Css>::new(40.0), Px::<Css>::new(96.0));
    let mini = MiniBox::on_page(Rect::new(701.0, 450.0, 959.0, 595.0)).expect("a box");
    assert_eq!(
        mini.on_canvas(origin),
        Rect::new(661.0, 354.0, 919.0, 499.0)
    );
    assert_eq!(MiniBox::on_page(Rect::new(10.0, 10.0, 10.0, 40.0)), None);
    assert_eq!(MiniBox::on_page(Rect::new(10.0, 10.0, 40.0, 10.0)), None);
}

/// `MURMURE-797`: the banner names the presenter while the member follows one, and nobody
/// once the member is free.
#[test]
fn the_banner_names_the_presenter_until_the_member_stops() {
    let ines = Id::<User>::mint();
    assert_eq!(Following::Presenter(ines).presenter(), Some(ines));
    assert_eq!(Following::Free.presenter(), None);
    assert_eq!(Following::default(), Following::Free);
}

/// The clock reads minutes and seconds, then hours past an hour.
#[test]
fn the_clock_reads_minutes_and_seconds() {
    let ms = |v: f64| TimeSpan::<FracMs>::new(v);
    assert_eq!(clock(ms(0.0)), "00:00");
    assert_eq!(clock(ms(872_400.0)), "14:32");
    assert_eq!(clock(ms(3_725_000.0)), "1:02:05");
    assert_eq!(clock(ms(-5.0)), "00:00");
}
