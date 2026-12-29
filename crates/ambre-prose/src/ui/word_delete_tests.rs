//! Backspace and Delete with Ctrl, or with the Option key of a Mac
//! (`features/ambre-spec-prose-text-editing.md section 3`).

use super::*;
use crate::message::HeaderField;
use crate::ui::band::BandPick;
use ambre_commands::{Keyboard, ModifierKeys, set_keyboard};

const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;

impl Rig {
    /// The key that erases a word, on one side of the caret.
    fn erase(&mut self, key: ProseKey) {
        self.input(ProseInput::Key { key, mods: PRIMARY });
    }

    fn read(&self, block: BlockId) -> String {
        self.logic.text_of(&block).expect("a text")
    }
}

/// `PROSE-UI-740`: from each place of a text, the key takes what Ctrl with an
/// arrow passes, and leaves the caret there. Option does the same on a Mac.
#[test]
fn a_word_goes_up_to_the_stop_of_the_arrow() {
    const TEXT: &str = "One, two  l'\u{e9}t\u{e9} -- 3.5 e\u{301}t (ok).";
    let letters: Vec<char> = TEXT.chars().collect();
    let len = letters.len();
    for (key, arrow) in [
        (ProseKey::Backspace, ProseKey::Left),
        (ProseKey::Delete, ProseKey::Right),
    ] {
        for at in 0..=len {
            for (keyboard, mods) in [
                (Keyboard::Other, PRIMARY),
                (Keyboard::Mac, ModifierKeys::ALT),
            ] {
                set_keyboard(keyboard);
                let mut rig = Rig::new(&[TEXT]);
                let block = rig.blocks()[0];
                // The first paragraph is the empty one of the document, and
                // an edge is another rule.
                let edge = if key == ProseKey::Delete { len } else { 0 };
                // No caret stands between a letter and its accent.
                if at == edge || letters.get(at) == Some(&'\u{301}') {
                    continue;
                }
                caret_at(&mut rig, block, at as u32);
                rig.input(ProseInput::Key { key: arrow, mods });
                rig.settle();
                let stop = rig.caret().offset.to_usize();
                assert_ne!(stop, at);
                caret_at(&mut rig, block, at as u32);
                rig.input(ProseInput::Key { key, mods });
                rig.settle();
                let (from, to) = (at.min(stop), at.max(stop));
                let kept = letters[..from].iter().chain(&letters[to..]);
                assert_eq!(rig.read(block), kept.collect::<String>(), "{key:?} {at}");
                assert_eq!(rig.caret().offset.to_usize(), from, "{key:?} {at}");
            }
        }
    }
}

/// `PROSE-UI-740`: the key held down takes one word after the other, whether
/// or not the document answers between two presses.
#[test]
fn the_key_held_down_takes_word_after_word() {
    for answered in [true, false] {
        for (key, at, left) in [
            (ProseKey::Backspace, 18, "one "),
            (ProseKey::Delete, 0, " four"),
        ] {
            let mut rig = Rig::new(&["one two three four"]);
            let block = rig.blocks()[0];
            caret_at(&mut rig, block, at);
            for _ in 0..3 {
                rig.erase(key);
                if answered {
                    rig.settle();
                }
            }
            rig.settle();
            assert_eq!(rig.read(block), left, "{key:?}, answered: {answered}");
        }
    }
}

/// `PROSE-UI-741`: one undo brings the word back, whole.
#[test]
fn one_undo_brings_the_word_back() {
    for (key, at, left) in [
        (ProseKey::Backspace, 7, "one "),
        (ProseKey::Delete, 3, "one"),
    ] {
        let mut rig = Rig::new(&["one two"]);
        let block = rig.blocks()[0];
        caret_at(&mut rig, block, at);
        rig.erase(key);
        rig.settle();
        assert_eq!(rig.read(block), left);
        rig.key(ProseKey::Undo, false, true);
        rig.settle();
        assert_eq!(rig.read(block), "one two");
    }
}

/// `PROSE-UI-740`: with text selected, the key takes the selection and nothing
/// more.
#[test]
fn a_selection_goes_and_no_word_beside_it() {
    for key in [ProseKey::Backspace, ProseKey::Delete] {
        let mut rig = Rig::new(&["one two three"]);
        let block = rig.blocks()[0];
        caret_at(&mut rig, block, 5);
        rig.key(ProseKey::Right, true, false);
        rig.erase(key);
        rig.settle();
        assert_eq!(rig.read(block), "one to three");
    }
}

/// `PROSE-190`: at the edge of a paragraph, the key with Ctrl joins the two
/// and takes no letter.
#[test]
fn at_the_edge_of_a_paragraph_the_two_join() {
    for (key, at) in [(ProseKey::Backspace, (1, 0)), (ProseKey::Delete, (0, 7))] {
        let mut rig = Rig::new(&["one two", "three four"]);
        let blocks = rig.blocks();
        caret_at(&mut rig, blocks[at.0], at.1);
        rig.erase(key);
        rig.settle();
        assert_eq!(rig.read(rig.blocks()[0]), "one twothree four", "{key:?}");
        assert_eq!(rig.caret().offset.get(), 7);
    }
}

/// `PROSE-UI-740`: a cell and a note lose one word, and the key at their start
/// leaves the text around them.
#[test]
fn a_word_goes_in_a_cell_and_in_a_note() {
    use crate::logic::outcome::block_id;
    use crate::logic::tables::tests::{cell_at, first_block_of, the_table};
    let mut rig = Rig::new(&["the body"]);
    let body = rig.blocks()[0];
    rig.outbox.push(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(body),
        rows: Len::<ambre_bus::app::grid::Row>::new(1),
        cols: Len::<ambre_bus::app::grid::Col>::new(2),
    });
    rig.settle();
    let cell = cell_at(&rig.logic, the_table(&rig.logic), 0, 1);
    let cell = block_id(first_block_of(&rig.logic, cell));
    caret_at(&mut rig, body, 3);
    rig.input(ProseInput::Format(crate::ui::commands::FOOTNOTE));
    rig.settle();
    let note = rig.caret().block_id;
    let around = rig.read(body);
    for inside in [cell, note] {
        caret_at(&mut rig, inside, 0);
        rig.type_text("one two");
        rig.settle();
        rig.erase(ProseKey::Backspace);
        rig.settle();
        assert_eq!(rig.read(inside), "one ");
        rig.key(ProseKey::Home, false, false);
        rig.erase(ProseKey::Backspace);
        rig.settle();
        assert_eq!(rig.read(inside), "one ");
        assert_eq!(rig.caret().block_id, inside);
        rig.erase(ProseKey::Delete);
        rig.settle();
        assert_eq!(rig.read(inside), " ");
        assert_eq!(rig.read(body), around);
    }
}

/// `PROSE-UI-740`, `PROSE-UI-618`: in a header, a field goes alone, as a word
/// would, and the words before it one by one.
#[test]
fn a_field_of_a_header_goes_as_a_word() {
    let mut rig = Rig::new(&["the body"]);
    rig.input(ProseInput::Format(crate::ui::commands::INSERT_HEADER));
    rig.settle();
    let header = rig.caret().block_id;
    rig.type_text("Page of ");
    rig.input(ProseInput::Band(BandPick::Field(HeaderField::PageNumber)));
    rig.settle();
    for left in ["Page of ", "Page ", ""] {
        rig.erase(ProseKey::Backspace);
        rig.settle();
        assert_eq!(rig.read(header), left);
    }
}

/// `PROSE-UI-740`: over the slash menu, the key takes the word typed, and the
/// menu closes.
#[test]
fn a_word_of_the_slash_menu_goes_and_the_menu_closes() {
    let mut rig = Rig::new(&[""]);
    let block = rig.blocks()[0];
    caret_at(&mut rig, block, 0);
    rig.type_text("/");
    rig.type_text("tab");
    assert!(rig.ui.slash_menu().visible());
    rig.erase(ProseKey::Backspace);
    rig.settle();
    assert!(!rig.ui.slash_menu().visible());
    assert_eq!(rig.read(block), "/");
}

/// `PROSE-UI-749`: Command with Backspace on a Mac takes the line drawn, up to
/// its start. At that start it takes the letter before, on the line above.
#[test]
fn command_with_backspace_takes_the_line_drawn() {
    let text = "word ".repeat(60);
    let mut rig = Rig::new(&[&text]);
    let block = rig.blocks()[0];
    let len = text.chars().count();
    caret_at(&mut rig, block, len as u32 - 3);
    rig.key(ProseKey::Home, false, false);
    let start = rig.caret().offset.to_usize();
    assert!(start > 0 && start < len - 3, "the text wraps");
    caret_at(&mut rig, block, len as u32 - 3);
    set_keyboard(Keyboard::Mac);
    rig.erase(ProseKey::Backspace);
    rig.settle();
    let kept: String = text.chars().take(start).chain("rd ".chars()).collect();
    assert_eq!(rig.read(block), kept);
    assert_eq!(rig.caret().offset.to_usize(), start);
}

/// `PROSE-UI-749`: at the start of a paragraph, Command with Backspace joins
/// it to the one before, as the key alone does. A selection goes whole.
#[test]
fn command_with_backspace_joins_at_the_start_of_a_paragraph() {
    set_keyboard(Keyboard::Mac);
    let mut rig = Rig::new(&["one", "two"]);
    let block = rig.blocks()[1];
    caret_at(&mut rig, block, 0);
    rig.erase(ProseKey::Backspace);
    rig.settle();
    assert_eq!(rig.blocks().len(), 1);
    assert_eq!(rig.read(rig.blocks()[0]), "onetwo");
}
