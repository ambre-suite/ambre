//! The session token of a cell edit and the band kind of a selection.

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
