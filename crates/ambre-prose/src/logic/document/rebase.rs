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

use crate::message::DocChar;
use ambre_core::index::{Delta, Len, Pos};

use crate::message::{BlockId, TextEdit};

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

/// Where a position lands once a run of edits applied, one after another.
#[must_use]
pub(crate) fn through_all(pos: Pos<DocChar>, block: BlockId, edits: &[TextEdit]) -> Pos<DocChar> {
    edits
        .iter()
        .fold(pos, |pos, edit| through(pos, block, edit))
}

/// Where the end of a range lands once `edits` applied. An insertion at the
/// end stays outside the range.
#[must_use]
pub(crate) fn end_through_all(
    pos: Pos<DocChar>,
    block: BlockId,
    edits: &[TextEdit],
) -> Pos<DocChar> {
    edits.iter().fold(pos, |pos, edit| {
        if edit.block_id == block && !edit.delta.is_negative() && edit.at == pos {
            pos
        } else {
            through(pos, block, edit)
        }
    })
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

/// Two lists of edits made from one text: the view's `cs`, and the Logic
/// thread's `os`. Answers `cs` rewritten after `os`, and `os` after `cs`.
///
/// Each edit of `cs` keeps its place in the list, since the Logic thread
/// acknowledges them by count. One with nothing left to do covers no text.
#[must_use]
pub(crate) fn transform_all(cs: &[TextEdit], os: &[TextEdit]) -> (Vec<TextEdit>, Vec<TextEdit>) {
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
                        let (c_after, parts) = transform(&held, &part);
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
