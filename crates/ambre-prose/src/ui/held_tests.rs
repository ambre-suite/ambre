//! The marks pressed at a caret, and the letters that take them
//! (`features/ambre-spec-prose-inline-styles.md section 3`).

use super::*;
use crate::logic::outcome::block_id;
use crate::logic::tables::tests::{cell_at, first_block_of, the_table};
use crate::message::mark::MarkRoot;
use crate::message::{HeldMarks, TriState};
use crate::ui::commands as c;
use crate::ui::toolbar::state_of;
use ambre_core::crdt::CrdtName as _;

/// Every mark a press holds, by the command its button, its chord and its
/// palette entry send.
const PRESSED: [(ambre_core::StaticKey<ambre_core::Commands>, MarkRoot); 7] = [
    (c::BOLD, MarkRoot::Bold),
    (c::ITALIC, MarkRoot::Italic),
    (c::UNDERLINE, MarkRoot::Underline),
    (c::STRIKETHROUGH, MarkRoot::Strike),
    (c::CODE, MarkRoot::Code),
    (c::SUPERSCRIPT, MarkRoot::Superscript),
    (c::SUBSCRIPT, MarkRoot::Subscript),
];

/// The text of a block, each run with the marks it carries.
fn runs(rig: &Rig, block: BlockId) -> Vec<(String, Vec<&'static str>)> {
    let Some(loro::LoroValue::List(runs)) = rig.logic.marks_of(&block) else {
        return Vec::new();
    };
    let read = |run: &loro::LoroValue| {
        let loro::LoroValue::Map(fields) = run else {
            panic!("a run is a map");
        };
        let text = fields.get("insert").and_then(|text| match text {
            loro::LoroValue::String(text) => Some(text.to_string()),
            _ => None,
        });
        let marks = match fields.get("attributes") {
            Some(loro::LoroValue::Map(marks)) => HeldMarks::ROOTS
                .into_iter()
                .map(MarkRoot::as_str)
                .filter(|root| {
                    marks
                        .get(*root)
                        .is_some_and(|value| *value != loro::LoroValue::Null)
                })
                .collect(),
            _ => Vec::new(),
        };
        (text.expect("a text"), marks)
    };
    runs.iter().map(read).collect()
}

fn answer(rig: &mut Rig) {
    rig.deliver();
    rig.lay();
}

fn caret(rig: &mut Rig, block: BlockId, at: u32) {
    rig.ui.set_caret((block, Pos::<DocChar>::new(at)));
}

fn shown(rig: &Rig, root: MarkRoot) -> TriState {
    let active = rig.ui.toolbar().active;
    active.map_or(TriState::Off, |marks| state_of(&marks, root))
}

fn run(text: &str, marks: &[&'static str]) -> (String, Vec<&'static str>) {
    (text.to_owned(), marks.to_vec())
}

/// `PROSE-FEAT-522`, `PROSE-FEAT-526`, `PROSE-UI-705`: each mark pressed at a
/// caret writes nothing, shows on its button, and marks every letter typed
/// next. One write carries it.
#[test]
fn each_mark_pressed_at_a_caret_marks_the_next_letters() {
    for (id, root) in PRESSED {
        let mut rig = Rig::new(&["ab"]);
        let block = rig.blocks()[0];
        caret(&mut rig, block, 1);
        rig.sent.clear();
        rig.input(ProseInput::Format(id));
        assert!(rig.sent.is_empty(), "{id:?}: {:?}", rig.sent);
        assert_eq!(shown(&rig, root), TriState::On, "{id:?}");
        rig.type_text("x");
        rig.type_text("y");
        let held = rig
            .sent
            .iter()
            .filter(|sent| matches!(sent, ProseCommand::InsertHeld { .. }));
        assert_eq!(held.count(), 1, "{:?}", rig.sent);
        answer(&mut rig);
        assert_eq!(
            runs(&rig, block),
            [run("a", &[]), run("xy", &[root.as_str()]), run("b", &[])]
        );
    }
}

/// `PROSE-FEAT-522`: a mark let go inside a marked text leaves the letters
/// plain, and a second press before any letter changes nothing.
#[test]
fn a_mark_let_go_leaves_the_letters_plain() {
    let mut rig = Rig::new(&["abcd"]);
    let block = rig.blocks()[0];
    rig.ui.cursor = Some(CursorPosition {
        block_id: block,
        offset: Pos::<DocChar>::new(4),
        anchor: Some((block, Pos::<DocChar>::ZERO)),
    });
    rig.input(ProseInput::Format(c::BOLD));
    answer(&mut rig);
    caret(&mut rig, block, 2);
    ask_marks(&mut rig);
    assert_eq!(shown(&rig, MarkRoot::Bold), TriState::On);
    rig.input(ProseInput::Format(c::BOLD));
    assert_eq!(shown(&rig, MarkRoot::Bold), TriState::Off);
    rig.type_text("x");
    rig.type_text("y");
    answer(&mut rig);
    let expected = [run("ab", &["b"]), run("xy", &[]), run("cd", &["b"])];
    assert_eq!(runs(&rig, block), expected);

    rig.sent.clear();
    caret(&mut rig, block, 6);
    rig.input(ProseInput::Format(c::ITALIC));
    rig.input(ProseInput::Format(c::ITALIC));
    rig.type_text("z");
    assert!(matches!(rig.sent[..], [ProseCommand::InsertText { .. }]));
}

/// Ask what the caret stands in, as each frame does.
fn ask_marks(rig: &mut Rig) {
    if let Some(query) = rig.ui.marks_query() {
        rig.outbox.push(query);
        rig.ui.marks_sent();
        rig.deliver();
    }
}

/// `PROSE-FEAT-522`: an input method, a paste of one line and one of several
/// lines take the mark. A letter typed after Backspace or Enter takes it too.
#[test]
fn every_way_to_enter_text_takes_the_mark() {
    let paste = |text: &str| ProseInput::Paste {
        text: text.to_owned(),
        html: None,
        rich: None,
    };
    let key = |key| ProseInput::Key {
        key,
        mods: ModifierKeys::NONE,
    };
    let text = |text: &str| ProseInput::Text(text.to_owned());
    let cases: [(&str, Vec<ProseInput>, &[&str]); 5] = [
        (
            "an input method",
            vec![
                ProseInput::Compose("e".to_owned()),
                ProseInput::ComposeEnd("\u{e9}".to_owned()),
            ],
            &["\u{e9}"],
        ),
        ("one line", vec![paste("one")], &["one"]),
        ("two lines", vec![paste("one\ntwo")], &["one", "two"]),
        (
            "backspace",
            vec![text("x"), key(ProseKey::Backspace), text("y")],
            &["y"],
        ),
        (
            "enter",
            vec![text("x"), key(ProseKey::Enter), text("y")],
            &["x", "y"],
        ),
    ];
    for (name, inputs, lines) in cases {
        let mut rig = Rig::new(&[""]);
        let block = rig.blocks()[0];
        caret(&mut rig, block, 0);
        rig.input(ProseInput::Format(c::BOLD));
        for input in inputs {
            rig.input(input);
            answer(&mut rig);
        }
        let written: Vec<_> = rig
            .blocks()
            .into_iter()
            .flat_map(|block| runs(&rig, block))
            .collect();
        let expected: Vec<_> = lines.iter().map(|line| run(line, &["b"])).collect();
        assert_eq!(written, expected, "{name}");
    }
}

/// `PROSE-FEAT-523`: an arrow, a press and an undo each drop the marks held.
#[test]
fn a_move_of_the_caret_drops_the_marks_held() {
    for how in 0..3 {
        let mut rig = Rig::new(&["abcd"]);
        let block = rig.blocks()[0];
        caret(&mut rig, block, 1);
        rig.input(ProseInput::Format(c::BOLD));
        match how {
            0 => {
                rig.key(ProseKey::Right, false, false);
            }
            1 => {
                let at = rig.point_of(block, 3);
                rig.press(at, false, Instant::<PageLoad>::new(10_000.0));
                rig.input(ProseInput::Release);
            }
            _ => {
                rig.key(ProseKey::Undo, false, true);
            }
        }
        answer(&mut rig);
        assert_eq!(shown(&rig, MarkRoot::Bold), TriState::Off, "{how}");
        rig.type_text("x");
        answer(&mut rig);
        assert!(
            runs(&rig, block).iter().all(|(_, marks)| marks.is_empty()),
            "{how}"
        );
    }
}

/// `PROSE-FEAT-523`: a heading pressed in the list, and `F7` on a misspelled
/// word, each move the caret far from where the mark was pressed.
#[test]
fn a_jump_drops_the_marks_held() {
    for how in [ProseInput::Heading as fn(BlockId) -> ProseInput, |_| {
        ProseInput::Key {
            key: ProseKey::Spelling(crate::ui::annotate::SpellingStep::Previous),
            mods: ModifierKeys::NONE,
        }
    }] {
        let mut rig = Rig::new(&["ab", "cd"]);
        let blocks = rig.blocks();
        rig.ui.headings.entries = vec![crate::message::HeadingEntry {
            block_id: blocks[0],
            placed: blocks[0],
            level: crate::message::HeadingLevel::H1,
            text: "ab".to_owned(),
        }];
        let word = Span::<DocChar>::new(Pos::<DocChar>::ZERO, Pos::<DocChar>::new(2));
        rig.ui.apply_event(&ProseEvent::Misspelled {
            block_id: blocks[0],
            ranges: vec![word],
        });
        caret(&mut rig, blocks[1], 1);
        rig.input(ProseInput::Format(c::BOLD));
        assert_eq!(shown(&rig, MarkRoot::Bold), TriState::On);
        rig.input(how(blocks[0]));
        assert_eq!(rig.caret().block_id, blocks[0]);
        assert_eq!(shown(&rig, MarkRoot::Bold), TriState::Off);
        rig.type_text("x");
        answer(&mut rig);
        let text = runs(&rig, blocks[0]);
        assert!(text.iter().all(|(_, marks)| marks.is_empty()), "{text:?}");
    }
}

/// `PROSE-FEAT-525`: one undo takes the letters and their mark away, and a
/// redo brings both back.
#[test]
fn an_undo_takes_the_letters_with_their_mark() {
    let mut rig = Rig::new(&["ab"]);
    let block = rig.blocks()[0];
    caret(&mut rig, block, 2);
    rig.input(ProseInput::Format(c::BOLD));
    rig.type_text("x");
    answer(&mut rig);
    rig.key(ProseKey::Undo, false, true);
    answer(&mut rig);
    assert_eq!(runs(&rig, block), [run("ab", &[])]);
    rig.key(ProseKey::Redo, false, true);
    answer(&mut rig);
    assert_eq!(runs(&rig, block), [run("ab", &[]), run("x", &["b"])]);
}

/// `PROSE-FEAT-522`: superscript held, then subscript: the letter takes the
/// second one alone.
#[test]
fn a_letter_is_never_above_and_under_the_line() {
    let mut rig = Rig::new(&["ab"]);
    let block = rig.blocks()[0];
    caret(&mut rig, block, 2);
    rig.input(ProseInput::Format(c::SUPERSCRIPT));
    rig.input(ProseInput::Format(c::SUBSCRIPT));
    rig.type_text("x");
    answer(&mut rig);
    assert_eq!(runs(&rig, block), [run("ab", &[]), run("x", &["sub"])]);
}

/// `PROSE-FEAT-524`: the letter is drawn with its mark in the frame of its
/// key, before the document answers. So is the text of an input method.
#[test]
fn the_letter_is_drawn_bold_at_once() {
    let mut rig = Rig::new(&["abcd"]);
    let block = rig.blocks()[0];
    caret(&mut rig, block, 2);
    rig.input(ProseInput::Format(c::BOLD));
    rig.input(ProseInput::Compose("e".to_owned()));
    draft(&mut rig);
    let (_, composed) = rig.ui.compose_shape.as_ref().expect("a preview");
    assert_eq!(
        composed.data().marks()[0].bold,
        Some(ambre_core::Weight::Bold),
        "the preview"
    );
    rig.input(ProseInput::ComposeEnd("e".to_owned()));
    rig.type_text("f");
    draft(&mut rig);
    let drawn = rig.ui.provisional_run(block).expect("a drawn paragraph");
    let bold: Vec<_> = drawn
        .data()
        .marks()
        .iter()
        .filter(|span| span.bold == Some(ambre_core::Weight::Bold))
        .map(|span| (span.start.to_usize(), span.end.to_usize()))
        .collect();
    assert_eq!(bold, [(2, 4)]);
}

fn draft(rig: &mut Rig) {
    let mut fonts = parley::FontContext::new();
    let mut shapes = parley::LayoutContext::new();
    rig.ui.shape_draft(&mut fonts, &mut shapes);
}

/// `PROSE-FEAT-522`: the mark holds in a cell, over empty cells, in a header
/// and in a footnote.
#[test]
fn a_mark_holds_in_a_cell_a_header_and_a_footnote() {
    let mut rig = Rig::new(&["before", "after"]);
    let first = rig.blocks()[0];
    rig.outbox.push(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(first),
        rows: Len::<ambre_bus::app::grid::Row>::new(2),
        cols: Len::<ambre_bus::app::grid::Col>::new(2),
    });
    answer(&mut rig);
    let table = the_table(&rig.logic);
    let cell = |rig: &Rig, row, col| {
        block_id(first_block_of(
            &rig.logic,
            cell_at(&rig.logic, table, row, col),
        ))
    };
    let (a, b) = (cell(&rig, 0, 0), cell(&rig, 0, 1));
    // Two empty cells selected.
    rig.ui.cursor = Some(CursorPosition {
        block_id: b,
        offset: Pos::<DocChar>::ZERO,
        anchor: Some((a, Pos::<DocChar>::ZERO)),
    });
    assert!(rig.ui.cell_range().is_some());
    rig.sent.clear();
    rig.input(ProseInput::Format(c::BOLD));
    assert!(rig.sent.is_empty(), "{:?}", rig.sent);
    assert_eq!(shown(&rig, MarkRoot::Bold), TriState::On);
    rig.type_text("x");
    answer(&mut rig);
    assert_eq!(runs(&rig, a), [run("x", &["b"])]);
    // A caret in a cell.
    let c1 = cell(&rig, 1, 0);
    caret(&mut rig, c1, 0);
    rig.input(ProseInput::Format(c::ITALIC));
    rig.type_text("y");
    answer(&mut rig);
    assert_eq!(runs(&rig, c1), [run("y", &["i"])]);
    // A header, then a footnote.
    rig.input(ProseInput::Format(c::INSERT_HEADER));
    answer(&mut rig);
    let header = rig.caret().block_id;
    assert!(rig.ui.is_band(header));
    rig.input(ProseInput::Format(c::BOLD));
    rig.type_text("h");
    answer(&mut rig);
    assert_eq!(runs(&rig, header), [run("h", &["b"])]);
    caret(&mut rig, first, 6);
    rig.input(ProseInput::Format(c::FOOTNOTE));
    answer(&mut rig);
    let note = rig.caret().block_id;
    assert_ne!(note, first);
    rig.input(ProseInput::Format(c::UNDERLINE));
    rig.type_text("n");
    answer(&mut rig);
    assert_eq!(runs(&rig, note), [run("n", &["u"])]);
}

/// `PROSE-FEAT-522`: a letter suggested takes the mark, and the suggestion
/// stays one.
#[test]
fn a_suggested_letter_takes_the_mark() {
    let mut rig = Rig::new(&["ab"]);
    let block = rig.blocks()[0];
    rig.logic
        .set_user_id(ambre_core::id::Id::<ambre_core::id::User>::mint());
    rig.take_sent(vec![ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Suggesting,
    }]);
    rig.deliver();
    caret(&mut rig, block, 2);
    rig.input(ProseInput::Format(c::BOLD));
    rig.type_text("x");
    rig.type_text("y");
    answer(&mut rig);
    assert_eq!(runs(&rig, block), [run("ab", &[]), run("xy", &["b"])]);
    assert_eq!(rig.logic.suggestions().len(), 1);
}

/// Select a range by its two ends, as a drag or Shift and an arrow does. No
/// answer of the Logic thread comes in between.
fn select(rig: &mut Rig, block: BlockId, from: u32, to: u32) {
    rig.ui.cursor = Some(CursorPosition {
        block_id: block,
        offset: Pos::<DocChar>::new(to),
        anchor: Some((block, Pos::<DocChar>::new(from))),
    });
}

/// `PROSE-UI-760`: a mark pressed right after the selection moved turns what
/// the document holds there, and not what the page last heard. Pressed twice
/// at once, it leaves the text as it was.
#[test]
fn a_mark_pressed_before_the_answer_turns_what_the_document_holds() {
    for (id, root) in PRESSED {
        let mut rig = Rig::new(&["abcdef"]);
        let block = rig.blocks()[0];
        select(&mut rig, block, 0, 3);
        rig.input(ProseInput::Format(id));
        answer(&mut rig);
        select(&mut rig, block, 3, 6);
        ask_marks(&mut rig);
        select(&mut rig, block, 0, 3);
        rig.input(ProseInput::Format(id));
        answer(&mut rig);
        assert_eq!(runs(&rig, block), [run("abcdef", &[])], "{root:?} off");
        select(&mut rig, block, 3, 6);
        ask_marks(&mut rig);
        rig.input(ProseInput::Format(id));
        rig.input(ProseInput::Format(id));
        answer(&mut rig);
        assert_eq!(runs(&rig, block), [run("abcdef", &[])], "{root:?} twice");
    }
}

/// `PROSE-UI-762`: a mark pressed right after the caret went into a marked
/// text lets that mark go: the page reads the text it draws.
#[test]
fn a_mark_pressed_at_a_caret_before_the_answer_reads_the_text_drawn() {
    // The page draws neither a superscript nor a subscript.
    for (id, root) in &PRESSED[..5] {
        let mut rig = Rig::new(&["abcd", "ef"]);
        let (block, other) = (rig.blocks()[0], rig.blocks()[1]);
        select(&mut rig, block, 0, 4);
        rig.input(ProseInput::Format(*id));
        answer(&mut rig);
        caret(&mut rig, other, 1);
        ask_marks(&mut rig);
        caret(&mut rig, block, 2);
        rig.input(ProseInput::Format(*id));
        rig.type_text("x");
        answer(&mut rig);
        let mark = root.as_str();
        let expected = [run("ab", &[mark]), run("x", &[]), run("cd", &[mark])];
        assert_eq!(runs(&rig, block), expected, "{root:?}");
    }
}
