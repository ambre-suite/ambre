//! A text selection across the messages of a list (the Murmure message list
//! spec).
//!
//! The text is read-only, so a selection has two ends and no caret. Each end
//! is a row and a byte of the body that row paints. A row key outlives a load
//! above, where an index does not. The paint resolves a pointer into an end,
//! since only the layout knows which byte lies under it.

use crate::message::Deletion;
use ambre_bus::{Authored, Instant};
use ambre_core::id::{Id, User};
use ambre_core::index::{IdxVec, Len, Pos, Span};
use ambre_core::{Byte, Point, Px, View};

use crate::ui::list::{ListRow, MessageList, RowKey, UNKNOWN_MEMBER, row_of};

/// One end of a selection: a row, and a byte of the body it paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub row: RowKey,
    pub byte: Pos<Byte>,
}

/// A selection: the anchor stays where the drag began, and the focus
/// follows the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSelection {
    pub anchor: Spot,
    pub focus: Spot,
}

/// What a region selects, and the points the next paint resolves.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Selecting {
    /// The selection the last paint resolved.
    pub selection: Option<TextSelection>,
    /// Where a press began, in the region's pixels: the anchor to come.
    pub press: Option<Point<Px<View>>>,
    /// Where the drag is now: the focus to come.
    pub drag: Option<Point<Px<View>>>,
    /// Where a click or a tap that moved nothing landed: the paint looks for
    /// a link under it (`MURMURE-567`).
    pub click: Option<Point<Px<View>>>,
}

impl TextSelection {
    /// The ends in the order of the list, as a row index and a byte each.
    /// `None` once a row of an end left the list.
    #[expect(
        clippy::type_complexity,
        reason = "the axis argument of the index family lengthens a tuple shape that predates it"
    )]
    fn ordered(
        &self,
        keys: &IdxVec<ListRow, RowKey>,
    ) -> Option<((Pos<ListRow>, Pos<Byte>), (Pos<ListRow>, Pos<Byte>))> {
        let at = |spot: Spot| {
            let row = row_of(keys, spot.row)?;
            Some((row, spot.byte))
        };
        let (anchor, focus) = (at(self.anchor)?, at(self.focus)?);
        Some(if anchor <= focus {
            (anchor, focus)
        } else {
            (focus, anchor)
        })
    }

    /// The bytes it selects of the row `row`, whose body is `len` bytes
    /// long. `None` when it selects none of them, or `row` left the list.
    pub fn range_in(
        &self,
        keys: &IdxVec<ListRow, RowKey>,
        row: RowKey,
        len: Len<Byte>,
    ) -> Option<Span<Byte>> {
        let ((first, from), (last, to)) = self.ordered(keys)?;
        let i = row_of(keys, row)?;
        if i < first || i > last {
            return None;
        }
        let end_of_body = len.as_end();
        let start = if i == first {
            from.min(end_of_body)
        } else {
            Pos::<Byte>::ZERO
        };
        let end = if i == last {
            to.min(end_of_body)
        } else {
            end_of_body
        };
        let span = Span::<Byte>::new(start, end);
        (!span.is_empty()).then_some(span)
    }

    /// The text a copy puts on the clipboard: each message it reaches under
    /// its author and its time (`MURMURE-426`). A band, a notice and a
    /// deleted message hold no text a member wrote, so they add nothing.
    /// `None` when it reaches no such text.
    pub fn copied(
        &self,
        list: &MessageList,
        name_of: &dyn Fn(Id<User>) -> Option<ambre_core::Validated<ambre_core::DisplayName>>,
        time_of: &dyn Fn(Instant<Authored>) -> String,
    ) -> Option<String> {
        let keys = list.keys();
        let mut parts = Vec::new();
        for (i, row) in list.rows().iter_enumerated() {
            let Some(message) = row.message() else {
                continue;
            };
            if message.deleted == Deletion::Deleted || message.notice.is_some() {
                continue;
            }
            // The body may end on the edited mark, which is no text of its.
            let body = row.words(name_of, time_of).body;
            let text = message.shown(name_of).len();
            let Some(span) = keys
                .get(i)
                .and_then(|&key| self.range_in(&keys, key, Len::<Byte>::of(body.len())))
            else {
                continue;
            };
            let (start, end) = (span.start.to_usize(), span.end.to_usize());
            let Some(words) = body.get(start..end.min(text)).filter(|w| !w.is_empty()) else {
                continue;
            };
            let author = name_of(message.author)
                .map(ambre_core::Validated::into_string)
                .unwrap_or_else(|| ambre_commands::shown(&UNKNOWN_MEMBER).to_owned());
            parts.push(format!("{author}, {}\n{words}", time_of(message.ts)));
        }
        (!parts.is_empty()).then(|| parts.join("\n\n"))
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "select_tests.rs"]
mod tests;
