//! Whether two documents hold the same operations of one session
//! (`ambre-spec-op-authorship.md` section 3).
//!
//! Loro keeps the sender's cut of a run of operations on every path tried, but
//! nothing promises it. A cut that differed would read as a forgery. So both
//! sides are cut at the union of their boundaries, Loro slices each piece
//! itself, and the two sides compare piece by piece.

use std::collections::BTreeSet;

use loro::{
    Counter, IdSpan, Lamport, LoroDoc, PeerID,
    json::{JsonChange, JsonOp},
};

/// One slice of operations, in a form that does not depend on how a peer
/// stored the run it belongs to.
#[derive(Debug, PartialEq)]
struct Piece {
    start: Counter,
    lamport: Lamport,
    deps: Vec<String>,
    container: String,
    content: serde_json::Value,
}

/// Whether `a` and `b` hold the same operations of `peer` below `end`. `None`
/// when Loro answers in a shape the comparison does not expect.
#[must_use]
pub fn same_operations(a: &LoroDoc, b: &LoroDoc, peer: PeerID, end: Counter) -> Option<bool> {
    let span = IdSpan::new(peer, 0, end);
    let changes_a = a.export_json_in_id_span(span);
    let changes_b = b.export_json_in_id_span(span);
    let mut cuts: BTreeSet<Counter> = BTreeSet::new();
    for change in changes_a.iter().chain(&changes_b) {
        cuts.extend(change.ops.iter().map(|op| op.counter));
    }
    cuts.insert(end);
    Some(pieces(a, peer, &changes_a, &cuts)? == pieces(b, peer, &changes_b, &cuts)?)
}

/// The operations of `changes`, cut at every counter of `cuts`. An operation
/// a cut falls inside is exported again piece by piece, so Loro slices it.
fn pieces(
    doc: &LoroDoc,
    peer: PeerID,
    changes: &[JsonChange],
    cuts: &BTreeSet<Counter>,
) -> Option<Vec<Piece>> {
    let mut out = Vec::new();
    let starts: Vec<Counter> = changes
        .iter()
        .flat_map(|change| change.ops.iter().map(|op| op.counter))
        .collect();
    let mut index = 0;
    for change in changes {
        for op in &change.ops {
            index += 1;
            let op_end = match starts.get(index) {
                Some(next) => *next,
                None => *cuts.last()?,
            };
            // Loro hands the operations in counter order. A start past the
            // end names no span, and the check answers it unreadable rather
            // than panic (audit `W433`).
            let first = op.counter.checked_add(1)?;
            if first > op_end {
                return None;
            }
            let inner: Vec<Counter> = cuts.range(first..op_end).copied().collect();
            if inner.is_empty() {
                out.push(piece(change, op.counter, op)?);
                continue;
            }
            let mut from = op.counter;
            for to in inner.into_iter().chain(std::iter::once(op_end)) {
                let sliced = doc.export_json_in_id_span(IdSpan::new(peer, from, to));
                let [single] = sliced.as_slice() else {
                    return None;
                };
                let [sliced_op] = single.ops.as_slice() else {
                    return None;
                };
                out.push(piece(single, sliced_op.counter, sliced_op)?);
                from = to;
            }
        }
    }
    Some(out)
}

/// One operation of `change` as a [`Piece`].
fn piece(change: &JsonChange, start: Counter, op: &JsonOp) -> Option<Piece> {
    let offset = u32::try_from(start.checked_sub(change.id.counter)?).ok()?;
    let deps = if start == change.id.counter {
        let mut deps: Vec<String> = change.deps.iter().map(ToString::to_string).collect();
        // Equal strings are identical, so the unstable sort gives the same
        // order, and it shares the copy of the sort Main links for strings.
        deps.sort_unstable();
        deps
    } else {
        vec![loro::ID::new(change.id.peer, start - 1).to_string()]
    };
    Some(Piece {
        start,
        lamport: change.lamport.checked_add(offset)?,
        deps,
        container: op.container.to_string(),
        content: serde_json::to_value(&op.content).ok()?,
    })
}
