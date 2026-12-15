use std::ops::Range;
use std::slice::from_ref;

use super::*;

fn mark(style: TextStyle, range: Range<usize>) -> StyleMark {
    StyleMark {
        style,
        range: Span::<Char>::from_usize_range(range),
    }
}

/// The draft once the marker `text` closes at its end leaves it, and the
/// chars of the text that took the style.
fn converted(text: &str) -> Option<(String, Range<usize>, TextStyle)> {
    let closed = closed(text, Pos::<Byte>::from_usize(text.len()), &[])?;
    let after = closed.apply(text).after;
    Some((after, closed.range(text).to_usize_range(), closed.style))
}

/// The draft once the break that ends `text` closes the marker of its
/// line, and the chars of the text that took the style.
fn broken(text: &str) -> Option<(String, Range<usize>, TextStyle)> {
    let closed = closed_by_break(text, Pos::<Byte>::from_usize(text.len()), &[])?;
    let after = closed.apply(text).after;
    Some((after, closed.range(text).to_usize_range(), closed.style))
}

/// Each marker becomes its mark as it closes, and its chars leave the
/// draft (`MURMURE-197`).
#[test]
fn each_marker_becomes_its_mark_as_it_closes() {
    let site = TextStyle::Link("https://ambre.dev".into());
    let cases = [
        ("say **done**", "say done", 4..8, TextStyle::Bold),
        ("an _aside_", "an aside", 3..8, TextStyle::Italic),
        ("run `ls -a`", "run ls -a", 4..9, TextStyle::Code),
        ("see [site](https://ambre.dev)", "see site", 4..8, site),
        ("é **ü ö**", "é ü ö", 2..5, TextStyle::Bold),
    ];
    for (typed, after, range, style) in cases {
        assert_eq!(
            converted(typed),
            Some((after.to_owned(), range, style)),
            "{typed}"
        );
    }

    // The caret closes the marker before it, on its own line.
    let text = "a\n**b** tail";
    let closed =
        closed(text, Pos::<Byte>::from_usize("a\n**b**".len()), &[]).expect("closed at the caret");
    assert_eq!(
        closed.apply(text),
        Unmarked {
            between: "a\n**b tail".to_owned(),
            after: "a\nb tail".to_owned(),
        }
    );
    assert_eq!(closed.range(text), Span::<Char>::from_usize_range(2..3));
    assert_eq!(
        super::closed("é", Pos::<Byte>::new(1), &[]),
        None,
        "not a char boundary"
    );
}

/// Text that only looks like a marker stays text.
#[test]
fn a_marker_that_holds_no_text_or_no_address_stays_text() {
    for typed in [
        "****",
        "** x**",
        "**x **",
        "**a\nb**",
        "snake_case_",
        "__",
        "``",
        "```",
        "` `",
        "[x](javascript:alert(1))",
        "[x](ftp://host)",
        "[](https://ambre.dev)",
        "[ x](https://ambre.dev)",
        "[a]b](https://ambre.dev)",
        "plain",
    ] {
        assert_eq!(converted(typed), None, "{typed}");
    }
    assert!(
        converted("call _now_").is_some(),
        "an italic opens at a word's start"
    );
}

/// A block marker at the start of a line becomes its mark as it closes
/// (`MURMURE-563`). A quote or a list item closes on its line break or on
/// the send, and a code block on its closing fence.
#[test]
fn each_block_marker_becomes_its_mark_as_it_closes() {
    let lines = [
        ("> said\n", "said\n", 0..5, TextStyle::Quote),
        ("a\n- item\n", "a\nitem\n", 2..7, TextStyle::List),
        ("> é ü\n", "é ü\n", 0..4, TextStyle::Quote),
    ];
    for (typed, after, range, style) in lines {
        assert_eq!(
            broken(typed),
            Some((after.to_owned(), range, style)),
            "{typed}"
        );
    }
    let blocks = [
        ("```let x```", "let x", 0..5),
        ("hi\n```\nfn a\nfn b\n```", "hi\nfn a\nfn b", 3..12),
    ];
    for (typed, after, range) in blocks {
        assert_eq!(
            converted(typed),
            Some((after.to_owned(), range, TextStyle::CodeBlock)),
            "{typed}"
        );
    }

    // Text typed after the break in the same frame leaves the line found.
    let text = "> one\n two";
    let closed = closed_by_break(text, Pos::<Byte>::from_usize(text.len()), &[])
        .expect("closed at the break");
    assert_eq!(closed.apply(text).after, "one\n two");
    assert_eq!(closed.range(text), Span::<Char>::from_usize_range(0..4));
    assert_eq!(closed_by_break("no break", Pos::<Byte>::new(8), &[]), None);
    assert_eq!(
        closed_by_break("é\n", Pos::<Byte>::new(1), &[]),
        None,
        "not a char boundary"
    );

    // The send closes the marker of the last line, and only of it.
    let sent = |text: &str| {
        let closed = closed_at_send(text, &[])?;
        Some((
            closed.apply(text).after,
            closed.range(text).to_usize_range(),
            closed.style,
        ))
    };
    let quote = Some(("a\nlast".to_owned(), 2..6, TextStyle::Quote));
    assert_eq!(sent("a\n> last"), quote);
    assert_eq!(
        sent("- one"),
        Some(("one".to_owned(), 0..3, TextStyle::List))
    );
    assert_eq!(sent("> a\nplain"), None, "the last line holds no marker");
}

/// A block marker that holds no text, or sits past a line's start,
/// stays text.
#[test]
fn a_block_marker_that_holds_no_text_stays_text() {
    for typed in ["> \n", "-  \n", "a > b\n", ">no space\n", "plain\n"] {
        assert_eq!(broken(typed), None, "{typed:?}");
    }
    for typed in ["``````", "```\n```", "a ```b```", "````b```"] {
        assert_eq!(converted(typed), None, "{typed:?}");
    }
    assert_eq!(closed_at_send("> ", &[]), None);
}

/// A block marker typed in a code block stays text (`MURMURE-198`).
#[test]
fn a_block_marker_typed_in_a_code_block_stays_text() {
    let text = "fn a\n> b\n";
    assert_eq!(
        closed_by_break(
            text,
            Pos::<Byte>::from_usize(text.len()),
            from_ref(&Span::<Char>::from_usize_range(0..9))
        ),
        None
    );
    assert_eq!(
        closed_at_send("fn a\n- b", from_ref(&Span::<Char>::from_usize_range(0..8))),
        None
    );
    assert!(
        closed_by_break(text, Pos::<Byte>::from_usize(text.len()), &[]).is_some(),
        "the same line outside code"
    );
    let text = "```\n> b\n";
    assert_eq!(
        closed_by_break(text, Pos::<Byte>::from_usize(text.len()), &[]),
        None,
        "under a fence still open"
    );
}

/// A marker that touches inline code stays text (`MURMURE-198`).
#[test]
fn a_marker_typed_in_code_stays_text() {
    let text = "`a **b**`";
    let caret = "`a **b**".len();
    assert_eq!(
        closed(
            text,
            Pos::<Byte>::from_usize(caret),
            from_ref(&Span::<Char>::from_usize_range(1..8))
        ),
        None,
        "inside a code run"
    );
    let text = "**a`b`c**";
    assert_eq!(
        closed(
            text,
            Pos::<Byte>::from_usize(text.len()),
            from_ref(&Span::<Char>::from_usize_range(3..4))
        ),
        None,
        "around a code run"
    );
    assert!(
        closed(text, Pos::<Byte>::from_usize(text.len()), &[]).is_some(),
        "the same marker outside code"
    );
    let text = "x **b**";
    assert!(
        closed(
            text,
            Pos::<Byte>::from_usize(text.len()),
            from_ref(&Span::<Char>::from_usize_range(0..1))
        )
        .is_some(),
        "code beside the marker leaves it a marker"
    );
}

/// `Ctrl` with `b`, `i` and `e`, and `Ctrl+Shift+X`, name their style, and
/// any other chord none (`MURMURE-431`).
#[test]
fn a_chord_names_its_style() {
    use ambre_commands::{Key, KeyBinding, ModifierKeys};
    let primary = |key: char| KeyBinding::primary(KeyChar::new(key));
    assert_eq!(chord_style(primary('b')), Some(TextStyle::Bold));
    assert_eq!(chord_style(primary('I')), Some(TextStyle::Italic));
    assert_eq!(chord_style(primary('e')), Some(TextStyle::Code));
    let strike = KeyBinding::primary_shift(KeyChar::new('X'));
    assert_eq!(chord_style(strike), Some(TextStyle::Strike));
    for chord in [
        primary('x'),
        KeyBinding::primary_shift(KeyChar::B),
        KeyBinding::new(ModifierKeys::PRIMARY, Key::Space),
        KeyBinding::new(ModifierKeys::PRIMARY, Key::Enter),
        KeyBinding::new(
            ModifierKeys::PRIMARY,
            Key::F(ambre_commands::FunctionKey::F2),
        ),
    ] {
        assert_eq!(chord_style(chord), None, "{chord:?}");
    }
    for key in ["*", "_", "`", ")"] {
        assert!(closes(key), "{key}");
    }
    assert!(!closes("a") && !closes("**"));
}

/// A run follows the text through an edit, and text typed at either end
/// stays out of it.
#[test]
fn a_style_follows_the_text_through_an_edit() {
    let bold = |range| vec![mark(TextStyle::Bold, range)];
    let kept = |before, after| kept_styles(DraftEdit { before, after }, &bold(2..6));
    assert_eq!(kept("a bold", "a bold!"), bold(2..6), "typed at its end");
    assert_eq!(kept("a bold", "a Xbold"), bold(3..7), "typed at its start");
    assert_eq!(kept("a bold", "a boXld"), bold(2..7), "typed inside");
    assert_eq!(kept("a bold", "Xa bold"), bold(3..7), "typed before");
    assert_eq!(kept("a bold", "a bd"), bold(2..4), "cut inside");
    assert_eq!(kept("a bold", "a ld"), bold(2..4), "cut at its start");
    assert_eq!(kept("a bold", "a "), [], "cut whole");
    assert_eq!(kept("a bold", "a bXX"), bold(2..5), "chars replaced inside");
    assert_eq!(kept("a bold x", "a bo"), bold(2..4), "cut past its end");
}

/// The debug form of an edit names the length of each text, never a
/// char of it: a draft is plaintext.
#[test]
fn an_edit_debugs_its_lengths_alone() {
    let edit = DraftEdit {
        before: "secret draft",
        after: "secret",
    };
    let shown = format!("{edit:?}");
    assert!(!shown.contains("secret"), "{shown}");
    assert!(shown.contains("before: ByteCount(12)"), "{shown}");
    assert!(shown.contains("after: ByteCount(6)"), "{shown}");
    let unmarked = Unmarked {
        between: "a **secret".to_owned(),
        after: "a secret".to_owned(),
    };
    let shown = format!("{unmarked:?}");
    assert!(!shown.contains("secret"), "{shown}");
    assert!(shown.contains("between: ByteCount(10)"), "{shown}");
    assert!(shown.contains("after: ByteCount(8)"), "{shown}");
}

/// A chord puts its style on the selection, and takes it off a
/// selection it covers whole (`MURMURE-431`).
#[test]
fn a_chord_puts_a_style_on_or_takes_it_off() {
    let bold = TextStyle::Bold;
    let on = toggled(&[], &bold, Span::<Char>::from_usize_range(2..4));
    assert_eq!(on, [mark(bold.clone(), 2..4)]);
    assert_eq!(
        toggled(&on, &bold, Span::<Char>::from_usize_range(2..4)),
        []
    );
    assert_eq!(
        toggled(
            &[mark(bold.clone(), 0..4)],
            &bold,
            Span::<Char>::from_usize_range(1..2)
        ),
        [mark(bold.clone(), 0..1), mark(bold.clone(), 2..4)]
    );
    assert_eq!(
        toggled(
            &[mark(bold.clone(), 0..4)],
            &bold,
            Span::<Char>::from_usize_range(3..6)
        ),
        [mark(bold.clone(), 0..6)],
        "a selection half covered takes the style"
    );
    let italic = mark(TextStyle::Italic, 0..4);
    assert_eq!(
        toggled(
            &[italic.clone(), mark(bold.clone(), 0..4)],
            &bold,
            Span::<Char>::from_usize_range(0..4)
        ),
        from_ref(&italic),
        "another style stays"
    );
    assert_eq!(
        toggled(
            from_ref(&italic),
            &bold,
            Span::<Char>::from_usize_range(2..2)
        ),
        [italic]
    );
}

/// The bar presses a control whose style covers the selection whole,
/// half-presses one covering part of it, and leaves the rest
/// (`MURMURE-432`). Another style counts for nothing.
#[test]
fn a_control_shows_how_much_of_the_selection_its_style_covers() {
    let bold = TextStyle::Bold;
    let styles = [mark(bold.clone(), 0..2), mark(bold.clone(), 2..4)];
    assert_eq!(
        cover(&styles, &bold, Span::<Char>::from_usize_range(1..4)),
        Cover::Whole,
        "two runs, one cover"
    );
    assert_eq!(
        cover(&styles, &bold, Span::<Char>::from_usize_range(3..6)),
        Cover::Part
    );
    assert_eq!(
        cover(&styles, &bold, Span::<Char>::from_usize_range(4..6)),
        Cover::None,
        "a run ending at it"
    );
    assert_eq!(
        cover(
            &styles,
            &TextStyle::Italic,
            Span::<Char>::from_usize_range(0..2)
        ),
        Cover::None
    );
    let shown: Vec<TextStyle> = MARK_BAR.iter().map(|(s, _)| s.clone()).collect();
    let chords: Vec<TextStyle> = MARK_CHORDS.iter().map(|(_, s)| s.clone()).collect();
    assert_eq!(shown, chords, "the bar shows the marks a chord takes");
}
