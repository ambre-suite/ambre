//! The tab stops of a block: one entry per stop, keyed by its position
//! (`ambre-spec-prose-schema.md section 3`, `PROSE-150`).

use super::Fields;
use super::error::{RefusalCause, WriteError};
use super::keys::NodeKey;
use super::tree::{BlockRef, block_fields};
use crate::message::{MAX_TAB_STOPS, TabAlignment, TabLeader, TabStop};
use ambre_core::{PrintLength, Pt};
use loro::{LoroMap, LoroTree, LoroValue};

/// The farthest a stop may sit from the left edge of the column: 22 inches,
/// the widest page Word lays out.
pub const MAX_TAB_POSITION: PrintLength<Pt> = PrintLength::<Pt>::new(1584.0);

/// The stops a block carries, by position: at most [`MAX_TAB_STOPS`], the
/// first by position. An entry whose key or value does not read is left
/// out, and so is an entry outside the column (`PROSE-FEAT-354`).
#[must_use]
pub fn read_tab_stops(tree: &LoroTree, id: &impl BlockRef) -> Vec<TabStop> {
    let Some(map) = block_fields(tree, id).and_then(|node| stops_read(&node)) else {
        return Vec::new();
    };
    let mut stops = Vec::new();
    map.for_each(|key, value| {
        let (Ok(twentieths), Ok(LoroValue::I64(code))) = (key.parse::<i64>(), value.into_value())
        else {
            return;
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "a key within the column fits an f32 exactly"
        )]
        let position = PrintLength::<Pt>::new(twentieths as f32 / 20.0);
        if let Some(stop) = decode(position, code).filter(|_| within(position)) {
            stops.push(stop);
        }
    });
    stops.sort_by_key(TabStop::key);
    stops.truncate(MAX_TAB_STOPS);
    stops
}

/// Remove the stop at `from`, then set `to`, in one write (`PROSE-UI-373`).
///
/// # Errors
/// [`RefusalCause::TabStopRefused`] when `to` sits outside the column or
/// would be a stop past [`MAX_TAB_STOPS`], before any key is written. The
/// CRDT engine's own refusal of a write.
pub(crate) fn write_tab_stop(
    node: &Fields<NodeKey>,
    from: Option<PrintLength<Pt>>,
    to: Option<TabStop>,
) -> Result<(), WriteError> {
    let held = stops_read(node);
    if let Some(stop) = to {
        let count = held.as_ref().map_or(0, LoroMap::len);
        let new_key = held
            .as_ref()
            .is_none_or(|map| map.get(&stop.key().to_string()).is_none());
        let removed = from.is_some_and(|from| TabStop::key_of(from) != stop.key());
        let full = new_key && !removed && count >= MAX_TAB_STOPS;
        if !within(stop.position) || full {
            return Err(WriteError::Refused(RefusalCause::TabStopRefused));
        }
    }
    let map = node.ensure_mergeable_map(NodeKey::TabStops)?;
    if let Some(from) = from {
        map.delete(&TabStop::key_of(from).to_string())?;
    }
    if let Some(stop) = to {
        map.insert(&stop.key().to_string(), encode(stop))?;
    }
    Ok(())
}

/// The stop map a node holds, `None` when it holds none.
fn stops_read(node: &Fields<NodeKey>) -> Option<LoroMap> {
    node.get(NodeKey::TabStops)?
        .into_container()
        .ok()?
        .into_map()
        .ok()
}

/// Whether a stop at `position` sits inside the column.
fn within(position: PrintLength<Pt>) -> bool {
    position.is_finite() && position >= PrintLength::<Pt>::ZERO && position <= MAX_TAB_POSITION
}

/// The stored value of a stop: its alignment, plus four times its leader.
fn encode(stop: TabStop) -> i64 {
    let alignment = match stop.alignment {
        TabAlignment::Left => 0,
        TabAlignment::Center => 1,
        TabAlignment::Right => 2,
        TabAlignment::Decimal => 3,
    };
    let leader = match stop.leader {
        TabLeader::None => 0,
        TabLeader::Dotted => 1,
        TabLeader::Dashed => 2,
        TabLeader::Line => 3,
    };
    alignment + 4 * leader
}

/// The stop a stored value stands for, `None` for a value no build writes.
fn decode(position: PrintLength<Pt>, code: i64) -> Option<TabStop> {
    let alignment = match code % 4 {
        0 => TabAlignment::Left,
        1 => TabAlignment::Center,
        2 => TabAlignment::Right,
        3 => TabAlignment::Decimal,
        _ => return None,
    };
    let leader = match code / 4 {
        0 => TabLeader::None,
        1 => TabLeader::Dotted,
        2 => TabLeader::Dashed,
        3 => TabLeader::Line,
        _ => return None,
    };
    Some(TabStop {
        position,
        alignment,
        leader,
    })
}

/// The tests of the tab stop register.
#[cfg(test)]
#[path = "tabs_tests.rs"]
mod tests;
