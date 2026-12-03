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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::Elements;
    use ambre_draw::Rect;

    /// A selection whose every id is gone reads neither a count nor a box,
    /// never `0 selected`.
    #[test]
    fn empty_selection_shows_nothing() {
        let s = SelStats::default();
        assert_eq!(count_label(&s), None);
        assert_eq!(bounds_label(&s), None);
    }

    /// `TOILE-UI-107`: with no selection the band counts the board, as
    /// `N items`, and shows no box, even when the reply carries one.
    #[test]
    fn no_selection_counts_the_items_of_the_board() {
        let board = |n| SelStats::board(Count::<Elements>::new(n));
        assert_eq!(count_label(&board(0)).as_deref(), Some("0 items"));
        assert_eq!(count_label(&board(1)).as_deref(), Some("1 item"));
        assert_eq!(count_label(&board(12)).as_deref(), Some("12 items"));
        let mut boxed = board(12);
        boxed.bounds = Some(Rect::new(0.0, 0.0, 10.0, 10.0));
        assert_eq!(bounds_label(&boxed), None);
        assert_eq!(boxed.selected(), Count::<Elements>::ZERO);
    }

    #[test]
    fn single_element_shows_count_and_bounds() {
        // A lone element: its count and its own box.
        let s = SelStats::from_reply(
            Count::<Elements>::new(1),
            Some(Rect::new(240.0, 120.0, 460.0, 240.0)),
        );
        assert_eq!(count_label(&s).as_deref(), Some("1 selected"));
        assert_eq!(
            bounds_label(&s).as_deref(),
            Some("x 240 \u{b7} y 120 \u{b7} 220 \u{d7} 120")
        );
    }

    #[test]
    fn multi_element_shows_count_and_bounds() {
        // Union rect (10,20)->(50,80): x=10 y=20 w=40 h=60.
        let s = SelStats::from_reply(
            Count::<Elements>::new(3),
            Some(Rect::new(10.0, 20.0, 50.0, 80.0)),
        );
        assert_eq!(count_label(&s).as_deref(), Some("3 selected"));
        assert_eq!(
            bounds_label(&s).as_deref(),
            Some("x 10 \u{b7} y 20 \u{b7} 40 \u{d7} 60")
        );
    }

    /// `TOILE-UI-054`: a fraction rounds to the nearest whole number, as
    /// the mockup writes `220 \u{d7} 120`, and a value just below zero
    /// reads `0`, never `-0`.
    #[test]
    fn world_values_read_as_whole_numbers() {
        let s = SelStats::from_reply(
            Count::<Elements>::new(2),
            Some(Rect::new(1.25, -0.2, 221.0, 120.04)),
        );
        // x=1.25 -> "1", y=-0.2 -> "0", w=219.75 -> "220", h=120.24 -> "120".
        assert_eq!(
            bounds_label(&s).as_deref(),
            Some("x 1 \u{b7} y 0 \u{b7} 220 \u{d7} 120"),
        );
    }
}
