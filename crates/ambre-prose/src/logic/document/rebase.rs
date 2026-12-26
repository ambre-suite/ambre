//! Two edits made from one text, each rewritten to apply after the other
//! (`features/ambre-spec-prose-text-editing.md section 3`).
//!
//! The view sends an edit before it has seen what the Logic thread applied
//! meanwhile. The Logic thread, in turn, applies changes the view has not
//! seen yet.
//! Both sides run the same transform, so both land on one text. The Logic
//! thread's change goes first when both touch one position.
//!
//! An edit is a [`TextEdit`]: an insertion when `delta` is positive, a
//! deletion of `-delta` code points when it is negative. A list of edits is
//! sequential: each one counts positions in the text the previous one left.
//!
//! The Logic thread's changes also hold [`TextMove`]s: the end of a block that
//! a peer parted or joined. The view sends none, since its own part of a
//! paragraph is a structural command it waits for.

use crate::message::DocChar;
use ambre_core::index::{Delta, Len, Pos, Span};

use crate::message::{BlockId, TextEdit, TextMove, TextStep};

/// A place in the text: the block, and the offset in it.
pub(crate) type Place = (BlockId, Pos<DocChar>);

/// The code points an edit covers.
fn len(edit: &TextEdit) -> Len<DocChar> {
    edit.delta.magnitude()
}

fn insertion(block_id: BlockId, at: Pos<DocChar>, n: Len<DocChar>) -> TextEdit {
    TextEdit {
        block_id,
        at,
        delta: Delta::<DocChar>::from_len(n),
    }
}

/// A deletion of `n` code points, or `None` when there is nothing to delete.
fn deletion(block_id: BlockId, at: Pos<DocChar>, n: Len<DocChar>) -> Option<TextEdit> {
    (!n.is_zero()).then(|| TextEdit {
        block_id,
        at,
        delta: Delta::<DocChar>::from_len(n).reversed(),
    })
}

/// Where a position lands once a deletion of `[at, at + n)` applied.
fn through_deletion(pos: Pos<DocChar>, at: Pos<DocChar>, n: Len<DocChar>) -> Pos<DocChar> {
    if pos <= at {
        pos
    } else if pos >= at + n {
        pos - n
    } else {
        at
    }
}

/// Where a position of `block` lands once `edit` applied. An insertion at the
/// position goes before it.
#[must_use]
pub(crate) fn through(pos: Pos<DocChar>, block: BlockId, edit: &TextEdit) -> Pos<DocChar> {
    if edit.block_id != block {
        return pos;
    }
    if !edit.delta.is_negative() {
        if edit.at <= pos {
            return pos + len(edit);
        }
        return pos;
    }
    through_deletion(pos, edit.at, len(edit))
}

/// Where a place lands once `moved` applied. A place where the paragraph parts
/// goes with the text after it, as an insertion there goes before the place.
/// One at the seam of a join stays before the text that came.
fn through_move((block, pos): Place, moved: &TextMove) -> Place {
    if block == moved.from && pos >= moved.at {
        (
            moved.to,
            moved.to_at + pos.len_from(moved.at).min(moved.len),
        )
    } else if block == moved.to && pos > moved.to_at {
        (block, pos + moved.len)
    } else {
        (block, pos)
    }
}

/// Where a place lands once a run of steps applied, one after another.
#[must_use]
pub(crate) fn through_all(place: Place, steps: &[TextStep]) -> Place {
    steps.iter().fold(place, |place, step| match step {
        TextStep::Edit(edit) => (place.0, through(place.1, place.0, edit)),
        TextStep::Move(moved) => through_move(place, moved),
    })
}

/// Where the end of a range lands once `steps` applied. An insertion at the
/// end stays outside the range, and so does a part of the paragraph there.
/// The start of a block is the end of no text in it, so it goes with the block.
#[must_use]
pub(crate) fn end_through_all(place: Place, steps: &[TextStep]) -> Place {
    steps.iter().fold(place, end_through)
}

fn end_through(place: Place, step: &TextStep) -> Place {
    let (block, pos) = place;
    match step {
        TextStep::Edit(edit)
            if edit.block_id == block && !edit.delta.is_negative() && edit.at == pos =>
        {
            place
        }
        TextStep::Edit(edit) => (block, through(pos, block, edit)),
        TextStep::Move(moved)
            if moved.from == block && moved.at == pos && pos > Pos::<DocChar>::ZERO =>
        {
            place
        }
        TextStep::Move(moved) => through_move(place, moved),
    }
}

/// Where the two ends of a selection land once `steps` applied, `head` first.
///
/// With no text left between them they are one place. The head follows the
/// text after it and the tail the text before, so a part would set them in the
/// wrong order.
#[must_use]
pub(crate) fn ends_through_all(head: Place, tail: Place, steps: &[TextStep]) -> (Place, Place) {
    let start = through_all(head, steps);
    if through_all(tail, steps) == start {
        return (start, start);
    }
    (start, end_through_all(tail, steps))
}

/// Where a range of one block lands once `steps` applied. A range that a peer
/// parted keeps the piece at its start, since it names one block.
#[must_use]
pub(crate) fn range_through_all(
    block: BlockId,
    range: Span<DocChar>,
    steps: &[TextStep],
) -> (BlockId, Span<DocChar>) {
    let (mut start, mut end) = ((block, range.start), (block, range.end));
    for step in steps {
        let parted = match step {
            TextStep::Move(moved) => moved.from == start.0 && start.1 < moved.at,
            TextStep::Edit(_) => false,
        };
        let at = start.0;
        start = through_all(start, std::slice::from_ref(step));
        end = match step {
            TextStep::Move(moved) if parted && end.1 > moved.at => (at, moved.at),
            _ => end_through(end, step),
        };
    }
    // An empty range at the cut: its start alone went on.
    let end = if end.0 == start.0 { end.1 } else { start.1 };
    (start.0, Span::<DocChar>::new(start.1, end))
}

/// Two edits made from one text: the view's `c`, and the Logic thread's `o`.
/// Answers `c` rewritten to apply after `o`, and `o` to apply after `c`.
///
/// A deletion takes the text a concurrent insertion put inside its range. An
/// insertion inside a concurrent deletion survives where the deletion was.
#[must_use]
pub(crate) fn transform(c: &TextEdit, o: &TextEdit) -> (Option<TextEdit>, Vec<TextEdit>) {
    if c.block_id != o.block_id {
        return (Some(*c), vec![*o]);
    }
    let block = c.block_id;
    let (p, n) = (c.at, len(c));
    let (q, m) = (o.at, len(o));
    match (!c.delta.is_negative(), !o.delta.is_negative()) {
        (true, true) => {
            if q <= p {
                (Some(insertion(block, p + m, n)), vec![*o])
            } else {
                (Some(*c), vec![insertion(block, q + n, m)])
            }
        }
        (true, false) => {
            if p <= q {
                (Some(*c), deletion(block, q + n, m).into_iter().collect())
            } else if p >= q + m {
                (Some(insertion(block, p - m, n)), vec![*o])
            } else {
                // The insertion survives where the deletion was, and the
                // deletion goes around it.
                let before = deletion(block, q, p.len_from(q));
                let after = deletion(block, q + n, (q + m).len_from(p));
                (
                    Some(insertion(block, q, n)),
                    before.into_iter().chain(after).collect(),
                )
            }
        }
        (false, true) => {
            if q <= p {
                (deletion(block, p + m, n), vec![*o])
            } else if q >= p + n {
                (Some(*c), vec![insertion(block, q - n, m)])
            } else {
                // The deletion takes the text inserted inside it.
                (deletion(block, p, n + m), Vec::new())
            }
        }
        (false, false) => {
            let start = through_deletion(p, q, m);
            let c_after = deletion(block, start, through_deletion(p + n, q, m).len_from(start));
            let start = through_deletion(q, p, n);
            let o_after = deletion(block, start, through_deletion(q + m, p, n).len_from(start));
            (c_after, o_after.into_iter().collect())
        }
    }
}

/// [`transform`], past a step that may move text to another block.
///
/// A deletion the peer's part cuts in two takes the piece before the cut. The
/// piece that moved is left in the paragraph the peer opened, so it comes back
/// on the view.
#[must_use]
pub(crate) fn transform_step(c: &TextEdit, o: &TextStep) -> (Option<TextEdit>, Vec<TextStep>) {
    let moved = match o {
        TextStep::Edit(o) => {
            let (c, parts) = transform(c, o);
            return (c, parts.into_iter().map(TextStep::Edit).collect());
        }
        TextStep::Move(moved) => *moved,
    };
    let n = len(c);
    let deletes = c.delta.is_negative();
    let end = if deletes { c.at + n } else { c.at };
    let kept = |c: TextEdit, moved: TextMove| (Some(c), vec![TextStep::Move(moved)]);
    if c.block_id == moved.from {
        let there = |at: Pos<DocChar>| through_move((c.block_id, at), &moved);
        match (deletes, c.at < moved.at) {
            (false, true) => kept(
                *c,
                TextMove {
                    at: moved.at + n,
                    ..moved
                },
            ),
            (false, false) => {
                let (block, at) = there(c.at);
                let len = moved.len + n;
                kept(insertion(block, at, n), TextMove { len, ..moved })
            }
            (true, true) if end <= moved.at => kept(
                *c,
                TextMove {
                    at: moved.at - n,
                    ..moved
                },
            ),
            (true, false) => {
                let (block, at) = there(c.at);
                let len = moved.len.saturating_sub(n);
                (
                    deletion(block, at, n),
                    vec![TextStep::Move(TextMove { len, ..moved })],
                )
            }
            (true, true) => {
                let taken = end.len_from(moved.at).min(moved.len);
                let rest = TextMove {
                    at: c.at,
                    len: moved.len.saturating_sub(taken),
                    ..moved
                };
                (
                    deletion(c.block_id, c.at, moved.at.len_from(c.at)),
                    vec![
                        TextStep::Move(rest),
                        insertion(moved.to, moved.to_at, taken).into(),
                    ],
                )
            }
        }
    } else if c.block_id == moved.to {
        match (deletes, c.at <= moved.to_at) {
            (false, true) => kept(
                *c,
                TextMove {
                    to_at: moved.to_at + n,
                    ..moved
                },
            ),
            (true, true) if end <= moved.to_at => kept(
                *c,
                TextMove {
                    to_at: moved.to_at - n,
                    ..moved
                },
            ),
            // The text that came lands inside the deletion, which keeps the
            // piece before it.
            (true, true) if c.at < moved.to_at => (
                deletion(c.block_id, c.at, moved.to_at.len_from(c.at)),
                vec![
                    TextStep::Move(TextMove {
                        to_at: c.at,
                        ..moved
                    }),
                    insertion(moved.to, c.at + moved.len, end.len_from(moved.to_at)).into(),
                ],
            ),
            _ => kept(
                TextEdit {
                    at: c.at + moved.len,
                    ..*c
                },
                moved,
            ),
        }
    } else {
        kept(*c, moved)
    }
}

/// Two lists made from one text: the view's `cs`, and the Logic thread's
/// `os`. Answers `cs` rewritten after `os`, and `os` after `cs`.
///
/// Each edit of `cs` keeps its place in the list, since the Logic thread
/// acknowledges them by count. One with nothing left to do covers no text.
#[must_use]
pub(crate) fn transform_all(cs: &[TextEdit], os: &[TextStep]) -> (Vec<TextEdit>, Vec<TextStep>) {
    let mut cs = cs.to_vec();
    let mut out = Vec::with_capacity(os.len());
    for o in os {
        let mut current = vec![*o];
        let mut next_cs = Vec::with_capacity(cs.len());
        for c in cs {
            let mut c_now = (!len(&c).is_zero()).then_some(c);
            let mut next = Vec::with_capacity(current.len());
            for part in current {
                match c_now {
                    Some(held) => {
                        let (c_after, parts) = transform_step(&held, &part);
                        c_now = c_after;
                        next.extend(parts);
                    }
                    None => next.push(part),
                }
            }
            current = next;
            next_cs.push(c_now.unwrap_or(insertion(c.block_id, c.at, Len::ZERO)));
        }
        cs = next_cs;
        out.extend(current);
    }
    (cs, out)
}

/// `edits` with each run that goes on from the one before it joined to it.
///
/// The document reports one deletion as several when several people wrote the
/// text, and the view drew it as one.
#[must_use]
pub(crate) fn joined(edits: Vec<TextEdit>) -> Vec<TextEdit> {
    let mut out: Vec<TextEdit> = Vec::with_capacity(edits.len());
    for edit in edits {
        // A deletion goes on where it stands, an insertion from its end.
        let goes_on = out.last_mut().filter(|last| {
            let from = if last.delta.is_negative() {
                last.at
            } else {
                last.at + len(last)
            };
            last.block_id == edit.block_id
                && last.delta.is_negative() == edit.delta.is_negative()
                && edit.at == from
        });
        match goes_on {
            Some(last) => last.delta = last.delta + edit.delta,
            None => out.push(edit),
        }
    }
    out
}

/// The edits that undo `edits`, last first. What a deletion took comes back
/// as an insertion of as many code points.
#[must_use]
pub(crate) fn inverse(edits: &[TextEdit]) -> Vec<TextEdit> {
    edits
        .iter()
        .rev()
        .map(|edit| TextEdit {
            delta: edit.delta.reversed(),
            ..*edit
        })
        .collect()
}

/// The unit tests of the `rebase` module.
#[cfg(test)]
#[path = "rebase_tests.rs"]
mod tests;
