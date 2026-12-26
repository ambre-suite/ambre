//! What the list draws between the rows or under one: the thread summary, a
//! call or join card, the day and the new line.
use super::{
    CARD_BORDER, CARD_CORNER, CARD_FACE, CARD_FACE_FONT, CARD_FACE_OVERLAP, CARD_FACES_FROM,
    CARD_GROUND, CARD_ICON, CARD_MAX, CARD_PAD_X, Days, EDGE, FACE_FONT, Inks, JOIN_TALL,
    PHONE_PATH, Pen, TEXT_LEFT, THREAD_FACE, THREAD_FACE_CORNER, THREAD_PAD, card_tall, draw,
    draw_face, fill_rounded, mix, painter_px, shape, surface_px, text_column, text_height,
    text_width, view_rect,
};
use crate::ui::faces::Faces;
use crate::ui::list::{CALL_JOIN, CallCard, CallState, RowWords, ThreadWords, UNREAD_LINE};
use ambre_canvas::TextCache;
use ambre_canvas::theme::{
    FONT_BODY, FONT_SMALL, FONT_UI, FONT_XS, SPACE_2, SPACE_3, SPACE_4, SPACE_5, SPACE_6,
};
use ambre_core::id::{Id, User};
use ambre_core::{Px, Surface, View};
use ambre_draw::{Affine, BezPath, Brush, Color, DrawSurface, FontContext, Rect};

/// The words of a thread summary after its count: who replied last, and
/// how long ago when the paint knows the clock (`MURMURE-742`).
pub(super) fn last_reply_words(words: &ThreadWords, days: Option<&Days<'_>>) -> Option<String> {
    let (name, at) = words.last.as_ref()?;
    let name = name.split_whitespace().next().unwrap_or(name);
    Some(match days {
        Some(days) => ambre_commands::trf!(
            "Last reply from {} {}",
            name,
            ago(days.calendar.now.since(*at))
        ),
        None => ambre_commands::trf!("Last reply from {}", name),
    })
}

/// How long ago a span reads, coarse: a minute, an hour or a day at most.
pub(super) fn ago(span: ambre_core::TimeSpan<ambre_core::Ms>) -> String {
    let minutes = span.get() / 60_000;
    match minutes {
        0 => ambre_commands::tr!("just now").to_owned(),
        1..60 => ambre_commands::trf!("{} min ago", minutes),
        60..1440 => ambre_commands::trf!("{} h ago", minutes / 60),
        _ => ambre_commands::trf!("{} d ago", minutes / 1440),
    }
}

/// Where the parts of a thread summary lie across the list. The paint and
/// the hit test read this one walk, so the two never drift.
pub(super) struct SummaryParts {
    /// The left of the count.
    count: Px<View>,
    /// The left of the last reply, and its words.
    last: Px<View>,
    last_words: Option<String>,
    /// The right end of the summary.
    pub(super) end: Px<View>,
}

/// The faces a summary shows: the latest repliers but `me`.
fn summary_faces(
    words: &ThreadWords,
    me: Option<Id<User>>,
) -> impl Iterator<Item = &crate::ui::list::Face> {
    words
        .faces
        .iter()
        .filter(move |f| Some(f.who) != me)
        .take(3)
}

/// The room the last reply of a summary has from `x`.
fn last_room(width: Px<View>, x: Px<View>) -> Px<View> {
    (TEXT_LEFT + width - x).max(Px::<View>::new(1.0))
}

/// Lay out the thread summary of `row` in a list `width` wide.
pub(super) fn summary_parts(
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    (row, words): (&RowWords, &ThreadWords),
    width: Px<View>,
    me: Option<Id<User>>,
    days: Option<&Days<'_>>,
) -> SummaryParts {
    let count =
        summary_faces(words, me).fold(TEXT_LEFT + SPACE_2, |x, _| x + THREAD_FACE + SPACE_4);
    let (mut last, mut end) = (count, count);
    if let Some(text) = &row.replies {
        let bold = ambre_canvas::Weight::Bold;
        end = count + text_width(shape(font_cx, cache, text, FONT_UI, width, bold));
        last = end + SPACE_4;
    }
    let last_words = last_reply_words(words, days);
    if let Some(text) = &last_words {
        let regular = ambre_canvas::Weight::Regular;
        let room = last_room(width, last);
        end = last + text_width(shape(font_cx, cache, text, FONT_UI, room, regular));
    }
    SummaryParts {
        count,
        last,
        last_words,
        end,
    }
}

/// Paint the thread summary of a root, its top at `top` (`MURMURE-742`). It
/// shows the faces of the latest repliers but `me`, then the count in the
/// accent, then the last reply.
#[expect(
    clippy::too_many_arguments,
    reason = "the pen, the row and the inks of one summary"
)]
pub(super) fn draw_thread<S: DrawSurface>(
    pen: Pen<'_, S>,
    row: &RowWords,
    words: &ThreadWords,
    top: Px<View>,
    width: Px<View>,
    (me, faces): (Option<Id<User>>, Option<&Faces>),
    inks: &Inks,
    days: Option<&Days<'_>>,
) {
    let Pen {
        surface,
        font_cx,
        cache,
        ..
    } = pen;
    let parts = summary_parts(font_cx, cache, (row, words), width, me, days);
    let mut x = TEXT_LEFT + SPACE_2;
    let face_top = top + THREAD_PAD;
    for face in summary_faces(words, me) {
        let rect = view_rect(x, face_top, x + THREAD_FACE, face_top + THREAD_FACE);
        draw_face(
            surface,
            font_cx,
            cache,
            (face, faces),
            rect,
            (THREAD_FACE_CORNER, FACE_FONT),
        );
        x += THREAD_FACE + SPACE_4;
    }
    let middle = face_top + THREAD_FACE / 2.0;
    if let Some(count) = &row.replies {
        let layout = shape(
            font_cx,
            cache,
            count,
            FONT_UI,
            width,
            ambre_canvas::Weight::Bold,
        );
        let tall = text_height(layout);
        draw(
            surface,
            layout,
            count,
            ambre_core::Point::new(parts.count, middle - tall / 2.0),
            inks.accent,
        );
    }
    if let Some(last) = &parts.last_words {
        let room = last_room(width, parts.last);
        let layout = shape(
            font_cx,
            cache,
            last,
            FONT_UI,
            room,
            ambre_canvas::Weight::Regular,
        );
        let tall = text_height(layout).min(THREAD_FACE);
        draw(
            surface,
            layout,
            last,
            ambre_core::Point::new(parts.last, middle - tall / 2.0),
            inks.faint,
        );
    }
}

/// The heights of the two lines of a call card.
pub(super) fn card_texts(
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    card: &CallCard,
) -> (Px<View>, Px<View>) {
    let wide = Px::<View>::new(1000.0);
    let title = text_height(shape(
        font_cx,
        cache,
        card.title(),
        FONT_BODY,
        wide,
        ambre_canvas::Weight::Bold,
    ));
    let started = text_height(shape(
        font_cx,
        cache,
        &card.started,
        FONT_SMALL,
        wide,
        ambre_canvas::Weight::Regular,
    ));
    (title, started)
}

/// Where the parts of a call card lie, on the surface.
#[derive(Debug, Clone, Copy)]
pub(super) struct CardParts {
    frame: Rect,
    icon: Rect,
    /// The left edge of the faces, when the card is wide enough for them.
    faces: Option<Px<View>>,
    /// The `Join` button, while the member is out of a live call.
    pub(super) join: Option<Rect>,
}

/// Lay a call card out, its top at `top`, in a list `width` wide.
pub(super) fn card_parts(
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    card: &CallCard,
    top: Px<View>,
    width: Px<View>,
    me: Option<Id<User>>,
) -> CardParts {
    let wide = text_column(width).min(CARD_MAX);
    let tall = card_tall(font_cx, cache, card);
    let (left, right) = (TEXT_LEFT, TEXT_LEFT + wide);
    let frame = view_rect(left, top, right, top + tall);
    let icon_top = top + (tall - CARD_ICON) / 2.0;
    let icon = view_rect(
        left + CARD_PAD_X,
        icon_top,
        left + CARD_PAD_X + CARD_ICON,
        icon_top + CARD_ICON,
    );
    let mut edge = right - CARD_PAD_X;
    let join = card.joinable(me).then(|| {
        let label = ambre_commands::shown(&CALL_JOIN);
        let layout = shape(
            font_cx,
            cache,
            label,
            FONT_BODY,
            wide,
            ambre_canvas::Weight::Bold,
        );
        let button = text_width(layout) + SPACE_6 * 2.0;
        let y = top + (tall - JOIN_TALL) / 2.0;
        let rect = view_rect(edge - button, y, edge, y + JOIN_TALL);
        // The mockup's flex gap and the button's own margin.
        edge = edge - button - SPACE_6 - SPACE_3;
        rect
    });
    let faces = (!card.faces.is_empty() && wide >= CARD_FACES_FROM).then(|| {
        let count = card.faces.len() as f32;
        edge - CARD_FACE * count + CARD_FACE_OVERLAP * (count - 1.0)
    });
    CardParts {
        frame,
        icon,
        faces,
        join,
    }
}

/// Paint a call card, its top at `top` (`MURMURE-745`): the phone, the
/// title and who started it, the faces in the call and `Join`.
pub(super) fn draw_card<S: DrawSurface>(
    pen: Pen<'_, S>,
    card: &CallCard,
    top: Px<View>,
    width: Px<View>,
    (me, faces): (Option<Id<User>>, Option<&Faces>),
    inks: &Inks,
    ground: Color,
) {
    let Pen {
        surface,
        font_cx,
        cache,
        ..
    } = pen;
    let parts = card_parts(font_cx, cache, card, top, width, me);
    let live = card.state == CallState::Live;
    let (fill, border, badge) = if live {
        (
            mix(inks.ok, ground, CARD_GROUND),
            mix(inks.ok, inks.line, CARD_BORDER),
            inks.ok,
        )
    } else {
        (inks.sunken, inks.line, inks.faint)
    };
    fill_rounded(surface, parts.frame, CARD_CORNER, fill, Some(border));
    fill_rounded(surface, parts.icon, Px::<Surface>::new(10.0), badge, None);
    if let Ok(mut phone) = BezPath::from_svg(PHONE_PATH) {
        // The 24 px box of the icon set, drawn 16 px wide at the icon's centre.
        let (cx, cy) = (parts.icon.center().x, parts.icon.center().y);
        phone.apply_affine(Affine::translate((cx - 8.0, cy - 8.0)) * Affine::scale(16.0 / 24.0));
        // The icon set strokes 1.9 units of its 24 px box.
        let stroke = ambre_draw::Stroke::new(1.9 * 16.0 / 24.0);
        let white = Color::from_rgba8(255, 255, 255, 255);
        surface.stroke_path(&phone, &Brush::Solid(white), &stroke);
    }
    let (title_tall, started_tall) = card_texts(font_cx, cache, card);
    let text_left = painter_px(Px::<Surface>::new(parts.icon.x1)) + SPACE_6;
    let text_top = painter_px(Px::<Surface>::new(parts.frame.y0))
        + (painter_px(Px::<Surface>::new(parts.frame.y1))
            - painter_px(Px::<Surface>::new(parts.frame.y0))
            - title_tall
            - started_tall)
            / 2.0;
    let wide = Px::<View>::new(1000.0);
    let layout = shape(
        font_cx,
        cache,
        card.title(),
        FONT_BODY,
        wide,
        ambre_canvas::Weight::Bold,
    );
    draw(
        surface,
        layout,
        card.title(),
        ambre_core::Point::new(text_left, text_top),
        inks.text,
    );
    let layout = shape(
        font_cx,
        cache,
        &card.started,
        FONT_SMALL,
        wide,
        ambre_canvas::Weight::Regular,
    );
    let at = ambre_core::Point::new(text_left, text_top + title_tall);
    draw(surface, layout, &card.started, at, inks.dim);
    if let Some(mut x) = parts.faces {
        let face_top = painter_px(Px::<Surface>::new(parts.icon.center().y)) - CARD_FACE / 2.0;
        for face in &card.faces {
            let rect = view_rect(x, face_top, x + CARD_FACE, face_top + CARD_FACE);
            let ring = Rect::new(rect.x0 - 2.0, rect.y0 - 2.0, rect.x1 + 2.0, rect.y1 + 2.0);
            fill_rounded(surface, ring, Px::<Surface>::new(99.0), inks.surface, None);
            draw_face(
                surface,
                font_cx,
                cache,
                (face, faces),
                rect,
                (Px::<Surface>::new(99.0), CARD_FACE_FONT),
            );
            x += CARD_FACE - CARD_FACE_OVERLAP;
        }
    }
    if let Some(button) = parts.join {
        fill_rounded(surface, button, Px::<Surface>::new(8.0), inks.ok, None);
        let label = ambre_commands::shown(&CALL_JOIN);
        let layout = shape(
            font_cx,
            cache,
            label,
            FONT_BODY,
            wide,
            ambre_canvas::Weight::Bold,
        );
        let (lw, lt) = (text_width(layout), text_height(layout));
        let left = painter_px(Px::<Surface>::new(button.x0))
            + (painter_px(Px::<Surface>::new(button.x1))
                - painter_px(Px::<Surface>::new(button.x0))
                - lw)
                / 2.0;
        let top = painter_px(Px::<Surface>::new(button.y0)) + (JOIN_TALL - lt) / 2.0;
        let white = Color::from_rgba8(255, 255, 255, 255);
        draw(
            surface,
            layout,
            label,
            ambre_core::Point::new(left, top),
            white,
        );
    }
}

/// Paint the day divider whose label tops at `y`: the label in the middle,
/// a rule on each side of it (`MURMURE-749`).
pub(super) fn draw_day<S: DrawSurface>(
    surface: &mut S,
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    label: &str,
    y: Px<View>,
    width: Px<View>,
    inks: &Inks,
) {
    let layout = shape(
        font_cx,
        cache,
        label,
        FONT_SMALL,
        width,
        ambre_canvas::Weight::Bold,
    );
    let (wide, tall) = (text_width(layout), text_height(layout));
    let left = ((width - wide) / 2.0).max(EDGE);
    let middle = surface_px(y + tall / 2.0).get().round();
    let rules = [
        (EDGE, left - SPACE_5),
        (left + wide + SPACE_5, width - EDGE),
    ];
    for (from, to) in rules {
        if to > from {
            let rule = Rect::new(
                surface_px(from).get(),
                middle,
                surface_px(to).get(),
                middle + 1.0,
            );
            surface.fill_rect(rule, inks.line);
        }
    }
    draw(
        surface,
        layout,
        label,
        ambre_core::Point::new(left, y),
        inks.faint,
    );
}

/// Paint the unread separator whose label tops at `y`: a rule across the
/// list in the mention ink, `New` at its right end (`MURMURE-750`).
pub(super) fn draw_new<S: DrawSurface>(
    surface: &mut S,
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    y: Px<View>,
    width: Px<View>,
    inks: &Inks,
) {
    let label = ambre_commands::shown(&UNREAD_LINE);
    let layout = shape(
        font_cx,
        cache,
        label,
        FONT_XS,
        width,
        ambre_canvas::Weight::Bold,
    );
    let (wide, tall) = (text_width(layout), text_height(layout));
    let left = width - EDGE - wide;
    let middle = surface_px(y + tall / 2.0).get().round();
    let rule = Rect::new(
        surface_px(EDGE).get(),
        middle,
        surface_px(left - SPACE_4).get(),
        middle + 1.0,
    );
    surface.fill_rect(rule, inks.mention);
    draw(
        surface,
        layout,
        label,
        ambre_core::Point::new(left, y),
        inks.mention,
    );
}
