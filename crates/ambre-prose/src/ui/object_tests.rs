//! The keys beside a picture, a rule, a page break and a table
//! (`features/ambre-spec-prose-text-editing.md section 3`).

use super::*;
use crate::logic::outcome::block_id;
use crate::logic::tables::tests::{cell_at, first_block_of, the_table};
use crate::message::{BlockInit, BlockType};
use ambre_draw::testing::{DrawOp, RecordingSurface};

const SEEN: [ProseKey; 2] = [ProseKey::Backspace, ProseKey::Delete];

fn press(rig: &mut Rig, key: ProseKey) {
    rig.key(key, false, false);
}

fn answer(rig: &mut Rig) {
    rig.deliver();
    rig.lay();
}

/// The paragraphs "before" and "after", with one object between them.
fn around(kind: BlockType) -> (Rig, BlockId, BlockId, BlockId) {
    let mut rig = Rig::new(&["before", "after"]);
    let (first, last) = (rig.blocks()[0], rig.blocks()[1]);
    if kind == BlockType::Image {
        rig.logic.insert_picture(
            None,
            Some(first),
            &ambre_core::Validated::parse("c".repeat(64)).expect("a hash"),
            &ambre_core::Validated::default(),
            ambre_core::Size::new(Px::<Doc>::new(60.0), Px::<Doc>::new(40.0)),
        );
    } else {
        let init = match kind {
            BlockType::HRule => BlockInit::HRule,
            _ => BlockInit::PageBreak,
        };
        rig.outbox.push(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(first),
            init,
            style_id: None,
        });
    }
    answer(&mut rig);
    let object = rig.blocks()[1];
    (rig, first, object, last)
}

/// Where the key stands, and the side it reaches the middle from.
fn edge(key: ProseKey, first: BlockId, last: BlockId) -> (BlockId, Pos<DocChar>) {
    match key {
        ProseKey::Backspace => (last, Pos::<DocChar>::ZERO),
        _ => (first, Pos::<DocChar>::new(6)),
    }
}

const OBJECTS: [BlockType; 3] = [BlockType::Image, BlockType::HRule, BlockType::PageBreak];

/// `PROSE-UI-704`, `PROSE-190`: the first press selects the object and writes
/// nothing. The second one removes it alone, and one undo brings it back.
#[test]
fn a_first_key_selects_the_object_and_a_second_removes_it() {
    for kind in OBJECTS {
        for key in SEEN {
            let (mut rig, first, object, last) = around(kind);
            let at = edge(key, first, last);
            rig.ui.set_caret(at);
            rig.sent.clear();
            press(&mut rig, key);
            assert!(rig.sent.is_empty(), "{kind:?} {key:?}: {:?}", rig.sent);
            assert_eq!(rig.ui.announced_block(), Some(object));
            answer(&mut rig);
            assert_eq!(rig.blocks(), [first, object, last]);

            press(&mut rig, key);
            answer(&mut rig);
            assert_eq!(rig.blocks(), [first, last], "{kind:?} {key:?}");
            assert_eq!(rig.logic.text_of(&first).as_deref(), Some("before"));
            assert_eq!(rig.logic.text_of(&last).as_deref(), Some("after"));
            assert_eq!((rig.caret().block_id, rig.caret().offset), at);

            rig.key(ProseKey::Undo, false, true);
            answer(&mut rig);
            assert_eq!(rig.blocks(), [first, object, last], "{kind:?} {key:?}");
        }
    }
}

/// `PROSE-UI-704`: any other key and a typed letter leave the object, and act
/// at the caret.
#[test]
fn another_key_or_a_letter_leaves_the_object() {
    for kind in OBJECTS {
        let (mut rig, first, object, last) = around(kind);
        rig.ui.set_caret((last, Pos::<DocChar>::ZERO));
        press(&mut rig, ProseKey::Backspace);
        press(&mut rig, ProseKey::Escape);
        assert_eq!(rig.ui.announced_block(), Some(last));
        press(&mut rig, ProseKey::Backspace);
        rig.type_text("Z");
        press(&mut rig, ProseKey::Backspace);
        rig.type_text("Y");
        answer(&mut rig);
        assert_eq!(rig.blocks(), [first, object, last], "{kind:?}");
        assert_eq!(rig.logic.text_of(&last).as_deref(), Some("Yafter"));
    }
}

/// `PROSE-UI-704`: a press leaves a selected break, so the next Backspace
/// takes a letter and not the break.
#[test]
fn a_press_leaves_the_object() {
    let (mut rig, _, object, last) = around(BlockType::HRule);
    rig.ui.set_caret((last, Pos::<DocChar>::ZERO));
    press(&mut rig, ProseKey::Backspace);
    let at = rig.point_of(last, 3);
    rig.press(at, false, Instant::<PageLoad>::new(10_000.0));
    rig.input(ProseInput::Release);
    press(&mut rig, ProseKey::Backspace);
    answer(&mut rig);
    assert_eq!(rig.blocks()[1], object);
    assert_eq!(rig.logic.text_of(&last).as_deref(), Some("afer"));
}

/// `PROSE-UI-704`: while the user suggests, the engine removes no object. It
/// stays, and stays selected.
#[test]
fn a_suggested_removal_leaves_the_object_selected() {
    let (mut rig, first, object, last) = around(BlockType::PageBreak);
    rig.logic
        .set_user_id(ambre_core::id::Id::<ambre_core::id::User>::mint());
    rig.take_sent(vec![ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Suggesting,
    }]);
    rig.deliver();
    rig.ui.set_caret((last, Pos::<DocChar>::ZERO));
    press(&mut rig, ProseKey::Backspace);
    press(&mut rig, ProseKey::Backspace);
    answer(&mut rig);
    assert_eq!(rig.blocks(), [first, object, last]);
    assert_eq!(rig.ui.announced_block(), Some(object));
}

/// What one frame draws.
fn drawn(rig: &mut Rig) -> Vec<DrawOp> {
    let mut fonts = parley::FontContext::new();
    let mut shapes = parley::LayoutContext::new();
    rig.ui.shape_draft(&mut fonts, &mut shapes);
    let mut surface = RecordingSurface::new();
    rig.ui.paint(&mut surface, &handle_palette());
    surface.ops().to_vec()
}

/// `PROSE-UI-703`, `PROSE-UI-704`: a rule is a line across the column. Once
/// selected it wears an outline, and a page break shows its line and words.
#[test]
fn a_rule_is_drawn_and_a_selected_object_shows() {
    let palette = handle_palette();
    let accent = palette.accent;
    for kind in [BlockType::HRule, BlockType::PageBreak] {
        let (mut rig, _, _, last) = around(kind);
        let layout = &rig.ui.shaped.layout;
        let width = f64::from(layout.first_part.sheet.content_width.get());
        let before = drawn(&mut rig);
        let lines = |ops: &[DrawOp]| {
            let across = ops.iter().filter(|op| {
                matches!(op, DrawOp::StrokeLine { line, color, .. }
                    if *color == palette.rule && (line.length() - width).abs() < 0.5)
            });
            across.count()
        };
        assert_eq!(lines(&before), usize::from(kind == BlockType::HRule));
        rig.ui.set_caret((last, Pos::<DocChar>::ZERO));
        press(&mut rig, ProseKey::Backspace);
        let shown = drawn(&mut rig);
        let marked = |ops: &[DrawOp]| match kind {
            BlockType::HRule => ops
                .iter()
                .any(|op| matches!(op, DrawOp::StrokeRect { color, .. } if *color == accent)),
            _ => ops
                .iter()
                .any(|op| matches!(op, DrawOp::Glyphs { color, .. } if *color == Some(accent))),
        };
        assert!(!marked(&before) && marked(&shown), "{kind:?}");
    }
}

/// `PROSE-UI-688`: with an object selected beside the caret, a move takes the
/// object and not the paragraph. It stays selected, the page is the one a
/// whole layout gives, and a rule is drawn once.
#[test]
fn a_move_takes_the_selected_object() {
    use crate::ui::commands::{MOVE_DOWN, MOVE_UP};
    for kind in OBJECTS {
        let (mut rig, first, object, last) = around(kind);
        rig.ui.set_caret((last, Pos::<DocChar>::ZERO));
        press(&mut rig, ProseKey::Backspace);
        for (id, order) in [
            (MOVE_UP, [object, first, last]),
            (MOVE_DOWN, [first, object, last]),
            (MOVE_DOWN, [first, last, object]),
        ] {
            rig.input(ProseInput::Format(id));
            answer(&mut rig);
            assert_eq!(rig.blocks(), order, "{kind:?}");
            let selected = rig.ui.object_selected.map(|object| object.block());
            assert_eq!(selected, Some(object), "{kind:?}");
            let placed: Vec<_> = rig
                .ui
                .shaped
                .layout
                .blocks
                .iter()
                .map(|b| b.block_id)
                .collect();
            let once = |id| placed.iter().filter(|p| block_id(**p) == id).count();
            assert_eq!(order.map(once), [1; 3], "{kind:?}");
        }
        assert_eq!(rig.caret().block_id, last, "the caret stays");
    }
}

/// The texts under the empty paragraph a document opens on, and a table of two
/// rows after the block at `after`, "kept" in each cell. All but the cells is
/// answered in document order.
fn beside_a_table(texts: &[&str], after: usize) -> (Rig, Vec<BlockId>, [BlockId; 2]) {
    let mut rig = Rig::new(texts);
    let blocks = rig.logic.root_blocks();
    rig.outbox.push(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(blocks[after]),
        rows: Len::<ambre_bus::app::grid::Row>::new(2),
        cols: Len::<ambre_bus::app::grid::Col>::new(1),
    });
    rig.deliver();
    let table = the_table(&rig.logic);
    let cells = [0, 1].map(|row| {
        let cell = cell_at(&rig.logic, table, row, 0);
        block_id(first_block_of(&rig.logic, cell))
    });
    for block_id in cells {
        rig.outbox.push(ProseCommand::InsertText {
            block_id,
            pos: Pos::<DocChar>::ZERO,
            text: "kept".to_owned(),
        });
    }
    answer(&mut rig);
    (rig, blocks, cells)
}

/// `PROSE-UI-687`, `PROSE-190`: beside a table the caret goes to the nearest
/// cell. The text it leaves and the text of the table both stay.
#[test]
fn a_key_beside_a_table_enters_the_nearest_cell() {
    for key in SEEN {
        let (mut rig, blocks, cells) = beside_a_table(&["before", "after"], 1);
        let (first, last) = (blocks[1], blocks[2]);
        rig.ui.set_caret(edge(key, first, last));
        press(&mut rig, key);
        rig.type_text("Z");
        answer(&mut rig);
        let texts = cells.map(|cell| rig.logic.text_of(&cell).expect("a text"));
        let wanted = match key {
            ProseKey::Backspace => ["kept", "keptZ"],
            _ => ["Zkept", "kept"],
        };
        assert_eq!(texts, wanted, "{key:?}");
        assert_eq!(rig.logic.text_of(&first).as_deref(), Some("before"));
        assert_eq!(rig.logic.text_of(&last).as_deref(), Some("after"));
    }
}

/// `PROSE-196`, `PROSE-UI-687`: an empty paragraph between the table and a
/// text goes. One that opens or ends the document stays, for a text to go there.
#[test]
fn an_empty_paragraph_beside_a_table_goes_unless_it_ends_the_document() {
    for key in SEEN {
        for alone in [false, true] {
            // The texts, the block above the table, and the empty paragraph.
            let (texts, above, at): (&[&str], usize, usize) = match (key, alone) {
                (ProseKey::Backspace, false) => (&["before", "", "after"], 1, 2),
                (ProseKey::Backspace, true) => (&["before", ""], 1, 2),
                (_, false) => (&["before", "", "after"], 2, 2),
                (_, true) => (&["after"], 0, 0),
            };
            let (mut rig, blocks, cells) = beside_a_table(texts, above);
            let empty = blocks[at];
            rig.ui.set_caret((empty, Pos::<DocChar>::ZERO));
            press(&mut rig, key);
            answer(&mut rig);
            let kept = rig.logic.root_blocks().contains(&empty);
            assert_eq!(kept, alone, "{key:?} {alone}");
            let cell = match key {
                ProseKey::Backspace => (cells[1], Pos::<DocChar>::new(4)),
                _ => (cells[0], Pos::<DocChar>::ZERO),
            };
            assert_eq!((rig.caret().block_id, rig.caret().offset), cell);
        }
    }
}
