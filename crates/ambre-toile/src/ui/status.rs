// ambre-toile/src/ui/status.rs
// ============================================================================
// Pure status-bar model + formatting for the selection status band
// (`toile-status-bar`). Kept in the always-compiled `ui` module (like `ui::find`)
// so the count/bounds formatting is host-unit-tested. The DOM `StatusBar`
// component (chrome/status.rs) is a thin wasm-only view over these helpers.
//
// With nothing selected, the band's left side reports the count of the board
// (`12 items`, `TOILE-UI-107`). With a selection, it reports the count of the
// selection and its combined world bounds (`3 selected`,
// `x 240 . y 120 . 220 x 120`, `TOILE-UI-053`). Each value is a whole number.
// The right side hosts the shared zoom and fps chips (`ambre-chrome`).
// ============================================================================

use crate::message::Elements;
use ambre_core::{Board, Count, Px};
use ambre_draw::Rect;

/// What a count of the band counts (`TOILE-UI-107`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tally {
    /// Every element of the board: nothing is selected.
    Board,
    /// The elements of the selection.
    #[default]
    Selection,
}

/// Aggregates rendered by the status bar, mirrored from
/// [`ToileEvent::SelectionStats`](crate::message::ToileEvent::SelectionStats).
/// `count` is the number of elements `tally` names. `bounds` is the union
/// AABB of a selection in world units. It is `None` for a count of the board
/// or an empty selection.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct SelStats {
    pub count: Count<Elements>,
    pub bounds: Option<Rect>,
    pub tally: Tally,
}

impl SelStats {
    /// Build the aggregates of a selection from a Logic-computed reply: the
    /// element count and the optional union rectangle (world space).
    pub fn from_reply(count: Count<Elements>, bounds: Option<Rect>) -> Self {
        Self {
            count,
            bounds,
            tally: Tally::Selection,
        }
    }

    /// Build the count of the board, which the band shows while nothing is
    /// selected. The box of the board is the fit's, never the band's.
    pub fn board(count: Count<Elements>) -> Self {
        Self {
            count,
            bounds: None,
            tally: Tally::Board,
        }
    }

    /// How many elements are selected: zero for a count of the board.
    #[must_use]
    pub fn selected(&self) -> Count<Elements> {
        match self.tally {
            Tally::Board => Count::<Elements>::ZERO,
            Tally::Selection => self.count,
        }
    }
}

/// Format a world coordinate / length for the band: the nearest whole number,
/// as the chrome mockup writes it (`TOILE-UI-054`). A board unit is coarse,
/// so a fraction is the noise of a drag or a zoom, never a value to read.
pub fn fmt_world(v: Px<Board>) -> String {
    // Adding zero turns a negative zero into a positive one, so a value just
    // below zero never reads `-0`.
    let whole = v.get().round() + 0.0;
    format!("{whole:.0}")
}

/// The count caption. A count of the board reads `"1 item"` or `"12 items"`,
/// `"0 items"` on an empty board (`TOILE-UI-107`). A selection reads
/// `"1 selected"` or `"3 selected"` (`TOILE-UI-053`), and `None` when every
/// id of it is gone, so the band never reads `0 selected`.
pub fn count_label(stats: &SelStats) -> Option<String> {
    match (stats.tally, stats.count.get()) {
        (Tally::Board, 1) => Some(ambre_commands::tr!("1 item", "1 \u{e9}l\u{e9}ment").to_owned()),
        (Tally::Board, n) => Some(ambre_commands::trf!("{} items", "{} \u{e9}l\u{e9}ments", n)),
        (Tally::Selection, 0) => None,
        (Tally::Selection, 1) => {
            Some(ambre_commands::tr!("1 selected", "1 s\u{e9}lectionn\u{e9}").to_owned())
        }
        (Tally::Selection, n) => Some(ambre_commands::trf!(
            "{} selected",
            "{} s\u{e9}lectionn\u{e9}s",
            n
        )),
    }
}

/// The bounds caption in world units, `x 240 \u{b7} y 120 \u{b7} 220 \u{d7} 120`:
/// the corner, then the width by the height. It shows from one element up
/// (`TOILE-UI-106`); an empty selection and a count of the board return
/// `None` (`TOILE-UI-107`).
pub fn bounds_label(stats: &SelStats) -> Option<String> {
    if stats.selected().get() == 0 {
        return None;
    }
    let board = Px::<Board>::new;
    stats.bounds.map(|b| {
        format!(
            "x {} \u{b7} y {} \u{b7} {} \u{d7} {}",
            fmt_world(board(b.x0)),
            fmt_world(board(b.y0)),
            fmt_world(board(b.width())),
            fmt_world(board(b.height())),
        )
    })
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
