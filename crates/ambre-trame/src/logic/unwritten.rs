//! Why a write found no line to land on, and the notice of each cause.

use super::*;

/// Why [`TrameState::materialize`] gave a cell no lines. Each refusal names
/// its own cause, so a batch that hits the cap and then spends the counter
/// reports both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unmaterialized {
    /// The cell lies past the materialization cap ([`MATERIALIZE_ROWS`]).
    BeyondCap,
    /// The cell needs a new line, and the session cannot mint its uid.
    IdsExhausted,
    /// The document refused a new line, so the cell still has none.
    Unwritten,
}

impl From<Unmaterialized> for WriteRefusal {
    /// The refusal a batch reports for a cell given no lines.
    fn from(refused: Unmaterialized) -> Self {
        match refused {
            Unmaterialized::BeyondCap => Self::BeyondCap,
            Unmaterialized::IdsExhausted => Self::IdsExhausted,
            Unmaterialized::Unwritten => Self::Unwritten,
        }
    }
}

impl Unmaterialized {
    /// The notice for one write refused for this cause (`TRAME-UI-164`).
    pub(super) fn notice(self) -> TrameEvent {
        match self {
            Self::BeyondCap => TrameEvent::Error {
                refusal: crate::message::TrameRefusal::BeyondCap(ambre_core::Count::new(1)),
            },
            Self::IdsExhausted => ids_exhausted(),
            Self::Unwritten => unwritten(),
        }
    }
}

/// The notice for a write whose new row or column the document refused.
pub(super) fn unwritten() -> TrameEvent {
    TrameEvent::Error {
        refusal: crate::message::TrameRefusal::LineRefused,
    }
}

/// The notice for a write that needs a new row or column after the session
/// minted its last uid. A reopened sheet mints under a new PeerID.
pub(super) fn ids_exhausted() -> TrameEvent {
    TrameEvent::Error {
        refusal: crate::message::TrameRefusal::LineIdsExhausted,
    }
}
