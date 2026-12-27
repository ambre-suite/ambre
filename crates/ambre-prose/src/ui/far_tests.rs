//! The keys, with the caret far from the pages the view holds.
//!
//! The view holds the text of the pages near the canvas and no other. Each
//! test acts on two documents alike: the canvas shows the caret in the first
//! one, and stands far from it in the second. Both must end the same.

use super::*;
use crate::logic::document;
use crate::logic::outcome::{block_id, tree_id};
use crate::logic::tables::tests::{cell_at, first_block_of, the_table};
use crate::message::Page;
use ambre_commands::ModifierKeys;
use loro::TreeID;

/// How many paragraphs the document holds. The view holds the near ones alone.
const LINES: usize = 400;

/// Where the canvas stands when the input comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Canvas {
    AtTheCaret,
    Above,
    Below,
}

/// A document of [`LINES`] paragraphs, each with its own number first.
fn long() -> Rig {
    let tail = words(30);
    let texts: Vec<String> = (0..LINES).map(|n| format!("{n} {tail}")).collect();
    Rig::new(&texts.iter().map(String::as_str).collect::<Vec<_>>())
}

/// Every text of the document, in reading order.
fn texts(rig: &Rig) -> Vec<String> {
    let tree = document::blocks(rig.logic.document());
    document::flow(&tree)
        .iter()
        .filter_map(|id| rig.logic.text_of(&block_id(*id)))
        .collect()
}

/// Run the frames of the host until the view has all it asks for.
fn settle(rig: &mut Rig) {
    for _ in 0..8 {
        rig.deliver();
        rig.lay();
        let mut sent = Vec::new();
        let _ = rig.ui.replay(&mut |command| {
            sent.push(command);
            SendResult::Sent
        });
        sent.extend(rig.ui.window_request());
        if sent.is_empty() && rig.outbox.is_empty() {
            return;
        }
        rig.take_sent(sent);
    }
    panic!("the view asks for ever");
}

/// Put the caret at `spot`, and the canvas where `canvas` says.
fn stand(rig: &mut Rig, spot: (BlockId, u32), canvas: Canvas) {
    let spot = (spot.0, Pos::<DocChar>::new(spot.1));
    rig.ui.set_caret(spot);
    rig.ui.awaited_reveal = Some(spot.0);
    settle(rig);
    let end = rig.ui.column.page_top_y(Pos::<Page>::new(100_000));
    match canvas {
        Canvas::AtTheCaret => {}
        Canvas::Above => rig.ui.viewport.scroll_y = Px::<Doc>::ZERO,
        Canvas::Below => {
            rig.ui.viewport.scroll_y = rig.ui.column.clamp_scroll(&rig.ui.viewport, end);
        }
    }
    settle(rig);
    let held = rig.ui.run_of(spot.0).is_some();
    let band = rig.ui.shaped.layout.bands.register_of(&tree_id(spot.0));
    assert_eq!(
        held,
        canvas == Canvas::AtTheCaret || band.is_some(),
        "{canvas:?}: the view holds the text of the pages it shows"
    );
}

fn key(key: ProseKey) -> ProseInput {
    ProseInput::Key {
        key,
        mods: ModifierKeys::NONE,
    }
}

fn with_ctrl(key: ProseKey) -> ProseInput {
    ProseInput::Key {
        key,
        mods: ModifierKeys::PRIMARY,
    }
}

fn pasted(text: &str) -> ProseInput {
    ProseInput::Paste {
        text: text.to_owned(),
        html: None,
        rich: None,
    }
}

/// The runs of input each test acts, by the name a failure prints.
fn runs() -> Vec<(&'static str, Vec<ProseInput>)> {
    let text = |text: &str| ProseInput::Text(text.to_owned());
    vec![
        ("Backspace", vec![key(ProseKey::Backspace)]),
        ("Delete", vec![key(ProseKey::Delete)]),
        ("Ctrl+Backspace", vec![with_ctrl(ProseKey::Backspace)]),
        ("Ctrl+Delete", vec![with_ctrl(ProseKey::Delete)]),
        ("Enter", vec![key(ProseKey::Enter)]),
        ("a letter", vec![text("Z")]),
        ("a paste", vec![pasted("one\ntwo")]),
        (
            "a cut of nothing",
            vec![ProseInput::Copy(ClipboardWrite::Cut)],
        ),
        (
            "moves and letters in order",
            vec![
                key(ProseKey::Left),
                text("Y"),
                key(ProseKey::Down),
                key(ProseKey::Backspace),
                text("X"),
                key(ProseKey::Home),
                key(ProseKey::Delete),
                with_ctrl(ProseKey::Left),
                text("W"),
            ],
        ),
        ("Page Up", vec![key(ProseKey::PageUp), text("V")]),
        ("Ctrl+Home", vec![with_ctrl(ProseKey::Home), text("U")]),
    ]
}

/// What is left after `run` acts at `spot`: the texts, and the caret. One
/// undo or more then gives the document back, for the next run.
fn after(
    rig: &mut Rig,
    spot: (BlockId, u32),
    canvas: Canvas,
    run: &[ProseInput],
) -> (Vec<String>, String) {
    let before = texts(rig);
    stand(rig, spot, canvas);
    // The keys come at once, before an answer.
    for input in run {
        rig.input(input.clone());
    }
    settle(rig);
    let caret = rig.caret();
    let text = rig.logic.text_of(&caret.block_id);
    let left = (texts(rig), format!("{} in {text:?}", caret.offset.get()));
    for _ in 0..20 {
        if texts(rig) == before {
            return left;
        }
        rig.key(ProseKey::Undo, false, false);
        settle(rig);
    }
    panic!("the document does not come back");
}

/// Each run of [`runs`] at each spot of `scene`: it leaves the same document
/// and the same caret wherever the canvas stands.
fn same_near_and_far(scene: &dyn Fn() -> (Rig, Vec<(BlockId, u32)>), canvases: &[Canvas]) {
    let mut wrong = Vec::new();
    let (mut near, spots) = scene();
    let mut far: Vec<(Canvas, Rig)> = canvases.iter().map(|c| (*c, scene().0)).collect();
    for (name, run) in runs() {
        for spot in &spots {
            let expected = after(&mut near, *spot, Canvas::AtTheCaret, &run);
            for (canvas, rig) in &mut far {
                let got = after(rig, *spot, *canvas, &run);
                if got != expected {
                    wrong.push(format!(
                        "{name} at {}, {canvas:?}: {} texts, caret {:.40}; near: {} texts, caret {:.40}",
                        spot.1,
                        got.0.len(),
                        got.1,
                        expected.0.len(),
                        expected.1,
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The count of characters of `block`, where its last caret stands.
fn end_of(rig: &Rig, block: BlockId) -> u32 {
    let text = rig.logic.text_of(&block).expect("a text");
    u32::try_from(text.chars().count()).expect("a short text")
}

/// `PROSE-UI-696`: the caret stands above the canvas or below it, and a key
/// does what it does with the caret in view. The order holds.
#[test]
fn a_key_far_from_its_caret_acts_as_one_in_view() {
    let scene = || {
        let rig = long();
        let block = rig.blocks()[200];
        let end = end_of(&rig, block);
        (rig, vec![(block, 0), (block, 9), (block, end)])
    };
    same_near_and_far(&scene, &[Canvas::Above, Canvas::Below]);
}

/// `PROSE-UI-696`: the same in a cell, whose page the view finds from the
/// table around it.
#[test]
fn a_key_far_from_its_cell_acts_as_one_in_view() {
    let scene = || {
        let mut rig = long();
        rig.outbox.push(ProseCommand::InsertTable {
            parent_id: None,
            after_id: Some(rig.blocks()[200]),
            rows: Len::<ambre_bus::app::grid::Row>::new(3),
            cols: Len::<ambre_bus::app::grid::Col>::new(2),
        });
        rig.deliver();
        let table = the_table(&rig.logic);
        let inside = block_id(first_block_of(&rig.logic, cell_at(&rig.logic, table, 1, 1)));
        rig.outbox.push(ProseCommand::InsertText {
            block_id: inside,
            pos: Pos::<DocChar>::ZERO,
            text: "a cell of the table".to_owned(),
        });
        // Two paragraphs in one cell.
        rig.outbox.push(ProseCommand::SplitBlock {
            block_id: inside,
            pos: Pos::<DocChar>::new(7),
        });
        rig.deliver();
        settle(&mut rig);
        let after = rig.blocks()[202];
        (rig, vec![(inside, 0), (inside, 7), (after, 0)])
    };
    same_near_and_far(&scene, &[Canvas::Above, Canvas::Below]);
}

/// `PROSE-UI-696`: the same in a note, whose page is that of its call, and in
/// a header, whose text the view always holds.
#[test]
fn a_key_far_from_its_note_or_its_header_acts_as_one_in_view() {
    let scene = || {
        let mut rig = long();
        let called = rig.blocks()[200];
        rig.outbox.push(ProseCommand::InsertFootnote {
            block_id: called,
            pos: Pos::<DocChar>::new(4),
            note_text: "the text of the note".to_owned(),
        });
        rig.outbox.push(ProseCommand::SetHeaderEnabled {
            shown: crate::message::BandState::On,
        });
        rig.deliver();
        let note = rig.caret().block_id;
        let header = rig.logic.bands().header.expect("the header block");
        rig.outbox.push(ProseCommand::InsertText {
            block_id: header,
            pos: Pos::<DocChar>::ZERO,
            text: "the running head".to_owned(),
        });
        rig.deliver();
        settle(&mut rig);
        (
            rig,
            vec![(note, 0), (note, 5), (note, 20), (header, 0), (header, 16)],
        )
    };
    same_near_and_far(&scene, &[Canvas::Above, Canvas::Below]);
}

/// `PROSE-UI-696`: right after Ctrl+End, before the last page is here, a key
/// takes one grapheme, and no paragraph goes.
#[test]
fn a_key_right_after_the_jump_to_the_end_acts_there() {
    for (last, expected) in [
        (key(ProseKey::Backspace), "wor"),
        (with_ctrl(ProseKey::Backspace), "wor"),
        (key(ProseKey::Delete), "word"),
        (ProseInput::Text("Z".to_owned()), "wordZ"),
    ] {
        let mut rig = long();
        let first = rig.blocks()[0];
        rig.ui.set_caret((first, Pos::<DocChar>::ZERO));
        rig.input(with_ctrl(ProseKey::End));
        rig.input(last.clone());
        settle(&mut rig);
        let texts = texts(&rig);
        assert_eq!(texts.len(), LINES + 1, "{last:?}");
        let end = texts.last().expect("a text");
        assert!(end.ends_with(&format!(" {expected}")), "{last:?}: {end}");
    }
}

/// `PROSE-UI-696`: a press ends the wait. The key that waited does nothing,
/// and the press puts the caret under it.
#[test]
fn a_press_ends_the_wait_for_the_page() {
    let mut rig = long();
    let (far, near) = (rig.blocks()[200], rig.blocks()[1]);
    let before = texts(&rig);
    stand(&mut rig, (far, 9), Canvas::Above);
    rig.input(key(ProseKey::Backspace));
    rig.type_text("Z");
    let at = rig.point_of(near, 2);
    rig.press(at, false, Instant::<PageLoad>::new(0.0));
    settle(&mut rig);
    assert_eq!(rig.caret().block_id, near);
    let text = rig.logic.text_of(&far).expect("a text");
    assert!(text.starts_with("200 word Zword"), "{text}");
    assert_eq!(texts(&rig).len(), before.len());
}

/// `PROSE-UI-697`: after a move inside a cell, a note or a header, the canvas
/// still finds the pages it scrolls to.
#[test]
fn a_move_in_a_cell_or_a_header_leaves_the_pages_loading() {
    let mut rig = long();
    rig.outbox.push(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(rig.blocks()[0]),
        rows: Len::<ambre_bus::app::grid::Row>::new(1),
        cols: Len::<ambre_bus::app::grid::Col>::new(1),
    });
    rig.outbox.push(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::On,
    });
    rig.deliver();
    settle(&mut rig);
    let table = the_table(&rig.logic);
    let cell = block_id(first_block_of(&rig.logic, cell_at(&rig.logic, table, 0, 0)));
    let header = rig.logic.bands().header.expect("the header block");
    for inside in [cell, header] {
        rig.ui.viewport.scroll_y = Px::<Doc>::ZERO;
        settle(&mut rig);
        rig.ui.set_caret((inside, Pos::<DocChar>::ZERO));
        rig.type_text("ab");
        settle(&mut rig);
        rig.input(key(ProseKey::Left));
        let ui = &mut rig.ui;
        let end = ui.column.page_top_y(Pos::<Page>::new(100_000));
        ui.viewport.scroll_y = ui.column.clamp_scroll(&ui.viewport, end);
        settle(&mut rig);
        let last = *rig.blocks().last().expect("a paragraph");
        assert!(rig.ui.run_of(last).is_some(), "the last page is here");
    }
}

/// `PROSE-190`: Backspace after a table or a picture, and Delete before it,
/// take nothing: the user selected neither.
#[test]
fn a_key_beside_a_table_or_a_picture_deletes_neither() {
    for pictured in [false, true] {
        for back in [true, false] {
            let mut rig = Rig::new(&["before", "after"]);
            let (first, second) = (rig.blocks()[0], rig.blocks()[1]);
            if pictured {
                rig.logic.insert_picture(
                    None,
                    Some(first),
                    &ambre_core::Validated::parse("c".repeat(64)).expect("a hash"),
                    &ambre_core::Validated::default(),
                    ambre_core::Size::new(Px::<Doc>::new(60.0), Px::<Doc>::new(40.0)),
                );
            } else {
                rig.outbox.push(ProseCommand::InsertTable {
                    parent_id: None,
                    after_id: Some(first),
                    rows: Len::<ambre_bus::app::grid::Row>::new(2),
                    cols: Len::<ambre_bus::app::grid::Col>::new(1),
                });
                rig.deliver();
                let table = the_table(&rig.logic);
                for row in [0, 1] {
                    let cell = cell_at(&rig.logic, table, row, 0);
                    rig.outbox.push(ProseCommand::InsertText {
                        block_id: block_id(first_block_of(&rig.logic, cell)),
                        pos: Pos::<DocChar>::ZERO,
                        text: "kept".to_owned(),
                    });
                }
            }
            rig.deliver();
            rig.lay();
            let (before, blocks) = (texts(&rig), rig.blocks());
            let (at, pressed) = if back {
                ((second, Pos::<DocChar>::ZERO), ProseKey::Backspace)
            } else {
                ((first, Pos::<DocChar>::new(6)), ProseKey::Delete)
            };
            rig.ui.set_caret(at);
            rig.input(key(pressed));
            settle(&mut rig);
            assert_eq!((texts(&rig), rig.blocks()), (before, blocks), "{pressed:?}");
            assert_eq!((rig.caret().block_id, rig.caret().offset), at);
        }
    }
}

/// Hold a drag at the edge of the canvas for `frames` frames. The pages come
/// every fifth frame, as they do behind a slow answer.
fn drag_on(rig: &mut Rig, y: f32, frames: u32) {
    for frame in 0..frames {
        rig.input(ProseInput::Drag {
            at: view_at(400.0, y),
        });
        rig.ui
            .tick_autoscroll(Instant::<PageLoad>::new(f64::from(frame) * 16.0));
        if frame % 5 == 0 {
            settle(rig);
        }
    }
    rig.input(ProseInput::Release);
    settle(rig);
}

/// The texts once the characters between two places of the page are gone.
fn without(texts: &[String], from: (usize, usize), to: (usize, usize)) -> Vec<String> {
    let head: String = texts[from.0].chars().take(from.1).collect();
    let tail: String = texts[to.0].chars().skip(to.1).collect();
    let mut left = texts[..from.0].to_vec();
    left.push(head + &tail);
    left.extend_from_slice(&texts[to.0 + 1..]);
    left
}

/// `PROSE-UI-038`: a drag held at an edge of the canvas, far past the pages
/// loaded at its press, selects all it crossed, in each direction.
#[test]
fn a_drag_past_the_loaded_pages_takes_what_it_covers() {
    for down in [true, false] {
        let mut rig = long();
        let blocks = rig.blocks();
        let place = |block| blocks.iter().position(|b| *b == block);
        let start = if down { 1 } else { 390 };
        stand(&mut rig, (blocks[start], 4), Canvas::AtTheCaret);
        rig.press((400.0, 450.0), false, Instant::<PageLoad>::new(0.0));
        let from = rig.caret();
        drag_on(&mut rig, if down { 899.0 } else { 1.0 }, 2200);
        let to = rig.caret();
        assert!(rig.ui.run_of(from.block_id).is_none(), "the press is far");
        let spot = |caret: CursorPosition| {
            let at = place(caret.block_id).expect("a paragraph");
            (at + 1, caret.offset.to_usize())
        };
        let (first, last) = (spot(from).min(spot(to)), spot(from).max(spot(to)));
        let before = texts(&rig);
        rig.input(key(ProseKey::Backspace));
        settle(&mut rig);
        assert!(texts(&rig) == without(&before, first, last), "down: {down}");
        assert_eq!(spot(rig.caret()), first);
    }
}

/// `PROSE-UI-698`: a selection starts in a cell, and its table is no longer
/// loaded. It keeps its order, and the letter typed goes to its start.
#[test]
fn a_selection_keeps_its_order_when_its_table_is_unloaded() {
    for down in [true, false] {
        let mut rig = long();
        rig.outbox.push(ProseCommand::InsertTable {
            parent_id: None,
            after_id: Some(rig.blocks()[if down { 1 } else { 380 }]),
            rows: Len::<ambre_bus::app::grid::Row>::new(2),
            cols: Len::<ambre_bus::app::grid::Col>::new(1),
        });
        rig.deliver();
        let table = the_table(&rig.logic);
        let cell = block_id(first_block_of(&rig.logic, cell_at(&rig.logic, table, 1, 0)));
        rig.outbox.push(ProseCommand::InsertText {
            block_id: cell,
            pos: Pos::<DocChar>::ZERO,
            text: "in the cell".to_owned(),
        });
        rig.deliver();
        settle(&mut rig);
        stand(&mut rig, (cell, 3), Canvas::AtTheCaret);
        // Shift and Page Up or Down until the table is far away.
        for _ in 0..12 {
            rig.input(ProseInput::Key {
                key: if down {
                    ProseKey::PageDown
                } else {
                    ProseKey::PageUp
                },
                mods: ModifierKeys::SHIFT,
            });
            settle(&mut rig);
        }
        assert!(rig.ui.run_of(cell).is_none(), "the table is not loaded");
        let far = rig.caret();
        let start = if down {
            (cell, 3)
        } else {
            (far.block_id, far.offset.get())
        };
        rig.type_text("Z");
        settle(&mut rig);
        let caret = rig.caret();
        assert_eq!((caret.block_id, caret.offset.get()), (start.0, start.1 + 1));
        let kept = if down { "in Z" } else { "the cell" };
        assert_eq!(rig.logic.text_of(&cell).as_deref(), Some(kept));
    }
}

/// `PROSE-UI-698`: a selection of cells is emptied whole after a scroll took
/// the canvas far from the table, whatever key empties it.
#[test]
fn cells_selected_far_from_the_canvas_are_emptied_whole() {
    for pressed in [ProseKey::Backspace, ProseKey::Delete] {
        let mut rig = long();
        rig.outbox.push(ProseCommand::InsertTable {
            parent_id: None,
            after_id: Some(rig.blocks()[200]),
            rows: Len::<ambre_bus::app::grid::Row>::new(3),
            cols: Len::<ambre_bus::app::grid::Col>::new(1),
        });
        rig.deliver();
        let table = the_table(&rig.logic);
        let cells: Vec<TreeID> = (0..3)
            .map(|row| cell_at(&rig.logic, table, row, 0))
            .collect();
        let inside = |rig: &Rig, row: usize| block_id(first_block_of(&rig.logic, cells[row]));
        for row in 0..3 {
            let block_id = inside(&rig, row);
            rig.outbox.push(ProseCommand::InsertText {
                block_id,
                pos: Pos::<DocChar>::ZERO,
                text: "kept".to_owned(),
            });
        }
        rig.deliver();
        settle(&mut rig);
        let (first, second) = (inside(&rig, 0), inside(&rig, 1));
        stand(&mut rig, (first, 2), Canvas::AtTheCaret);
        rig.ui.cursor = Some(CursorPosition {
            block_id: second,
            offset: Pos::<DocChar>::new(2),
            anchor: Some((first, Pos::<DocChar>::new(2))),
        });
        rig.ui.viewport.scroll_y = Px::<Doc>::ZERO;
        settle(&mut rig);
        assert!(rig.ui.run_of(first).is_none(), "the table is not loaded");
        rig.input(key(pressed));
        settle(&mut rig);
        let left: Vec<_> = (0..3)
            .map(|row| rig.logic.text_of(&inside(&rig, row)))
            .collect();
        assert_eq!(
            left,
            [
                Some(String::new()),
                Some(String::new()),
                Some("kept".to_owned())
            ]
        );
    }
}

/// `PROSE-FEAT-156`: Replace all changes every page, loaded or not, and the
/// caret stays with its text on a page far from the canvas.
#[test]
fn replace_all_reaches_every_page() {
    let mut rig = long();
    let far = rig.blocks()[200];
    let expected: Vec<String> = texts(&rig)
        .iter()
        .map(|text| text.replace("word", "a"))
        .collect();
    stand(&mut rig, (far, 13), Canvas::Above);
    let query = ambre_bus::app::find::FindText::new("word".to_owned()).map(|text| {
        ambre_bus::app::find::FindQuery::new(text, crate::message::FindOptions::default())
    });
    for command in [
        crate::message::FindCommand::FindStart { query },
        crate::message::FindCommand::ReplaceAll {
            replacement: "a".to_owned(),
        },
    ] {
        rig.input(ProseInput::Command(Box::new(ProseCommand::Find(command))));
    }
    settle(&mut rig);
    assert!(texts(&rig) == expected, "every page is replaced");
    rig.type_text("Z");
    settle(&mut rig);
    let text = rig.logic.text_of(&far).expect("a text");
    assert!(text.starts_with("200 a aZ a a"), "{text}");
}
