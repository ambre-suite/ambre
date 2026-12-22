use super::*;
use crate::logic::command::Slide;

/// `TOILE-289`: a notes edit's debug form prints lengths, none of the note.
#[test]
fn a_notes_edit_debug_form_prints_no_note() {
    let base = "merger talk".to_owned();
    let delta = notes_delta(&base, "merger talk friday").expect("a splice");
    let form = format!("{:?}", PresenterIntent::EditNotes { base, delta });
    assert!(!form.contains("merger"), "{form}");
    assert!(!form.contains("friday"), "{form}");
    assert!(form.contains("base: 11 chars"), "{form}");
    assert!(form.contains("insert: 7 chars"), "{form}");
}

/// `TOILE-UI-316`: the notes caret shifts past a peer's prefix and stays put
/// under a suffix.
#[test]
fn a_caret_keeps_its_place_under_a_peer_write() {
    // A prefix before the caret shifts it; a suffix after it does not.
    assert_eq!(
        caret_through("Hello world", Pos::<Utf16>::new(5), "Dear Hello world"),
        Pos::<Utf16>::new(10)
    );
    assert_eq!(
        caret_through("Hello world", Pos::<Utf16>::new(5), "Hello world!"),
        Pos::<Utf16>::new(5)
    );
    // A caret inside a removed run lands after its replacement.
    assert_eq!(
        caret_through("Hello world", Pos::<Utf16>::new(8), "Hello you"),
        Pos::<Utf16>::new(9)
    );
    // Offsets count UTF-16 units: an astral emoji is two.
    assert_eq!(
        caret_through("\u{1f600}ab", Pos::<Utf16>::new(3), "x\u{1f600}ab"),
        Pos::<Utf16>::new(4)
    );
    assert_eq!(
        caret_through("same", Pos::<Utf16>::new(2), "same"),
        Pos::<Utf16>::new(2)
    );
}

fn position(index: u32, count: u32) -> SlidePosition {
    SlidePosition::new(Pos::<Slide>::new(index), Len::<Slide>::new(count))
}

#[test]
fn counter_label_is_one_based() {
    let label = |i, n| slide_counter_label(position(i, n));
    assert_eq!(label(0, 10), "1 / 10");
    assert_eq!(label(2, 10), "3 / 10");
    assert_eq!(label(9, 10), "10 / 10");
}

#[test]
fn counter_label_empty_deck() {
    assert_eq!(slide_counter_label(position(0, 0)), "0 / 0");
}

/// A slide position keeps its index inside the deck (`UI-THREAD-060`).
#[test]
fn a_slide_position_stays_inside_its_deck() {
    assert_eq!(position(12, 10).index(), Pos::<Slide>::new(9));
    assert_eq!(position(3, 0).index(), Pos::<Slide>::ZERO);
    assert_eq!(slide_counter_label(position(12, 10)), "10 / 10");
}

#[test]
fn delta_none_on_no_change() {
    assert_eq!(notes_delta("hello", "hello"), None);
    assert_eq!(notes_delta("", ""), None);
}

#[test]
fn delta_pure_append() {
    // "abc" -> "abcd": insert "d" at 3, delete nothing.
    assert_eq!(
        notes_delta("abc", "abcd"),
        Some(TextDelta {
            at: Pos::<Char>::new(3),
            delete: Len::<Char>::ZERO,
            insert: "d".to_owned()
        })
    );
}

#[test]
fn delta_pure_prefix_insert() {
    // "bc" -> "abc": insert "a" at 0.
    assert_eq!(
        notes_delta("bc", "abc"),
        Some(TextDelta {
            at: Pos::<Char>::ZERO,
            delete: Len::<Char>::ZERO,
            insert: "a".to_owned()
        })
    );
}

#[test]
fn delta_pure_delete() {
    // "abcd" -> "abd": delete 1 codepoint at 2.
    assert_eq!(
        notes_delta("abcd", "abd"),
        Some(TextDelta {
            at: Pos::<Char>::new(2),
            delete: Len::<Char>::new(1),
            insert: String::new()
        })
    );
}

#[test]
fn delta_mid_string_replace() {
    // "abXYcd" -> "abZcd": at 2, delete "XY" (2), insert "Z".
    assert_eq!(
        notes_delta("abXYcd", "abZcd"),
        Some(TextDelta {
            at: Pos::<Char>::new(2),
            delete: Len::<Char>::new(2),
            insert: "Z".to_owned()
        })
    );
}

#[test]
fn delta_from_empty() {
    assert_eq!(
        notes_delta("", "hi"),
        Some(TextDelta {
            at: Pos::<Char>::ZERO,
            delete: Len::<Char>::ZERO,
            insert: "hi".to_owned()
        })
    );
}

#[test]
fn delta_to_empty() {
    assert_eq!(
        notes_delta("hi", ""),
        Some(TextDelta {
            at: Pos::<Char>::ZERO,
            delete: Len::<Char>::new(2),
            insert: String::new()
        })
    );
}

#[test]
fn delta_multibyte_indices_are_codepoints() {
    // Each "e-acute" is one codepoint but two bytes; inserting "!" after the
    // second must land at codepoint index 2, not a byte offset.
    assert_eq!(
        notes_delta("\u{e9}\u{e9}", "\u{e9}\u{e9}!"),
        Some(TextDelta {
            at: Pos::<Char>::new(2),
            delete: Len::<Char>::ZERO,
            insert: "!".to_owned()
        })
    );
}

#[test]
fn delta_multibyte_mid_replace() {
    // "a-cafe-b" style: replace the middle multibyte run, prefix/suffix
    // trimmed by codepoint. "x\u{e9}y" -> "x\u{fc}y": at 1, delete 1, insert
    // the new codepoint.
    assert_eq!(
        notes_delta("x\u{e9}y", "x\u{fc}y"),
        Some(TextDelta {
            at: Pos::<Char>::new(1),
            delete: Len::<Char>::new(1),
            insert: "\u{fc}".to_owned()
        })
    );
}

#[test]
fn delta_repeated_char_prefers_prefix() {
    // "aaa" -> "aa": one deletion. Prefix eats 2, suffix 0 (capped by the
    // remaining length), so delete 1 at index 2.
    assert_eq!(
        notes_delta("aaa", "aa"),
        Some(TextDelta {
            at: Pos::<Char>::new(2),
            delete: Len::<Char>::new(1),
            insert: String::new()
        })
    );
}

/// `TOILE-UI-472`: a move in the lower third shows the bar. A move above it
/// leaves the bar as it is, and the linger timer hides it.
#[test]
fn a_move_in_the_lower_third_shows_the_bar() {
    let h = Px::<View>::new(900.0);
    let at = |y: f32| Px::<View>::new(y);
    assert_eq!(
        bar_after_move(at(600.0), h, BarShown::Hidden),
        BarShown::Shown
    );
    assert_eq!(
        bar_after_move(at(899.0), h, BarShown::Hidden),
        BarShown::Shown
    );
    assert_eq!(
        bar_after_move(at(599.0), h, BarShown::Hidden),
        BarShown::Hidden
    );
    assert_eq!(
        bar_after_move(at(10.0), h, BarShown::Shown),
        BarShown::Shown
    );
    assert_eq!(
        bar_after_move(at(f32::NAN), h, BarShown::Hidden),
        BarShown::Hidden
    );
    assert_eq!(BAR_LINGER, std::time::Duration::from_secs(2));
}

/// `TOILE-UI-469`: leaving the whole screen the show held ends the show. A
/// refusal of the browser, which never gave the whole screen, ends nothing.
#[test]
fn leaving_the_whole_screen_ends_the_show() {
    use crate::message::PresentMode::{Editing, Presenting};
    use Screen::{Whole, Windowed};
    assert_eq!(
        after_screen_change(Windowed, Whole, Presenting),
        (Whole, ShowEnds::Stays)
    );
    assert_eq!(
        after_screen_change(Whole, Windowed, Presenting),
        (Windowed, ShowEnds::Ends)
    );
    assert_eq!(
        after_screen_change(Windowed, Windowed, Presenting),
        (Windowed, ShowEnds::Stays)
    );
    assert_eq!(
        after_screen_change(Whole, Windowed, Editing),
        (Windowed, ShowEnds::Stays)
    );
}

/// `TOILE-UI-489`: the two buttons step the size of the notes, inside its
/// bounds.
#[test]
fn the_notes_size_steps_inside_its_bounds() {
    assert_eq!(notes_size(NOTES_START, Sizing::Larger), Px::new(22.0));
    assert_eq!(notes_size(NOTES_START, Sizing::Smaller), Px::new(18.0));
    assert_eq!(notes_size(NOTES_MAX, Sizing::Larger), NOTES_MAX);
    assert_eq!(notes_size(NOTES_MIN, Sizing::Smaller), NOTES_MIN);
}

/// `TOILE-UI-487`: the elapsed time runs, pauses, runs again from where it
/// stopped, and resets to zero; it prints as minutes and seconds.
#[test]
fn the_elapsed_time_pauses_and_resets() {
    use ambre_core::{Instant, PageLoad};
    let at = |ms: u64| Instant::<PageLoad>::new(ms as f64);
    let clock = Elapsed::started(at(0));
    assert_eq!(clock_label(clock.at(at(65_000))), "1:05");
    let paused = clock.toggled(at(65_000));
    assert!(!paused.is_running());
    assert_eq!(clock_label(paused.at(at(500_000))), "1:05");
    let resumed = paused.toggled(at(500_000));
    assert_eq!(clock_label(resumed.at(at(510_000))), "1:15");
    assert_eq!(
        clock_label(resumed.reset(at(510_000)).at(at(512_000))),
        "0:02"
    );
    assert_eq!(clock_label(std::time::Duration::from_secs(3725)), "1:02:05");
}
