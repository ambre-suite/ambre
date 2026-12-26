use super::*;

fn ten_a_char(text: &str) -> Px<Surface> {
    Px::<Surface>::new(10.0 * text.chars().count() as f64)
}

fn shown(text: &str, overwide: Overwide, room: f64) -> String {
    let content = CellContent {
        overwide,
        ..CellContent::plain(text)
    };
    narrow_number(&content, Px::<Surface>::new(room), ten_a_char).text
}

/// `TRAME-UI-266`: the marks fill the room, and a room too narrow for one
/// still shows one.
#[test]
fn a_formatted_number_shows_the_marks_its_room_holds() {
    for text in ["1 234.50", "314.2%", "2026-09-29", "\u{20ac}9,999.00"] {
        assert_eq!(shown(text, Overwide::Marks, 45.0), "####", "{text}");
    }
    assert_eq!(shown("314.2%", Overwide::Marks, 3.0), "#");
}

/// `TRAME-UI-267`: a number in General keeps the most decimals its room
/// holds, in the decimal mark it shows. It shows marks only when its whole
/// part is too wide.
#[test]
fn a_general_number_rounds_before_it_shows_marks() {
    let general = |text, room| shown(text, Overwide::Round, room);
    assert_eq!(general("3.14159", 60.0), "3.1416");
    assert_eq!(general("3,14159", 60.0), "3,1416");
    assert_eq!(general("-3.14159", 50.0), "-3.14");
    assert_eq!(general("-.55555", 50.0), "-0.56");
    assert_eq!(general("1234.5678", 50.0), "1235");
    // A half goes away from zero, as in every other text (`TRAME-395`).
    assert_eq!(general("2.675", 40.0), "2.68");
    assert_eq!(general("1234.5", 50.0), "1235");
    // A rounding that leaves zeros drops them, and the mark with them.
    assert_eq!(general("9.99999", 40.0), "10");
    assert_eq!(general("-0.00012", 40.0), "0");
    // The whole part, or a number with no decimal, never loses a digit.
    assert_eq!(general("1234.5678", 30.0), "###");
    assert_eq!(general("123456", 30.0), "###");
    assert_eq!(general("1.5e10", 30.0), "###");
}
