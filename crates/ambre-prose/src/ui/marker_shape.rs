//! The marker of a list item, shaped once and drawn each frame.

use crate::logic::layout::run::ShapedRun;

/// The marker of a list item as the thread that paints shaped it. It holds
/// its text, its shape, and where it starts from the left edge of the item's
/// text. It also holds the run of the item it took its look from. A face that arrives shapes the
/// item again, and so its marker.
#[derive(Clone)]
pub(crate) struct MarkerShape {
    pub(crate) text: String,
    pub(crate) run: ShapedRun,
    pub(crate) at: ambre_core::Px<ambre_core::Doc>,
    pub(crate) source: ShapedRun,
}
