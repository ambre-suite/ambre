//! A marker typed at the start of a paragraph starts a list
//! (`features/ambre-spec-prose-lists.md section 1.7`).

use super::*;
use crate::message::{BlockType, HeadingLevel, ListStyle, OrderedStyle};

const DECIMAL: ListStyle = ListStyle::Ordered(OrderedStyle::Decimal);

/// The text of a block, its type and its marker, on the Logic side.
fn state_of(rig: &Rig, block: BlockId) -> (String, BlockType, Option<ListStyle>) {
    (
        rig.logic.text_of(&block).expect("a live block"),
        rig.logic.block_type_of(&block).expect("a live block"),
        rig.logic.list_style_of(&block),
    )
}

/// What a block that stayed a paragraph reads.
fn paragraph(text: &str) -> (String, BlockType, Option<ListStyle>) {
    (text.to_owned(), BlockType::Paragraph, None)
}

fn item(text: &str, style: ListStyle) -> (String, BlockType, Option<ListStyle>) {
    (text.to_owned(), BlockType::ListItem, Some(style))
}

/// Deliver what is in flight, and take the layout it answers.
fn settle(rig: &mut Rig) {
    rig.deliver();
    rig.lay();
}

/// Type `text` one key at a time, each answered before the next.
fn type_slowly(rig: &mut Rig, text: &str) {
    for key in text.chars() {
        rig.type_text(&key.to_string());
        settle(rig);
    }
}

/// A rig over one paragraph, with the caret at its start.
fn at_the_start_of(text: &str) -> (Rig, BlockId) {
    let mut rig = Rig::new(&[text]);
    let block = rig.blocks()[0];
    rig.ui.set_caret((block, Pos::<DocChar>::ZERO));
    (rig, block)
}

/// `PROSE-FEAT-450`, `PROSE-FEAT-451`: the marker makes the item and leaves
/// the text. The rest stays, and the caret stands before it.
#[test]
fn a_marker_typed_at_the_start_of_a_paragraph_starts_a_list() {
    for (marker, style) in [
        ("- ", ListStyle::Bullet),
        ("* ", ListStyle::Bullet),
        ("1. ", DECIMAL),
    ] {
        for rest in ["", "hello"] {
            let (mut rig, block) = at_the_start_of(rest);
            type_slowly(&mut rig, marker);
            assert_eq!(state_of(&rig, block), item(rest, style), "{marker:?}");
            assert_eq!(rig.caret().offset, Pos::<DocChar>::ZERO);
            type_slowly(&mut rig, "x");
            assert_eq!(state_of(&rig, block), item(&format!("x{rest}"), style));
            assert_eq!(
                rig.ui.shown_text(block).as_deref(),
                Some(format!("x{rest}").as_str())
            );
        }
    }
}

/// `PROSE-FEAT-450`: a paragraph of a table cell takes a list too.
#[test]
fn a_marker_typed_in_a_table_cell_starts_a_list() {
    use crate::logic::tables::tests::{cell_at, first_block_of, the_table};
    let mut rig = Rig::new(&["one"]);
    let blocks = rig.blocks();
    rig.logic.handle_command(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(blocks[0]),
        rows: Len::<ambre_bus::app::grid::Row>::new(1),
        cols: Len::<ambre_bus::app::grid::Col>::new(1),
    });
    rig.lay();
    let table = the_table(&rig.logic);
    let cell = crate::logic::outcome::block_id(first_block_of(
        &rig.logic,
        cell_at(&rig.logic, table, 0, 0),
    ));
    rig.ui.set_caret((cell, Pos::<DocChar>::ZERO));
    type_slowly(&mut rig, "- x");
    assert_eq!(state_of(&rig, cell), item("x", ListStyle::Bullet));
}

/// `PROSE-FEAT-453`: one undo gives the typed characters back in a plain
/// paragraph, with the caret after them. The next key starts no list again.
#[test]
fn one_undo_gives_the_typed_marker_back() {
    for marker in ["- ", "* ", "1. "] {
        let (mut rig, block) = at_the_start_of("hello");
        type_slowly(&mut rig, marker);
        rig.key(ProseKey::Undo, false, true);
        settle(&mut rig);
        assert_eq!(state_of(&rig, block), paragraph(&format!("{marker}hello")));
        assert_eq!(rig.caret().offset.to_usize(), marker.len());
        type_slowly(&mut rig, "milk ");
        let whole = format!("{marker}milk hello");
        assert_eq!(state_of(&rig, block), paragraph(&whole));
    }
}

/// `PROSE-UI-504`: keys that wait for no answer land in the item, in order.
/// The view may hold them apart, or as one run.
#[test]
fn text_typed_right_after_a_marker_lands_in_the_item() {
    let (mut rig, block) = at_the_start_of("");
    for key in ["1", ".", " ", "a", "b"] {
        rig.type_text(key);
    }
    settle(&mut rig);
    assert_eq!(state_of(&rig, block), item("ab", DECIMAL));
    assert_eq!(rig.caret().offset, Pos::<DocChar>::new(2));

    // Behind a split the view holds the keys, and replays them as one run.
    let mut rig = Rig::new(&["hello"]);
    let block = rig.blocks()[0];
    rig.ui.set_caret((block, Pos::<DocChar>::new(5)));
    rig.key(ProseKey::Enter, false, false);
    for key in ["-", " ", "a", "b"] {
        rig.type_text(key);
    }
    settle(&mut rig);
    let opened = rig.blocks()[1];
    assert_eq!(state_of(&rig, block), paragraph("hello"));
    assert_eq!(state_of(&rig, opened), item("ab", ListStyle::Bullet));
    assert_eq!(rig.caret().offset, Pos::<DocChar>::new(2));
}

/// `PROSE-FEAT-453`: the marker, the undo and the text after
/// it, with no answer between them.
#[test]
fn an_undo_pressed_before_the_list_answers_gives_the_marker_back() {
    let (mut rig, block) = at_the_start_of("");
    rig.type_text("-");
    rig.type_text(" ");
    rig.key(ProseKey::Undo, false, true);
    for key in ["m", "i", "l", "k"] {
        rig.type_text(key);
    }
    settle(&mut rig);
    assert_eq!(state_of(&rig, block), paragraph("- milk"));
}

/// `PROSE-UI-504`: a paste right after a marker waits for the list, and lands
/// at the start of the item.
#[test]
fn a_paste_right_after_a_marker_lands_in_the_item() {
    let (mut rig, block) = at_the_start_of("");
    rig.type_text("-");
    rig.type_text(" ");
    rig.input(ProseInput::Paste {
        text: "one\ntwo".to_owned(),
        html: None,
        rich: None,
    });
    settle(&mut rig);
    assert_eq!(state_of(&rig, block), item("one", ListStyle::Bullet));
    assert_eq!(
        rig.logic.text_of(&rig.blocks()[1]).as_deref(),
        Some("two"),
        "the second line is a block of its own"
    );
}

/// `PROSE-UI-504`: a split answered, and no layout of the paragraph it opened
/// yet. The marker is read off the draft.
#[test]
fn a_marker_typed_before_the_layout_of_its_paragraph_starts_a_list() {
    let mut rig = Rig::new(&["hello"]);
    let block = rig.blocks()[0];
    rig.ui.set_caret((block, Pos::<DocChar>::new(5)));
    rig.key(ProseKey::Enter, false, false);
    rig.deliver();
    rig.type_text("-");
    rig.deliver();
    rig.type_text(" ");
    settle(&mut rig);
    let opened = rig.blocks()[1];
    assert_eq!(state_of(&rig, opened), item("", ListStyle::Bullet));
}

/// `PROSE-FEAT-454`: a marker after other text is text, typed key by key or
/// handed as one run, as a dictation does. The view asks for no list.
#[test]
fn a_marker_typed_after_other_text_stays_text() {
    for marker in ["- ", "* ", "1. "] {
        for one_run in [false, true] {
            let (mut rig, block) = at_the_start_of("a");
            rig.ui.set_caret((block, Pos::<DocChar>::new(1)));
            if one_run {
                rig.type_text(marker);
                settle(&mut rig);
            } else {
                type_slowly(&mut rig, marker);
            }
            assert_eq!(state_of(&rig, block), paragraph(&format!("a{marker}")));
            assert!(
                !rig.sent
                    .iter()
                    .any(|sent| matches!(sent, ProseCommand::StartTypedList { .. })),
                "{marker:?}, one run {one_run}"
            );
        }
    }
}

/// `PROSE-FEAT-454`: an item, a heading and a code block keep their kind and
/// take the characters. No refusal reaches the person.
#[test]
fn a_marker_typed_in_a_block_that_is_no_plain_paragraph_stays_text() {
    for init in [
        BlockInit::ListItem { style: DECIMAL },
        BlockInit::Heading {
            level: HeadingLevel::H2,
        },
        BlockInit::CodeBlock { lang: None },
    ] {
        let mut rig = Rig::new(&["intro"]);
        append(&mut rig.logic, init.clone(), "x");
        rig.lay();
        let block = rig.blocks()[1];
        let was = state_of(&rig, block);
        rig.ui.set_caret((block, Pos::<DocChar>::ZERO));
        type_slowly(&mut rig, "- ");
        let now = state_of(&rig, block);
        assert_eq!(now, ("- x".to_owned(), was.1, was.2), "{init:?}");
    }
}

/// `PROSE-FEAT-455`: a paste and a drop of a marker write text.
#[test]
fn a_pasted_or_a_dropped_marker_stays_text() {
    let (mut rig, block) = at_the_start_of("hello");
    rig.input(ProseInput::Paste {
        text: "- ".to_owned(),
        html: None,
        rich: None,
    });
    settle(&mut rig);
    assert_eq!(state_of(&rig, block), paragraph("- hello"));

    let (mut rig, block) = at_the_start_of("hello");
    let (x, y) = rig.point_of(block, 0);
    rig.input(ProseInput::Drop {
        at: view_at(x - 1.0, y),
        text: "- ".to_owned(),
    });
    settle(&mut rig);
    assert_eq!(state_of(&rig, block), paragraph("- hello"));
}

/// `PROSE-FEAT-457`: a preview that reads as a marker starts nothing. The end
/// of the composition commits the text, and the text then counts as typed.
#[test]
fn a_composed_marker_starts_a_list_once_it_is_committed() {
    let (mut rig, block) = at_the_start_of("hello");
    rig.input(ProseInput::Compose("- ".to_owned()));
    settle(&mut rig);
    assert!(rig.sent.is_empty());
    assert_eq!(state_of(&rig, block), paragraph("hello"));
    rig.input(ProseInput::ComposeEnd("- ".to_owned()));
    settle(&mut rig);
    assert_eq!(state_of(&rig, block), item("hello", ListStyle::Bullet));
}

/// `PROSE-FEAT-458`: a collaborator's text lands before the marker while it is
/// in flight. The paragraph starts with that text, so the marker stays.
#[test]
fn a_remote_insertion_before_a_marker_in_flight_keeps_it_as_text() {
    let (mut rig, block) = at_the_start_of("");
    type_slowly(&mut rig, "-");
    let mut other = a_collaborator(&rig);
    rig.type_text(" ");
    receive(
        &mut rig,
        &mut other,
        ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: "Bob ".to_owned(),
        },
    );
    rig.type_text("x");
    settle(&mut rig);
    let (text, kind, _) = state_of(&rig, block);
    assert_eq!(kind, BlockType::Paragraph);
    assert!(text.contains("- x"), "{text:?}");
    assert_eq!(rig.ui.shown_text(block), Some(text));
}
