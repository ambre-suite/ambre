use crate::logic::ProseState;
use crate::message::{
    BlockId, BlockInit, BlockType, BreakKind, DocChar, ProseCommand, ProseEvent, ProseRefusal,
};
use ambre_core::index::Pos;
use ambre_core::{Flag as _, PeerId};

fn at(pos: u32) -> Pos<DocChar> {
    Pos::<DocChar>::new(pos)
}

/// A document of these paragraphs.
fn written(paragraphs: &[&str]) -> (ProseState, Vec<BlockId>) {
    let mut state = ProseState::with_peer(PeerId::new(1)).expect("a document");
    let blank = state.root_blocks()[0];
    for text in paragraphs {
        append(&mut state, BlockInit::Paragraph, text);
    }
    state.handle_command(ProseCommand::DeleteBlock { block_id: blank });
    let blocks = state.root_blocks();
    (state, blocks)
}

fn append(state: &mut ProseState, init: BlockInit, text: &str) -> BlockId {
    let after_id = state.root_blocks().last().copied();
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id,
        init,
        style_id: None,
    });
    let block_id = *state.root_blocks().last().expect("a block");
    if !text.is_empty() {
        state.handle_command(ProseCommand::InsertText {
            block_id,
            pos: at(0),
            text: text.to_owned(),
        });
    }
    block_id
}

/// Set a break, and answer the block the caret goes to.
fn break_at(
    state: &mut ProseState,
    block_id: BlockId,
    pos: u32,
    kind: BreakKind,
) -> Option<BlockId> {
    let outcome = state.handle_command(ProseCommand::InsertBreak {
        block_id,
        pos: at(pos),
        kind,
    });
    outcome.display.into_iter().find_map(|event| match event {
        ProseEvent::CaretPlaced { block, offset } => {
            assert_eq!(offset, Pos::ZERO);
            Some(block)
        }
        _ => None,
    })
}

/// Each block of the body: its text, or the type of one with no text.
fn body(state: &ProseState) -> Vec<String> {
    let one = |block: &BlockId| match state.block_type_of(block) {
        Some(BlockType::PageBreak) => "<page>".to_owned(),
        Some(BlockType::SectionBreak) => "<section>".to_owned(),
        Some(BlockType::Table) => "<table>".to_owned(),
        _ => state.text_of(block).unwrap_or_default(),
    };
    state.root_blocks().iter().map(one).collect()
}

/// `PROSE-FEAT-554`: at the start of a text the break goes before it, inside
/// it parts it, and at its end it goes after. The caret goes to the text after
/// the break, and one undo takes the whole back.
#[test]
fn a_break_parts_the_text_at_the_caret() {
    for (kind, name) in [
        (BreakKind::Page, "<page>"),
        (BreakKind::Section, "<section>"),
    ] {
        for (pos, wanted) in [
            (0, vec![name, "one two", "three"]),
            (4, vec!["one ", name, "two", "three"]),
            (7, vec!["one two", name, "three"]),
        ] {
            let (mut state, blocks) = written(&["one two", "three"]);
            let caret = break_at(&mut state, blocks[0], pos, kind);
            assert_eq!(body(&state), wanted);
            let after = wanted.iter().position(|text| *text == name).map(|i| i + 1);
            assert_eq!(caret, after.map(|i| state.root_blocks()[i]));
            state.handle_command(ProseCommand::Undo);
            assert_eq!(body(&state), ["one two", "three"], "{name} at {pos}");
        }
        // The last text of the document leaves a line to write on.
        let (mut state, blocks) = written(&["one"]);
        break_at(&mut state, blocks[0], 3, kind);
        assert_eq!(body(&state), ["one", name, ""]);
        // An empty line goes with the caret.
        let (mut state, blocks) = written(&["one", ""]);
        assert_eq!(
            break_at(&mut state, blocks[1], 0, kind),
            Some(blocks[1]),
            "the empty line"
        );
        assert_eq!(body(&state), ["one", name, ""]);
    }
}

/// `PROSE-FEAT-554`, `PROSE-FEAT-556`: the text after the break keeps its type and its marks.
#[test]
fn the_text_after_a_break_keeps_its_look() {
    let (mut state, blocks) = written(&["Plan of the week"]);
    let level = Some(crate::message::HeadingLevel::H2);
    state.handle_command(ProseCommand::SetHeadingLevel {
        block_id: blocks[0],
        level,
    });
    let marked = crate::logic::gestures::mark(
        blocks[0],
        ambre_core::index::Span::<DocChar>::new(at(8), at(16)),
        "i".into(),
        None,
    );
    state.handle_command(marked);
    let caret = break_at(&mut state, blocks[0], 5, BreakKind::Section).expect("a caret");
    assert_eq!(state.block_type_of(&caret), Some(BlockType::Heading));
    assert_eq!(state.text_of(&caret).as_deref(), Some("of the week"));
    let runs = state.resolved_runs(&caret);
    let leaning: Vec<_> = runs.iter().map(|(_, look)| look.italic.as_bool()).collect();
    assert_eq!(leaning, [false, true]);
}

/// `PROSE-FEAT-554`: out of a cell the break goes after the table. A header
/// and a place past the text hold none.
#[test]
fn a_break_in_a_cell_goes_after_the_table() {
    use crate::logic::outcome::block_id;
    use crate::logic::tables::tests::{cell_at, document_with_table};
    let (mut state, table) = document_with_table(PeerId::new(1), 1, 1);
    let cell = cell_at(&state, table, 0, 0);
    let held = *state
        .child_blocks(&block_id(cell))
        .first()
        .expect("a text in the cell");
    break_at(&mut state, held, 0, BreakKind::Section);
    let found = body(&state);
    let place = found
        .iter()
        .position(|one| one == "<table>")
        .expect("it stays");
    assert_eq!(found[place + 1], "<section>");
    assert_eq!(state.sections().len(), 2);

    let (mut state, blocks) = written(&["one"]);
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::On,
    });
    let header = state.bands().header.expect("a header");
    for (block, pos) in [(header, 0), (blocks[0], 9)] {
        assert_eq!(break_at(&mut state, block, pos, BreakKind::Section), None);
        assert_eq!(body(&state), ["one"]);
    }
    let gone = state.handle_command(ProseCommand::InsertBreak {
        block_id: header,
        pos: at(0),
        kind: BreakKind::Page,
    });
    assert!(gone.display.iter().any(|event| matches!(
        event,
        ProseEvent::Error(e) if !matches!(e.reason, ProseRefusal::NotASectionBreak(_))
    )));
}
