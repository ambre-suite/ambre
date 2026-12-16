use super::*;
use ambre_prose_form::clip::ClipRow;

/// A table of `rows` rows of `cols` empty cells.
fn table(rows: usize, cols: usize) -> ClipTable {
    ClipTable {
        rows: (0..rows)
            .map(|_| ClipRow {
                cells: (0..cols).map(|_| ClipCell::Own(Vec::new())).collect(),
            })
            .collect(),
    }
}

/// `PROSE-157`, audit `W461`: a pasted table past the cell bound is refused
/// whole, and mints no block. A table inside the bound lands.
#[test]
fn a_pasted_table_past_the_cell_bound_mints_nothing() {
    let state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    let target = crate::logic::outcome::tree_id(state.root_blocks()[0]);
    let before = document::blocks(&state.doc).nodes().len();
    assert!(state.place_table(target, None, &table(200, 64)).is_err());
    assert_eq!(document::blocks(&state.doc).nodes().len(), before);
    assert!(state.place_table(target, None, &table(3, 2)).is_ok());
}
