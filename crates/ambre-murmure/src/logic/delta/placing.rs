//! Where a delta lands. It depends only on what the document holds
//! (`MURMURE-885`). Each item it inserts in a root list lands at the end
//! (`MURMURE-890`). Every client reads the same delta and the same
//! dependencies, so every client reaches the same verdict (`MURMURE-079`).

use super::authorship::is_root;
use crate::logic::document::schema::Root;
use loro::json::{JsonOp, JsonOpContent, JsonSchema, ListOp};
use loro::{ContainerType, ID, VersionVector};

/// Whether every operation `update` depends on is one the document holds,
/// as `version` names them, or one an earlier change of `update` writes
/// (`MURMURE-885`). Loro holds back a change that waits on another, and
/// applies it once that one lands with no check run again. So a delta
/// checked against the document now must also land now (audit `W421`).
pub(super) fn lands_whole(update: &JsonSchema, version: &VersionVector) -> bool {
    let mut held = version.clone();
    update.changes.iter().all(|change| {
        let next = held.get(&change.id.peer).copied().unwrap_or(0);
        let lands =
            change.id.counter <= next && change.deps.iter().all(|dep| held.includes_id(*dep));
        let len = i32::try_from(change.op_len()).unwrap_or(i32::MAX);
        if lands && len > 0 {
            held.extend_to_include_last_id(ID::new(
                change.id.peer,
                change.id.counter.saturating_add(len - 1),
            ));
        }
        lands
    })
}

/// Whether each item `update` inserts in the root list `root` lands at the
/// end of the list its change held. That end sits at the change's
/// dependencies, past the items the change inserted before it
/// (`MURMURE-890`, audit `W427`). A dependency may be an operation of an
/// earlier change of `update`, whose items count then. Every peer that holds
/// those dependencies counts the same items, so every peer reaches the same
/// verdict, whatever concurrent appends it holds besides (`MURMURE-079`).
///
/// `at` names the version of dependencies the document holds, and `placed`
/// counts the items of the list a version holds. The list takes no delete.
pub(super) fn appended(
    update: &JsonSchema,
    root: Root,
    at: &dyn Fn(&[ID]) -> Option<VersionVector>,
    placed: &dyn Fn(&VersionVector) -> usize,
) -> bool {
    let insert = |op: &JsonOp| {
        if !is_root(&op.container, root, ContainerType::List) {
            return None;
        }
        match &op.content {
            JsonOpContent::List(ListOp::Insert { pos, value }) => Some((*pos, value.len())),
            _ => None,
        }
    };
    if !update
        .changes
        .iter()
        .flat_map(|c| &c.ops)
        .any(|op| insert(op).is_some())
    {
        return true;
    }
    // Each earlier change: its first operation, the counter past its last,
    // and the version its dependencies name.
    let mut earlier: Vec<(ID, i32, VersionVector)> = Vec::new();
    // The items the earlier changes inserted.
    let mut inserted: Vec<ID> = Vec::new();
    for change in &update.changes {
        let mut seen = VersionVector::new();
        for dep in &change.deps {
            let within = earlier.iter().find(|(first, past, _)| {
                dep.peer == first.peer && (first.counter..*past).contains(&dep.counter)
            });
            match within {
                Some((_, _, version)) => {
                    seen.merge(version);
                    seen.extend_to_include_last_id(*dep);
                }
                None => match at(&[*dep]) {
                    Some(version) => seen.merge(&version),
                    None => return false,
                },
            }
        }
        let mut end = placed(&seen) + inserted.iter().filter(|id| seen.includes_id(**id)).count();
        for op in &change.ops {
            let Some((pos, len)) = insert(op) else {
                continue;
            };
            if usize::try_from(pos).ok() != Some(end) {
                return false;
            }
            end = end.saturating_add(len);
            for offset in 0..len {
                let Some(counter) = i32::try_from(offset)
                    .ok()
                    .and_then(|offset| op.counter.checked_add(offset))
                else {
                    return false;
                };
                inserted.push(ID::new(change.id.peer, counter));
            }
        }
        let len = i32::try_from(change.op_len()).unwrap_or(i32::MAX);
        earlier.push((change.id, change.id.counter.saturating_add(len), seen));
    }
    true
}
