//! The letters a session wrote in a paragraph a peer took without seeing them
//! (`PROSE-UI-598`).
//!
//! A join hides the paragraph and writes its text at the end of the one
//! before. A letter written there meanwhile stays in the hidden body, which no
//! page shows. The session that wrote it moves it to the text it stood in.
//! Its author alone moves it, so two sessions never write it twice.

use ambre_core::crdt::CrdtName as _;
use ambre_core::hash::HashMap;
use ambre_core::index::{Len, Pos, Span};
use loro::json::{JsonOpContent, MapOp};
use loro::{ContainerTrait, Frontiers, LoroDoc, TreeID, VersionVector};
use std::collections::BTreeMap;

use super::carried::{
    Around, Letters, Neighbours, OldTexts, Shared, Side, Turnover, around, forward,
};
use super::document;
use super::outcome::block_id;
use super::text::{MarkedRun, marked_runs, write_runs};
use crate::message::{DocChar, TextEdit};

/// One run of letters to move, and where it goes.
struct Rescue {
    from: TreeID,
    span: Span<DocChar>,
    runs: Vec<MarkedRun>,
    to: TreeID,
    at: Pos<DocChar>,
}

/// Move each letter of this session that a peer hid without seeing it. Answers
/// the paragraphs that took one. The caller commits.
pub(super) fn keep(doc: &LoroDoc, before: &Frontiers, turnover: &Turnover<'_>) -> Vec<TreeID> {
    let Some(known) = doc.frontiers_to_vv(before) else {
        return Vec::new();
    };
    let me = doc.peer_id();
    // Most joins find a session that wrote nothing in the paragraph.
    let Some(mine) = known.get(&me).copied() else {
        return Vec::new();
    };
    let mut unseen: BTreeMap<TreeID, Vec<Span<DocChar>>> = BTreeMap::new();
    for (block, seen) in hiders(doc, &known, turnover.removed) {
        if seen.get(&me).copied().unwrap_or(0) < mine {
            let runs = unseen_runs(doc, &block, &seen);
            if !runs.is_empty() {
                unseen.insert(block, runs);
            }
        }
    }
    if unseen.is_empty() {
        return Vec::new();
    }
    let Ok(back) = doc.diff(&doc.state_frontiers(), before) else {
        return Vec::new();
    };
    let old = OldTexts::new(doc, &back);
    let own: BTreeMap<TreeID, Vec<TextEdit>> = old
        .back
        .iter()
        .map(|(block, delta)| (*block, forward(block_id(*block), delta)))
        .collect();
    let around = around(doc, &own, turnover);
    let mut rescues = Vec::new();
    for near in &around.neighbours {
        let runs = own.get(&near.block).map_or(&[][..], Vec::as_slice);
        rescues.extend(into_the_join(doc, near, runs, &mut unseen));
    }
    rescues.extend(beside(doc, &around, &unseen));
    write(doc, &rescues)
}

/// What the peers that hid each of `blocks` since `known` had seen. A block a
/// session hid inside another one is not listed: no text of it was carried.
fn hiders(
    doc: &LoroDoc,
    known: &VersionVector,
    blocks: &[TreeID],
) -> BTreeMap<TreeID, VersionVector> {
    let tree = document::blocks(doc);
    let nodes: HashMap<_, _> = blocks
        .iter()
        .filter_map(|block| {
            let meta = tree.get_meta(*block).ok()?;
            let node = meta.id();
            // A note stands beside the body, so its letters never go in a
            // paragraph (`PROSE-FEAT-070`).
            let fields = document::Fields::<document::NodeKey>::new(meta);
            let note = document::read_bool(&fields, document::NodeKey::Note) == Some(true);
            (!note).then_some((node, *block))
        })
        .collect();
    let mut out: BTreeMap<TreeID, VersionVector> = BTreeMap::new();
    for (peer, end) in doc.oplog_vv().iter() {
        let start = known.get(peer).copied().unwrap_or(0);
        if *peer == doc.peer_id() || *end <= start {
            continue;
        }
        for change in doc.export_json_in_id_span(loro::IdSpan::new(*peer, start, *end)) {
            for op in &change.ops {
                let hides = matches!(&op.content, JsonOpContent::Map(MapOp::Insert { key, .. })
                    if key == document::NodeKey::Hidden.as_str());
                let Some(block) = nodes.get(&op.container).filter(|_| hides) else {
                    continue;
                };
                let seen = doc.frontiers_to_vv(&Frontiers::from(change.deps.clone()));
                out.entry(*block)
                    .or_default()
                    .merge(&seen.unwrap_or_default());
            }
        }
    }
    out
}

/// The runs of `block` this session wrote past `seen`.
fn unseen_runs(doc: &LoroDoc, block: &TreeID, seen: &VersionVector) -> Vec<Span<DocChar>> {
    let body = document::get_block_text(doc, block);
    let mut out: Vec<Span<DocChar>> = Vec::new();
    for at in 0..body.len_unicode() {
        let id = body
            .get_cursor(at, loro::cursor::Side::Middle)
            .and_then(|cursor| cursor.id);
        if !id.is_some_and(|id| id.peer == doc.peer_id() && !seen.includes_id(id)) {
            continue;
        }
        let letter = Span::<DocChar>::from_len(Pos::<DocChar>::from_usize(at), Len::of(1));
        match out.last_mut() {
            Some(run) if run.end == letter.start => run.end = letter.end,
            _ => out.push(letter),
        }
    }
    out
}

/// The places of the letters in the text a join wrote at the end of `near`.
/// Takes out of `unseen` the paragraphs it placed.
fn into_the_join(
    doc: &LoroDoc,
    near: &Neighbours,
    runs: &[TextEdit],
    unseen: &mut BTreeMap<TreeID, Vec<Span<DocChar>>>,
) -> Vec<Rescue> {
    let now = Letters::of(doc, &near.block);
    let Some(last) = runs.last().filter(|last| {
        !last.delta.is_negative() && last.at + last.delta.magnitude() == now.len().as_end()
    }) else {
        return Vec::new();
    };
    // The text the peer carried: the paragraphs without the letters it had
    // not seen, one after the other.
    let mut carried = Letters::default();
    let mut found = Vec::new();
    for block in &near.taken {
        let spans = unseen.remove(block).unwrap_or_default();
        let mut at = Pos::<DocChar>::ZERO;
        let text = Letters::of(doc, block);
        while at < text.len().as_end() {
            match spans.iter().find(|span| span.start <= at && at < span.end) {
                Some(span) if span.start == at => {
                    found.push((*block, *span, carried.len()));
                }
                Some(_) => {}
                None => carried.push_from(&text, at),
            }
            at += Len::of(1);
        }
    }
    let come = now.from(last.at);
    let shared = Shared::between(&carried, &come);
    found
        .into_iter()
        .map(|(from, span, place)| {
            // Past the text the two share at the start, a place is read from
            // the end, else it goes to the seam.
            let left = carried.len().saturating_sub(place);
            let into = if place <= shared.head {
                place
            } else if left <= shared.tail {
                come.len().saturating_sub(left)
            } else {
                shared.head
            };
            Rescue::of(doc, (from, span), (near.block, last.at + into))
        })
        .collect()
}

/// The letters of a paragraph whose text went nowhere: they go where its caret
/// goes (`PROSE-UI-178`).
fn beside(
    doc: &LoroDoc,
    around: &Around,
    unseen: &BTreeMap<TreeID, Vec<Span<DocChar>>>,
) -> Vec<Rescue> {
    let mut out = Vec::new();
    for (block, spans) in unseen {
        let Some((to, side)) = around.beside.get(block) else {
            continue;
        };
        let at = match side {
            Side::Start => Pos::<DocChar>::ZERO,
            Side::End => Letters::of(doc, to).len().as_end(),
        };
        let one = |span: &Span<DocChar>| Rescue::of(doc, (*block, *span), (*to, at));
        out.extend(spans.iter().map(one));
    }
    out
}

impl Rescue {
    fn of(
        doc: &LoroDoc,
        (from, span): (TreeID, Span<DocChar>),
        (to, at): (TreeID, Pos<DocChar>),
    ) -> Self {
        let runs = marked_runs(&document::get_block_text(doc, &from), span);
        Self {
            from,
            span,
            runs,
            to,
            at,
        }
    }
}

/// Write each run at its place and take it out of the hidden paragraph. The
/// last one goes first, so no write moves the place of the next.
fn write(doc: &LoroDoc, rescues: &[Rescue]) -> Vec<TreeID> {
    let mut out = Vec::new();
    for rescue in rescues.iter().rev() {
        let target = document::get_block_text(doc, &rescue.to);
        if let Err(e) = write_runs(&target, rescue.at, &rescue.runs) {
            tracing::warn!("Prose: a letter in a joined paragraph stayed hidden: {e:?}");
            continue;
        }
        let (at, len) = (rescue.span.start.to_usize(), rescue.span.len().to_usize());
        if let Err(e) = document::get_block_text(doc, &rescue.from).delete(at, len) {
            tracing::warn!("Prose: a letter stayed in a hidden paragraph too: {e:?}");
        }
        out.push(rescue.to);
    }
    out
}
