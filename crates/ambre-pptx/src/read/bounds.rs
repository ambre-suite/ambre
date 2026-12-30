//! The bounds of a read: the items, the picture bytes and the text bytes a
//! deck may hold. Each item charges its weight against them.

use ambre_chart::FileCell;
use ambre_core::{Count, NarrowCount, Octets};

use super::state::SlideOut;
use crate::PptxError;
use crate::model::{Geometry, Item, PathSegment};

/// The most items a deck may hold once its masters are flattened onto every
/// slide. A master drawn on a thousand slides multiplies its shapes by a
/// thousand, so the bound is read on the flattened deck.
pub(super) const MAX_ITEMS: Count<DeckItems> = Count::new(100_000);

/// The most bytes the pictures of a flattened deck may hold together: a
/// logo on the master is copied onto every slide. The package bound of
/// `ambre-opc`, 64 MiB.
pub(super) const MAX_PICTURE_BYTES: Count<Octets> = Count::new(64 * 1024 * 1024);

/// The most bytes the names, the texts and the paths of a flattened deck
/// may hold together. The text of a master is copied onto every slide, as
/// its logo is, so the bound is read on the flattened deck (`W303`). The
/// package bound of `ambre-opc`, 64 MiB, as for the pictures.
pub(super) const MAX_TEXT_BYTES: Count<Octets> = Count::new(64 * 1024 * 1024);

/// The bytes `item` holds beside its fixed record: its name, its text, its
/// typeface and the segments of its path.
pub(super) fn weight(item: &Item) -> Count<Octets> {
    let bytes = match item {
        Item::Shape(shape) => {
            let text = shape
                .text
                .as_ref()
                .map_or(0, |body| body.text.text().len() + body.typeface.len());
            let path = match &shape.geometry {
                Geometry::Freeform(segments) => segments.len() * std::mem::size_of::<PathSegment>(),
                _ => 0,
            };
            shape.name.len() + text + path
        }
        Item::Picture(picture) => picture.name.len(),
        Item::Connector(connector) => connector.name.len(),
        Item::Chart(held) => held.name.len() + values(&held.chart),
    };
    Count::of(bytes)
}

/// The weight of the last item of `out`, and one item, charged to `items`
/// and `text`.
///
/// # Errors
///
/// [`PptxError::TooLarge`] past [`MAX_ITEMS`] or [`MAX_TEXT_BYTES`].
pub(super) fn charge(
    items: &mut Count<DeckItems>,
    text: &mut Count<Octets>,
    out: &SlideOut,
) -> Result<(), PptxError> {
    *items = items.incremented();
    *text = text.plus(out.items.last().map_or(Count::ZERO, weight));
    if *items > MAX_ITEMS || *text > MAX_TEXT_BYTES {
        Err(PptxError::TooLarge)
    } else {
        Ok(())
    }
}

/// The items of a deck, counted against [`MAX_ITEMS`].
pub enum DeckItems {}

impl NarrowCount for DeckItems {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("DeckItemCount");
}

/// The bytes of the values `chart` keeps.
fn values(chart: &ambre_chart::FileChart) -> usize {
    chart
        .series
        .iter()
        .flat_map(|series| [&series.name, &series.across, &series.values])
        .flat_map(|part| &part.cells)
        .map(|cell| match cell {
            FileCell::Text(text) => text.as_str().len(),
            FileCell::Empty | FileCell::Number(_) => std::mem::size_of::<FileCell>(),
        })
        .sum()
}
