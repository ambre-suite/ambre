use super::*;

/// A key that moved the caret: the text stays.
fn kept(text: &str) -> DraftEdit<'_> {
    DraftEdit {
        before: text,
        after: text,
    }
}

/// The caret at the byte `at`, with no selection and no layout.
fn caret(at: usize) -> CaretAt {
    CaretAt {
        caret: Some(Pos::<Byte>::from_usize(at)),
        ..CaretAt::default()
    }
}

/// A move by a char says the char after the caret, by its name for a
/// space, a line break or the end. A move by a word says the word
/// (`MURMURE-571`).
#[test]
fn a_move_says_the_char_or_the_word_after_the_caret() {
    let text = "one two\nthree";
    let say = |say, at| said(say, kept(text), caret(at));
    assert_eq!(say(Say::Char, 0).as_deref(), Some("o"));
    assert_eq!(say(Say::Char, 3).as_deref(), Some("space"));
    assert_eq!(say(Say::Char, 7).as_deref(), Some("new line"));
    assert_eq!(say(Say::Char, text.len()).as_deref(), Some("blank"));
    assert_eq!(say(Say::Word, 4).as_deref(), Some("two"));
    assert_eq!(say(Say::Word, 3).as_deref(), Some("space"));
    assert_eq!(
        said(Say::Char, kept(text), CaretAt::default()),
        None,
        "no caret, nothing said"
    );
    assert_eq!(
        say(Say::Char, 99),
        None,
        "a caret past the text says nothing"
    );
}

/// A move by a line says the line of the caret, between its breaks, and
/// an empty line says `blank` (`MURMURE-571`).
#[test]
fn a_line_move_says_the_line_of_the_caret() {
    let text = "one\n\nthree";
    let say = |at| said(Say::Line, kept(text), caret(at));
    assert_eq!(say(1).as_deref(), Some("one"));
    assert_eq!(say(4).as_deref(), Some("blank"));
    assert_eq!(say(text.len()).as_deref(), Some("three"));
}

/// A line move on a draft the layout wraps says the line drawn, not the
/// text between its breaks (`MURMURE-576`).
#[test]
fn a_line_move_says_the_line_drawn() {
    let text = "one two three\nfour";
    let say = |drawn: Option<std::ops::Range<usize>>| {
        let at = CaretAt {
            drawn: drawn.map(Span::<Byte>::from_usize_range),
            ..caret(5)
        };
        said(Say::Line, kept(text), at)
    };
    assert_eq!(say(Some(4..8)).as_deref(), Some("two"));
    assert_eq!(say(None).as_deref(), Some("one two three"), "no layout");
    assert_eq!(
        say(Some(4..99)).as_deref(),
        Some("one two three"),
        "a line off the text falls back to the breaks"
    );
}

/// A delete says what it took: a char by its name, more by their text.
/// An edit that took nothing says nothing (`MURMURE-572`).
#[test]
fn a_delete_says_what_it_took() {
    let take = |before, after| {
        said(
            Say::Removed,
            DraftEdit { before, after },
            CaretAt::default(),
        )
    };
    assert_eq!(take("one two", "one tw").as_deref(), Some("o"));
    assert_eq!(take("one two", "onetwo").as_deref(), Some("space"));
    assert_eq!(take("one two", "one ").as_deref(), Some("two"));
    assert_eq!(take("aaa", "aa").as_deref(), Some("a"), "a repeated char");
    assert_eq!(take("é!", "!").as_deref(), Some("é"));
    assert_eq!(take("one", "one!"), None, "a key that typed");
    assert_eq!(take("one", "ox"), None, "a replace is not a delete");
    assert_eq!(take("one", "one"), None);
}

/// A move that leaves a selection says the text selected
/// (`MURMURE-573`).
#[test]
fn a_selection_says_its_text() {
    let text = "one two";
    let at = CaretAt {
        selection: Some(Span::<Byte>::from_usize_range(4..7)),
        ..CaretAt::default()
    };
    let said = said(Say::Char, kept(text), at);
    assert_eq!(said.as_deref(), Some("two, selected"));
}

/// The draft is said whole, trimmed and clipped, and an empty one says
/// `blank` (`MURMURE-574`).
#[test]
fn the_draft_is_said_by_its_start() {
    let draft = |after: &str| {
        let edit = DraftEdit { before: "", after };
        said(Say::Draft, edit, CaretAt::default())
    };
    assert_eq!(draft("  hi \n").as_deref(), Some("hi"));
    assert_eq!(draft(" ").as_deref(), Some("blank"));
    let long = "a".repeat(TEXT_LIMIT.to_usize() + 5);
    assert_eq!(
        draft(&long).map(|s| Len::<Char>::of(s.chars().count())),
        Some(TEXT_LIMIT)
    );
}
