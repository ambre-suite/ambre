use crate::logic::ProseState;
use crate::message::DocChar;
use crate::message::{CursorPosition, ProseCommand, ProseEvent};
use crate::ui::state::ProseUiState;
use ambre_core::index::{Pos, Span};

fn placed(display: &[ProseEvent]) -> Option<(crate::message::BlockId, Pos<DocChar>)> {
    display.iter().find_map(|event| match event {
        ProseEvent::CaretPlaced { block, offset } => Some((*block, *offset)),
        _ => None,
    })
}

fn typed() -> (ProseState, crate::message::BlockId) {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    let block = *state.root_blocks().first().expect("a root block");
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "h\u{e9}llo".to_owned(),
    });
    (state, block)
}

#[test]
fn an_undo_puts_the_caret_where_the_text_was_taken_out() {
    let (mut state, block) = typed();
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::new(2),
        text: "XY".to_owned(),
    });
    let undone = state.handle_command(ProseCommand::Undo);
    assert_eq!(
        placed(&undone.display),
        Some((block, Pos::<DocChar>::new(2)))
    );
    let redone = state.handle_command(ProseCommand::Redo);
    assert_eq!(
        placed(&redone.display),
        Some((block, Pos::<DocChar>::new(4)))
    );
}

#[test]
fn an_undone_deletion_puts_the_caret_after_the_restored_text() {
    let (mut state, block) = typed();
    state.handle_command(ProseCommand::DeleteText {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(1..3),
    });
    let undone = state.handle_command(ProseCommand::Undo);
    assert_eq!(
        placed(&undone.display),
        Some((block, Pos::<DocChar>::new(3)))
    );
}

/// The undo shows the row again, and a row holds no text of its own.
#[test]
fn an_undone_row_deletion_puts_the_caret_in_the_text_of_the_row() {
    use crate::logic::outcome::block_id;
    use crate::logic::tables::tests::{cell_at, document_with_table, first_block_of};
    let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
    let inside = first_block_of(&state, cell_at(&state, table, 1, 0));
    let row = state.grid_of(&table).expect("a table").rows[1];
    state.handle_command(ProseCommand::DeleteTableRow {
        row_id: block_id(row),
    });
    let undone = state.handle_command(ProseCommand::Undo);
    assert_eq!(
        placed(&undone.display),
        Some((block_id(inside), Pos::<DocChar>::ZERO))
    );
}

#[test]
fn an_open_selection_collapses_to_the_placed_caret() {
    let (mut state, block) = typed();
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::new(5),
        text: "!".to_owned(),
    });
    let mut ui = ProseUiState::default();
    ui.cursor = Some(CursorPosition {
        block_id: block,
        offset: Pos::<DocChar>::ZERO,
        anchor: Some((block, Pos::<DocChar>::new(4))),
    });
    for event in &state.handle_command(ProseCommand::Undo).display {
        ui.apply_event(event);
    }
    assert_eq!(
        ui.cursor,
        Some(CursorPosition {
            block_id: block,
            offset: Pos::<DocChar>::new(5),
            anchor: None,
        })
    );
}

#[test]
fn placing_the_caret_writes_nothing_beyond_the_inverse() {
    let (mut state, block) = typed();
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "a".to_owned(),
    });
    let peer = loro::LoroDoc::new();
    peer.import(state.export_snapshot().as_bytes())
        .expect("the peer opens the document");
    let undone = state.handle_command(ProseCommand::Undo);
    assert!(placed(&undone.display).is_some());
    peer.import(undone.update.expect("the inverse travels").as_bytes())
        .expect("the peer takes the inverse");
    assert_eq!(
        peer.get_deep_value(),
        state.document().get_deep_value(),
        "the peer holds what this author holds, and no caret"
    );
}
