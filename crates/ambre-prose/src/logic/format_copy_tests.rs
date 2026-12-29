use crate::logic::ProseState;
use crate::logic::document::mark::MarkRoot;
use crate::logic::gestures;
use crate::logic::outcome::{ProseOutcome, block_id, tree_id};
use crate::logic::selection::tests::{two_paragraphs, values};
use crate::logic::styles::tests::made_style;
use crate::logic::tables::tests::{cell_at, document_with_table, first_block_of, type_in};
use crate::message::{
    Align, BlockId, BlockInit, BlockType, DocChar, EditMode, FormatStep, HeadingLevel, ListStyle,
    MarkAction, OrderedStyle, ParagraphKind, ParagraphStyle, ProseCommand, ProseEvent,
    ProseRefusal, StyleCommand, TabAlignment, TabLeader, TabStop, TodoMark,
};
use ambre_core::index::{Pos, Span};
use ambre_core::{PrintLength, Pt};

type Spot = (BlockId, Pos<DocChar>);

fn at(block: BlockId, offset: u32) -> Spot {
    (block, Pos::<DocChar>::new(offset))
}

fn copy(state: &mut ProseState, anchor: Spot, focus: Spot, step: FormatStep) -> ProseOutcome {
    state.handle_command(ProseCommand::CopyFormat {
        anchor,
        focus,
        step,
    })
}

fn mark(state: &mut ProseState, from: Spot, to: Spot, key: MarkRoot, raw: Option<&str>) {
    let out = state.handle_command(gestures::mark(
        from.0,
        Span::<DocChar>::new(from.1, to.1),
        key.key(),
        raw.and_then(|raw| {
            crate::logic::document::mark::validate_value(&key.key(), Some(raw)).ok()
        }),
    ));
    assert!(out.update.is_some(), "the mark is written");
}

fn kind(state: &mut ProseState, block: BlockId, kind: ParagraphKind) {
    let out = state.handle_command(ProseCommand::SetSelectionKind {
        anchor: at(block, 0),
        focus: at(block, 0),
        kind,
    });
    assert!(out.update.is_some(), "the kind is written");
}

/// The marks of each run of a block, its text first.
fn runs(state: &ProseState, block: BlockId) -> Vec<(String, Vec<(String, String)>)> {
    let body = state.body_of(&tree_id(block)).expect("a body");
    let span = crate::logic::text::body_span(&body);
    crate::logic::text::marked_runs(&body, span)
        .into_iter()
        .map(|run| {
            let mut marks: Vec<_> = run
                .marks
                .into_iter()
                .map(|(key, value)| match value {
                    loro::LoroValue::String(value) => (key.as_str().to_owned(), value.to_string()),
                    other => panic!("no text: {other:?}"),
                })
                .collect();
            marks.sort();
            (run.text, marks)
        })
        .collect()
}

fn pairs(marks: &[(&str, &str)]) -> Vec<(String, String)> {
    marks
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

fn refusal(outcome: &ProseOutcome) -> Option<ProseRefusal> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::Error(error) => Some(error.reason.clone()),
        _ => None,
    })
}

fn fresh() -> (ProseState, BlockId, BlockId) {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    let (first, second, _, _) = two_paragraphs(&mut state);
    (state, first, second)
}

/// `PROSE-FEAT-461`: a take writes nothing. A lay writes the marks, the
/// size, the font, the colour and the highlight, in one commit that one undo
/// takes back. It takes off what the source lacks.
#[test]
fn a_lay_writes_the_look_of_the_source_and_is_one_undo_item() {
    let (mut state, first, second) = fresh();
    let look = [
        (MarkRoot::Bold, None),
        (MarkRoot::Ink, Some("#ff0000")),
        (MarkRoot::Highlight, Some("#ffff00")),
        (MarkRoot::FontSize, Some("20")),
        (MarkRoot::FontFamily, Some("Lora")),
    ];
    for (key, raw) in look {
        mark(&mut state, at(first, 1), at(first, 3), key, raw);
    }
    mark(
        &mut state,
        at(second, 0),
        at(second, 5),
        MarkRoot::Italic,
        None,
    );
    let source = runs(&state, first)[1].1.clone();
    let before = runs(&state, second);

    let taken = copy(&mut state, at(first, 1), at(first, 3), FormatStep::Take);
    assert!(taken.update.is_none(), "a take writes nothing");
    let laid = copy(&mut state, at(second, 1), at(second, 4), FormatStep::Lay);
    assert!(laid.update.is_some(), "a lay writes");
    let after = runs(&state, second);
    assert_eq!(after[1], ("orl".to_owned(), source), "no italic is left");
    assert_eq!(after[0].1, pairs(&[("i", "")]), "outside the selection");

    state.handle_command(ProseCommand::Undo);
    assert_eq!(runs(&state, second), before, "one undo takes the lay back");
}

/// `PROSE-FEAT-461`: a second lay writes the same format, and a lay with
/// nothing taken writes nothing.
#[test]
fn a_format_is_laid_as_often_as_asked() {
    let (mut state, first, second) = fresh();
    let none = copy(&mut state, at(second, 0), at(second, 2), FormatStep::Lay);
    assert!(none.update.is_none() && refusal(&none).is_none());
    mark(&mut state, at(first, 0), at(first, 2), MarkRoot::Bold, None);
    copy(&mut state, at(first, 0), at(first, 2), FormatStep::Take);
    for (from, to) in [(0, 1), (3, 5)] {
        copy(
            &mut state,
            at(second, from),
            at(second, to),
            FormatStep::Lay,
        );
    }
    let bold: Vec<String> = runs(&state, second)
        .into_iter()
        .filter(|(_, marks)| *marks == pairs(&[("b", "")]))
        .map(|(text, _)| text)
        .collect();
    assert_eq!(bold, ["w", "ld"]);
}

/// `PROSE-FEAT-462`: a source of several formats gives that of its first
/// character, whichever end the selection started from. A caret gives that
/// of the text it would extend.
#[test]
fn a_mixed_source_gives_its_first_character_and_a_caret_the_text_before_it() {
    for (anchor, focus) in [(1, 5), (5, 1), (3, 3)] {
        let (mut state, first, second) = fresh();
        mark(&mut state, at(first, 1), at(first, 3), MarkRoot::Bold, None);
        mark(
            &mut state,
            at(first, 3),
            at(first, 5),
            MarkRoot::Italic,
            None,
        );
        copy(
            &mut state,
            at(first, anchor),
            at(first, focus),
            FormatStep::Take,
        );
        copy(&mut state, at(second, 0), at(second, 5), FormatStep::Lay);
        assert_eq!(
            runs(&state, second),
            [("world".to_owned(), pairs(&[("b", "")]))],
            "from {anchor} to {focus}"
        );
    }
}

/// `PROSE-FEAT-463`: part of a heading gives its look to body text, and the
/// paragraph stays a paragraph. Body text laid on a heading reads as body.
#[test]
fn part_of_a_heading_gives_its_look_and_no_paragraph_kind() {
    let (mut state, first, second) = fresh();
    kind(&mut state, first, ParagraphKind::Heading(HeadingLevel::H1));
    let heading = state.resolved_runs(&first)[0].1.clone();
    let body = state.resolved_runs(&second)[0].1.clone();
    assert_ne!(heading, body);
    copy(&mut state, at(first, 0), at(first, 3), FormatStep::Take);
    copy(&mut state, at(second, 0), at(second, 5), FormatStep::Lay);
    assert_eq!(state.block_type_of(&second), Some(BlockType::Paragraph));
    assert_eq!(state.resolved_runs(&second)[0].1, heading);

    let (mut state, first, second) = fresh();
    kind(&mut state, first, ParagraphKind::Heading(HeadingLevel::H1));
    copy(&mut state, at(second, 0), at(second, 3), FormatStep::Take);
    copy(&mut state, at(first, 0), at(first, 5), FormatStep::Lay);
    let marks = runs(&state, first)[0].1.clone();
    assert!(
        marks.contains(&("rg".to_owned(), String::new())),
        "{marks:?}"
    );
    assert_eq!(state.resolved_runs(&first)[0].1.font_size, body.font_size);
    assert_eq!(state.block_type_of(&first), Some(BlockType::Heading));
}

/// `PROSE-FEAT-463`: a selection of a whole paragraph gives its kind, its
/// named style, its settings and its tab stops. A setting the source lacks
/// leaves the target. The marks its block and its style give are not
/// written over the text.
#[test]
fn a_whole_paragraph_gives_its_kind_its_style_and_its_settings() {
    let (mut state, first, second) = fresh();
    let named = made_style(&mut state, at(first, 0), at(first, 5), "Centred");
    let stop = TabStop {
        position: PrintLength::<Pt>::new(72.0),
        alignment: TabAlignment::Left,
        leader: TabLeader::None,
    };
    state.handle_command(ProseCommand::SetTabStop {
        block_id: first,
        from: None,
        to: Some(stop),
    });
    let set = |state: &mut ProseState, block, style| {
        state.handle_command(ProseCommand::SetSelectionParagraph {
            anchor: at(block, 0),
            focus: at(block, 0),
            style,
        });
    };
    set(
        &mut state,
        first,
        ParagraphStyle {
            indent_left: Some(PrintLength::<Pt>::new(36.0)),
            ..ParagraphStyle::default()
        },
    );
    set(
        &mut state,
        second,
        ParagraphStyle {
            align: Some(Align::Right),
            space_after: Some(PrintLength::<Pt>::new(40.0)),
            ..ParagraphStyle::default()
        },
    );
    copy(&mut state, at(first, 0), at(first, 5), FormatStep::Take);
    copy(&mut state, at(second, 1), at(second, 2), FormatStep::Lay);
    assert_eq!(state.style_of(&second), Some(named));
    assert_eq!(
        state.paragraph_style_of(&second),
        state.paragraph_style_of(&first)
    );
    assert_eq!(state.tab_stops_of(&second), [stop]);
    assert_eq!(runs(&state, second), [("world".to_owned(), Vec::new())]);
    state.handle_command(ProseCommand::Undo);
    assert_eq!(state.style_of(&second), None, "one undo");
    assert_eq!(
        state.paragraph_style_of(&second).align,
        Some(Align::Right),
        "one undo"
    );

    // A heading and a list item, over the same path.
    for (given, laid) in [
        (
            ParagraphKind::Heading(HeadingLevel::H2),
            ParagraphKind::Heading(HeadingLevel::H2),
        ),
        (
            ParagraphKind::List(ListStyle::Ordered(OrderedStyle::Decimal)),
            ParagraphKind::List(ListStyle::Ordered(OrderedStyle::Decimal)),
        ),
        (
            ParagraphKind::List(ListStyle::Todo(TodoMark::Done)),
            ParagraphKind::List(ListStyle::Todo(TodoMark::Open)),
        ),
        (ParagraphKind::Quote, ParagraphKind::Quote),
    ] {
        // An item keeps its marker under a kind that names another.
        kind(&mut state, first, ParagraphKind::Body);
        kind(&mut state, first, given);
        copy(&mut state, at(first, 0), at(first, 5), FormatStep::Take);
        copy(&mut state, at(second, 0), at(second, 5), FormatStep::Lay);
        assert_eq!(state.paragraph_kind_of(&second), Some(laid));
        assert_eq!(runs(&state, second), [("world".to_owned(), Vec::new())]);
    }
}

/// `PROSE-FEAT-464`: the link, the comment and the text of the source stay
/// where they are, and so do those of the target.
#[test]
fn no_link_no_comment_and_no_text_travels() {
    let (mut state, first, second) = fresh();
    state.set_user_id(ambre_core::Id::from_bytes([1; 16]));
    mark(&mut state, at(first, 0), at(first, 5), MarkRoot::Bold, None);
    for (block, url) in [(first, "https://a.example"), (second, "https://b.example")] {
        mark(
            &mut state,
            at(block, 0),
            at(block, 5),
            MarkRoot::Link,
            Some(url),
        );
        state.handle_command(ProseCommand::AddComment {
            block_id: block,
            range: Span::<DocChar>::from_usize_range(0..5),
            text: "Why?".to_owned(),
            now: ambre_core::Instant::<ambre_core::Authored>::new(10),
        });
    }
    let anchors = |state: &ProseState, block| -> Vec<(String, String)> {
        let (_, marks) = runs(state, block).remove(0);
        marks.into_iter().filter(|(key, _)| key != "b").collect()
    };
    let (source, target) = (anchors(&state, first), anchors(&state, second));
    assert_eq!(target.len(), 2, "a link and a comment: {target:?}");
    copy(&mut state, at(first, 0), at(first, 5), FormatStep::Take);
    copy(&mut state, at(second, 0), at(second, 5), FormatStep::Lay);
    let (text, marks) = runs(&state, second).remove(0);
    assert_eq!(text, "world");
    assert!(marks.contains(&("b".to_owned(), String::new())));
    assert_eq!(anchors(&state, second), target);
    assert_eq!(anchors(&state, first), source);
    assert_eq!(state.comments().len(), 2);
}

/// `PROSE-FEAT-465`: a code block among the targets stays as it is, and one
/// alone takes nothing. As a source, it gives the code mark.
#[test]
fn a_code_block_takes_no_format_and_gives_the_code_mark() {
    let (mut state, first, second) = fresh();
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::CodeBlock { lang: None },
        style_id: None,
    });
    let code = state.root_blocks()[1];
    state.handle_command(ProseCommand::InsertText {
        block_id: code,
        pos: Pos::<DocChar>::ZERO,
        text: "let x".to_owned(),
    });
    mark(&mut state, at(first, 0), at(first, 5), MarkRoot::Bold, None);
    copy(&mut state, at(first, 0), at(first, 5), FormatStep::Take);
    let alone = copy(&mut state, at(code, 0), at(code, 5), FormatStep::Lay);
    assert!(refusal(&alone).is_none(), "a lay with no target is quiet");
    let plain = [("let x".to_owned(), Vec::new())];
    assert_eq!(runs(&state, code), plain);
    copy(&mut state, at(first, 0), at(second, 5), FormatStep::Lay);
    assert_eq!(runs(&state, code), plain);
    assert_eq!(state.block_type_of(&code), Some(BlockType::CodeBlock));
    assert_eq!(runs(&state, second)[0].1, pairs(&[("b", "")]));

    copy(&mut state, at(code, 0), at(code, 5), FormatStep::Take);
    copy(&mut state, at(second, 0), at(second, 5), FormatStep::Lay);
    assert_eq!(runs(&state, second)[0].1, pairs(&[("c", "")]));
    assert_eq!(state.block_type_of(&second), Some(BlockType::Paragraph));
}

/// `PROSE-FEAT-465`: the text of a cell takes the format as any text does.
#[test]
fn the_text_of_a_cell_takes_the_format() {
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    let cells = [cell_at(&state, table, 0, 0), cell_at(&state, table, 1, 1)];
    for cell in cells {
        type_in(&mut state, cell, "cell");
    }
    let [from, to] = cells.map(|cell| block_id(first_block_of(&state, cell)));
    kind(&mut state, from, ParagraphKind::Heading(HeadingLevel::H3));
    mark(&mut state, at(from, 0), at(from, 4), MarkRoot::Italic, None);
    copy(&mut state, at(from, 0), at(from, 4), FormatStep::Take);
    copy(&mut state, at(to, 0), at(to, 4), FormatStep::Lay);
    assert_eq!(state.block_type_of(&to), Some(BlockType::Heading));
    assert_eq!(runs(&state, to)[0].1, pairs(&[("i", "")]));
}

/// `PROSE-FEAT-467`: a kind the tree cannot hold under one target refuses
/// the whole lay, and no target changes.
#[test]
fn a_kind_one_target_cannot_hold_refuses_the_whole_lay() {
    let (mut state, first, second) = fresh();
    kind(&mut state, second, ParagraphKind::List(ListStyle::Bullet));
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: Some(second),
        after_id: None,
        init: BlockInit::Paragraph,
        style_id: None,
    });
    let child = state.child_blocks(&second)[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: child,
        pos: Pos::<DocChar>::ZERO,
        text: "inner".to_owned(),
    });
    kind(&mut state, first, ParagraphKind::Heading(HeadingLevel::H1));
    copy(&mut state, at(first, 0), at(first, 5), FormatStep::Take);
    let out = copy(&mut state, at(second, 0), at(child, 5), FormatStep::Lay);
    assert_eq!(refusal(&out), Some(ProseRefusal::NestingRefused));
    assert_eq!(state.block_type_of(&second), Some(BlockType::ListItem));
    assert_eq!(state.block_type_of(&child), Some(BlockType::Paragraph));
}

/// `PROSE-FEAT-466`: a peer that deletes the source between the two
/// gestures changes no lay. The two documents end the same.
#[test]
fn a_source_a_peer_deletes_still_gives_its_format() {
    let (mut alice, first, second) = fresh();
    mark(&mut alice, at(first, 0), at(first, 5), MarkRoot::Bold, None);
    let mut bob = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document is built");
    bob.import_snapshot(&alice.export_snapshot())
        .expect("the seed imports");
    copy(&mut alice, at(first, 0), at(first, 5), FormatStep::Take);
    let gone = bob
        .handle_command(ProseCommand::DeleteBlock { block_id: first })
        .update
        .expect("a delta");
    alice.apply_remote(&gone);
    let laid = copy(&mut alice, at(second, 0), at(second, 5), FormatStep::Lay)
        .update
        .expect("a delta");
    bob.apply_remote(&laid);
    for state in [&alice, &bob] {
        assert_eq!(runs(state, second)[0].1, pairs(&[("b", "")]));
    }
}

/// `PROSE-FEAT-466`: a style a peer deletes between the two gestures is
/// named by no target.
#[test]
fn a_style_deleted_after_the_take_is_not_named() {
    let (mut state, first, second) = fresh();
    let named = made_style(&mut state, at(first, 0), at(first, 5), "Centred");
    copy(&mut state, at(first, 0), at(first, 5), FormatStep::Take);
    state.handle_command(ProseCommand::Style(StyleCommand::DeleteStyle {
        style: named,
    }));
    copy(&mut state, at(second, 0), at(second, 5), FormatStep::Lay);
    assert_eq!(state.style_of(&second), None);
}

/// `PROSE-FEAT-468`: while suggesting, a take passes and a lay is refused.
/// The role gate reads a take as no write and a lay as one, so a viewer lays
/// nothing.
#[test]
fn a_lay_is_refused_while_suggesting() {
    let (mut state, first, second) = fresh();
    state.set_user_id(ambre_core::Id::from_bytes([1; 16]));
    mark(&mut state, at(first, 0), at(first, 2), MarkRoot::Bold, None);
    state.handle_command(ProseCommand::EnableTrackChanges {
        mode: EditMode::Suggesting,
    });
    let taken = copy(&mut state, at(first, 0), at(first, 2), FormatStep::Take);
    assert_eq!(refusal(&taken), None);
    let laid = copy(&mut state, at(second, 0), at(second, 5), FormatStep::Lay);
    assert_eq!(refusal(&laid), Some(ProseRefusal::NotWhileSuggesting));
    assert_eq!(runs(&state, second)[0].1, Vec::new());
    for (step, writes) in [(FormatStep::Take, false), (FormatStep::Lay, true)] {
        let command = ProseCommand::CopyFormat {
            anchor: at(first, 0),
            focus: at(first, 2),
            step,
        };
        assert_eq!(command.is_mutating(), writes);
    }
}

/// The reading of the panel follows a lay (`PROSE-FEAT-461`).
#[test]
fn the_panel_reads_the_format_a_lay_wrote() {
    let (mut state, first, second) = fresh();
    state.handle_command(ProseCommand::FormatSelection {
        anchor: at(first, 0),
        focus: at(first, 5),
        key: MarkRoot::Underline.key(),
        action: MarkAction::Apply,
    });
    mark(
        &mut state,
        at(first, 0),
        at(first, 5),
        MarkRoot::FontSize,
        Some("18"),
    );
    copy(&mut state, at(first, 0), at(first, 5), FormatStep::Take);
    copy(&mut state, at(second, 0), at(second, 5), FormatStep::Lay);
    assert_eq!(
        values(&mut state, at(second, 0), at(second, 5)).font_size,
        values(&mut state, at(first, 0), at(first, 5)).font_size
    );
}
