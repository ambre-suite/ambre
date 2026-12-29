//! The key, the press or the drag of a row of the surface tables, with the
//! document behind the view (`ambre-spec-testing.md`, the entry proofs). Each
//! test starts from the input a host hands over and reads the document.

use super::*;
use crate::logic::outcome::block_id;
use crate::logic::tables::tests::{cell_at, first_block_of, the_table};
use crate::message::{DropCapPosition, ListStyle, OrderedStyle, TodoMark};

impl Rig {
    /// An input, with every answer of the Logic side read.
    fn act(&mut self, input: ProseInput) {
        self.input(input);
        self.deliver();
        self.lay();
    }

    fn act_key(&mut self, key: ProseKey, mods: ambre_core::Flags<ModifierKeys>) {
        self.act(ProseInput::Key { key, mods });
    }

    fn text(&self, block: BlockId) -> String {
        self.logic.text_of(&block).unwrap_or_default()
    }
}

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;

/// `PROSE-UI-040`, `PROSE-UI-167`: with no caret yet, Select all takes the
/// whole text. The copy chord asks for all of it, and the answer the host mirrors holds its text.
#[test]
fn the_copy_of_a_selection_answers_its_whole_text() {
    let lines: Vec<String> = (0..200).map(|i| format!("line {i}")).collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mut rig = Rig::new(&refs);
    rig.act_key(ProseKey::SelectAll, PRIMARY);
    rig.act(ProseInput::Copy(ClipboardWrite::Copy));
    let copied = rig.ui.poll_clipboard().expect("the host mirrors a copy");
    for line in [&lines[0], &lines[199]] {
        assert!(
            copied.text.contains(line.as_str()),
            "{line} left the screen"
        );
    }
}

/// `PROSE-UI-045`: the undo key and the redo key put the caret at the edit
/// they take back or put back.
#[test]
fn the_history_keys_put_the_caret_at_the_edit() {
    let mut rig = Rig::new(&["one", "two"]);
    let (first, second) = (rig.blocks()[0], rig.blocks()[1]);
    rig.ui.set_caret((first, Pos::<DocChar>::new(3)));
    rig.act(ProseInput::Text("!".to_owned()));
    let at = |rig: &Rig| (rig.caret().block_id, rig.caret().offset.get());
    for (key, text, offset) in [(ProseKey::Undo, "one", 3), (ProseKey::Redo, "one!", 4)] {
        rig.ui.set_caret((second, Pos::<DocChar>::ZERO));
        rig.act_key(key, PRIMARY);
        assert_eq!(rig.text(first), text);
        assert_eq!(at(&rig), (first, offset));
    }
}

/// `PROSE-UI-045`: an undo that brings a table back puts the caret in its
/// first text.
#[test]
fn an_undo_that_brings_a_table_back_puts_the_caret_in_it() {
    let mut rig = Rig::new(&["above"]);
    let above = rig.blocks()[0];
    rig.act(ProseInput::Command(Box::new(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(above),
        rows: Len::<ambre_bus::app::grid::Row>::new(2),
        cols: Len::<ambre_bus::app::grid::Col>::new(2),
    })));
    let table = the_table(&rig.logic);
    let first = block_id(first_block_of(&rig.logic, cell_at(&rig.logic, table, 0, 0)));
    rig.act(ProseInput::Command(Box::new(ProseCommand::DeleteTable {
        table_id: block_id(table),
    })));
    assert_eq!(rig.logic.text_of(&first), None, "the table is gone");
    rig.ui.set_caret((above, Pos::<DocChar>::ZERO));
    rig.act_key(ProseKey::Undo, PRIMARY);
    assert!(rig.logic.text_of(&first).is_some(), "the table is back");
    assert_eq!(rig.caret().block_id, first);
}

/// `UNDO-003`: the undo key with nothing left to take back writes nothing and
/// leaves the caret.
#[test]
fn an_undo_key_with_nothing_left_does_nothing() {
    let mut rig = Rig::new(&["one"]);
    for _ in 0..20 {
        rig.act_key(ProseKey::Undo, PRIMARY);
    }
    rig.lay();
    let (blocks, held) = (rig.logic.root_blocks(), rig.logic.export_snapshot());
    let caret = rig.ui.cursor;
    rig.act_key(ProseKey::Undo, PRIMARY);
    assert_eq!(rig.logic.root_blocks(), blocks);
    assert_eq!(rig.logic.export_snapshot(), held, "nothing is written");
    assert_eq!(rig.ui.cursor, caret);
}

/// `PROSE-FEAT-488`, `PROSE-038`: Enter in a list item, at its end or inside
/// it, opens a sibling of the same marker. A box opens unticked.
#[test]
fn enter_on_an_item_opens_a_sibling_of_its_marker() {
    let open = ListStyle::Todo(TodoMark::Open);
    let decimal = ListStyle::Ordered(OrderedStyle::Decimal);
    for (style, opened) in [
        (ListStyle::Bullet, ListStyle::Bullet),
        (decimal, decimal),
        (open, open),
        (ListStyle::Todo(TodoMark::Done), open),
    ] {
        for (offset, halves) in [(6, ["onetwo", ""]), (3, ["one", "two"])] {
            let mut rig = Rig::new(&[]);
            append(&mut rig.logic, BlockInit::ListItem { style }, "onetwo");
            rig.lay();
            let block = rig.blocks()[0];
            rig.ui.set_caret((block, Pos::<DocChar>::new(offset)));
            rig.act_key(ProseKey::Enter, NONE);
            let items = rig.blocks();
            assert_eq!(items.len(), 2, "{style:?}");
            assert_eq!([rig.text(items[0]), rig.text(items[1])], halves);
            let marks = [0, 1].map(|at| rig.logic.list_style_of(&items[at]));
            assert_eq!(marks, [Some(style), Some(opened)], "at {offset}");
            assert_eq!(
                rig.logic.parent_of(&items[1]),
                rig.logic.parent_of(&items[0])
            );
        }
    }
}

/// Two items of `style`, the second one empty and with the caret in it, in a
/// new document. A paragraph follows them.
fn list_ending_empty(style: ListStyle) -> (Rig, [BlockId; 3]) {
    let mut rig = Rig::new(&[]);
    rig.logic.handle_command(ProseCommand::SeedNewDocument);
    append(&mut rig.logic, BlockInit::ListItem { style }, "one");
    append(&mut rig.logic, BlockInit::ListItem { style }, "");
    append(&mut rig.logic, BlockInit::Paragraph, "after");
    rig.lay();
    let blocks = rig.blocks();
    rig.ui.set_caret((blocks[1], Pos::<DocChar>::ZERO));
    (rig, [blocks[0], blocks[1], blocks[2]])
}

/// `PROSE-FEAT-552`: Enter in an empty item of the first level makes it a body
/// paragraph, whatever its marker. No block is added, the caret stays, and one
/// undo gives the item back.
#[test]
fn enter_in_an_empty_item_ends_the_list() {
    for style in [
        ListStyle::Bullet,
        ListStyle::Ordered(OrderedStyle::Decimal),
        ListStyle::Todo(TodoMark::Open),
    ] {
        let (mut rig, [one, empty, after]) = list_ending_empty(style);
        // An item that stands in the body style by name leaves it too.
        rig.logic
            .handle_command(ProseCommand::SetSelectionParagraph {
                anchor: (empty, Pos::<DocChar>::ZERO),
                focus: (empty, Pos::<DocChar>::ZERO),
                style: crate::message::ParagraphStyle {
                    indent_left: Some(ambre_core::PrintLength::new(60.0)),
                    ..Default::default()
                },
            });
        rig.lay();
        rig.act_key(ProseKey::Enter, NONE);
        assert_eq!(rig.blocks(), [one, empty, after], "no block is added");
        assert_eq!(
            rig.logic.paragraph_kind_of(&empty),
            Some(crate::message::ParagraphKind::Body)
        );
        assert_eq!(rig.logic.list_style_of(&one), Some(style));
        let own = rig.logic.paragraph_style_of(&empty);
        assert_eq!(own.indent_left, None, "the place of the marker goes");
        assert_eq!((rig.caret().block_id, rig.caret().offset.get()), (empty, 0));
        rig.act(ProseInput::Text("x".to_owned()));
        assert_eq!(rig.text(empty), "x");
        rig.act_key(ProseKey::Undo, PRIMARY);
        rig.act_key(ProseKey::Undo, PRIMARY);
        assert_eq!(rig.logic.list_style_of(&empty), Some(style), "one undo");
        rig.act_key(ProseKey::Redo, PRIMARY);
        assert_eq!(rig.logic.list_style_of(&empty), None);
    }
}

/// `PROSE-FEAT-552`: text typed before the document answers the key lands in
/// the paragraph the item became.
#[test]
fn text_typed_right_after_the_list_ends_lands_in_the_paragraph() {
    let (mut rig, [_, empty, _]) = list_ending_empty(ListStyle::Bullet);
    rig.input(ProseInput::Key {
        key: ProseKey::Enter,
        mods: NONE,
    });
    rig.input(ProseInput::Text("x".to_owned()));
    rig.deliver();
    rig.lay();
    assert_eq!(rig.text(empty), "x");
    assert_eq!(rig.blocks().len(), 3);
}

/// `PROSE-FEAT-551`, `PROSE-FEAT-553`: Enter in an empty nested item raises it
/// one level. The items after it keep their level and their place. A second
/// Enter raises it again, and a third ends the list.
#[test]
fn enter_in_an_empty_nested_item_goes_up_one_level() {
    let (mut rig, [one, empty, after]) = list_ending_empty(ListStyle::Bullet);
    let item = |rig: &mut Rig, text: &str| {
        append(
            &mut rig.logic,
            BlockInit::ListItem {
                style: ListStyle::Bullet,
            },
            text,
        );
        *rig.logic.root_blocks().last().expect("the item")
    };
    let top = item(&mut rig, "top");
    let (deep, next) = (item(&mut rig, "deep"), item(&mut rig, "next"));
    let last = item(&mut rig, "last");
    for block in [deep, next] {
        rig.logic
            .handle_command(ProseCommand::IndentList { block_id: block });
    }
    rig.logic.handle_command(ProseCommand::DeleteText {
        block_id: deep,
        range: ambre_core::index::Span::<DocChar>::from_usize_range(0..4),
    });
    rig.lay();
    rig.ui.set_caret((deep, Pos::<DocChar>::ZERO));
    let flow = |rig: &Rig| {
        let tree = crate::logic::document::blocks(rig.logic.document());
        crate::logic::document::flow(&tree)
    };
    let before = flow(&rig);
    rig.act_key(ProseKey::Enter, NONE);
    assert_eq!(rig.logic.parent_of(&deep), None, "one level up");
    assert_eq!(rig.logic.parent_of(&next), Some(deep), "its level stays");
    assert_eq!(flow(&rig), before, "no item moves on the page");
    assert_eq!(rig.caret().block_id, deep);
    rig.act_key(ProseKey::Enter, NONE);
    assert_eq!(rig.logic.list_style_of(&deep), None, "the list ends");
    assert_eq!(flow(&rig), before);
    rig.act_key(ProseKey::Undo, PRIMARY);
    rig.act_key(ProseKey::Undo, PRIMARY);
    assert_eq!(rig.logic.parent_of(&deep), Some(top));
    assert_eq!(rig.logic.parent_of(&next), Some(top));
    assert_eq!(rig.blocks(), [one, empty, after, top, last]);
}

/// `PROSE-UI-754`, `PROSE-UI-752`: the items of a list stand close in a new
/// document. The last one keeps the 9 points of the body before a paragraph.
#[test]
fn the_items_of_a_new_document_stand_close() {
    let (mut rig, [one, two, after]) = list_ending_empty(ListStyle::Bullet);
    let top = |rig: &Rig, block| rig.point_of(block, 0).1;
    let nine = 9.0 * 96.0 / 72.0;
    let line = top(&rig, two) - top(&rig, one);
    let after_list = top(&rig, after) - top(&rig, two);
    assert!(
        (after_list - line - nine).abs() < 0.6,
        "{line} {after_list}"
    );
    // The same two blocks as paragraphs stand 9 points apart.
    rig.logic.handle_command(ProseCommand::SetSelectionList {
        anchor: (one, Pos::<DocChar>::ZERO),
        focus: (two, Pos::<DocChar>::ZERO),
        edit: crate::message::ListEdit::Off,
    });
    rig.lay();
    let apart = top(&rig, two) - top(&rig, one);
    assert!((apart - line - nine).abs() < 0.6, "{line} {apart}");
}

/// `PROSE-UI-451`, `PROSE-UI-445`, `PROSE-UI-447`: the Drop cap command drops
/// the first letter. A press on either half of it, then Home, set the caret.
#[test]
fn the_drop_cap_command_then_a_press_and_home_set_the_caret_by_the_letter() {
    let mut rig = Rig::new(&[&words(60)]);
    let block = rig.blocks()[0];
    rig.ui.set_caret((block, Pos::<DocChar>::new(5)));
    rig.act(ProseInput::Format(crate::ui::commands::DROP_CAP));
    let cap = rig.logic.drop_cap_of(&block).expect("a drop cap");
    assert_eq!(cap.position, DropCapPosition::Dropped);

    let left = rig.point_of(block, 0);
    let width = rig.point_of(block, 1).0 - left.0;
    assert!(width > 8.0, "the letter is large: {width}");
    for (share, offset) in [(0.15, 0), (0.85, 1)] {
        rig.press(
            (left.0 + width * share, left.1),
            false,
            Instant::<PageLoad>::new(f64::from(offset + 1) * 5_000.0),
        );
        rig.input(ProseInput::Release);
        assert_eq!(rig.caret().offset.get(), offset, "at {share} of the letter");
    }
    rig.ui.set_caret((block, Pos::<DocChar>::new(6)));
    rig.act_key(ProseKey::Home, NONE);
    assert_eq!(rig.caret().offset.get(), 0, "Home goes before the letter");
    rig.act(ProseInput::Format(crate::ui::commands::DROP_CAP));
    assert_eq!(rig.logic.drop_cap_of(&block), None);
}

/// `PROSE-UI-576`: with `Ctrl` held, an arrow moves by one word, and Home and
/// End reach the two ends of the document. Shift extends the selection.
#[test]
fn ctrl_moves_the_caret_by_a_word_and_to_the_ends_of_the_document() {
    let mut rig = Rig::new(&["one two three", "last"]);
    let (first, last) = (rig.blocks()[0], rig.blocks()[1]);
    let top = rig.logic.root_blocks()[0];
    let extend = PRIMARY.shift_if(ambre_commands::KeyState::Held);
    rig.ui.set_caret((first, Pos::<DocChar>::ZERO));
    let at = |rig: &Rig| (rig.caret().block_id, rig.caret().offset.get());
    rig.act_key(ProseKey::Right, PRIMARY);
    let word = at(&rig);
    assert!(word == (first, 3) || word == (first, 4), "{word:?}");
    rig.act_key(ProseKey::Right, PRIMARY);
    rig.act_key(ProseKey::Left, PRIMARY);
    assert_eq!(at(&rig), (first, 4), "the start of the second word");
    rig.act_key(ProseKey::End, PRIMARY);
    assert_eq!(at(&rig), (last, 4));
    rig.act_key(ProseKey::Home, PRIMARY);
    assert_eq!(at(&rig), (top, 0));
    rig.act_key(ProseKey::End, extend);
    assert_eq!(at(&rig), (last, 4));
    assert_eq!(
        rig.caret().anchor,
        Some((top, Pos::<DocChar>::ZERO)),
        "Shift keeps the anchor"
    );
}

/// `PROSE-UI-771`: a key pressed right after the letters, before the document
/// answers and before a frame draws them, moves the caret as it would later.
#[test]
fn a_move_reads_the_letters_typed_just_before_it() {
    let extend = PRIMARY.shift_if(ambre_commands::KeyState::Held);
    let mut font_cx = parley::FontContext::new();
    for bytes in crate::logic::layout::fonts::shipped_faces() {
        crate::logic::layout::fonts::register_faces(&mut font_cx, &bytes);
    }
    let mut layout_cx = parley::LayoutContext::new();
    let long = words(40);
    for typed in ["two three", "e\u{301}t\u{e9}", long.as_str()] {
        for (key, mods) in [
            (ProseKey::Left, NONE),
            (ProseKey::Left, PRIMARY),
            (ProseKey::Left, extend),
            (ProseKey::Right, NONE),
            (ProseKey::Right, PRIMARY),
            (ProseKey::Home, NONE),
            (ProseKey::End, NONE),
            (ProseKey::Up, NONE),
        ] {
            let mut landed = Vec::new();
            for answered in [true, false] {
                let mut rig = Rig::new(&["one ", "last"]);
                let block = rig.blocks()[0];
                rig.ui.set_caret((block, Pos::<DocChar>::new(4)));
                for letter in typed.chars() {
                    rig.type_text(&letter.to_string());
                }
                if answered {
                    rig.settle();
                }
                // The host shapes them before it hands the key over.
                if !matches!(key, ProseKey::Left | ProseKey::Right) {
                    rig.ui.shape_typed(&mut font_cx, &mut layout_cx);
                }
                rig.input(ProseInput::Key { key, mods });
                let caret = rig.caret();
                let nth = |id| rig.blocks().iter().position(|block| *block == id);
                let anchor = caret.anchor.map(|(id, at)| (nth(id), at));
                landed.push((nth(caret.block_id), caret.offset, anchor));
            }
            assert_eq!(landed[0], landed[1], "{key:?} {mods:?} after {typed:?}");
        }
    }
}

/// `PROSE-UI-577`: Page Down and Page Up move the caret by one canvas of
/// lines, and keep its column.
#[test]
fn page_down_and_page_up_move_the_caret_by_one_canvas() {
    let mut rig = long_rig();
    let blocks = rig.blocks();
    rig.ui.set_caret((blocks[0], Pos::<DocChar>::new(4)));
    let index = |rig: &Rig| {
        let block = rig.caret().block_id;
        blocks.iter().position(|b| *b == block).expect("a line")
    };
    rig.act_key(ProseKey::PageDown, NONE);
    let down = index(&rig);
    assert!(down > 10, "{down} lines");
    assert_eq!(rig.caret().offset.get(), 4, "the column is kept");
    assert!(rig.caret_on_screen());
    rig.act_key(ProseKey::PageUp, NONE);
    assert!(index(&rig) < down);
}

/// `PROSE-UI-578`: a character typed puts the caret after it, on screen.
#[test]
fn a_letter_typed_moves_the_caret_past_it_and_shows_it() {
    let mut rig = long_rig();
    let last = *rig.blocks().last().expect("a line");
    rig.ui.set_caret((last, Pos::<DocChar>::new(2)));
    rig.act(ProseInput::Text("\u{e9}x".to_owned()));
    assert_eq!(rig.caret().offset.get(), 4);
    assert!(rig.caret_on_screen());
}
