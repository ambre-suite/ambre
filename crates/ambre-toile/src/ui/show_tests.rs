use super::*;
use ambre_commands::{Key, KeyChar, ModifierKeys};
use ambre_core::index::{Len, Pos};

const NONE: Flags<ModifierKeys> = ModifierKeys::NONE;

fn at(index: u32, count: usize) -> SlidePosition {
    SlidePosition::new(Pos::<Slide>::new(index), Len::<Slide>::of(count))
}

fn press(show: &mut ShowState, key: Key, now: SlidePosition) -> ShowAction {
    show.key(key, NONE, now)
}

fn digit(d: char) -> Key {
    Key::Char(KeyChar::new(d))
}

/// `TOILE-UI-475`: each next-slide key moves on, each previous-slide key back.
#[test]
fn the_next_and_previous_keys_step_one_slide() {
    let next = [
        Key::ArrowRight,
        Key::ArrowDown,
        Key::Space,
        Key::PageDown,
        Key::Enter,
        Key::Char(KeyChar::N),
    ];
    let prev = [
        Key::ArrowLeft,
        Key::ArrowUp,
        Key::PageUp,
        Key::Backspace,
        Key::Char(KeyChar::P),
    ];
    for key in next {
        assert_eq!(
            press(&mut ShowState::default(), key, at(1, 5)),
            ShowAction::Next,
            "{key:?}"
        );
    }
    for key in prev {
        assert_eq!(
            press(&mut ShowState::default(), key, at(1, 5)),
            ShowAction::Prev,
            "{key:?}"
        );
    }
}

/// `TOILE-UI-475`: a chord with the primary key or Alt is not the show's, so
/// The browser and the keymap keep it.
#[test]
fn a_chord_is_left_to_the_keymap() {
    let mut show = ShowState::default();
    assert_eq!(
        show.key(Key::ArrowRight, ModifierKeys::PRIMARY, at(1, 5)),
        ShowAction::Ignored
    );
    assert_eq!(
        show.key(Key::Char(KeyChar::Z), ModifierKeys::PRIMARY, at(1, 5)),
        ShowAction::Ignored
    );
    assert_eq!(
        show.key(Key::ArrowLeft, ModifierKeys::ALT, at(1, 5)),
        ShowAction::Ignored
    );
    assert_eq!(
        show.key(Key::Space, ModifierKeys::SHIFT, at(1, 5)),
        ShowAction::Next
    );
}

/// `TOILE-UI-476`: `Home` and `End` reach the two ends of the deck.
#[test]
fn home_and_end_reach_the_two_ends() {
    let mut show = ShowState::default();
    assert_eq!(
        press(&mut show, Key::Home, at(3, 5)),
        ShowAction::Goto(Pos::<Slide>::ZERO)
    );
    assert_eq!(
        press(&mut show, Key::End, at(0, 5)),
        ShowAction::Goto(Pos::<Slide>::new(4))
    );
}

/// `TOILE-UI-477`: digits then `Enter` reach that slide, one-based and clamped.
#[test]
fn a_typed_number_reaches_that_slide_clamped() {
    let mut show = ShowState::default();
    assert_eq!(press(&mut show, digit('3'), at(0, 5)), ShowAction::Changed);
    assert_eq!(show.typed().map(Len::get), Some(3));
    assert_eq!(
        press(&mut show, Key::Enter, at(0, 5)),
        ShowAction::Goto(Pos::<Slide>::new(2))
    );
    assert_eq!(show.typed(), None, "the number is spent");

    press(&mut show, digit('1'), at(0, 5));
    press(&mut show, digit('2'), at(0, 5));
    assert_eq!(
        press(&mut show, Key::Enter, at(0, 5)),
        ShowAction::Goto(Pos::<Slide>::new(4))
    );

    press(&mut show, digit('0'), at(2, 5));
    assert_eq!(
        press(&mut show, Key::Enter, at(2, 5)),
        ShowAction::Changed,
        "slide 0 is no slide"
    );
}

/// `TOILE-UI-477`: a number of many digits saturates rather than wrapping.
#[test]
fn a_long_number_saturates() {
    let mut show = ShowState::default();
    for _ in 0..30 {
        press(&mut show, digit('9'), at(0, 5));
    }
    assert_eq!(
        press(&mut show, Key::Enter, at(0, 5)),
        ShowAction::Goto(Pos::<Slide>::new(4))
    );
}

/// `G` opens the grid on the active slide; the arrows move
/// Its cursor, and `Enter` picks the slide under it and closes the grid.
#[test]
fn the_grid_opens_moves_and_picks() {
    let mut show = ShowState::default();
    assert_eq!(
        press(&mut show, Key::Char(KeyChar::G), at(1, 5)),
        ShowAction::Changed
    );
    assert_eq!(show.grid(), Some(Pos::<Slide>::new(1)));
    press(&mut show, Key::ArrowRight, at(1, 5));
    press(&mut show, Key::ArrowRight, at(1, 5));
    assert_eq!(
        show.grid(),
        Some(Pos::<Slide>::new(3)),
        "the arrows move the cursor, not the slide"
    );
    press(&mut show, Key::End, at(1, 5));
    press(&mut show, Key::ArrowRight, at(1, 5));
    assert_eq!(
        show.grid(),
        Some(Pos::<Slide>::new(4)),
        "the cursor stays in the deck"
    );
    assert_eq!(
        press(&mut show, Key::Enter, at(1, 5)),
        ShowAction::Goto(Pos::<Slide>::new(4))
    );
    assert_eq!(show.grid(), None);
}

/// A slide picked by the pointer closes the grid too.
#[test]
fn a_slide_picked_in_the_grid_closes_it() {
    let mut show = ShowState::default();
    press(&mut show, Key::Char(KeyChar::G), at(0, 5));
    assert_eq!(
        show.pick(Pos::<Slide>::new(2), Len::<Slide>::of(5)),
        ShowAction::Goto(Pos::<Slide>::new(2))
    );
    assert_eq!(show.grid(), None);
    assert_eq!(
        show.pick(Pos::<Slide>::new(9), Len::<Slide>::of(5)),
        ShowAction::Goto(Pos::<Slide>::new(4))
    );
}

/// `TOILE-UI-479`: `B` and `W` blank the screen, and the next key, whatever
/// It is, brings the same slide back and moves nothing.
#[test]
fn a_blank_screen_comes_back_on_any_key() {
    let mut show = ShowState::default();
    assert_eq!(
        press(&mut show, Key::Char(KeyChar::B), at(2, 5)),
        ShowAction::Changed
    );
    assert_eq!(show.blank(), Some(Blank::Black));
    assert_eq!(
        press(&mut show, Key::ArrowRight, at(2, 5)),
        ShowAction::Changed
    );
    assert_eq!(show.blank(), None);
    press(&mut show, Key::Char(KeyChar::W), at(2, 5));
    assert_eq!(show.blank(), Some(Blank::White));
    assert_eq!(
        press(&mut show, Key::Escape, at(2, 5)),
        ShowAction::Changed,
        "Escape only lifts the blank"
    );
}

/// `TOILE-UI-480`: `Escape` closes the grid or a typed number first, and ends
/// The show only when nothing is open.
#[test]
fn escape_closes_what_is_open_before_it_ends_the_show() {
    let mut show = ShowState::default();
    press(&mut show, Key::Char(KeyChar::G), at(0, 5));
    assert_eq!(press(&mut show, Key::Escape, at(0, 5)), ShowAction::Changed);
    assert_eq!(show.grid(), None);
    press(&mut show, digit('4'), at(0, 5));
    assert_eq!(press(&mut show, Key::Escape, at(0, 5)), ShowAction::Changed);
    assert_eq!(show.typed(), None);
    assert_eq!(press(&mut show, Key::Escape, at(0, 5)), ShowAction::Leave);
}

/// `L` turns the laser on and off.
#[test]
fn l_toggles_the_laser() {
    let mut show = ShowState::default();
    assert_eq!(show.laser(), Laser::Off);
    press(&mut show, Key::Char(KeyChar::L), at(0, 5));
    assert_eq!(show.laser(), Laser::On);
    press(&mut show, Key::Char(KeyChar::L), at(0, 5));
    assert_eq!(show.laser(), Laser::Off);
}

/// `S` asks for the presenter view.
#[test]
fn s_asks_for_the_presenter_view() {
    assert_eq!(
        press(&mut ShowState::default(), Key::Char(KeyChar::S), at(0, 5)),
        ShowAction::PresenterView
    );
}

/// A horizontal swipe past the threshold steps, a short
/// Touch is a tap, and a vertical or diagonal drag does nothing.
#[test]
fn a_swipe_steps_and_a_short_touch_taps() {
    let o = Point::new(200.0, 200.0);
    assert_eq!(
        swipe(o, Point::new(100.0, 210.0)),
        Swipe::Next,
        "a swipe to the left moves on"
    );
    assert_eq!(swipe(o, Point::new(300.0, 190.0)), Swipe::Prev);
    assert_eq!(swipe(o, Point::new(203.0, 202.0)), Swipe::Tap);
    assert_eq!(
        swipe(o, Point::new(210.0, 320.0)),
        Swipe::Nothing,
        "a vertical drag"
    );
    assert_eq!(
        swipe(o, Point::new(230.0, 200.0)),
        Swipe::Nothing,
        "short of the threshold"
    );
    assert_eq!(
        swipe(o, Point::new(f64::NAN, 200.0)),
        Swipe::Nothing,
        "a point that is not a number"
    );
}

/// Leaving the show forgets the grid, the blank, the number and the laser.
#[test]
fn a_reset_forgets_every_open_state() {
    let mut show = ShowState::default();
    press(&mut show, Key::Char(KeyChar::G), at(0, 5));
    press(&mut show, Key::Char(KeyChar::L), at(0, 5));
    show.reset();
    assert_eq!(show, ShowState::default());
}

/// `TOILE-UI-478`: in the grid `Up` and `Down` move one row, and `Left` and
/// `Right` one slide. A short last row takes its last slide.
#[test]
fn the_grid_steps_a_row_up_and_down() {
    let mut show = ShowState::default();
    show.set_grid_row(Len::<Slide>::of(3));
    let now = at(1, 8);
    press(&mut show, Key::Char(KeyChar::G), now);
    press(&mut show, Key::ArrowDown, now);
    assert_eq!(show.grid(), Some(Pos::<Slide>::new(4)), "one row down");
    press(&mut show, Key::ArrowDown, now);
    assert_eq!(show.grid(), Some(Pos::<Slide>::new(7)), "one more row down");
    press(&mut show, Key::ArrowDown, now);
    assert_eq!(
        show.grid(),
        Some(Pos::<Slide>::new(7)),
        "the last row stays"
    );
    press(&mut show, Key::ArrowUp, now);
    assert_eq!(show.grid(), Some(Pos::<Slide>::new(4)), "one row up");
    press(&mut show, Key::ArrowUp, now);
    press(&mut show, Key::ArrowUp, now);
    assert_eq!(
        show.grid(),
        Some(Pos::<Slide>::new(1)),
        "the first row stays"
    );
    press(&mut show, Key::ArrowLeft, now);
    assert_eq!(show.grid(), Some(Pos::<Slide>::new(0)), "one slide back");
}
