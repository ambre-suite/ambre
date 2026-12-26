//! The text a peer's part or join carried from one block to another
//! (`features/ambre-spec-prose-text-editing.md section 3`).
//!
//! A part writes the end of the paragraph into a new block. A join writes a
//! paragraph at the end of the one before it. The document reports each as
//! text deleted here and inserted there. A caret in that text would stay
//! behind, and the next letter would land in the wrong paragraph. This reads
//! the two halves of such a change back as one [`TextMove`].
//!
//! Only an import is read this way. A user's own part is a structural command
//! its view waits for.

use ambre_core::hash::{HashMap, HashSet};
use ambre_core::index::{Delta, Len, Pos, Span};
use loro::event::{Diff, DiffBatch};
use loro::{ContainerID, Frontiers, LoroDoc, LoroTree, TextDelta, TreeID, TreeParentId};
use std::collections::{BTreeMap, BTreeSet};

use crate::logic::document;
use crate::logic::outcome::block_id;
use crate::message::{BlockId, DocChar, TextEdit, TextMove, TextStep};

/// The blocks a change brought and took.
pub(super) struct Turnover<'a> {
    pub(super) created: &'a [TreeID],
    /// The blocks an undo showed again, whose text never left them.
    pub(super) shown: &'a [TreeID],
    pub(super) removed: &'a [TreeID],
}

/// A text block that stays, and what a change did right after it, in reading
/// order.
pub(super) struct Neighbours {
    pub(super) block: TreeID,
    parent: TreeParentId,
    /// The text blocks the change brought right after it, beside it.
    brought: Vec<TreeID>,
    /// The blocks the change took right after it. A peer joins the paragraph
    /// after a table to its last cell, so their parent may be another.
    pub(super) taken: Vec<TreeID>,
}

/// What a change did to the text since `before`, with each part and each join
/// as a move. `edits` holds its runs, in the order the document told them.
pub(super) fn steps(
    doc: &LoroDoc,
    before: &Frontiers,
    edits: Vec<TextEdit>,
    turnover: &Turnover<'_>,
) -> Vec<TextStep> {
    let brought = !turnover.created.is_empty() || !turnover.shown.is_empty();
    let parts = brought && edits.iter().any(|e| e.delta.is_negative());
    // A document that opens held no text a view could have named.
    if before.is_empty() || (!parts && turnover.removed.is_empty()) {
        return edits.into_iter().map(TextStep::Edit).collect();
    }
    // The change read backwards holds the text it deleted. It is read only
    // when a part or a join may be there, since the document replays it.
    let Ok(back) = doc.diff(&doc.state_frontiers(), before) else {
        return edits.into_iter().map(TextStep::Edit).collect();
    };
    let old = OldTexts::new(doc, &back);
    // Several deltas may come as one change. Read backwards, each block tells
    // its runs once, from its start.
    let mut own: BTreeMap<TreeID, Vec<TextEdit>> = old
        .back
        .iter()
        .map(|(block, delta)| (*block, forward(block_id(*block), delta)))
        .collect();
    let mut out = Vec::new();
    let mut left: BTreeSet<TreeID> = turnover.removed.iter().copied().collect();
    let around = around(doc, &own, turnover);
    for near in &around.neighbours {
        let runs = own.get(&near.block).map_or(&[][..], Vec::as_slice);
        let read = parted(doc, &old, near, runs)
            .map(|steps| (steps, &near.brought))
            .or_else(|| joined(doc, &old, near, runs).map(|steps| (steps, &near.taken)));
        if let Some((steps, others)) = read {
            out.extend(steps);
            own.remove(&near.block);
            for other in others {
                own.remove(other);
                left.remove(other);
            }
        }
    }
    own.retain(|block, _| !left.contains(block));
    out.extend(own.into_values().flatten().map(TextStep::Edit));
    for block in left {
        if let Some((to, side)) = around.beside.get(&block) {
            let to_at = match side {
                Side::Start => Pos::<DocChar>::ZERO,
                Side::End => Letters::of(doc, to).len().as_end(),
            };
            out.extend(edit(
                block_id(block),
                Pos::<DocChar>::ZERO,
                taken(old.of(&block).len()),
            ));
            out.push(TextStep::Move(TextMove {
                from: block_id(block),
                at: Pos::<DocChar>::ZERO,
                len: Len::<DocChar>::ZERO,
                to: block_id(*to),
                to_at,
            }));
        }
    }
    out
}

/// The runs of one body, from the delta that takes them back. Where a run was
/// deleted and another put in its place, the deletion comes first.
pub(super) fn forward(block_id: BlockId, back: &[TextDelta]) -> Vec<TextEdit> {
    let mut at = Pos::<DocChar>::ZERO;
    let mut out: Vec<TextEdit> = Vec::new();
    for item in back {
        match item {
            TextDelta::Retain { retain, .. } => at += Len::<DocChar>::of(*retain),
            TextDelta::Insert { insert, .. } => {
                let delta = taken(ambre_core::char_len(insert).as_axis::<DocChar>());
                let beside = out
                    .last()
                    .filter(|put| !put.delta.is_negative() && put.at + put.delta.magnitude() == at)
                    .copied();
                match beside {
                    Some(put) => {
                        out.pop();
                        out.push(TextEdit { delta, ..put });
                        out.push(put);
                    }
                    None => out.push(TextEdit {
                        block_id,
                        at,
                        delta,
                    }),
                }
            }
            TextDelta::Delete { delete } => {
                out.push(TextEdit {
                    block_id,
                    at,
                    delta: Delta::<DocChar>::from_len(Len::<DocChar>::of(*delete)),
                });
                at += Len::<DocChar>::of(*delete);
            }
        }
    }
    crate::logic::document::rebase::joined(out)
}

/// The end of the paragraph before a deleted block, or the start of the one
/// after it.
#[derive(Clone, Copy)]
pub(super) enum Side {
    Start,
    End,
}

/// What stands around the blocks the change brought and took.
pub(super) struct Around {
    /// In reading order, the text blocks that stay beside one of them.
    pub(super) neighbours: Vec<Neighbours>,
    /// Where a place in each block the change took goes, when its text went
    /// nowhere. It is the paragraph that stays beside it in the same
    /// container, else beside that container.
    pub(super) beside: HashMap<TreeID, (TreeID, Side)>,
}

pub(super) fn around(
    doc: &LoroDoc,
    edited: &BTreeMap<TreeID, Vec<TextEdit>>,
    turnover: &Turnover<'_>,
) -> Around {
    let tree = document::blocks(doc);
    let created: HashSet<TreeID> = turnover.created.iter().copied().collect();
    let shown: HashSet<TreeID> = turnover.shown.iter().copied().collect();
    let removed: HashSet<TreeID> = turnover.removed.iter().copied().collect();
    let mut neighbours: Vec<Neighbours> = Vec::new();
    let mut beside = HashMap::default();
    let mut near: Option<Neighbours> = None;
    let mut last: HashMap<TreeParentId, TreeID> = HashMap::default();
    let mut waiting: HashMap<TreeParentId, Vec<TreeID>> = HashMap::default();
    let mut stack: Vec<(TreeID, TreeParentId)> = Vec::new();
    let push = |stack: &mut Vec<_>, parent: TreeParentId| {
        let children = tree.children(parent).unwrap_or_default();
        stack.extend(children.into_iter().rev().map(|child| (child, parent)));
    };
    push(&mut stack, TreeParentId::Root);
    while let Some((block, parent)) = stack.pop() {
        let taken = removed.contains(&block);
        // A table hidden before the change stands beside nothing, and so do
        // its cells, which carry no marker of their own.
        if !taken && document::node_of(&tree, &block).is_none() {
            continue;
        }
        // A note and a band stand beside no paragraph of the flow.
        if document::is_aside(&tree, &block) {
            continue;
        }
        push(&mut stack, TreeParentId::Node(block));
        if taken {
            if let Some(near) = &mut near {
                near.taken.push(block);
            }
            let outside = std::iter::successors(Some(parent), |inner| match inner {
                TreeParentId::Node(node) => tree.parent(*node),
                _ => None,
            });
            if let Some(before) = outside.into_iter().find_map(|held| last.get(&held)) {
                beside.insert(block, (*before, Side::End));
            }
            if !last.contains_key(&parent) {
                waiting.entry(parent).or_default().push(block);
            }
            if !beside.contains_key(&block) {
                waiting.entry(TreeParentId::Root).or_default().push(block);
            }
            continue;
        }
        if !document::block_type_of(&tree, &block).is_some_and(|kind| kind.has_body()) {
            continue;
        }
        for first in waiting.remove(&parent).unwrap_or_default() {
            // The start of the same cell goes before the end of a paragraph
            // outside it, and before the start of one after the table.
            if parent != TreeParentId::Root || !beside.contains_key(&first) {
                beside.insert(first, (block, Side::Start));
            }
        }
        last.insert(parent, block);
        if created.contains(&block) || shown.contains(&block) {
            // The tree also tells as created a block that a change made at the
            // same time put in another place. It received no text.
            let received = shown.contains(&block) || edited.contains_key(&block);
            let next = near.as_mut().filter(|near| near.parent == parent);
            if let Some(near) = next.filter(|_| received) {
                near.brought.push(block);
            }
            continue;
        }
        neighbours.extend(near.take());
        near = Some(Neighbours {
            block,
            parent,
            brought: Vec::new(),
            taken: Vec::new(),
        });
    }
    let mut lines = HashMap::default();
    for block in turnover.removed {
        if let Some(cell) = took_place(&tree, &removed, &mut lines, block) {
            beside.insert(*block, (cell, Side::Start));
        }
    }
    neighbours.extend(near);
    neighbours.retain(|near| !near.brought.is_empty() || !near.taken.is_empty());
    Around { neighbours, beside }
}

/// Where a caret of each row of a table goes. It stays in a row that stays,
/// else goes to the next one left, else to the last one.
type RowsLeft = HashMap<TreeID, TreeID>;

fn rows_left(tree: &LoroTree, table: TreeID) -> RowsLeft {
    let rows = tree.children(TreeParentId::Node(table)).unwrap_or_default();
    let live = |row: &&TreeID| document::node_of(tree, row).is_some();
    let mut to = rows.iter().rev().find(live).copied();
    let mut out = RowsLeft::default();
    for row in rows.iter().rev() {
        to = Some(row).filter(live).copied().or(to);
        out.extend(to.map(|to| (*row, to)));
    }
    out
}

/// The first text of the cell that took the place of the one `block` was in.
/// `None` unless the change took its row or its column and left the table. With
/// no line after the one taken, it is the last one left (`PROSE-UI-178`).
fn took_place(
    tree: &LoroTree,
    removed: &HashSet<TreeID>,
    lines: &mut HashMap<TreeID, RowsLeft>,
    block: &TreeID,
) -> Option<TreeID> {
    // A table stands at the root, its rows in it and its cells in them.
    let parent = |id: &TreeID| match tree.parent(*id) {
        Some(TreeParentId::Node(parent)) => Some(parent),
        _ => None,
    };
    let mut chain: Vec<TreeID> = std::iter::successors(Some(*block), parent).collect();
    let (table, row, cell) = (chain.pop()?, chain.pop()?, chain.pop()?);
    if chain.is_empty()
        || !removed.contains(&cell)
        || document::block_type_of(tree, &table) != Some(crate::message::BlockType::Table)
    {
        return None;
    }
    let rows = lines.entry(table).or_insert_with(|| rows_left(tree, table));
    let to = rows.get(&row)?;
    // A cell of a hidden row counts, unless its column went before the row.
    let stood = |other: &TreeID| {
        document::node_of(tree, other).is_some()
            || (removed.contains(&row) && !document::carries_hiding(tree, other))
    };
    let col = tree
        .children(TreeParentId::Node(row))
        .unwrap_or_default()
        .iter()
        .take_while(|other| **other != cell)
        .filter(|other| stood(other))
        .count();
    let cells = document::children_of(tree, Some(*to));
    super::tables::first_text_block(tree, cells.get(col).or(cells.last())?)
}

/// The bodies as they stood before the change.
pub(super) struct OldTexts<'a> {
    doc: &'a LoroDoc,
    pub(super) back: HashMap<TreeID, &'a [TextDelta]>,
}

impl<'a> OldTexts<'a> {
    pub(super) fn new(doc: &'a LoroDoc, back: &'a DiffBatch) -> Self {
        let back = back
            .iter()
            .filter_map(|(container, diff)| match (container, diff) {
                (ContainerID::Root { name, .. }, Diff::Text(delta)) => {
                    Some((document::parse_body_key(name)?, delta.as_slice()))
                }
                _ => None,
            })
            .collect();
        Self { doc, back }
    }

    fn of(&self, block: &TreeID) -> Letters {
        let now = Letters::of(self.doc, block);
        let Some(delta) = self.back.get(block) else {
            return now;
        };
        let mut now = now.0.into_iter();
        let mut old = Vec::new();
        for item in *delta {
            match item {
                TextDelta::Retain { retain, .. } => old.extend(now.by_ref().take(*retain)),
                TextDelta::Insert { insert, .. } => old.extend(insert.chars()),
                TextDelta::Delete { delete } => {
                    now.by_ref().take(*delete).for_each(drop);
                }
            }
        }
        old.extend(now);
        Letters(old)
    }
}

/// A text as its characters, since the document counts them.
#[derive(Default)]
pub(super) struct Letters(Vec<char>);

impl Letters {
    pub(super) fn of(doc: &LoroDoc, block: &TreeID) -> Self {
        let text = document::get_block_text(doc, block).to_string();
        Self(text.chars().collect())
    }

    pub(super) fn len(&self) -> Len<DocChar> {
        Len::<DocChar>::of(self.0.len())
    }

    /// Adds the letter of `text` at `at`, if there is one.
    pub(super) fn push_from(&mut self, text: &Self, at: Pos<DocChar>) {
        self.0.extend(text.0.get(at.to_usize()));
    }

    pub(super) fn from(&self, at: Pos<DocChar>) -> Self {
        Self(self.0.iter().skip(at.to_usize()).copied().collect())
    }

    fn joined(texts: &[(TreeID, Self)]) -> Self {
        Self(
            texts
                .iter()
                .flat_map(|(_, text)| &text.0)
                .copied()
                .collect(),
        )
    }
}

/// How much of one text stands in another: the characters the two share at
/// their start, then at their end.
#[derive(Clone, Copy)]
pub(super) struct Shared {
    pub(super) head: Len<DocChar>,
    pub(super) tail: Len<DocChar>,
}

impl Shared {
    pub(super) fn between(gone: &Letters, come: &Letters) -> Self {
        let (gone, come) = (&gone.0, &come.0);
        let head = gone.iter().zip(come).take_while(|(a, b)| a == b).count();
        let tail = gone
            .iter()
            .skip(head)
            .rev()
            .zip(come.iter().skip(head).rev())
            .take_while(|(a, b)| a == b)
            .count();
        Self {
            head: Len::<DocChar>::of(head),
            tail: Len::<DocChar>::of(tail),
        }
    }

    fn kept(self) -> Len<DocChar> {
        self.head + self.tail
    }

    /// Out of the piece `piece` of a text of `whole` characters, how many are
    /// shared at the start, and how many in all.
    fn of_piece(self, piece: Span<DocChar>, whole: Len<DocChar>) -> (Len<DocChar>, Len<DocChar>) {
        let tail_at = whole.saturating_sub(self.tail).as_end();
        let head = piece.end.min(self.head.as_end()).len_from(piece.start);
        (head, head + piece.end.len_from(piece.start.max(tail_at)))
    }
}

fn edit(block: BlockId, at: Pos<DocChar>, delta: Delta<DocChar>) -> Option<TextStep> {
    (delta != Delta::<DocChar>::ZERO).then_some(TextStep::Edit(TextEdit {
        block_id: block,
        at,
        delta,
    }))
}

fn taken(len: Len<DocChar>) -> Delta<DocChar> {
    Delta::<DocChar>::from_len(len).reversed()
}

/// The end of a paragraph that stands in the ones the change brought after it.
/// `None` when the change is no part.
fn parted(
    doc: &LoroDoc,
    old: &OldTexts<'_>,
    near: &Neighbours,
    runs: &[TextEdit],
) -> Option<Vec<TextStep>> {
    if near.brought.is_empty() {
        return None;
    }
    let source = block_id(near.block);
    let cut_at = runs.iter().rposition(|run| run.delta.is_negative())?;
    let (earlier, rest) = runs.split_at(cut_at);
    let (cut, later) = rest.split_first()?;
    let was = old.of(&near.block);
    let cut_len = cut.delta.magnitude();
    // The text went to the end of the paragraph, and what the peer typed
    // since stands at the cut.
    let end = earlier.iter().fold(was.len().as_end(), |end, run| {
        end.saturating_offset(run.delta)
    });
    if cut.at + cut_len != end || later.iter().any(|run| run.at < cut.at) {
        return None;
    }
    let gone = was.from(was.len().saturating_sub(cut_len).as_end());
    let come: Vec<(TreeID, Letters)> = near
        .brought
        .iter()
        .map(|block| (*block, Letters::of(doc, block)))
        .collect();
    let whole = Letters::joined(&come);
    let shared = Shared::between(&gone, &whole);
    // With less than half of the text there, the peer deleted it and wrote
    // another one.
    if shared.kept().is_zero() || shared.kept() + shared.kept() < cut_len {
        return None;
    }
    let mut out: Vec<TextStep> = earlier.iter().copied().map(TextStep::Edit).collect();
    // The characters the peer deleted since went first, where they stood.
    out.extend(edit(
        source,
        cut.at + shared.head,
        taken(cut_len.saturating_sub(shared.kept())),
    ));
    let mut at = Pos::<DocChar>::ZERO;
    let mut typed = Vec::new();
    let mut moves = Vec::new();
    let mut from = cut.at;
    for (block, text) in &come {
        let (len, to) = (text.len(), block_id(*block));
        let (head, kept) = shared.of_piece(Span::<DocChar>::from_len(at, len), whole.len());
        at += len;
        if !kept.is_zero() {
            moves.push(TextStep::Move(TextMove {
                from: source,
                at: from,
                len: kept,
                to,
                to_at: Pos::<DocChar>::ZERO,
            }));
            from += kept;
        }
        // What the peer typed in the new paragraph since.
        let put = Delta::<DocChar>::from_len(len.saturating_sub(kept));
        typed.extend(edit(to, head.as_end(), put));
    }
    // Last first: each piece runs to the end of what the source still holds.
    out.extend(moves.into_iter().rev());
    out.extend(typed);
    out.extend(later.iter().copied().map(TextStep::Edit));
    Some(out)
}

/// The paragraphs a change took, that stand at the end of the one before them.
/// `None` when the change is no join.
fn joined(
    doc: &LoroDoc,
    old: &OldTexts<'_>,
    near: &Neighbours,
    runs: &[TextEdit],
) -> Option<Vec<TextStep>> {
    if near.taken.is_empty() {
        return None;
    }
    let target = block_id(near.block);
    let (last, earlier) = runs.split_last()?;
    let now = Letters::of(doc, &near.block);
    if last.delta.is_negative() || last.at + last.delta.magnitude() != now.len().as_end() {
        return None;
    }
    let come = now.from(last.at);
    let was: Vec<(TreeID, Letters)> = near
        .taken
        .iter()
        .map(|block| (*block, old.of(block)))
        .collect();
    let gone = Letters::joined(&was);
    // Text came at the end of a paragraph, and the next one was taken. That
    // is a join, whatever the user typed or deleted there meanwhile. What the
    // two texts share tells where each place went.
    let shared = Shared::between(&gone, &come);
    let mut out: Vec<TextStep> = earlier.iter().copied().map(TextStep::Edit).collect();
    let (mut at, mut to_at) = (Pos::<DocChar>::ZERO, last.at);
    for (block, text) in &was {
        let (len, block) = (text.len(), block_id(*block));
        let (head, kept) = shared.of_piece(Span::<DocChar>::from_len(at, len), gone.len());
        out.extend(edit(block, head.as_end(), taken(len.saturating_sub(kept))));
        out.push(TextStep::Move(TextMove {
            from: block,
            at: Pos::<DocChar>::ZERO,
            len: kept,
            to: target,
            to_at,
        }));
        to_at += kept;
        at += len;
    }
    let put = come.len().saturating_sub(shared.kept());
    let put = Delta::<DocChar>::from_len(put);
    out.extend(edit(target, last.at + shared.head, put));
    Some(out)
}
