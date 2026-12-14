//! `UNDO-006`: every mutating command refreshes the Undo/Redo availability,
//! and a read-only command does not.

use kurbo::{Point, Size};

use crate::message::ToileEvent;

use crate::logic::command::{InitContent, ToileCommand};
use crate::logic::document::values::{ElementKind, ShapeKind};
use crate::logic::state::ToileState;

/// Every mutating command refreshes the Undo/Redo availability, so the
/// chrome enables the Undo button right after the first edit. It does not
/// wait for the user to trigger an undo. A read-only command emits no
/// `UndoState`.
#[test]
fn mutating_command_reports_undo_state() {
    let mut st = ToileState::new();

    let evts = st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::ZERO,
        size: Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    assert!(
        matches!(
            evts.display.last(),
            Some(ToileEvent::UndoState {
                undo: ambre_core::Availability::Enabled,
                redo: ambre_core::Availability::Disabled
            }),
        ),
        "an edit enables Undo: {:?}",
        evts.display.last(),
    );

    // A read-only command produces no CRDT delta -> no UndoState refresh.
    let evts = st.handle_command(ToileCommand::ReadDeck);
    assert!(
        !evts
            .display
            .iter()
            .any(|e| matches!(e, ToileEvent::UndoState { .. })),
        "a read-only command does not touch the history stacks",
    );
}

/// `UNDO-009`: a command that changes nothing refreshes no affordance, the
/// history steps on an empty stack included.
#[test]
fn a_command_that_changes_nothing_reports_no_undo_state() {
    let mut st = ToileState::new();
    st.handle_command(ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: Point::ZERO,
        size: Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    });
    for no_op in [
        ToileCommand::Redo,
        ToileCommand::ReadDeck,
        ToileCommand::DeleteElements { ids: Vec::new() },
        ToileCommand::MoveElements {
            ids: Vec::new(),
            delta: kurbo::Vec2::new(5.0, 5.0),
        },
        ToileCommand::LockElements {
            ids: Vec::new(),
            lock: crate::message::LockState::Locked,
        },
    ] {
        let label = format!("{no_op:?}");
        let evts = st.handle_command(no_op);
        assert!(evts.update.is_none(), "{label} wrote");
        assert!(
            !evts
                .display
                .iter()
                .any(|e| matches!(e, ToileEvent::UndoState { .. })),
            "{label} refreshed the history",
        );
    }
    st.handle_command(ToileCommand::Undo);
    let evts = st.handle_command(ToileCommand::Undo);
    assert!(evts.update.is_none() && evts.display.is_empty());
}
