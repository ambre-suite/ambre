//! The drop cap of a block: four keys of its node map, one per field
//! (`ambre-spec-prose-schema.md section 3`, `PROSE-172`).

use super::Fields;
use super::error::{RefusalCause, WriteError};
use super::keys::NodeKey;
use super::tree::{BlockRef, block_fields};
use super::values::{read_i64, read_pt, read_string};
use crate::message::{DropCap, DropCapEdit, DropCapLines, DropCapPosition, LetterFont};
use ambre_core::{Bounded, FontFamily};
use loro::LoroTree;

/// The code `dc` stores for a place.
fn code_of(position: DropCapPosition) -> i64 {
    match position {
        DropCapPosition::Dropped => 1,
        DropCapPosition::InMargin => 2,
    }
}

/// The place a stored code names, `None` for a code no build writes.
fn position_of(code: i64) -> Option<DropCapPosition> {
    match code {
        1 => Some(DropCapPosition::Dropped),
        2 => Some(DropCapPosition::InMargin),
        _ => None,
    }
}

/// The drop cap a block carries, `None` when its `dc` key is absent or
/// unreadable. A field whose key is absent or out of range reads as the
/// default of a new drop cap (`PROSE-FEAT-380`).
#[must_use]
pub fn read_drop_cap(tree: &LoroTree, id: &impl BlockRef) -> Option<DropCap> {
    read_drop_cap_fields(&block_fields(tree, id)?)
}

/// The drop cap the fields of one node hold.
fn read_drop_cap_fields(node: &Fields<NodeKey>) -> Option<DropCap> {
    let position = read_i64(node, NodeKey::DropCap).and_then(position_of)?;
    let fresh = DropCap::dropped();
    Some(DropCap {
        position,
        lines: read_i64(node, NodeKey::DropCapLines)
            .and_then(|n| u8::try_from(n).ok())
            .and_then(Bounded::<DropCapLines>::new)
            .unwrap_or(fresh.lines),
        font: read_string(node, NodeKey::DropCapFont)
            .filter(|label| !label.is_empty())
            .map(|label| FontFamily::from_label(&label)),
        distance: read_pt(node, NodeKey::DropCapDistance)
            .filter(|distance| DropCap::admits(*distance))
            .unwrap_or(fresh.distance),
    })
}

/// Write the fields `edit` names whose stored value differs, and nothing
/// else (`PROSE-FEAT-382`, `PROSE-FEAT-383`). Answers whether a key moved.
///
/// Taking the drop cap off removes `dc` alone: the other fields stay, and
/// come back with the next drop cap.
///
/// # Errors
/// [`RefusalCause::DropCapRefused`] for a distance outside 0 to 72 points,
/// before any key is written (`PROSE-FEAT-381`). The CRDT engine's own
/// refusal of a write.
pub(crate) fn write_drop_cap(
    node: &Fields<NodeKey>,
    edit: &DropCapEdit,
) -> Result<bool, WriteError> {
    if edit
        .distance
        .is_some_and(|distance| !DropCap::admits(distance))
    {
        return Err(WriteError::Refused(RefusalCause::DropCapRefused));
    }
    let mut wrote = false;
    if let Some(place) = edit.place {
        let held = read_i64(node, NodeKey::DropCap);
        match place.position() {
            None if held.is_some() => {
                node.delete(NodeKey::DropCap)?;
                wrote = true;
            }
            None => {}
            Some(position) if held != Some(code_of(position)) => {
                node.insert(NodeKey::DropCap, code_of(position))?;
                wrote = true;
            }
            Some(_) => {}
        }
    }
    if let Some(lines) = edit.lines {
        let wanted = i64::from(lines.get());
        if read_i64(node, NodeKey::DropCapLines) != Some(wanted) {
            node.insert(NodeKey::DropCapLines, wanted)?;
            wrote = true;
        }
    }
    if let Some(font) = &edit.font {
        let held = read_string(node, NodeKey::DropCapFont);
        match font {
            LetterFont::Paragraph if held.is_some() => {
                node.delete(NodeKey::DropCapFont)?;
                wrote = true;
            }
            LetterFont::Paragraph => {}
            LetterFont::Family(family) if held.as_deref() != Some(family.label()) => {
                node.insert(NodeKey::DropCapFont, family.label())?;
                wrote = true;
            }
            LetterFont::Family(_) => {}
        }
    }
    if let Some(distance) = edit.distance
        && read_pt(node, NodeKey::DropCapDistance) != Some(distance)
    {
        node.insert(NodeKey::DropCapDistance, f64::from(distance.get()))?;
        wrote = true;
    }
    Ok(wrote)
}

/// The edit that writes `cap` whole, every field named.
#[must_use]
pub fn edit_of(cap: &DropCap) -> DropCapEdit {
    DropCapEdit {
        place: Some(crate::message::DropCapPlace::of(Some(cap))),
        lines: Some(cap.lines),
        font: Some(
            cap.font
                .clone()
                .map_or(LetterFont::Paragraph, LetterFont::Family),
        ),
        distance: Some(cap.distance),
    }
}

/// The unit tests of the `drop_cap` module.
#[cfg(test)]
#[path = "drop_cap_tests.rs"]
mod tests;
