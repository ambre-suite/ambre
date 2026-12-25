//! The session token of a cell edit and the band kind of a selection.

use ambre_core::index::{Len, Span};

/// The family of the tokens the UI knows an open cell-edit session by,
/// echoed in every event about it (`trame-cell-editing`). The view mints the
/// tokens, one per session, so an event about a closed session matches no
/// open editor.
pub enum EditSession {}

impl ambre_bus::token::TokenKind for EditSession {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("EditSessionId");
}

/// Shape of a Trame selection band (`trame-selection`), the bus-side mirror of
/// `ambre_trame`'s `SelKind`. `Cells` is the ordinary rectangle; `Cols`/`Rows`
/// are whole-axis bands the Logic thread resolves to the used range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectionKind {
    #[default]
    Cells,
    Cols,
    Rows,
}

/// The lines an insert beside `selected` adds, from the first selected line
/// on. It adds as many as are selected (`TRAME-374`). A selection of the whole
/// axis, `grid`, counts one line, as a lone cell does. A band of columns
/// selects every row, and no one means to double the grid.
#[must_use]
pub fn inserted_lines<L: ambre_core::index::Axis>(selected: Span<L>, grid: Len<L>) -> Span<L> {
    if selected.len() >= grid {
        Span::from_len(selected.start, Len::ONE)
    } else {
        selected
    }
}
