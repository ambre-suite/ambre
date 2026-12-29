//! How one row is drawn: its header, its body and its grounds, its pills, its
//! files and its previews.

use super::{
    AVATAR, AVATAR_CORNER, AVATAR_FONT, Above, Days, EDGE, Inks, MENTION_GROUND, Pen, Pictured,
    Placed, Played, TEXT_LEFT, byte_boxes, draw, draw_card, draw_day, draw_face, draw_new,
    draw_thread, file_chips, fill_rounded, first_baseline, mix, painter_px, pill_boxes,
    preview_boxes, surface_px, text_column, text_width, view_rect,
};
use crate::message::{Attachment, TextStyle};
use crate::ui::list::{BodyInk, Face, RowWords, chip_label, file_label};
use crate::ui::look;
use crate::ui::pictures::{frame_at, frame_key, previews};
use ambre_canvas::theme::{FONT_BODY, FONT_SMALL, FONT_UI, SPACE_1, SPACE_2, SPACE_3, SPACE_4};
use ambre_canvas::{Palette, SpanShape, TextCache};
use ambre_core::id::{Id, User};
use ambre_core::index::Span;
use ambre_core::{Byte, Px, Surface, View};
use ambre_draw::{
    Affine, Brush, Color, DrawSurface, FontContext, ImageSource, Layout, ParleyBrush, Point,
    PositionedLayoutItem, Rect,
};

/// Paint what lies behind the words of a body. That is the chip of each
/// inline code and each mention, the margin marks of a block, and the
/// selection.
pub(super) fn draw_body_grounds<S: DrawSurface>(
    pen: Pen<'_, S>,
    row: &RowWords,
    body_y: Px<View>,
    width: Px<View>,
    inks: &Inks,
    band: Option<(Span<Byte>, Color)>,
) {
    let Pen {
        surface,
        font_cx,
        cache,
        palette,
    } = pen;
    let codes: Vec<Span<Byte>> = row
        .marks
        .iter()
        .filter(|mark| look::chip(&mark.style))
        .map(|mark| mark.bytes)
        .collect();
    let blocks = row
        .marks
        .iter()
        .any(|mark| matches!(mark.style, TextStyle::Quote | TextStyle::List));
    let tints: Vec<Span<Byte>> = row
        .marks
        .iter()
        .filter(|mark| mark.style == TextStyle::CodeBlock)
        .map(|mark| mark.bytes)
        .collect();
    if band.is_none() && codes.is_empty() && row.mentions.is_empty() && !blocks && tints.is_empty()
    {
        return;
    }
    let layout = body(font_cx, cache, row, width);
    for bytes in tints {
        fill_bytes(surface, layout, bytes, body_y, inks.sunken);
    }
    // A chip of code: the sunken ground framed by the line (`MURMURE-744`).
    for bytes in codes {
        for b in byte_boxes(layout, bytes, body_y) {
            let chip = Rect::new(b.x0 - 3.0, b.y0 + 1.0, b.x1 + 3.0, b.y1 - 1.0);
            fill_rounded(
                surface,
                chip,
                Px::<Surface>::new(4.0),
                inks.sunken,
                Some(inks.line),
            );
        }
    }
    // A chip of a mention: a faint ground of the mention ink (`MURMURE-743`).
    for &bytes in &row.mentions {
        for b in byte_boxes(layout, bytes, body_y) {
            let chip = Rect::new(b.x0 - 2.0, b.y0 + 1.0, b.x1 + 2.0, b.y1 - 1.0);
            let ground = mix(inks.mention, palette.content_bg, MENTION_GROUND);
            fill_rounded(surface, chip, Px::<Surface>::new(4.0), ground, None);
        }
    }
    let (x, y) = (surface_px(TEXT_LEFT).get(), surface_px(body_y).get());
    for mark in &row.marks {
        for at in look::margin(layout, &row.body, &mark.style, mark.bytes) {
            let at = Rect::new(at.x0 + x, at.y0 + y, at.x1 + x, at.y1 + y);
            surface.fill_rect(at, look::margin_ink(palette));
        }
    }
    if let Some((bytes, tint)) = band {
        fill_bytes(surface, layout, bytes, body_y, tint);
    }
}

/// Paint the reaction pills of a row, their top-left at `at`. A pill that
/// holds `me` takes the accent (`MURMURE-751`).
fn draw_pills<S: DrawSurface>(
    pen: Pen<'_, S>,
    row: &RowWords,
    at: ambre_core::Point<Px<View>>,
    width: Px<View>,
    me: Option<Id<User>>,
    inks: &Inks,
) {
    let Pen {
        surface,
        font_cx,
        cache,
        ..
    } = pen;
    let (boxes, _) = pill_boxes(font_cx, cache, row, width);
    let (dx, dy) = (surface_px(at.x).get(), surface_px(at.y).get());
    for (reaction, b) in row.reactions.iter().zip(boxes) {
        let rect = Rect::new(b.x0 + dx, b.y0 + dy, b.x1 + dx, b.y1 + dy);
        let mine = me.is_some_and(|me| reaction.users.contains(&me));
        let (ground, border, ink, weight) = if mine {
            (
                inks.accent_soft,
                inks.accent,
                inks.accent,
                ambre_canvas::Weight::Bold,
            )
        } else {
            (
                inks.surface,
                inks.line,
                inks.dim,
                ambre_canvas::Weight::Regular,
            )
        };
        let corner = Px::<Surface>::new(rect.height() / 2.0);
        fill_rounded(surface, rect, corner, ground, Some(border));
        let label = chip_label(reaction);
        // Both weights shape the box the bold one takes, so a pill keeps
        // its width when it becomes the member's own.
        let layout = shape(font_cx, cache, &label, FONT_UI, width, weight);
        let left = painter_px(Px::<Surface>::new(rect.x0)) + SPACE_4;
        let top = painter_px(Px::<Surface>::new(rect.y0)) + SPACE_1;
        draw(
            surface,
            layout,
            &label,
            ambre_core::Point::new(left, top),
            ink,
        );
    }
}

/// Paint the file chips of a row, their top-left at `at`, in the ink of
/// a link: a click fetches the file.
fn draw_files<S: DrawSurface>(
    surface: &mut S,
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    row: &RowWords,
    at: Point,
    width: Px<View>,
    palette: &Palette,
) {
    let (boxes, _) = file_chips(font_cx, cache, row, width);
    let (dx, dy) = (at.x, at.y);
    for (file, b) in row.files.iter().zip(boxes) {
        let at = Rect::new(b.x0 + dx, b.y0 + dy, b.x1 + dx, b.y1 + dy);
        surface.fill_rect(at, palette.header_bg);
        surface.stroke_rect(
            at,
            palette.header_border,
            ambre_core::Px::<ambre_core::Surface>::new(1.0),
        );
        let label = file_label(file);
        let layout = shape(
            font_cx,
            cache,
            &label,
            FONT_UI,
            width,
            ambre_canvas::Weight::Regular,
        );
        let (left, top) = (
            painter_px(Px::<Surface>::new(at.x0)) + SPACE_4,
            painter_px(Px::<Surface>::new(at.y0)) + SPACE_2,
        );
        draw(
            surface,
            layout,
            &label,
            ambre_core::Point::new(left, top),
            palette.selection,
        );
    }
}

/// The layout of one text of a row, shaped once and kept in the cache.
pub(crate) fn shape<'c>(
    font_cx: &mut FontContext,
    cache: &'c mut TextCache,
    text: &str,
    size: Px<View>,
    width: Px<View>,
    weight: ambre_canvas::Weight,
) -> &'c Layout<ParleyBrush> {
    cache.get_or_build(
        font_cx,
        text,
        ambre_canvas::Look {
            weight: weight.into(),
            ..ambre_canvas::Look::body(size, width)
        },
    )
}

/// The layout of a row's body, each of its marks shaped in (`MURMURE-565`).
/// A mention takes the heavy face (`MURMURE-743`). A body with no mark takes
/// the same entry as its plain text.
pub(super) fn body<'c>(
    font_cx: &mut FontContext,
    cache: &'c mut TextCache,
    row: &RowWords,
    width: Px<View>,
) -> &'c Layout<ParleyBrush> {
    let spans: Vec<SpanShape> = row
        .marks
        .iter()
        .map(|mark| look::shape(&mark.style, mark.bytes))
        .chain(row.mentions.iter().map(|&range| SpanShape {
            range,
            weight: Some(ambre_core::Bounded::<ambre_core::FontWeight>::BOLD),
            ..SpanShape::default()
        }))
        // The edit marker is a run of its own, so it takes its own ink
        // (`MURMURE-889`).
        .chain(row.edited.map(|range| SpanShape {
            range,
            italic: ambre_core::Slant::Italic,
            ..SpanShape::default()
        }))
        // The words a press runs read as a link does (`MURMURE-1003`).
        .chain(row.action.map(|range| SpanShape {
            range,
            underline: ambre_core::Underline::Underlined,
            ..SpanShape::default()
        }))
        .collect();
    cache.get_or_build_spans(font_cx, &row.body, FONT_BODY, width, &spans)
}

/// Fill the boxes `layout` gives the bytes `bytes`, its top at `body_y`.
fn fill_bytes<S: DrawSurface>(
    surface: &mut S,
    layout: &Layout<ParleyBrush>,
    bytes: Span<Byte>,
    body_y: Px<View>,
    color: Color,
) {
    for rect in byte_boxes(layout, bytes, body_y) {
        surface.fill_rect(rect, color);
    }
}

/// The files of a row that preview: a type the Logic thread decodes, and
/// not failed. None when the paint previews nothing.
pub(super) fn previewed<'r>(row: &'r RowWords, pics: Option<Pictured<'_>>) -> Vec<&'r Attachment> {
    let Some(pics) = pics else {
        return Vec::new();
    };
    row.files
        .iter()
        .filter(|file| previews(&file.media_type) && !pics.shelf.failed(&file.media_ref))
        .collect()
}

/// Paint the previews of a row, their top-left at `at`. A decoded
/// picture draws the frame its clock reaches. One not decoded yet draws
/// its box empty. `played` records each file and the next frame due.
fn draw_previews<S: DrawSurface>(
    surface: &mut S,
    row: &RowWords,
    pics: Option<Pictured<'_>>,
    at: Point,
    width: Px<View>,
    palette: &Palette,
    played: &mut Played,
) {
    let Some(pictured) = pics else {
        return;
    };
    let (dx, dy) = (at.x, at.y);
    for (file, b) in preview_boxes(row, pics, width) {
        let at = Rect::new(b.x0 + dx, b.y0 + dy, b.x1 + dx, b.y1 + dy);
        played.files.push(file.media_ref.clone());
        let Some(picture) = pictured.shelf.get(&file.media_ref) else {
            surface.fill_rect(at, palette.header_bg);
            surface.stroke_rect(
                at,
                palette.header_border,
                ambre_core::Px::<ambre_core::Surface>::new(1.0),
            );
            continue;
        };
        let (index, next) = frame_at(picture, pictured.now, pictured.motion);
        let Some(frame) = crate::ui::pictures::frame(picture, index) else {
            continue;
        };
        let image = ImageSource {
            key: frame_key(&file.media_ref, index),
            pixels: &frame.pixels,
            size: picture.size,
        };
        surface.draw_image(&image, at);
        played.next = match (played.next, next) {
            (Some(a), Some(b)) => Some(if b < a { b } else { a }),
            (a, b) => a.or(b),
        };
    }
}

/// Paint one row where `placed` lays it.
#[expect(
    clippy::too_many_arguments,
    reason = "the pen, the row, its place and what decorates it"
)]
pub(super) fn draw_row<S: DrawSurface>(
    pen: Pen<'_, S>,
    row: &RowWords,
    above: &Above,
    placed: &Placed,
    width: Px<View>,
    me: Option<Id<User>>,
    pics: Option<Pictured<'_>>,
    played: &mut Played,
    inks: &Inks,
    days: Option<&Days<'_>>,
) {
    let Pen {
        surface,
        font_cx,
        cache,
        palette,
    } = pen;
    let text = text_column(width);
    if let (Some(label), Some(y)) = (&above.day, placed.day) {
        draw_day(surface, font_cx, cache, label, y, width, inks);
    }
    if let Some(y) = placed.unread {
        draw_new(surface, font_cx, cache, y, width, inks);
    }
    if let (Some(words), Some(y)) = (&row.header, placed.header) {
        let avatar = view_rect(EDGE, y, EDGE + AVATAR, y + AVATAR);
        let face = Face {
            who: words.who,
            initials: words.initials.clone(),
        };
        draw_face(
            surface,
            font_cx,
            cache,
            (&face, pics.map(|pics| pics.faces)),
            avatar,
            (AVATAR_CORNER, AVATAR_FONT),
        );
        let layout = shape(
            font_cx,
            cache,
            &words.author,
            FONT_BODY,
            text,
            ambre_canvas::Weight::Bold,
        );
        let (wide, author_line) = (text_width(layout), first_baseline(layout));
        draw(
            surface,
            layout,
            &words.author,
            ambre_core::Point::new(TEXT_LEFT, y),
            palette.cell_text,
        );
        let layout = shape(
            font_cx,
            cache,
            &words.time,
            FONT_SMALL,
            text,
            ambre_canvas::Weight::Regular,
        );
        // The time shares the baseline of the name, as inline text does.
        let time_top = y + author_line - first_baseline(layout);
        let at = ambre_core::Point::new(TEXT_LEFT + wide + SPACE_3, time_top);
        draw(surface, layout, &words.time, at, inks.faint);
    }
    if let Some(card) = &row.call {
        if let Some(y) = placed.card {
            let pen = Pen {
                surface,
                font_cx,
                cache,
                palette,
            };
            draw_card(
                pen,
                card,
                y,
                width,
                (me, pics.map(|pics| pics.faces)),
                inks,
                palette.content_bg,
            );
        }
    } else {
        let ink = match row.ink {
            BodyInk::Muted => palette.header_text,
            BodyInk::Plain => palette.cell_text,
        };
        let layout = body(font_cx, cache, row, text);
        let at = ambre_core::Point::new(TEXT_LEFT, placed.body);
        draw_body(
            surface,
            layout,
            &row.body,
            at,
            ink,
            palette,
            (&row.mentions, inks.mention),
            row.edited,
        );
    }
    let at = Point::new(
        surface_px(TEXT_LEFT).get(),
        surface_px(placed.previews).get(),
    );
    draw_previews(surface, row, pics, at, text, palette, played);
    let at = Point::new(surface_px(TEXT_LEFT).get(), surface_px(placed.files).get());
    draw_files(surface, font_cx, cache, row, at, text, palette);
    if let Some(y) = placed.pills {
        let pen = Pen {
            surface,
            font_cx,
            cache,
            palette,
        };
        draw_pills(
            pen,
            row,
            ambre_core::Point::new(TEXT_LEFT, y),
            text,
            me,
            inks,
        );
    }
    if let (Some(words), Some(y)) = (&row.thread, placed.thread) {
        let pen = Pen {
            surface,
            font_cx,
            cache,
            palette,
        };
        draw_thread(
            pen,
            row,
            words,
            y,
            text,
            (me, pics.map(|pics| pics.faces)),
            inks,
            days,
        );
    }
    if let (Some(line), Some(y)) = (&row.replies, placed.replies) {
        let layout = shape(
            font_cx,
            cache,
            line,
            FONT_UI,
            text,
            ambre_canvas::Weight::Regular,
        );
        draw(
            surface,
            layout,
            line,
            ambre_core::Point::new(TEXT_LEFT, y),
            inks.accent,
        );
    }
}

/// Emit every glyph run of a body, its top-left at `(x, y)`. An underlined
/// run is a link: it takes the link ink and a rule under its baseline. A
/// struck run takes a rule through its middle. A
/// run inside a mention takes the mention ink (`MURMURE-743`).
#[expect(
    clippy::too_many_arguments,
    reason = "the layout, its place and its three inks"
)]
fn draw_body<S: DrawSurface>(
    surface: &mut S,
    layout: &Layout<ParleyBrush>,
    text: &str,
    at: ambre_core::Point<Px<View>>,
    ink: Color,
    palette: &Palette,
    (mentions, mention): (&[Span<Byte>], Color),
    edited: Option<Span<Byte>>,
) {
    let (x, y) = (at.x.get(), at.y.get());
    for line in layout.lines() {
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let linked = run.style().underline.is_some();
            let range = run.run().text_range();
            let named = mentions
                .iter()
                .any(|m| m.start.to_usize() <= range.start && range.end <= m.end.to_usize());
            // The edit marker takes the muted ink, which no body takes. A
            // body that ends with its words reads as no edit (`MURMURE-889`,
            // audit `W479`).
            let marker = edited.is_some_and(|m| {
                m.start.to_usize() <= range.start && range.end <= m.end.to_usize()
            });
            let color = if marker {
                palette.header_text
            } else if linked {
                look::link_ink(palette)
            } else if named {
                mention
            } else {
                ink
            };
            let (left, baseline) = (x + run.offset(), y + run.baseline());
            let at = (f64::from(left), f64::from(baseline));
            surface.draw_glyphs(
                &run,
                ambre_draw::LayoutText::whole(text),
                &Brush::Solid(color),
                Affine::translate(at),
            );
            let metrics = run.run().metrics();
            let mut rule = |offset: f32, size: f32| {
                let top = baseline - offset;
                let rule = Rect::new(
                    f64::from(left),
                    f64::from(top),
                    f64::from(left + run.advance()),
                    f64::from(top + size.max(1.0)),
                );
                surface.fill_rect(rule, color);
            };
            if linked {
                rule(metrics.underline_offset, metrics.underline_size);
            }
            if run.style().strikethrough.is_some() {
                rule(metrics.strikethrough_offset, metrics.strikethrough_size);
            }
        }
    }
}
