//! What a point on the list hits: a row, a chip, a pill, a file, a link or a
//! preview, and the boxes each takes.

use super::{
    Above, Days, LaidRow, LinkHit, PILL_GAP, PLACEHOLDER_ASPECT, PREVIEW_TALL, Pictured, Placed,
    TEXT_LEFT, THREAD_FACE, THREAD_PAD, body, card_parts, place, previewed, shape, summary_parts,
    surface_px, text_column, text_height, text_width, view_rect,
};
use crate::message::{Attachment, TextStyle};
use crate::ui::list::{ListRow, RowKey, RowWords, chip_label, file_label};
use crate::ui::select::Spot;
use ambre_bus::Emoji;
use ambre_canvas::TextCache;
use ambre_canvas::theme::{FONT_UI, SPACE_1, SPACE_2, SPACE_4};
use ambre_core::id::{Id, User};
use ambre_core::index::{IdxVec, Pos, Span};
use ambre_core::{Byte, Px, View};
use ambre_draw::{Affinity, Cursor, FontContext, Layout, ParleyBrush, Rect, Selection};
use std::collections::HashMap;

/// The boxes `layout` gives the bytes `bytes`, on the surface, its top at
/// `body_y`.
pub(super) fn byte_boxes(
    layout: &Layout<ParleyBrush>,
    bytes: Span<Byte>,
    body_y: Px<View>,
) -> Vec<Rect> {
    let from = Cursor::from_byte_index(layout, bytes.start.to_usize(), Affinity::Downstream);
    let to = Cursor::from_byte_index(layout, bytes.end.to_usize(), Affinity::Upstream);
    let (x, y) = (surface_px(TEXT_LEFT).get(), surface_px(body_y).get());
    Selection::new(from, to)
        .geometry(layout)
        .into_iter()
        .map(|(bb, _)| Rect::new(bb.x0 + x, bb.y0 + y, bb.x1 + x, bb.y1 + y))
        .collect()
}

/// What a hit test reads: the rows laid out and their words.
pub(super) struct Hit<'h, 'p> {
    pub(super) rows: &'h [LaidRow],
    pub(super) words: &'h HashMap<Pos<ListRow>, (RowWords, Above)>,
    pub(super) width: Px<View>,
    pub(super) pics: Option<Pictured<'p>>,
}

impl Hit<'_, '_> {
    /// The row under the height `y`, its words and where its parts lie.
    fn row_at(
        &self,
        font_cx: &mut FontContext,
        cache: &mut TextCache,
        y: Px<View>,
    ) -> Option<(Pos<ListRow>, &RowWords, Placed)> {
        let &LaidRow { index, top, .. } = self.rows.iter().find(|row| row.holds(y))?;
        let (row, above) = self.words.get(&index)?;
        Some((
            index,
            row,
            place(font_cx, cache, row, above, top, self.width, self.pics),
        ))
    }

    /// The reaction pill drawn under `at`: the index of its row and its
    /// emoji. `None` off every pill.
    pub(super) fn chip(
        &self,
        font_cx: &mut FontContext,
        cache: &mut TextCache,
        at: ambre_core::Point<Px<View>>,
    ) -> Option<(Pos<ListRow>, Emoji)> {
        let (i, row, placed) = self.row_at(font_cx, cache, at.y)?;
        let pills_y = placed.pills?;
        let (boxes, _) = pill_boxes(font_cx, cache, row, text_column(self.width));
        let (x, y) = (
            surface_px(at.x - TEXT_LEFT).get(),
            surface_px(at.y - pills_y).get(),
        );
        boxes
            .iter()
            .zip(&row.reactions)
            .find(|(b, _)| b.x0 <= x && x < b.x1 && b.y0 <= y && y < b.y1)
            .map(|(_, reaction)| (i, reaction.emoji.clone()))
    }

    /// The `Join` button of a call card drawn under `at`: the index of its
    /// row and its call (`MURMURE-746`). `None` off every button.
    pub(super) fn join(
        &self,
        font_cx: &mut FontContext,
        cache: &mut TextCache,
        at: ambre_core::Point<Px<View>>,
        me: Option<Id<User>>,
    ) -> Option<(Pos<ListRow>, Id<ambre_core::id::Call>)> {
        let (i, row, placed) = self.row_at(font_cx, cache, at.y)?;
        let card = row.call.as_ref()?;
        let parts = card_parts(font_cx, cache, card, placed.card?, self.width, me);
        let button = parts.join?;
        let (x, y) = (surface_px(at.x).get(), surface_px(at.y).get());
        (button.x0 <= x && x < button.x1 && button.y0 <= y && y < button.y1)
            .then_some((i, card.call))
    }

    /// The row whose thread summary lies under `at`, or the line a copy
    /// carries (`MURMURE-941`). `None` right of the words, and off both.
    pub(super) fn thread(
        &self,
        font_cx: &mut FontContext,
        cache: &mut TextCache,
        at: ambre_core::Point<Px<View>>,
        me: Option<Id<User>>,
        days: Option<&Days<'_>>,
    ) -> Option<Pos<ListRow>> {
        let (i, row, placed) = self.row_at(font_cx, cache, at.y)?;
        let text = text_column(self.width);
        let (top, tall, end) = if let (Some(words), Some(top)) = (&row.thread, placed.thread) {
            let parts = summary_parts(font_cx, cache, (row, words), text, me, days);
            (top, THREAD_FACE + THREAD_PAD * 2.0, parts.end)
        } else {
            let (line, top) = (row.replies.as_ref()?, placed.replies?);
            let regular = ambre_canvas::Weight::Regular;
            let layout = shape(font_cx, cache, line, FONT_UI, text, regular);
            (top, text_height(layout), TEXT_LEFT + text_width(layout))
        };
        (TEXT_LEFT <= at.x && at.x < end && top <= at.y && at.y < top + tall).then_some(i)
    }

    /// The preview or the file chip drawn under `at`: the file a click
    /// fetches. `None` off every one.
    pub(super) fn file(
        &self,
        font_cx: &mut FontContext,
        cache: &mut TextCache,
        at: ambre_core::Point<Px<View>>,
    ) -> Option<Attachment> {
        let (_, row, placed) = self.row_at(font_cx, cache, at.y)?;
        if row.files.is_empty() {
            return None;
        }
        let text = text_column(self.width);
        let (x, y) = (
            surface_px(at.x - TEXT_LEFT).get(),
            surface_px(at.y - placed.previews).get(),
        );
        let hit = |b: &Rect| b.x0 <= x && x < b.x1 && b.y0 <= y && y < b.y1;
        if let Some((file, _)) = preview_boxes(row, self.pics, text)
            .into_iter()
            .find(|(_, b)| hit(b))
        {
            return Some(file.clone());
        }
        let y = surface_px(at.y - placed.files).get();
        let (boxes, _) = file_chips(font_cx, cache, row, text);
        boxes
            .iter()
            .zip(&row.files)
            .find(|(b, _)| b.x0 <= x && x < b.x1 && b.y0 <= y && y < b.y1)
            .map(|(_, file)| file.clone())
    }

    /// The address of the link drawn under `at`, `None` off any link. An
    /// address the write rule would refuse opens nothing (`MURMURE-561`).
    pub(super) fn link(
        &self,
        font_cx: &mut FontContext,
        cache: &mut TextCache,
        at: ambre_core::Point<Px<View>>,
    ) -> Option<LinkHit> {
        let (_, row, placed) = self.row_at(font_cx, cache, at.y)?;
        let layout = body(font_cx, cache, row, text_column(self.width));
        let (x, y) = (
            surface_px(at.x - TEXT_LEFT).get(),
            surface_px(at.y - placed.body).get(),
        );
        row.marks.iter().find_map(|mark| {
            let TextStyle::Link(address) = &mark.style else {
                return None;
            };
            let from =
                Cursor::from_byte_index(layout, mark.bytes.start.to_usize(), Affinity::Downstream);
            let to = Cursor::from_byte_index(layout, mark.bytes.end.to_usize(), Affinity::Upstream);
            let hit = Selection::new(from, to)
                .geometry(layout)
                .iter()
                .any(|(bb, _)| bb.x0 <= x && x < bb.x1 && bb.y0 <= y && y < bb.y1);
            (hit && crate::logic::style::linkable(address)).then(|| LinkHit {
                address: address.clone(),
                shown: row
                    .body
                    .get(mark.bytes.start.to_usize()..mark.bytes.end.to_usize())
                    .unwrap_or_default()
                    .to_owned(),
            })
        })
    }

    /// Each link of the rows on screen that opens, with the boxes its text
    /// covers on the surface. The view finds the link under the pointer here,
    /// with no paint (`MURMURE-899`).
    pub(super) fn links(
        &self,
        font_cx: &mut FontContext,
        cache: &mut TextCache,
    ) -> Vec<(Rect, ambre_core::LinkUrl)> {
        let mut links = Vec::new();
        for laid in self.rows {
            let Some((row, above)) = self.words.get(&laid.index) else {
                continue;
            };
            let opens = |mark: &&crate::ui::list::BodyMark| matches!(&mark.style, TextStyle::Link(address) if crate::logic::style::linkable(address));
            if !row.marks.iter().any(|mark| opens(&mark)) {
                continue;
            }
            let placed = place(font_cx, cache, row, above, laid.top, self.width, self.pics);
            let layout = body(font_cx, cache, row, text_column(self.width));
            for mark in row.marks.iter().filter(opens) {
                let TextStyle::Link(address) = &mark.style else {
                    continue;
                };
                for rect in byte_boxes(layout, mark.bytes, placed.body) {
                    links.push((rect, address.clone()));
                }
            }
        }
        links
    }

    /// The end of a selection under `at`: the byte of the body the layout
    /// puts there. A point above every row falls on the first one. A point
    /// below them falls on the last, so a drag past an edge reaches it.
    pub(super) fn spot(
        &self,
        font_cx: &mut FontContext,
        cache: &mut TextCache,
        keys: &IdxVec<ListRow, RowKey>,
        at: ambre_core::Point<Px<View>>,
    ) -> Option<Spot> {
        let &LaidRow { index: i, top, .. } = self
            .rows
            .iter()
            .find(|row| at.y < row.top + row.tall)
            .or_else(|| self.rows.last())?;
        let (row, above) = self.words.get(&i)?;
        let placed = place(font_cx, cache, row, above, top, self.width, self.pics);
        let layout = body(font_cx, cache, row, text_column(self.width));
        let cursor =
            Cursor::from_point(layout, (at.x - TEXT_LEFT).get(), (at.y - placed.body).get());
        Some(Spot {
            row: *keys.get(i)?,
            byte: Pos::<Byte>::from_usize(cursor.index()),
        })
    }
}

/// The box of each reaction pill of a row, from the top-left of the first,
/// and the height they take. The pills run left to right and wrap past
/// `width` (`MURMURE-751`).
pub(super) fn pill_boxes(
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    row: &RowWords,
    width: Px<View>,
) -> (Vec<Rect>, Px<View>) {
    let mut boxes = Vec::with_capacity(row.reactions.len());
    let (mut x, mut y, mut line) = (Px::<View>::ZERO, Px::<View>::ZERO, Px::<View>::ZERO);
    for reaction in &row.reactions {
        let label = chip_label(reaction);
        let layout = shape(
            font_cx,
            cache,
            &label,
            FONT_UI,
            width,
            ambre_canvas::Weight::Bold,
        );
        let (wide, tall) = (
            text_width(layout) + SPACE_4 * 2.0,
            text_height(layout) + SPACE_1 * 2.0,
        );
        if x > Px::<View>::ZERO && x + wide > width {
            (x, y) = (Px::<View>::ZERO, y + line + PILL_GAP);
            line = Px::<View>::ZERO;
        }
        boxes.push(view_rect(x, y, x + wide, y + tall));
        x += wide + PILL_GAP;
        line = line.max(tall);
    }
    (boxes, y + line)
}

/// The box of each file chip of a row, as the pills give the reactions.
pub(super) fn file_chips(
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    row: &RowWords,
    width: Px<View>,
) -> (Vec<Rect>, Px<View>) {
    let labels: Vec<String> = row.files.iter().map(file_label).collect();
    chip_boxes(font_cx, cache, &labels, width)
}

/// The box of a chip for each of `labels`, from the top-left of the first,
/// and the height they take with the space above them.
fn chip_boxes(
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    labels: &[String],
    width: Px<View>,
) -> (Vec<Rect>, Px<View>) {
    if labels.is_empty() {
        return (Vec::new(), Px::<View>::ZERO);
    }
    let mut boxes = Vec::with_capacity(labels.len());
    let (mut x, mut y, mut line) = (Px::<View>::ZERO, SPACE_2, Px::<View>::ZERO);
    for label in labels {
        let layout = shape(
            font_cx,
            cache,
            label,
            FONT_UI,
            width,
            ambre_canvas::Weight::Regular,
        );
        let (wide, tall) = (
            text_width(layout) + SPACE_4 * 2.0,
            text_height(layout) + SPACE_2 * 2.0,
        );
        if x > Px::<View>::ZERO && x + wide > width {
            (x, y) = (Px::<View>::ZERO, y + line + SPACE_2);
            line = Px::<View>::ZERO;
        }
        boxes.push(view_rect(x, y, x + wide, y + tall));
        x += wide + SPACE_4;
        line = line.max(tall);
    }
    (boxes, y + line)
}

/// The box of each preview of a row, from the top-left of the first, one
/// under the other. A picture keeps its aspect within `width`. One not
/// decoded yet takes [`PLACEHOLDER_ASPECT`].
pub(super) fn preview_boxes<'r>(
    row: &'r RowWords,
    pics: Option<Pictured<'_>>,
    width: Px<View>,
) -> Vec<(&'r Attachment, Rect)> {
    let mut y = Px::<View>::ZERO;
    let mut boxes = Vec::new();
    for file in previewed(row, pics) {
        let aspect = pics
            .and_then(|pics| pics.shelf.get(&file.media_ref))
            .filter(|picture| picture.size.width > Px::ZERO && picture.size.height > Px::ZERO)
            .map_or(PLACEHOLDER_ASPECT, |picture| {
                picture.size.width.get() as f32 / picture.size.height.get() as f32
            });
        y += SPACE_2;
        let mut wide = PREVIEW_TALL * aspect;
        let mut tall = PREVIEW_TALL;
        if wide > width {
            (wide, tall) = (width, width / aspect);
        }
        boxes.push((file, view_rect(Px::<View>::ZERO, y, wide, y + tall)));
        y += PREVIEW_TALL;
    }
    boxes
}
