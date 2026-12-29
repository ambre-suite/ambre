//! The flow: measured blocks laid down one continuous column, the layout of
//! a canvas narrower than the page (`PROSE-UI-355`). It has no page, so no
//! constraint of placement holds in it. Its slices exist for the window the
//! view asks for (`PROSE-125`).

use super::beside::Opened;
use super::gap::Spaces;
use crate::logic::layout::measure::BlockLine;
use crate::logic::layout::place::{BlockLayout, FootnoteLayout, MeasuredBlock, Placement};
use crate::message::Page;
use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Px};

/// Lay measured blocks down one continuous column, cut into slices of
/// `slice` (`PROSE-UI-355`).
///
/// A reflow has no page. Each block sits under the one before it, at the
/// collapse of their two margins, and no block moves to a later slice. The
/// slices exist for the window the view asks for (`PROSE-125`). So a cut
/// falls at the edge of a slice, inside a line or not.
///
/// The view draws the slices edge to edge, which joins the two halves of the
/// line. `pad` is
/// the paper above the first block and below the last. A reflow has no foot:
/// the notes a block calls follow it below a separator, and the next block
/// follows them (`PROSE-UI-362`).
#[must_use]
pub fn flow(blocks: &[MeasuredBlock], slice: Px<Doc>, pad: Px<Doc>) -> Placement {
    let slice = slice.max(Px::<Doc>::new(1.0));
    let mut placed: Vec<BlockLayout> = Vec::with_capacity(blocks.len());
    let mut y = pad;
    let mut pending: Option<Spaces> = None;
    let mut opened: Option<Opened> = None;
    for block in blocks {
        let height = if block.block_type.ends_page() {
            // A manual break is a print rule: the flow keeps its entry, so
            // a reader still finds it, and takes no room for it.
            Px::<Doc>::ZERO
        } else {
            block.height
        };
        let top = y + match opened {
            Some(opened) => opened.gap(y, pending.unwrap_or_default(), block),
            None => pending.map_or(Px::<Doc>::ZERO, |before| before.gap(Spaces::of(block))),
        };
        let notes = flowed_notes(block, top + height, slice);
        let foot = if notes.is_empty() {
            Px::<Doc>::ZERO
        } else {
            lead_of(block) + notes.iter().map(|note| note.height).sum()
        };
        let mut entry = flowed(block, top, height + foot, slice);
        entry.notes = notes;
        entry.opened = Opened::by(block, top).or(opened.filter(|_| block.runs_beside()));
        placed.push(entry);
        if block.opens_beside() {
            // The text after it starts at its top (`PROSE-FEAT-537`).
            opened = Opened::by(block, top);
            y = top;
            pending = None;
            continue;
        }
        if !block.runs_beside() {
            opened = None;
        }
        y = top + height + foot;
        if !block.block_type.ends_page() {
            pending = Some(Spaces::of(block));
        }
    }
    let end = opened.map_or(y, |opened| y.max(opened.bottom())) + pad;
    Placement {
        blocks: placed,
        page_count: Len::<Page>::through(slice_of(end - Px::<Doc>::new(0.5), slice)),
    }
}

/// The band above the notes `block` calls (`PROSE-167`).
fn lead_of(block: &MeasuredBlock) -> Px<Doc> {
    block
        .notes
        .iter()
        .map(|note| note.lead)
        .fold(Px::<Doc>::ZERO, Px::max)
}

/// The notes `block` calls, one under the other, below a separator that
/// starts at `bottom` down the flow (`PROSE-UI-362`). Each takes the slice its
/// top falls on, and a note the edge of a slice cuts shows on both.
fn flowed_notes(block: &MeasuredBlock, bottom: Px<Doc>, slice: Px<Doc>) -> Vec<FootnoteLayout> {
    let mut top = bottom + lead_of(block);
    block
        .notes
        .iter()
        .map(|note| {
            let page = slice_of(top, slice);
            let placed = FootnoteLayout {
                footnote_id: note.footnote_id,
                block_id: note.block_id,
                ordinal: note.ordinal,
                at: note.at,
                page,
                height: note.height,
                flow_top: Some(top - slice * page.get() as f32),
            };
            top += note.height;
            placed
        })
        .collect()
}

/// The slice a distance down the flow falls on.
fn slice_of(y: Px<Doc>, slice: Px<Doc>) -> Pos<Page> {
    // Not negative, and floored: a slice index, saturated past `u32::MAX`.
    let index = (y.get().max(0.0) / slice.get()).floor();
    Pos::<Page>::new(index as u32)
}

/// One block of a flow, from `top` down the column, cut at the edge of each
/// slice it crosses.
fn flowed(block: &MeasuredBlock, top: Px<Doc>, height: Px<Doc>, slice: Px<Doc>) -> BlockLayout {
    let page_start = slice_of(top, slice);
    let start = slice * page_start.get() as f32;
    let bottom = top + height;
    let mut split_points = Vec::new();
    let mut continuation_heights = Vec::new();
    let mut run_cuts = Vec::new();
    let mut edge = start + slice;
    while edge < bottom {
        let cut = edge - top;
        run_cuts.push(cut);
        split_points.push(Pos::<BlockLine>::ZERO + block.lines_fitting_in(cut));
        continuation_heights.push((bottom - edge).min(slice));
        edge += slice;
    }
    BlockLayout {
        block_id: block.block_id,
        block_type: block.block_type,
        height: (bottom.min(start + slice) - top).max(Px::<Doc>::ZERO),
        page_start,
        y_in_page: top - start,
        split_points,
        continuation_heights,
        run_cuts,
        head: Px::<Doc>::ZERO,
        notes: Vec::new(),
        foot_height: Px::<Doc>::ZERO,
        opened: None,
    }
}
