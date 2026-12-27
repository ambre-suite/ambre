use crate::logic::ProseState;
use crate::logic::gestures;
use crate::message::DocChar;
use crate::message::HeadingLevel;
use crate::message::{BlockInit, ProseCommand};
use ambre_core::Validated;
use ambre_core::index::{Pos, Span};

#[test]
fn a_marked_run_prints_its_text_by_length_alone() {
    let run = super::MarkedRun {
        text: "body".into(),
        marks: Vec::new(),
    };
    assert!(crate::logic::redact::tests::hides(&run, "body"));
}

/// A document of three root paragraphs holding `texts`.
fn document_of(texts: &[&str]) -> (ProseState, Vec<crate::message::BlockId>) {
    let mut state = ProseState::new().expect("a document is built");
    let first = state.root_blocks()[0];
    let mut ids = vec![first];
    let mut previous = first;
    for _ in 1..texts.len() {
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(previous),
            init: BlockInit::Paragraph,
            style_id: None,
        });
        let roots = state.root_blocks();
        let next = roots[ids.len()];
        ids.push(next);
        previous = next;
    }
    for (id, text) in ids.iter().zip(texts) {
        state.handle_command(ProseCommand::InsertText {
            block_id: *id,
            pos: Pos::<DocChar>::ZERO,
            text: (*text).to_owned(),
        });
    }
    (state, ids)
}

/// `PROSE-124`: a range that ends or starts inside a cluster takes the
/// whole of it, in one paragraph and across two.
#[test]
fn a_deletion_never_splits_a_grapheme() {
    let (mut state, ids) = document_of(&["xe\u{301}z", "e\u{301}y"]);
    state.handle_command(ProseCommand::DeleteText {
        block_id: ids[0],
        range: Span::<DocChar>::from_usize_range(1..2),
    });
    assert_eq!(state.text_of(&ids[0]).as_deref(), Some("xz"));
    state.handle_command(ProseCommand::DeleteRange {
        anchor: (ids[0], Pos::<DocChar>::new(2)),
        focus: (ids[1], Pos::<DocChar>::new(1)),
    });
    assert_eq!(state.text_of(&ids[0]).as_deref(), Some("xzy"));
}

#[test]
fn an_offset_past_the_body_is_refused() {
    let (mut state, ids) = document_of(&["abc"]);
    let outcome = state.handle_command(ProseCommand::InsertText {
        block_id: ids[0],
        pos: Pos::<DocChar>::new(99),
        text: "x".to_owned(),
    });
    assert!(outcome.update.is_none());
    assert_eq!(state.text_of(&ids[0]).as_deref(), Some("abc"));
}

#[test]
fn a_deletion_across_a_boundary_joins_the_two_paragraphs() {
    let (mut state, ids) = document_of(&["hello", "world"]);
    state.handle_command(ProseCommand::DeleteRange {
        anchor: (ids[0], Pos::<DocChar>::new(5)),
        focus: (ids[1], Pos::<DocChar>::ZERO),
    });
    assert_eq!(state.text_of(&ids[0]).as_deref(), Some("helloworld"));
    assert_eq!(state.root_blocks(), vec![ids[0]]);
}

/// A caret at an edge of `id`, asking for the join on `side`.
fn join(
    state: &mut ProseState,
    id: crate::message::BlockId,
    pos: u32,
    side: ambre_core::StepDirection,
) -> crate::logic::outcome::ProseOutcome {
    state.handle_command(ProseCommand::JoinBlock {
        block_id: id,
        pos: Pos::<DocChar>::new(pos),
        side,
    })
}

/// `PROSE-190`, `PROSE-039`: a join takes the block that touches the one
/// named, on each side, and answers where the caret goes.
#[test]
fn a_join_takes_the_block_that_touches_the_one_named() {
    use ambre_core::StepDirection::{Backward, Forward};
    for (named, pos, side) in [(1, 0, Backward), (0, 3, Forward)] {
        let (mut state, ids) = document_of(&["aaa", "bbb", "ccc"]);
        let outcome = join(&mut state, ids[named], pos, side);
        assert_eq!(state.text_of(&ids[0]).as_deref(), Some("aaabbb"));
        assert_eq!(state.root_blocks(), vec![ids[0], ids[2]]);
        let placed = format!("{:?}", outcome.display);
        assert!(placed.contains("CaretPlaced"), "{placed}");
    }
}

/// `PROSE-190`: a caret away from the edge of its text joins nothing,
/// whatever the view believed. Nor does one at an end of the document.
#[test]
fn a_join_away_from_an_edge_writes_nothing() {
    use ambre_core::StepDirection::{Backward, Forward};
    let (mut state, ids) = document_of(&["aaa", "bbb", "ccc"]);
    for (named, pos, side) in [
        (1, 1, Backward),
        (1, 0, Forward),
        (1, 99, Forward),
        (0, 0, Backward),
        (2, 3, Forward),
    ] {
        assert!(join(&mut state, ids[named], pos, side).update.is_none());
        assert_eq!(state.root_blocks(), ids);
    }
}

#[test]
fn the_endpoints_arrive_in_either_order() {
    let (mut state, ids) = document_of(&["hello", "world"]);
    state.handle_command(ProseCommand::DeleteRange {
        anchor: (ids[1], Pos::<DocChar>::ZERO),
        focus: (ids[0], Pos::<DocChar>::new(5)),
    });
    assert_eq!(state.text_of(&ids[0]).as_deref(), Some("helloworld"));
}

#[test]
fn a_deletion_removes_every_paragraph_it_emptied() {
    let (mut state, ids) = document_of(&["aaa", "bbb", "ccc"]);
    state.handle_command(ProseCommand::DeleteRange {
        anchor: (ids[0], Pos::<DocChar>::new(1)),
        focus: (ids[2], Pos::<DocChar>::new(2)),
    });
    assert_eq!(state.text_of(&ids[0]).as_deref(), Some("ac"));
    assert_eq!(state.root_blocks(), vec![ids[0]]);
}

/// The one paragraph a deletion does not remove, even when it empties it.
/// The first of the range keeps its identity and its style (`PROSE-041`),
/// which is the exception `PROSE-101` names.
#[test]
fn a_deletion_that_empties_the_first_paragraph_keeps_it() {
    let (mut state, ids) = document_of(&["head", "tail"]);
    state.handle_command(ProseCommand::DeleteRange {
        anchor: (ids[0], Pos::<DocChar>::ZERO),
        focus: (ids[1], Pos::<DocChar>::new(4)),
    });
    assert_eq!(state.root_blocks(), vec![ids[0]]);
    assert_eq!(state.text_of(&ids[0]).as_deref(), Some(""));
}

/// `PROSE-148`: Enter at the end of a heading opens a body paragraph,
/// with no level, no centring and the space after of a new document.
/// The heading keeps its type.
#[test]
fn enter_at_the_end_of_a_heading_opens_a_body_paragraph() {
    let mut state = ProseState::new().expect("a document is built");
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::Heading {
            level: HeadingLevel::H2,
        },
        style_id: None,
    });
    let heading = state.root_blocks()[1];
    state.handle_command(ProseCommand::InsertText {
        block_id: heading,
        pos: Pos::<DocChar>::ZERO,
        text: "a title".to_owned(),
    });
    state.handle_command(ProseCommand::SetParagraphStyle {
        block_id: heading,
        style: crate::message::ParagraphStyle {
            align: Some(crate::message::Align::Center),
            ..crate::message::ParagraphStyle::default()
        },
    });
    state.handle_command(ProseCommand::SplitBlock {
        block_id: heading,
        pos: Pos::<DocChar>::new(7),
    });
    let body = state.root_blocks()[2];
    assert_eq!(
        state.block_type_of(&body),
        Some(crate::message::BlockType::Paragraph)
    );
    assert_eq!(state.heading_level_of(&body), None);
    let style = state.paragraph_style_of(&body);
    assert_eq!(style.align, None, "the heading's centring stays on it");
    assert_eq!(style.indent_first, None);
    assert_eq!(
        style.space_after,
        Some(ambre_core::PrintLength::<ambre_core::Pt>::new(9.0))
    );
    assert_eq!(
        state.block_type_of(&heading),
        Some(crate::message::BlockType::Heading)
    );
}

#[test]
fn the_join_keeps_the_first_paragraphs_identity_and_style() {
    let (mut state, ids) = document_of(&["one", "two"]);
    let tree = crate::logic::document::blocks(&state.doc);
    crate::logic::document::node_of(&tree, &crate::logic::outcome::tree_id(ids[0]))
        .expect("the first paragraph")
        .insert(crate::logic::document::NodeKey::Style, "quote")
        .expect("a style is written");
    state.doc.commit();
    state.handle_command(ProseCommand::DeleteRange {
        anchor: (ids[0], Pos::<DocChar>::new(3)),
        focus: (ids[1], Pos::<DocChar>::ZERO),
    });
    assert_eq!(state.root_blocks(), vec![ids[0]]);
    assert_eq!(
        state.style_of(&ids[0]),
        Some(crate::message::StyleId::new("quote".to_owned()))
    );
}

#[test]
fn a_split_leaves_the_text_the_two_paragraphs_carry_between_them() {
    let (mut state, ids) = document_of(&["hello world"]);
    let outcome = state.handle_command(ProseCommand::SplitBlock {
        block_id: ids[0],
        pos: Pos::<DocChar>::new(5),
    });
    let new_block = outcome
        .display
        .iter()
        .find_map(|e| match e {
            crate::message::ProseEvent::BlockSplit { new_block, .. } => Some(*new_block),
            _ => None,
        })
        .expect("the split names the new block");
    assert_eq!(state.text_of(&ids[0]).as_deref(), Some("hello"));
    assert_eq!(state.text_of(&new_block).as_deref(), Some(" world"));
    assert_eq!(state.root_blocks(), vec![ids[0], new_block]);
}

#[test]
fn the_new_paragraph_carries_the_sources_type_and_style() {
    let mut state = ProseState::new().expect("a document is built");
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::Heading {
            level: HeadingLevel::H3,
        },
        style_id: None,
    });
    let heading = state.root_blocks()[1];
    state.handle_command(ProseCommand::InsertText {
        block_id: heading,
        pos: Pos::<DocChar>::ZERO,
        text: "a title".to_owned(),
    });
    state.handle_command(ProseCommand::SetParagraphStyle {
        block_id: heading,
        style: crate::message::ParagraphStyle {
            align: Some(crate::message::Align::Center),
            ..crate::message::ParagraphStyle::default()
        },
    });
    let outcome = state.handle_command(ProseCommand::SplitBlock {
        block_id: heading,
        pos: Pos::<DocChar>::new(1),
    });
    let new_block = outcome
        .display
        .iter()
        .find_map(|e| match e {
            crate::message::ProseEvent::BlockSplit { new_block, .. } => Some(*new_block),
            _ => None,
        })
        .expect("the split names the new block");
    assert_eq!(
        state.block_type_of(&new_block),
        state.block_type_of(&heading)
    );
    assert_eq!(
        state.paragraph_style_of(&new_block).align,
        Some(crate::message::Align::Center)
    );
    assert_eq!(
        state.heading_level_of(&new_block),
        Some(crate::logic::document::StoredLevel::of(HeadingLevel::H3))
    );
}

#[test]
fn a_deletion_that_empties_the_tree_keeps_one_block() {
    let (mut state, ids) = document_of(&["only"]);
    state.handle_command(ProseCommand::DeleteBlock { block_id: ids[0] });
    assert_eq!(state.root_blocks().len(), 1);
}

/// A selection that merely crossed a table used to take the table with it:
/// every node in the document-order span was deleted, structure included.
/// A block that carries no body was never emptied by a text deletion.
#[test]
fn a_deletion_crossing_a_table_leaves_the_table_standing() {
    use crate::message::BlockType;
    let (mut state, ids) = document_of(&["hello"]);
    let table = state
        .insert_for_test(None, BlockType::Table)
        .expect("a table");
    let row = state
        .insert_for_test(Some(table), BlockType::TableRow)
        .expect("a row");
    let cell = state
        .insert_for_test(Some(row), BlockType::TableCell)
        .expect("a cell");
    let inner = state
        .insert_for_test(Some(cell), BlockType::Paragraph)
        .expect("a paragraph in the cell");
    state.handle_command(ProseCommand::InsertText {
        block_id: inner,
        pos: Pos::<DocChar>::ZERO,
        text: "inside".to_owned(),
    });
    state.handle_command(ProseCommand::DeleteRange {
        anchor: (ids[0], Pos::<DocChar>::new(1)),
        focus: (inner, Pos::<DocChar>::new(2)),
    });
    assert!(state.root_blocks().contains(&table));
    assert_eq!(state.parent_of(&cell), Some(row));
    assert!(state.parentages_are_declared());
}

/// `LoroText::slice` answers a plain `String`, so the suffix a split moved
/// used to reach its new block with every inline mark stripped.
#[test]
fn a_split_carries_the_marks_of_the_text_it_moves() {
    let (mut state, ids) = document_of(&["hello world"]);
    state.handle_command(gestures::mark(
        ids[0],
        Span::<DocChar>::from_usize_range(0..11),
        "b".into(),
        None,
    ));
    let outcome = state.handle_command(ProseCommand::SplitBlock {
        block_id: ids[0],
        pos: Pos::<DocChar>::new(5),
    });
    let new_block = outcome
        .display
        .iter()
        .find_map(|e| match e {
            crate::message::ProseEvent::BlockSplit { new_block, .. } => Some(*new_block),
            _ => None,
        })
        .expect("the split names the new block");
    assert_eq!(state.text_of(&new_block).as_deref(), Some(" world"));
    let rendered = format!("{:?}", state.marks_of(&new_block));
    assert!(rendered.contains("\"b\""), "{rendered}");
}

/// A mark that covered the point the paragraph parts covers, on each half,
/// exactly the characters it covered before (`PROSE-116`).
///
/// An anchor is held beside a formatting mark. A comment spanning the cut
/// must reach both halves, or the range it was written over is lost.
#[test]
fn a_mark_across_the_cut_reaches_both_halves() {
    let (mut state, ids) = document_of(&["hello world"]);
    state.handle_command(gestures::mark(
        ids[0],
        Span::<DocChar>::from_usize_range(0..11),
        "b".into(),
        None,
    ));
    crate::logic::marks::tests::anchor(&mut state, &ids[0], 0..11);
    let outcome = state.handle_command(ProseCommand::SplitBlock {
        block_id: ids[0],
        pos: Pos::<DocChar>::new(5),
    });
    let new_block = outcome
        .display
        .iter()
        .find_map(|e| match e {
            crate::message::ProseEvent::BlockSplit { new_block, .. } => Some(*new_block),
            _ => None,
        })
        .expect("the split names the new block");
    for key in ["\"b\"", "\"cm\""] {
        for block in [ids[0], new_block] {
            let rendered = format!("{:?}", state.marks_of(&block));
            assert!(rendered.contains(key), "{key} in {rendered}");
        }
    }
}

/// The deletion joined the two halves, and the marks the tail carried are
/// part of the text the head must end up holding.
#[test]
fn a_join_carries_the_marks_of_the_surviving_tail() {
    let (mut state, ids) = document_of(&["hello", "world"]);
    state.handle_command(gestures::mark(
        ids[1],
        Span::<DocChar>::from_usize_range(0..5),
        "i".into(),
        None,
    ));
    state.handle_command(ProseCommand::DeleteRange {
        anchor: (ids[0], Pos::<DocChar>::new(5)),
        focus: (ids[1], Pos::<DocChar>::ZERO),
    });
    assert_eq!(state.text_of(&ids[0]).as_deref(), Some("helloworld"));
    let rendered = format!("{:?}", state.marks_of(&ids[0]));
    assert!(rendered.contains("\"i\""), "{rendered}");
}

/// A split used to drop the language of the half it minted: `carry_style`
/// carried the heading level and nothing else.
#[test]
fn a_split_code_block_carries_its_language() {
    let mut state = ProseState::new().expect("a document is built");
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::CodeBlock {
            lang: ambre_core::Validated::<crate::message::CodeLang>::parse("rust").ok(),
        },
        style_id: None,
    });
    let code = state.root_blocks()[1];
    state.handle_command(ProseCommand::InsertText {
        block_id: code,
        pos: Pos::<DocChar>::ZERO,
        text: "fn main".to_owned(),
    });
    let outcome = state.handle_command(ProseCommand::SplitBlock {
        block_id: code,
        pos: Pos::<DocChar>::new(2),
    });
    let new_block = outcome
        .display
        .iter()
        .find_map(|e| match e {
            crate::message::ProseEvent::BlockSplit { new_block, .. } => Some(*new_block),
            _ => None,
        })
        .expect("the split names the new block");
    assert_eq!(
        state
            .code_lang_of(&new_block)
            .as_ref()
            .map(Validated::as_str),
        Some("rust")
    );
}

/// `PROSE-FEAT-505`, `PROSE-FEAT-504`: a split on the empty last line of the code ends it. A
/// paragraph follows, the empty line goes, and one undo brings both back.
#[test]
fn a_split_on_the_empty_last_line_of_code_gives_a_paragraph() {
    let rust = Validated::<crate::message::CodeLang>::parse("rust").ok();
    let mut state = ProseState::new().expect("a document is built");
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(first),
        init: BlockInit::CodeBlock { lang: rust.clone() },
        style_id: None,
    });
    let code = state.root_blocks()[1];
    state.handle_command(ProseCommand::InsertText {
        block_id: code,
        pos: Pos::<DocChar>::ZERO,
        text: "a\nb\n".to_owned(),
    });
    state.handle_command(ProseCommand::SplitBlock {
        block_id: code,
        pos: Pos::<DocChar>::new(4),
    });
    let blocks = state.root_blocks();
    assert_eq!(blocks.len(), 3);
    assert_eq!(state.text_of(&code).as_deref(), Some("a\nb"));
    assert_eq!(
        state.block_type_of(&blocks[2]),
        Some(crate::message::BlockType::Paragraph)
    );
    assert_eq!(state.code_lang_of(&code), rust);
    assert_eq!(state.text_of(&first).as_deref(), Some(""));
    state.handle_command(ProseCommand::Undo);
    assert_eq!(state.root_blocks().len(), 2);
    assert_eq!(state.text_of(&code).as_deref(), Some("a\nb\n"));
}

/// `PROSE-FEAT-503`: the language of a code block changes neither its text nor
/// the block beside it, of code too.
#[test]
fn the_language_of_a_code_block_changes_nothing_else() {
    let mut state = ProseState::new().expect("a document is built");
    let first = state.root_blocks()[0];
    for text in ["below", "above"] {
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(first),
            init: BlockInit::CodeBlock { lang: None },
            style_id: None,
        });
        let block_id = state.root_blocks()[1];
        state.handle_command(ProseCommand::InsertText {
            block_id,
            pos: Pos::<DocChar>::ZERO,
            text: text.to_owned(),
        });
    }
    let (above, below) = (state.root_blocks()[1], state.root_blocks()[2]);
    let lang = Validated::<crate::message::CodeLang>::parse("rust").ok();
    state.handle_command(ProseCommand::SetCodeLang {
        block_id: above,
        lang: lang.clone(),
    });
    assert_eq!(state.code_lang_of(&above), lang);
    assert_eq!(state.code_lang_of(&below), None);
    assert_eq!(state.text_of(&above).as_deref(), Some("above"));
    assert_eq!(state.text_of(&below).as_deref(), Some("below"));
}
