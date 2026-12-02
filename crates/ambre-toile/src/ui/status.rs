// ambre-toile/src/ui/status.rs
// ============================================================================
// Pure status-bar model + formatting for the selection status band
// (`toile-status-bar`). Kept in the always-compiled `ui` module (like `ui::find`)
// so the count/bounds formatting is host-unit-tested. The DOM `StatusBar`
// component (chrome/status.rs) is a thin wasm-only view over these helpers.
//
// The band's left side reports the selection count and its combined world
// bounds (`x 240 . y 120 . 220 x 120`). The right side hosts the shared zoom
// and fps chips (`ambre-chrome`). An empty selection shows nothing.
// ============================================================================

use crate::message::Elements;
use ambre_core::{Board, Count, Px};
use ambre_draw::Rect;

/// Selection aggregates rendered by the status bar, mirrored from
/// [`ToileEvent::SelectionStats`](crate::message::ToileEvent::SelectionStats).
/// `count` is the number of selected elements; `bounds` is their union AABB in
/// world units, `None` when the selection is empty (nothing to frame).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct SelStats {
    pub count: Count<Elements>,
    pub bounds: Option<Rect>,
}

impl SelStats {
    /// Build the aggregates from a Logic-computed reply: the element count and
    /// the optional union rectangle (world space).
    pub fn from_reply(count: Count<Elements>, bounds: Option<Rect>) -> Self {
        Self { count, bounds }
    }
}

/// Format a world coordinate / length for the band: no decimals when whole,
/// otherwise one decimal (world units are coarse; sub-pixel noise is not useful).
pub fn fmt_world(v: Px<Board>) -> String {
    let v = v.get();
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

/// The selection-count caption, for example `"1 item"` / `"3 items"`. `None` on
/// an empty selection so the band shows only the zoom chip.
pub fn count_label(stats: &SelStats) -> Option<String> {
    match stats.count.get() {
        0 => None,
        1 => Some(ambre_commands::tr!("1 item", "1 \u{e9}l\u{e9}ment").to_owned()),
        n => Some(ambre_commands::trf!("{} items", "{} \u{e9}l\u{e9}ments", n)),
    }
}

/// The bounds caption in world units, `x 240 \u{b7} y 120 \u{b7} 220 \u{d7} 120`:
/// the corner, then the width by the height. It shows from one element up
/// (`TOILE-UI-106`); an empty selection returns `None`.
pub fn bounds_label(stats: &SelStats) -> Option<String> {
    if stats.count.get() == 0 {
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

    #[test]
    fn empty_selection_shows_nothing() {
        let s = SelStats::default();
        assert_eq!(count_label(&s), None);
        assert_eq!(bounds_label(&s), None);
    }

    #[test]
    fn single_element_shows_count_and_bounds() {
        // A lone element: its count and its own box.
        let s = SelStats::from_reply(
            Count::<Elements>::new(1),
            Some(Rect::new(240.0, 120.0, 460.0, 240.0)),
        );
        assert_eq!(count_label(&s).as_deref(), Some("1 item"));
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
        assert_eq!(count_label(&s).as_deref(), Some("3 items"));
        assert_eq!(
            bounds_label(&s).as_deref(),
            Some("x 10 \u{b7} y 20 \u{b7} 40 \u{d7} 60")
        );
    }

    #[test]
    fn fractional_world_values_get_one_decimal() {
        let s = SelStats::from_reply(
            Count::<Elements>::new(2),
            Some(Rect::new(1.25, 0.0, 4.0, 3.5)),
        );
        // x=1.25 -> "1.2" (one decimal), w=2.75 -> "2.8", h=3.5 -> "3.5".
        assert_eq!(
            bounds_label(&s).as_deref(),
            Some("x 1.2 \u{b7} y 0 \u{b7} 2.8 \u{d7} 3.5"),
        );
    }
}
