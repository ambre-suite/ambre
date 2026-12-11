use super::*;
use crate::message::Elements;
use ambre_draw::Rect;

/// A selection whose every id is gone reads neither a count nor a box,
/// never `0 selected`.
#[test]
fn empty_selection_shows_nothing() {
    let s = SelStats::default();
    assert_eq!(count_label(&s), None);
    assert_eq!(bounds_label(&s), None);
}

/// `TOILE-UI-107`: with no selection the band counts the board, as
/// `N items`, and shows no box, even when the reply carries one.
#[test]
fn no_selection_counts_the_items_of_the_board() {
    let board = |n| SelStats::board(Count::<Elements>::new(n));
    assert_eq!(count_label(&board(0)).as_deref(), Some("0 items"));
    assert_eq!(count_label(&board(1)).as_deref(), Some("1 item"));
    assert_eq!(count_label(&board(12)).as_deref(), Some("12 items"));
    let mut boxed = board(12);
    boxed.bounds = Some(Rect::new(0.0, 0.0, 10.0, 10.0));
    assert_eq!(bounds_label(&boxed), None);
    assert_eq!(boxed.selected(), Count::<Elements>::ZERO);
}

#[test]
fn single_element_shows_count_and_bounds() {
    // A lone element: its count and its own box.
    let s = SelStats::from_reply(
        Count::<Elements>::new(1),
        Some(Rect::new(240.0, 120.0, 460.0, 240.0)),
    );
    assert_eq!(count_label(&s).as_deref(), Some("1 selected"));
    assert_eq!(
        bounds_label(&s).as_deref(),
        Some("x 240 \u{b7} y 120 \u{b7} 220 \u{d7} 120")
    );
}

#[test]
fn multi_element_shows_count_and_bounds() {
    // Union rect (10,20)->(50,80): x=10 y=20 w=40 h=60.
    let s = SelStats::from_reply(
        Count::<Elements>::new(3),
        Some(Rect::new(10.0, 20.0, 50.0, 80.0)),
    );
    assert_eq!(count_label(&s).as_deref(), Some("3 selected"));
    assert_eq!(
        bounds_label(&s).as_deref(),
        Some("x 10 \u{b7} y 20 \u{b7} 40 \u{d7} 60")
    );
}

/// `TOILE-UI-054`: a fraction rounds to the nearest whole number, as
/// the mockup writes `220 \u{d7} 120`, and a value just below zero
/// reads `0`, never `-0`.
#[test]
fn world_values_read_as_whole_numbers() {
    let s = SelStats::from_reply(
        Count::<Elements>::new(2),
        Some(Rect::new(1.25, -0.2, 221.0, 120.04)),
    );
    // x=1.25 -> "1", y=-0.2 -> "0", w=219.75 -> "220", h=120.24 -> "120".
    assert_eq!(
        bounds_label(&s).as_deref(),
        Some("x 1 \u{b7} y 0 \u{b7} 220 \u{d7} 120"),
    );
}
