//! Where each row of the list goes: its day, its header, its height, and
//! the place it takes on the surface.
use super::{
    AVATAR, Above, CARD_ICON, CARD_PAD_Y, Calendar, DAY_MARGIN, Day, EDGE, JOINED_PAD, NEW_MARGIN,
    PREVIEW_TALL, Pictured, ROW_PAD, TEXT_LEFT, THREAD_FACE, THREAD_PAD, UNDER, Unread, body,
    card_texts, file_chips, pill_boxes, previewed, shape, text_height,
};
use crate::ui::list::{BodyInk, CallCard, HeaderWords, RowWords, UNREAD_LINE};
use ambre_bus::{Authored, Instant};
use ambre_canvas::TextCache;
use ambre_canvas::theme::{FONT_BODY, FONT_SMALL, FONT_UI, FONT_XS, SPACE_2};
use ambre_core::{Px, View};
use ambre_draw::FontContext;

/// The words of the divider of `day`: today, yesterday or its date
/// (`MURMURE-749`).
fn day_label(day: &Day, today: &Day, yesterday: &Day) -> String {
    if day.start == today.start {
        ambre_commands::tr!("Today", "Aujourd'hui").to_owned()
    } else if day.start == yesterday.start {
        ambre_commands::tr!("Yesterday", "Hier").to_owned()
    } else {
        day.written.clone()
    }
}

/// The days a paint compares each message with.
pub(super) struct Days<'a> {
    pub(super) calendar: Calendar<'a>,
    today: Day,
    yesterday: Day,
}

impl<'a> Days<'a> {
    pub(super) fn of(calendar: Calendar<'a>) -> Self {
        let today = (calendar.day_of)(calendar.now);
        let eve = Instant::<Authored>::new(today.start.get().saturating_sub(1));
        let yesterday = (calendar.day_of)(eve);
        Self {
            calendar,
            today,
            yesterday,
        }
    }

    /// The divider above `message`, given the message above it: one at the
    /// first message of a day.
    pub(super) fn divider(
        &self,
        message: Instant<Authored>,
        above: Option<Instant<Authored>>,
    ) -> Option<String> {
        let day = (self.calendar.day_of)(message);
        let same = above.is_some_and(|above| (self.calendar.day_of)(above).start == day.start);
        (!same).then(|| day_label(&day, &self.today, &self.yesterday))
    }
}

/// Where each part of a row lies. The measure, the paint and each hit test
/// read this one walk of its layouts, so the three never drift.
#[derive(Debug, Clone, Copy)]
pub(super) struct Placed {
    /// The top of the root of a thread over the row.
    pub(super) root: Option<Px<View>>,
    /// The top of the day divider's label.
    pub(super) day: Option<Px<View>>,
    /// The top of the unread separator's label.
    pub(super) unread: Option<Px<View>>,
    /// The top of the header and of the avatar beside it.
    pub(super) header: Option<Px<View>>,
    /// The top of the body.
    pub(super) body: Px<View>,
    /// The top of the previews.
    pub(super) previews: Px<View>,
    /// The top of the file chips, the space above them included.
    pub(super) files: Px<View>,
    /// The top of the pills.
    pub(super) pills: Option<Px<View>>,
    /// The top of the thread summary.
    pub(super) thread: Option<Px<View>>,
    /// The top of the call card.
    pub(super) card: Option<Px<View>>,
    /// The top of the line that names the thread of a reply also sent.
    pub(super) replies: Option<Px<View>>,
    /// The bottom of the row.
    pub(super) bottom: Px<View>,
}

/// The heights of the two labels a row may draw above its header.
fn label_tall(
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    text: &str,
    size: Px<View>,
) -> Px<View> {
    text_height(shape(
        font_cx,
        cache,
        text,
        size,
        Px::<View>::new(1000.0),
        ambre_canvas::Weight::Bold,
    ))
}

/// Lay `row` out from `top`, in a list `width` wide.
pub(super) fn place(
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    row: &RowWords,
    above: &Above,
    top: Px<View>,
    width: Px<View>,
    pics: Option<Pictured<'_>>,
) -> Placed {
    let text = text_column(width);
    let mut y = top + above.lead;
    let root = above.root.as_ref().map(|words| {
        let at = y;
        y = place(font_cx, cache, words, &Above::plain(), at, width, pics).bottom;
        at
    });
    let day = above.day.as_ref().map(|label| {
        let at = y + DAY_MARGIN;
        y = at + label_tall(font_cx, cache, label, FONT_SMALL) + DAY_MARGIN;
        at
    });
    let unread = (above.unread == Unread::Above).then(|| {
        let at = y + NEW_MARGIN;
        let label = ambre_commands::shown(&UNREAD_LINE);
        y = at + label_tall(font_cx, cache, label, FONT_XS) + NEW_MARGIN;
        at
    });
    let opens = row.header.is_some() || row.ink == BodyInk::Muted;
    y += if opens { ROW_PAD } else { JOINED_PAD };
    let header = row.header.as_ref().map(|words| {
        let at = y;
        y += header_tall(font_cx, cache, words, text);
        at
    });
    let body = y;
    if row.call.is_none() {
        y += text_height(self::body(font_cx, cache, row, text));
    }
    let previews = y;
    y += previews_height(row, pics);
    let files = y;
    y += file_chips(font_cx, cache, row, text).1;
    let pills = (!row.reactions.is_empty()).then(|| {
        let at = y + UNDER;
        y = at + pill_boxes(font_cx, cache, row, text).1;
        at
    });
    let thread = row.thread.as_ref().map(|_| {
        let at = y + UNDER;
        y = at + THREAD_FACE + THREAD_PAD * 2.0;
        at
    });
    let card = row.call.as_ref().map(|card| {
        let at = y + if row.header.is_some() {
            UNDER
        } else {
            Px::<View>::ZERO
        };
        y = at + card_tall(font_cx, cache, card);
        at
    });
    let replies = match (&row.thread, &row.replies) {
        (None, Some(line)) => {
            let at = y;
            y += text_height(shape(
                font_cx,
                cache,
                line,
                FONT_UI,
                text,
                ambre_canvas::Weight::Regular,
            ));
            Some(at)
        }
        _ => None,
    };
    let mut bottom = y + ROW_PAD;
    if let Some(at) = header {
        bottom = bottom.max(at + AVATAR + ROW_PAD);
    }
    Placed {
        root,
        day,
        unread,
        header,
        body,
        previews,
        files,
        pills,
        thread,
        card,
        replies,
        bottom,
    }
}

/// The width the text of a row wraps to, in a list `width` wide.
pub(super) fn text_column(width: Px<View>) -> Px<View> {
    (width - TEXT_LEFT - EDGE).max(Px::<View>::new(1.0))
}

/// The height of a header line: the name and the time beside it.
fn header_tall(
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    words: &HeaderWords,
    width: Px<View>,
) -> Px<View> {
    let author = text_height(shape(
        font_cx,
        cache,
        &words.author,
        FONT_BODY,
        width,
        ambre_canvas::Weight::Bold,
    ));
    let time = text_height(shape(
        font_cx,
        cache,
        &words.time,
        FONT_SMALL,
        width,
        ambre_canvas::Weight::Regular,
    ));
    author.max(time)
}

/// The height of a call card: its content between its paddings.
pub(super) fn card_tall(
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    card: &CallCard,
) -> Px<View> {
    let (title, started) = card_texts(font_cx, cache, card);
    CARD_PAD_Y * 2.0 + CARD_ICON.max(title + started)
}

/// The height the previews of a row take, the space above each included.
/// Each takes [`PREVIEW_TALL`], so a row keeps its height when one lands.
fn previews_height(row: &RowWords, pics: Option<Pictured<'_>>) -> Px<View> {
    let count = previewed(row, pics).len() as f32;
    (SPACE_2 + PREVIEW_TALL) * count
}
