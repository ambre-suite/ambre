use super::*;
use crate::logic::ProseState;
use crate::logic::outcome::block_id;
use crate::message::DocChar;
use crate::message::{BlockInit, ProseCommand};
use ambre_core::index::{Len, Pos};

/// A document of one paragraph per string, in order.
fn document_of(paragraphs: &[&str]) -> ProseState {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    let mut last = state.root_blocks()[0];
    for (index, text) in paragraphs.iter().enumerate() {
        if index > 0 {
            state.handle_command(ProseCommand::InsertBlock {
                parent_id: None,
                after_id: Some(last),
                init: BlockInit::Paragraph,
                style_id: None,
            });
            last = *state.root_blocks().last().expect("a block was inserted");
        }
        state.handle_command(ProseCommand::InsertText {
            block_id: last,
            pos: Pos::<DocChar>::ZERO,
            text: (*text).to_owned(),
        });
    }
    state
}

fn count_of(paragraphs: &[&str]) -> WordCount {
    let state = document_of(paragraphs);
    compute_word_count(state.document(), state.roots())
}

#[test]
fn an_empty_document_counts_zero_for_the_four_counts() {
    let state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    assert_eq!(
        compute_word_count(state.document(), state.roots()),
        WordCount::default()
    );
}

#[test]
fn a_character_is_a_grapheme_cluster_and_not_a_code_point() {
    // An accented letter written as two code points, and a family emoji
    // joined from seven: two characters to the reader.
    let count = count_of(&["e\u{301}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}"]);
    assert_eq!(count.characters.get(), 2);
    assert_eq!(count.characters_with_spaces.get(), 2);
}

/// `PROSE-FEAT-471`: the typographic forms count the words the typed
/// characters count.
#[test]
fn a_typographic_form_counts_the_words_of_what_was_typed() {
    for (typed, form) in [
        ("don't \"go\"", "don\u{2019}t \u{201c}go\u{201d}"),
        (
            "l'or \" oui \" !",
            "l\u{2019}or \u{ab}\u{a0}oui\u{a0}\u{bb}\u{202f}!",
        ),
        ("oui : non", "oui\u{a0}: non"),
    ] {
        assert_eq!(count_of(&[form]).words, count_of(&[typed]).words, "{typed}");
    }
}

#[test]
fn whitespace_and_the_break_between_paragraphs_count_only_with_the_spaces() {
    let count = count_of(&["one two", "three\tfour"]);
    assert_eq!(count.characters.get(), 15);
    // Two spaces, one tab, and the break between the two paragraphs.
    assert_eq!(count.characters_with_spaces.get(), 18);
    assert_eq!(count.paragraphs.get(), 2);
    assert_eq!(count.words.get(), 4);
}

#[test]
fn a_word_holds_a_letter_or_a_digit() {
    let count = count_of(&["-- ... well-known 3.14 !"]);
    // `well` and `known` split at the hyphen; the number is one word, and
    // the punctuation counts nothing.
    assert_eq!(count.words.get(), 3);
}

#[test]
fn an_empty_paragraph_between_two_is_neither_a_paragraph_nor_a_break() {
    let count = count_of(&["a", "", "b"]);
    assert_eq!(count.paragraphs.get(), 2);
    assert_eq!(count.characters_with_spaces.get(), 3);
}

#[test]
fn the_text_of_a_table_cell_is_counted() {
    let mut state = document_of(&["before"]);
    let root = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(root),
        rows: Len::<ambre_bus::app::grid::Row>::new(1),
        cols: Len::<ambre_bus::app::grid::Col>::new(1),
    });
    let table = crate::logic::tables::tests::the_table(&state);
    let cell = crate::logic::tables::tests::cell_at(&state, table, 0, 0);
    let paragraph = crate::logic::tables::tests::first_block_of(&state, cell);
    state.handle_command(ProseCommand::InsertText {
        block_id: block_id(paragraph),
        pos: Pos::<DocChar>::ZERO,
        text: "inside".to_owned(),
    });
    let count = compute_word_count(state.document(), state.roots());
    assert_eq!(count.words.get(), 2);
    assert_eq!(count.paragraphs.get(), 2);
}

#[test]
fn counting_writes_nothing_to_the_document() {
    let state = document_of(&["some words", "and more"]);
    let before = state.document().oplog_vv();
    let _ = compute_word_count(state.document(), state.roots());
    assert_eq!(state.document().oplog_vv(), before);
}
