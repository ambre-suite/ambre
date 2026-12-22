use crate::logic::ProseState;
use crate::logic::document::{self, NodeKey};
use crate::logic::outcome::tree_id;
use crate::message::{
    DropCap, DropCapEdit, DropCapLines, DropCapPlace, DropCapPosition, LetterFont,
};
use ambre_core::{Bounded, FontFamily, PrintLength, Pt};

fn document() -> ProseState {
    ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built")
}

/// Write `edit` on the first block, straight through the store.
fn write(state: &ProseState, edit: &DropCapEdit) -> Result<bool, document::WriteError> {
    let block = state.root_blocks()[0];
    let tree = document::blocks(&state.doc);
    let node = document::node_of(&tree, &tree_id(block)).expect("the block has a node");
    document::write_drop_cap(&node, edit)
}

/// `PROSE-FEAT-433`, `PROSE-172`: a drop cap written whole reads back field
/// by field, each field under its own key.
#[test]
fn a_drop_cap_reads_back_as_it_was_written() {
    let state = document();
    let block = state.root_blocks()[0];
    assert_eq!(state.drop_cap_of(&block), None, "a new paragraph has none");
    let cap = DropCap {
        position: DropCapPosition::InMargin,
        lines: Bounded::<DropCapLines>::of_u8::<5>(),
        font: Some(FontFamily::Serif),
        distance: PrintLength::<Pt>::new(6.0),
    };
    assert!(matches!(
        write(&state, &document::drop_cap_edit_of(&cap)),
        Ok(true)
    ));
    assert_eq!(state.drop_cap_of(&block), Some(cap));
    let tree = document::blocks(&state.doc);
    let node = document::node_of(&tree, &tree_id(block)).expect("a node");
    for key in [
        NodeKey::DropCap,
        NodeKey::DropCapLines,
        NodeKey::DropCapFont,
        NodeKey::DropCapDistance,
    ] {
        assert!(node.get(key).is_some(), "one key per field");
    }
    // Off removes the place alone; the fields stay for the next drop cap.
    let off = DropCapEdit {
        place: Some(DropCapPlace::Off),
        ..DropCapEdit::default()
    };
    assert!(matches!(write(&state, &off), Ok(true)));
    assert_eq!(state.drop_cap_of(&block), None);
    assert!(node.get(NodeKey::DropCapLines).is_some());
    // A place alone reads the defaults of the fields it lacks.
    let fresh = document();
    let dropped = DropCapEdit {
        place: Some(DropCapPlace::Dropped),
        ..DropCapEdit::default()
    };
    assert!(matches!(write(&fresh, &dropped), Ok(true)));
    assert_eq!(
        fresh.drop_cap_of(&fresh.root_blocks()[0]),
        Some(DropCap::dropped())
    );
    let _ = LetterFont::Paragraph;
}

/// `PROSE-FEAT-433`, `PROSE-FEAT-434`: lines outside 2 to 5 do not build, a
/// distance outside 0 to 72 points is refused before any key moves, and a
/// stored value out of range reads as the default.
#[test]
fn a_value_outside_its_range_is_refused() {
    assert!(Bounded::<DropCapLines>::new(1).is_none());
    assert!(Bounded::<DropCapLines>::new(6).is_none());
    let state = document();
    let block = state.root_blocks()[0];
    for distance in [-1.0, 72.5, f32::NAN, f32::INFINITY] {
        let edit = DropCapEdit {
            place: Some(DropCapPlace::Dropped),
            distance: Some(PrintLength::<Pt>::new(distance)),
            ..DropCapEdit::default()
        };
        assert!(
            matches!(
                write(&state, &edit),
                Err(document::WriteError::Refused(
                    document::RefusalCause::DropCapRefused
                ))
            ),
            "{distance}"
        );
        assert_eq!(state.drop_cap_of(&block), None, "nothing written");
    }
    // A peer of a later build may store more lines than this one reads.
    let tree = document::blocks(&state.doc);
    let node = document::node_of(&tree, &tree_id(block)).expect("a node");
    node.insert(NodeKey::DropCap, 1_i64).expect("a write");
    node.insert(NodeKey::DropCapLines, 9_i64).expect("a write");
    node.insert(NodeKey::DropCapDistance, 500.0_f64)
        .expect("a write");
    assert_eq!(state.drop_cap_of(&block), Some(DropCap::dropped()));
}
