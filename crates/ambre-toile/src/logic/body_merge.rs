//! Three-way merge of a body: its letters, and the looks on them.
//!
//! [`merge_body`] merges the letters as [`super::text_merge`] does, then
//! carries each look the editor changed to the place its letters took. An
//! editor states every look of the body it shows, so a look counts as a
//! change where it differs from the base alone (`TOILE-327`). Logic writes
//! the result and the view paints it, from the same three bodies.

use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Char, char_len};

use crate::message::{Body, ParagraphLook, RunLook};

use super::text_merge::{Edit, Moved, merge_edits, merge_moved};

/// The body that keeps the change from `base` to `stored` and the one from
/// `base` to `typed`. The edits bring the letters of `stored` to it. Where both set one field of one letter, the typed look holds.
pub fn merge_body(base: &Body, stored: &Body, typed: &Body) -> (Body, Vec<Edit>) {
    if typed == base {
        return (stored.clone(), Vec::new());
    }
    if base.is_plain() && stored.is_plain() && typed.is_plain() {
        let merge = merge_edits(base.text(), stored.text(), typed.text());
        return (merge.text.into(), merge.edits);
    }
    let (merge, moved) = merge_moved(base.text(), stored.text(), typed.text());
    let mut merged = stored.clone();
    for e in &merge.edits {
        let gone = Span::<Char>::from_len(e.at, e.delete);
        merged.splice(gone, &e.insert, RunLook::default());
    }
    for run in &moved {
        carry_runs(&mut merged, base, typed, run);
    }
    carry_paragraphs(&mut merged, [base, stored, typed], &merge.edits, &moved);
    merged.drop_unheld();
    (merged, merge.edits)
}

/// Bring to `merged` the looks of the letters of `moved`.
fn carry_runs(merged: &mut Body, base: &Body, typed: &Body, moved: &Moved) {
    let mut from = moved.typed.start;
    while from < moved.typed.end {
        let into = from.len_from(moved.typed.start);
        let (new, mut to) = typed.run_at(from);
        let old = moved.base.map(|at| {
            let (old, end) = base.run_at(at + into);
            // The base run ends as many letters on in the typed text.
            let end = end.map(|end| from + end.len_from(at + into));
            to = [to, end].into_iter().flatten().min();
            old
        });
        let to = to.unwrap_or(moved.typed.end).min(moved.typed.end);
        let span = Span::<Char>::from_len(moved.merged + into, to.len_from(from));
        match old {
            Some(old) if old == new => {}
            Some(old) => merged.restyle(span, |look| look.take_changes(&old, &new)),
            None => merged.restyle(span, |look| look.clone_from(&new)),
        }
        from = to;
    }
}

/// Bring to `merged` the looks of the paragraphs. The first letter of the
/// base that a paragraph holds names the paragraph it was in on each side. So
/// it keeps the look `stored` gives it, with the fields the typed change set.
/// A paragraph the typed change brought whole takes its typed look.
fn carry_paragraphs(
    merged: &mut Body,
    [base, stored, typed]: [&Body; 3],
    edits: &[Edit],
    moved: &[Moved],
) {
    if [base, stored, typed]
        .into_iter()
        .all(Body::has_no_paragraph_look)
    {
        return;
    }
    let end = char_len(merged.text()).as_end();
    let spans: Vec<Span<Char>> = merged
        .paragraphs()
        .map(|(span, _, _)| Span::new(span.start, span.end.next().min(end)))
        .filter(|span| !span.is_empty())
        .collect();
    for paragraph in spans {
        // How many of its letters the typed change brought, the typed place
        // of the first of them, and the first letter of the base.
        let (mut brought, mut opened, mut kept) = (Len::<Char>::ZERO, None, None);
        for run in moved {
            let start = run.merged.max(paragraph.start);
            let stop = (run.merged + run.typed.len()).min(paragraph.end);
            if start >= stop {
                continue;
            }
            let into = start.len_from(run.merged);
            let at = run.typed.start + into;
            match run.base {
                Some(from) => kept = kept.or(Some((from + into, start, at))),
                None => {
                    brought += stop.len_from(start);
                    opened = opened.or(Some(at));
                }
            }
        }
        let look = if let Some((was, held, now)) = kept {
            let mut look = look_at(stored, stored_place(held, edits));
            look.take_changes(&look_at(base, was), &look_at(typed, now));
            look
        } else if let Some(at) = opened.filter(|_| brought == paragraph.len()) {
            look_at(typed, at)
        } else {
            continue;
        };
        merged.realign(Span::new(paragraph.start, paragraph.start), |held| {
            *held = look
        });
    }
}

/// The look of the paragraph of `body` that holds the letter `at`.
fn look_at(body: &Body, at: Pos<Char>) -> ParagraphLook {
    body.paragraph(body.paragraph_at(at))
}

/// Where a letter of the stored text that `edits` left alone stood before
/// them, from the place `at` they moved it to.
fn stored_place(at: Pos<Char>, edits: &[Edit]) -> Pos<Char> {
    let (mut put, mut gone) = (Len::<Char>::ZERO, Len::<Char>::ZERO);
    for e in edits.iter().take_while(|e| e.at < at) {
        put += char_len(&e.insert);
        gone += e.delete;
    }
    // An edit right at the letter that only deletes stood before it too.
    for e in edits.iter().filter(|e| e.at == at && e.insert.is_empty()) {
        gone += e.delete;
    }
    at + gone - put
}

/// The unit tests of this module.
// Host-only: proptest does not build on wasm32, and the merge is pure.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "body_merge_tests.rs"]
mod tests;
