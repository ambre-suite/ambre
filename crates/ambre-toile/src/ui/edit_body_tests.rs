use super::*;
use ambre_core::{OrderedStyle, StepDirection, TextAlign, Weight};

fn at(index: usize) -> Pos<Char> {
    Pos::<Char>::from_usize(index)
}

fn letters(from: usize, to: usize) -> Span<Char> {
    Span::new(at(from), at(to))
}

/// A body whose letters `from` to `to` are bold.
fn bold(text: &str, from: usize, to: usize) -> Body {
    let mut body = Body::from(text);
    body.restyle(letters(from, to), |look| look.weight = Some(Weight::Bold));
    body
}

/// A body whose every paragraph is an item of the first level.
fn items(text: &str, kind: ListKind) -> Body {
    let mut body = Body::from(text);
    body.realign(letters(0, text.chars().count()), |look| {
        TextEdit::List(Some(kind)).on_paragraph(look);
    });
    body
}

/// `TOILE-UI-501`: a letter typed after a bold one is bold, and one typed
/// before the bold word is not.
#[test]
fn a_typed_letter_takes_the_look_of_the_one_before_it() {
    let mut edit = BodyEdit::open(bold("a big cat", 2, 5));
    edit.follow("a bigs cat", Some(at(6)));
    assert_eq!(edit.body(), &bold("a bigs cat", 2, 6));
    edit.follow("a  bigs cat", Some(at(2)));
    assert_eq!(edit.body(), &bold("a  bigs cat", 3, 7));
}

/// A letter typed at the start of a paragraph takes the look of the next one,
/// not of the paragraph above.
#[test]
fn a_letter_typed_at_the_start_of_a_paragraph_reads_forward() {
    let mut edit = BodyEdit::open(bold("ab\ncd", 0, 2));
    edit.follow("ab\nxcd", Some(at(4)));
    assert_eq!(edit.body(), &bold("ab\nxcd", 0, 2));
}

/// The caret tells which of two equal letters was typed.
#[test]
fn a_letter_typed_beside_the_same_letter_is_placed_by_the_caret() {
    let mut edit = BodyEdit::open(bold("aa", 1, 2));
    edit.follow("aaa", Some(at(1)));
    assert_eq!(edit.body().run_at(at(0)).0.weight, None);
    assert_eq!(edit.body().run_at(at(2)).0.weight, Some(Weight::Bold));
}

/// A control used with nothing selected waits for the next letter, and a move
/// of the caret drops it.
#[test]
fn a_look_set_at_the_caret_is_the_look_of_the_next_letter() {
    let mut edit = BodyEdit::open("ab".into());
    edit.format(
        letters(1, 1),
        &TextEdit::Weight(Weight::Bold),
        &FontSpec::default(),
    );
    assert!(shown(&edit, 1, 1).0.base.unwrap().font.weight.is_bold());
    edit.follow("axb", Some(at(2)));
    assert_eq!(edit.body(), &bold("axb", 1, 2));

    edit.format(
        letters(0, 0),
        &TextEdit::Weight(Weight::Bold),
        &FontSpec::default(),
    );
    edit.follow("axb", Some(at(3)));
    edit.follow("axby", Some(at(4)));
    assert_eq!(edit.body(), &bold("axby", 1, 2), "the caret moved on");
}

/// What the controls show for the letters from `from` to `to`.
fn shown(edit: &BodyEdit, from: usize, to: usize) -> (StyleFold, TextShown) {
    edit.shown(letters(from, to), TextHost::Text, &ElementStyle::default())
}

/// `TOILE-UI-513`: the controls read the letters selected alone: on when each
/// has the look, and mixed when some do.
#[test]
fn the_controls_read_the_letters_selected() {
    let edit = BodyEdit::open(bold("a big cat", 2, 5));
    let (all, text) = shown(&edit, 2, 5);
    assert!(all.base.unwrap().font.weight.is_bold() && !all.mixed.bold.is_mixed());
    assert_eq!(text.letters.map(|n| n.to_usize()), Some(3));
    assert!(shown(&edit, 2, 6).0.mixed.bold.is_mixed());
    let (none, _) = shown(&edit, 6, 9);
    assert!(!none.base.unwrap().font.weight.is_bold() && !none.mixed.bold.is_mixed());
}

/// `TOILE-UI-507`: each marker a person types at the start of a plain
/// paragraph makes it an item, and the marker leaves the text.
#[test]
fn a_typed_marker_starts_a_list() {
    let starts = [
        ("- ", ListKind::Bullet),
        ("* ", ListKind::Bullet),
        ("1. ", ListKind::Ordered(OrderedStyle::Decimal)),
    ];
    for (typed, kind) in starts {
        let mut edit = BodyEdit::open("milk".into());
        let len = typed.chars().count();
        let mut done = Followed::Done;
        for upto in 1..=len {
            let so_far: String = typed.chars().take(upto).collect();
            done = edit.follow(&format!("{so_far}milk"), Some(at(upto)));
        }
        assert_eq!(done, Followed::Marker(letters(0, len)), "{typed:?}");
        edit.follow("milk", Some(at(0)));
        assert_eq!(edit.body(), &items("milk", kind), "{typed:?}");
    }
}

/// A marker inside a line, or in an item, is text.
#[test]
fn a_marker_elsewhere_stays_text() {
    let mut edit = BodyEdit::open("a -".into());
    assert_eq!(edit.follow("a - ", Some(at(4))), Followed::Done);
    let mut edit = BodyEdit::open(items("-", ListKind::Bullet));
    assert_eq!(edit.follow("- ", Some(at(2))), Followed::Done);
}

/// `TOILE-UI-507`: a new line of an item is an item of the same level.
#[test]
fn a_new_line_of_an_item_is_an_item() {
    let mut edit = BodyEdit::open(items("milk", ListKind::Bullet));
    edit.format(
        letters(0, 0),
        &TextEdit::Level(StepDirection::Forward),
        &FontSpec::default(),
    );
    edit.follow("milk\n", Some(at(5)));
    edit.follow("milk\nx", Some(at(6)));
    let looks: Vec<_> = edit
        .body()
        .paragraphs()
        .map(|(_, _, look)| look.list)
        .collect();
    assert_eq!(looks.len(), 2);
    assert!(looks[0].is_some());
    assert_eq!(looks[0], looks[1]);
}

/// `TOILE-UI-507`: `Enter` leaves an empty item and `Backspace` leaves an item
/// at its start. Elsewhere each key keeps its own meaning.
#[test]
fn an_item_is_left_one_level_at_a_time() {
    let mut edit = BodyEdit::open(items("milk\n", ListKind::Bullet));
    edit.format(
        letters(5, 5),
        &TextEdit::List(Some(ListKind::Bullet)),
        &FontSpec::default(),
    );
    assert!(!edit.leaves_item(Some(at(4)), ItemKey::Enter));
    assert!(edit.leaves_item(Some(at(5)), ItemKey::Enter));
    assert!(!edit.in_list(letters(5, 5)));

    edit.format(
        letters(0, 0),
        &TextEdit::Level(StepDirection::Forward),
        &FontSpec::default(),
    );
    assert!(!edit.leaves_item(Some(at(1)), ItemKey::Backspace));
    assert!(edit.leaves_item(Some(at(0)), ItemKey::Backspace));
    assert!(edit.in_list(letters(0, 0)), "still in the outer list");
    assert!(edit.leaves_item(Some(at(0)), ItemKey::Backspace));
    assert!(!edit.in_list(letters(0, 0)));
    assert!(!edit.leaves_item(Some(at(0)), ItemKey::Backspace));
}

/// A change of a look alone is a change to write, and one undone is not.
#[test]
fn a_change_of_look_alone_is_committed() {
    let mut edit = BodyEdit::open("ab".into());
    assert_eq!(edit.committed(), None);
    edit.format(
        letters(0, 1),
        &TextEdit::Align(TextAlign::Right),
        &FontSpec::default(),
    );
    assert!(edit.committed().is_some());
    let mut same = BodyEdit::open(bold("ab", 0, 1));
    same.format(
        letters(0, 1),
        &TextEdit::Weight(Weight::Bold),
        &FontSpec::default(),
    );
    assert_eq!(same.committed(), None);
}

/// A composition shows in the look of the letter before it.
#[test]
fn a_composition_takes_the_look_at_the_caret() {
    let edit = BodyEdit::open(bold("ab", 0, 1));
    assert_eq!(edit.composed(at(1), "xy"), bold("axyb", 0, 3));
}
