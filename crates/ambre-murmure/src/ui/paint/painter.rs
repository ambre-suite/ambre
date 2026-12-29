//! The painter of the message list: the row bounds, the layout and the draw.

use super::hit::Hit;
use super::ink::{Inks, selection_tint};
use super::place::{Days, place, text_column};
use super::row::shape;
use super::row::{draw_body_grounds, draw_row};
use crate::message::Attachment;
use crate::ui::list::{JUMP_TO_LATEST, ListRow, MessageList, OnScreen, RowWords, window};
use crate::ui::pictures::Pictures;
use crate::ui::select::{Selecting, TextSelection};
use ambre_bus::{Authored, ContentHash, Emoji, Instant};
use ambre_canvas::Theme;
use ambre_canvas::theme::{
    FONT_UI, SPACE_2, SPACE_3, SPACE_4, SPACE_5, SPACE_6, SPACE_8, SPACE_12,
};
use ambre_canvas::{Palette, TextCache};
use ambre_core::id::{Id, Message, User};
use ambre_core::index::{IdxVec, Len, Pos};
use ambre_core::{Byte, Px, Size, Surface, View};
use ambre_core::{PageLoad, Validated};
use ambre_draw::{
    Affine, Brush, Color, DrawSurface, FontContext, Layout, ParleyBrush, PositionedLayoutItem, Rect,
};
use std::collections::HashMap;

/// The height of the box an image previews in. A picture not decoded yet
/// takes the same, so its row keeps its height when it lands.
pub const PREVIEW_TALL: Px<View> = Px::<View>::new(160.0);
/// The width of the bar at the left of the message of a link.
const LINK_BAR: Px<View> = Px::<View>::new(3.0);
/// The aspect of the box a picture not decoded yet holds.
pub(super) const PLACEHOLDER_ASPECT: f32 = 4.0 / 3.0;

/// The link a click landed on: its target, and the text it covers
/// (`MURMURE-898`). `Debug` prints neither: a member wrote both.
#[derive(Clone, PartialEq, Eq)]
pub struct LinkHit {
    pub address: ambre_core::LinkUrl,
    pub shown: String,
}

impl std::fmt::Debug for LinkHit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinkHit")
            .field("address", &self.address)
            .field("shown", &self.shown.len())
            .finish()
    }
}

/// The pictures a paint previews, and the clock that plays them.
#[derive(Clone, Copy)]
pub struct Pictured<'a> {
    pub shelf: &'a Pictures,
    /// The faces of the avatars, each drawn in place of the initials of its
    /// user (`PROFILE-003`).
    pub faces: &'a crate::ui::faces::Faces,
    pub now: Instant<PageLoad>,
    /// The motion the user asks for: under reduced motion each picture
    /// shows its first frame (`MURMURE-130`).
    pub motion: crate::ui::pictures::Motion,
}

impl std::fmt::Debug for Pictured<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pictured")
            .field("now", &self.now)
            .field("motion", &self.motion)
            .finish_non_exhaustive()
    }
}

/// What the previews of one paint drew: the files they show, and when the
/// next frame of one is due.
#[derive(Debug, Default)]
pub(super) struct Played {
    pub(super) files: Vec<Validated<ContentHash>>,
    pub(super) next: Option<Instant<PageLoad>>,
}

/// The top and the bottom of a row on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowBounds {
    pub top: Px<View>,
    pub bottom: Px<View>,
}

impl RowBounds {
    /// Whether the height `y` falls on the row, its bottom left out.
    pub fn holds(self, y: Px<View>) -> bool {
        self.top <= y && y < self.bottom
    }
}

/// A row on screen: its index in the list, and where it lies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaintedRow {
    pub index: Pos<ListRow>,
    pub bounds: RowBounds,
    /// The top of its body, under its header.
    pub body: Px<View>,
}

/// A row the paint laid out: its index in the list, its top and its height.
#[derive(Debug, Clone, Copy)]
pub(super) struct LaidRow {
    pub(super) index: Pos<ListRow>,
    pub(super) top: Px<View>,
    pub(super) tall: Px<View>,
}

impl LaidRow {
    /// Whether the height `y` falls on the row, its bottom left out.
    pub(super) fn holds(self, y: Px<View>) -> bool {
        self.top <= y && y < self.top + self.tall
    }
}

/// A length of the painter, on the surface. The painter draws from the top
/// left of the surface, so the two spaces share their origin; only the
/// float widens.
pub(crate) fn surface_px(length: Px<View>) -> Px<Surface> {
    length.on_surface(Px::<Surface>::ZERO)
}

/// A coordinate of the surface, as a length of the painter: the inverse of
/// [`surface_px`]. Only the float narrows.
pub(crate) fn painter_px(at: Px<Surface>) -> Px<View> {
    at.in_view(Px::<Surface>::ZERO)
}

/// The rectangle of the surface between the edges `left`, `top`, `right`
/// and `bottom` of the painter.
pub(crate) fn view_rect(left: Px<View>, top: Px<View>, right: Px<View>, bottom: Px<View>) -> Rect {
    Rect::new(
        surface_px(left).get(),
        surface_px(top).get(),
        surface_px(right).get(),
        surface_px(bottom).get(),
    )
}

/// The width a shaped text takes, in the painter's pixels.
pub(crate) fn text_width(layout: &Layout<ParleyBrush>) -> Px<View> {
    Px::<View>::new(layout.width())
}

/// How far below the top of a shaped text its first baseline lies.
pub(super) fn first_baseline(layout: &Layout<ParleyBrush>) -> Px<View> {
    Px::<View>::new(
        layout
            .lines()
            .next()
            .map_or(0.0, |line| line.metrics().baseline),
    )
}

/// The height a shaped text takes, in the painter's pixels.
pub(crate) fn text_height(layout: &Layout<ParleyBrush>) -> Px<View> {
    Px::<View>::new(layout.height())
}

/// The paint context of a Murmure painter: the surface it draws on, the
/// shaping context, the shaped-text cache and the palette. The four travel
/// together through every painter of the crate.
pub struct Pen<'p, S> {
    /// The surface the painter draws on.
    pub surface: &'p mut S,
    /// The shaping context.
    pub font_cx: &'p mut FontContext,
    /// The shaped-text cache.
    pub cache: &'p mut TextCache,
    /// The colours of the theme.
    pub palette: &'p Palette,
}

/// What one paint of the list did.
#[derive(Debug, Clone, PartialEq)]
pub struct Painted {
    /// The rows laid out: the ones the viewport reaches, never the whole
    /// list.
    pub laid_out: Len<ListRow>,
    /// Whether the latest row is on screen.
    pub latest_shown: OnScreen,
    /// Whether the oldest row the list holds is on screen (`MURMURE-191`).
    pub oldest_shown: OnScreen,
    /// Whether the unread line is on screen (`MURMURE-184`).
    pub line_shown: OnScreen,
    /// The row the list rests on and its top, `None` on the latest row.
    pub rest: Option<(Pos<ListRow>, Px<View>)>,
    /// The first row on screen and its top, wherever the list rests.
    pub top: Option<(Pos<ListRow>, Px<View>)>,
    /// The last row on screen, wherever the list rests.
    pub bottom: Option<Pos<ListRow>>,
    /// The top and the bottom of the focused row, `None` when it is off
    /// screen (`MURMURE-205`).
    pub focus: Option<RowBounds>,
    /// Each row on screen, top first: its index, its top and its bottom. A
    /// press finds the row under it here.
    pub rows: Vec<PaintedRow>,
    /// The selection, with the points the paint resolved into it
    /// (`MURMURE-425`).
    pub selection: Option<TextSelection>,
    /// The link a click landed on (`MURMURE-567`).
    pub link: Option<LinkHit>,
    /// Each link on screen that opens, with a box its text covers on the
    /// surface (`MURMURE-899`).
    pub links: Vec<(Rect, ambre_core::LinkUrl)>,
    /// The reaction chip a click landed on: the index of its row, and its
    /// emoji.
    pub chip: Option<(Pos<ListRow>, Emoji)>,
    /// The file chip a click landed on: the file it fetches.
    pub file: Option<Attachment>,
    /// The `Join` button of a call card a click landed on: the index of its
    /// row and its call (`MURMURE-746`).
    pub join: Option<(Pos<ListRow>, Id<ambre_core::id::Call>)>,
    /// The row whose thread summary a click landed on, or whose line naming
    /// a thread (`MURMURE-941`).
    pub thread: Option<Pos<ListRow>>,
    /// The files whose preview this paint drew, decoded or not. Only these
    /// are on screen, so only these play (`MURMURE-131`).
    pub pictures: Vec<Validated<ContentHash>>,
    /// When the next frame of a picture on screen is due, `None` when none
    /// plays.
    pub next_frame: Option<Instant<PageLoad>>,
}

impl Painted {
    /// The target of the link under `at`, `None` off every link
    /// (`MURMURE-899`).
    pub fn link_under(&self, at: ambre_core::Point<Px<View>>) -> Option<&ambre_core::LinkUrl> {
        let (x, y) = (surface_px(at.x).get(), surface_px(at.y).get());
        self.links
            .iter()
            .find(|(b, _)| b.x0 <= x && x < b.x1 && b.y0 <= y && y < b.y1)
            .map(|(_, address)| address)
    }

    /// The index of the row under the height `y`, `None` between rows or
    /// past them.
    pub fn row_at(&self, y: Px<View>) -> Option<Pos<ListRow>> {
        self.rows
            .iter()
            .find(|row| row.bounds.holds(y))
            .map(|row| row.index)
    }
}

/// The day of a message in the reader's zone, as the page names it
/// (`MURMURE-749`).
///
/// `Debug` prints the start alone.
#[derive(Clone, PartialEq, Eq)]
pub struct Day {
    /// The start of the day, in the reader's zone: two messages of one day
    /// share it.
    pub start: Instant<Authored>,
    /// The date the divider writes when the day is neither today nor
    /// yesterday.
    pub written: String,
}

impl std::fmt::Debug for Day {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Day")
            .field("start", &self.start)
            .finish_non_exhaustive()
    }
}

/// The reader's clock and calendar, which the day dividers and the age of a
/// last reply read (`MURMURE-749`, `MURMURE-742`).
#[derive(Clone, Copy)]
pub struct Calendar<'a> {
    /// The wall clock at this paint.
    pub now: Instant<Authored>,
    /// The day of an instant, in the reader's zone.
    pub day_of: &'a dyn Fn(Instant<Authored>) -> Day,
}

impl std::fmt::Debug for Calendar<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Calendar")
            .field("now", &self.now)
            .finish_non_exhaustive()
    }
}

/// What the list paints: the messages, the first unread one, which the
/// unread line sits above (`MURMURE-184`), and the row it rests on.
#[derive(Debug, Clone, Copy)]
pub struct Shown<'a> {
    pub list: &'a MessageList,
    pub unread: Option<Id<Message>>,
    /// The row at the top and its top, `None` to rest on the latest row.
    pub anchor: Option<(Pos<ListRow>, Px<View>)>,
    /// The row that holds the focus, ringed in the accent (`MURMURE-205`).
    pub focus: Option<Pos<ListRow>>,
    /// The message of the link the page followed, marked (`MURMURE-985`).
    pub linked: Option<Pos<ListRow>>,
    /// The selection, and the points of a drag the paint resolves.
    pub selecting: Selecting,
    /// The signed-in member, whose own reactions take the accent.
    pub me: Option<Id<User>>,
    /// The pictures to preview. `None` previews nothing: each file shows
    /// as its chip alone.
    pub pictures: Option<Pictured<'a>>,
    /// The theme, whose chrome colours the decorations of a row share.
    pub theme: Theme,
    /// The reader's calendar. `None` draws no day divider, and a last reply
    /// with no age.
    pub calendar: Option<Calendar<'a>>,
    /// The root of the thread the list holds, at the head of its replies
    /// (`MURMURE-806`). `None` in a channel.
    pub root: Option<&'a crate::message::MessageView>,
}

/// The left edge of the avatars and of the dividers: the mockup's gutter.
pub(crate) const EDGE: Px<View> = SPACE_8;
/// The side of an avatar beside a header (`MURMURE-748`).
pub(super) const AVATAR: Px<View> = Px::<View>::new(36.0);
/// The corner of an avatar beside a header.
pub(super) const AVATAR_CORNER: Px<Surface> = Px::<Surface>::new(10.0);
/// The size of the initials in an avatar beside a header.
pub(super) const AVATAR_FONT: Px<View> = FONT_UI;
/// The left edge of the text of a row: past the avatar and its gap.
pub(crate) const TEXT_LEFT: Px<View> = Px::<View>::new(EDGE.get() + AVATAR.get() + SPACE_5.get());
/// The space of the list above its oldest row.
const LIST_TOP: Px<View> = SPACE_4;
/// The space above a row that opens a group, and below every row.
pub(crate) const ROW_PAD: Px<View> = Px::<View>::new(5.0);
/// The space above a row that joins the group above it.
pub(super) const JOINED_PAD: Px<View> = Px::<View>::new(1.0);
/// The space between a body and what hangs under it: the pills, the thread
/// summary, the call card.
pub(super) const UNDER: Px<View> = Px::<View>::new(5.0);
/// The space above and below the label of a day divider.
pub(super) const DAY_MARGIN: Px<View> = SPACE_5;
/// The space above and below the unread separator.
pub(super) const NEW_MARGIN: Px<View> = SPACE_3;
/// The space between two pills.
pub(crate) const PILL_GAP: Px<View> = Px::<View>::new(5.0);
/// The side of a face in a thread summary.
pub(super) const THREAD_FACE: Px<View> = Px::<View>::new(20.0);
/// The corner of a face in a thread summary.
pub(super) const THREAD_FACE_CORNER: Px<Surface> = Px::<Surface>::new(6.0);
/// The size of the initials of a small face.
pub(super) const FACE_FONT: Px<View> = Px::<View>::new(8.5);
/// The space around the faces of a thread summary.
pub(super) const THREAD_PAD: Px<View> = Px::<View>::new(3.0);
/// The widest a call card grows.
pub(super) const CARD_MAX: Px<View> = Px::<View>::new(520.0);
/// The space inside a call card.
pub(super) const CARD_PAD_X: Px<View> = SPACE_6;
/// The space above and below the content of a call card.
pub(super) const CARD_PAD_Y: Px<View> = SPACE_5;
/// The corner of a call card.
pub(super) const CARD_CORNER: Px<Surface> = Px::<Surface>::new(12.0);
/// The side of the icon of a call card.
pub(super) const CARD_ICON: Px<View> = Px::<View>::new(34.0);
/// The side of a face in a call card.
pub(super) const CARD_FACE: Px<View> = SPACE_12;
/// How far a face in a call card slides over the one before it.
pub(super) const CARD_FACE_OVERLAP: Px<View> = Px::<View>::new(7.0);
/// The size of the initials of a face in a call card.
pub(super) const CARD_FACE_FONT: Px<View> = Px::<View>::new(9.5);
/// The height of the `Join` button of a call card.
pub(super) const JOIN_TALL: Px<View> = Px::<View>::new(30.0);
/// A card narrower than this drops its faces, as the phone mockup does.
pub(super) const CARD_FACES_FROM: Px<View> = Px::<View>::new(420.0);

/// The phone of the mockup's icon set, on a 24 px box.
pub(super) const PHONE_PATH: &str =
    "M5 4h4l2 5-2.5 1.5a11 11 0 0 0 5 5L15 13l5 2v4a2 2 0 0 1-2 2A16 16 0 0 1 3 6a2 2 0 0 1 2-2";

/// What a row draws above its header: a day divider, the unread separator,
/// or both.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Above {
    /// The label of the day divider, `None` inside a day (`MURMURE-749`).
    pub(super) day: Option<String>,
    /// The unread separator: the first unread message follows
    /// (`MURMURE-184`).
    pub(super) unread: Unread,
    /// The space above the row: the padding of the list above its oldest
    /// row, nothing above any other.
    pub(super) lead: Px<View>,
    /// The root of a thread over its first reply, whose divider then counts
    /// the replies (`MURMURE-806`, `MURMURE-807`).
    pub(super) root: Option<Box<RowWords>>,
}

impl Above {
    /// Nothing above the row: no divider, no separator, no lead.
    pub(super) fn plain() -> Self {
        Self {
            day: None,
            unread: Unread::No,
            lead: Px::<View>::ZERO,
            root: None,
        }
    }
}

ambre_core::define_flag! {
    /// Whether the unread separator stands above a row.
    pub(super) enum Unread {
        /// It does not.
        No,
        /// The first unread message follows.
        Above,
    }
}

/// Paint `shown` from its anchor, in a viewport of `size`.
///
/// `name_of` names a member, and `time_of` writes a time in the reader's
/// language and zone (`MURMURE-418`).
pub fn paint_list<S: DrawSurface>(
    pen: Pen<'_, S>,
    shown: Shown<'_>,
    size: Size<Px<View>>,
    name_of: &dyn Fn(Id<User>) -> Option<ambre_core::Validated<ambre_core::DisplayName>>,
    time_of: &dyn Fn(Instant<Authored>) -> String,
) -> Painted {
    let Pen {
        surface,
        font_cx,
        cache,
        palette,
    } = pen;
    let inks = Inks::of(shown.theme);
    let (width, height) = (size.width, size.height);
    let backdrop = view_rect(Px::<View>::ZERO, Px::<View>::ZERO, width, height);
    surface.fill_rect(backdrop, palette.content_bg);
    let rows = shown.list.rows();
    let text_width = text_column(width);
    let days = shown.calendar.map(Days::of);
    let pics = shown.pictures;
    // The root of a thread heads its replies, and the divider under it
    // counts them in place of the day (`MURMURE-806`, `MURMURE-807`).
    let listed = rows.iter().filter(|row| row.message().is_some()).fold(
        ambre_core::Count::<crate::message::Replies>::ZERO,
        |n, _| n.incremented(),
    );
    let root = shown
        .root
        .map(|root| crate::ui::list::root_words(root, listed, name_of, time_of));
    let mut words: HashMap<Pos<ListRow>, (RowWords, Above)> = HashMap::new();
    let reached = window(rows.len(), height, shown.anchor, |i| {
        let Some(row) = rows.get(i) else {
            return Px::<View>::ZERO;
        };
        let unread = if shown.unread.is_some() && shown.unread == row.message().map(|m| m.id) {
            Unread::Above
        } else {
            Unread::No
        };
        let day = days
            .as_ref()
            .zip(row.message())
            .and_then(|(days, message)| {
                let previous = i.prev().and_then(|p| rows.get(p)).and_then(|r| r.message());
                days.divider(message.ts, previous.map(|m| m.ts))
            });
        let first = i == Pos::<ListRow>::ZERO;
        let lead = if first { LIST_TOP } else { Px::<View>::ZERO };
        let (root, day) = match (&root, first) {
            (Some((words, count)), true) => (Some(Box::new(words.clone())), Some(count.clone())),
            _ => (None, day),
        };
        let above = Above {
            day,
            unread,
            lead,
            root,
        };
        let row = row.words(name_of, time_of);
        let placed = place(font_cx, cache, &row, &above, Px::<View>::ZERO, width, pics);
        words.insert(i, (row, above));
        placed.bottom
    });
    // The rows the paint draws and hit-tests.
    let laid: Vec<LaidRow> = reached
        .rows
        .iter()
        .map(|&(index, top, tall)| LaidRow { index, top, tall })
        .collect();
    let selecting = shown.selecting;
    let active = selecting != Selecting::default();
    let keys = if active {
        shown.list.keys()
    } else {
        IdxVec::<ListRow, _>::new()
    };
    let mut selection = selecting.selection;
    let hit = Hit {
        rows: &laid,
        words: &words,
        width,
        pics,
    };
    if let Some(at) = selecting.press {
        selection = hit
            .spot(font_cx, cache, &keys, at)
            .map(|spot| TextSelection {
                anchor: spot,
                focus: spot,
            });
    }
    if let (Some(at), Some(selection)) = (selecting.drag, selection.as_mut())
        && let Some(spot) = hit.spot(font_cx, cache, &keys, at)
    {
        selection.focus = spot;
    }
    let link = selecting.click.and_then(|at| hit.link(font_cx, cache, at));
    let links = hit.links(font_cx, cache);
    let chip = selecting.click.and_then(|at| hit.chip(font_cx, cache, at));
    let file = selecting.click.and_then(|at| hit.file(font_cx, cache, at));
    let join = selecting
        .click
        .and_then(|at| hit.join(font_cx, cache, at, shown.me));
    let thread = selecting
        .click
        .and_then(|at| hit.thread(font_cx, cache, at, shown.me, days.as_ref()));
    let mut played = Played::default();
    let mut line_shown = OnScreen::Hidden;
    let mut focus = None;
    let mut placed_rows = Vec::with_capacity(laid.len());
    for &LaidRow {
        index: i,
        top,
        tall,
    } in &laid
    {
        let Some((row, above)) = words.get(&i) else {
            continue;
        };
        let placed = place(font_cx, cache, row, above, top, width, pics);
        placed_rows.push(PaintedRow {
            index: i,
            bounds: RowBounds {
                top,
                bottom: top + tall,
            },
            body: placed.body,
        });
        if let (Some(words), Some(at)) = (&above.root, placed.root) {
            let pen = Pen {
                surface,
                font_cx,
                cache,
                palette,
            };
            paint_root(pen, words, at, width, pics, &mut played, &inks);
        }
        let band = selection
            .zip(keys.get(i))
            .and_then(|(s, &key)| s.range_in(&keys, key, Len::<Byte>::of(row.body.len())));
        if row.call.is_none() {
            draw_body_grounds(
                Pen {
                    surface,
                    font_cx,
                    cache,
                    palette,
                },
                row,
                placed.body,
                text_width,
                &inks,
                band.map(|band| (band, selection_tint(palette.selection))),
            );
        }
        if placed.unread.is_some() {
            line_shown = OnScreen::Shown;
        }
        let pen = Pen {
            surface,
            font_cx,
            cache,
            palette,
        };
        if shown.linked == Some(i) {
            // Behind the message alone: a day or an unread line over it stays
            // out of the mark.
            let from = placed.header.unwrap_or(placed.body) - SPACE_2;
            let ground = view_rect(Px::<View>::ZERO, from, width, top + tall);
            pen.surface.fill_rect(ground, inks.accent_soft);
            let bar = view_rect(Px::<View>::ZERO, from, LINK_BAR, top + tall);
            pen.surface.fill_rect(bar, inks.accent);
        }
        draw_row(
            pen,
            row,
            above,
            &placed,
            width,
            shown.me,
            pics,
            &mut played,
            &inks,
            days.as_ref(),
        );
        if shown.focus == Some(i) {
            let ring = view_rect(SPACE_2, top, width - SPACE_2, top + tall);
            surface.stroke_rect(
                ring,
                palette.selection,
                ambre_core::Px::<ambre_core::Surface>::new(2.0),
            );
            focus = Some(RowBounds {
                top,
                bottom: top + tall,
            });
        }
    }
    // A thread with no reply listed yet shows its root alone.
    if let (Some((words, _)), true) = (&root, laid.is_empty()) {
        let pen = Pen {
            surface,
            font_cx,
            cache,
            palette,
        };
        paint_root(pen, words, LIST_TOP, width, pics, &mut played, &inks);
    }
    Painted {
        laid_out: Len::<ListRow>::of(words.len()),
        latest_shown: reached.latest,
        oldest_shown: reached.oldest,
        line_shown,
        rest: reached.anchor,
        top: reached.rows.first().map(|&(i, top, _)| (i, top)),
        bottom: reached.rows.last().map(|&(i, _, _)| i),
        focus,
        rows: placed_rows,
        selection,
        link,
        links,
        chip,
        file,
        join,
        thread,
        pictures: played.files,
        next_frame: played.next,
    }
}

/// Paint the root of a thread, its top at `top`: its body grounds, then the
/// row as the list draws it (`MURMURE-806`).
fn paint_root<S: DrawSurface>(
    pen: Pen<'_, S>,
    words: &RowWords,
    top: Px<View>,
    width: Px<View>,
    pics: Option<Pictured<'_>>,
    played: &mut Played,
    inks: &Inks,
) {
    let Pen {
        surface,
        font_cx,
        cache,
        palette,
    } = pen;
    let above = Above::plain();
    let placed = place(font_cx, cache, words, &above, top, width, pics);
    if words.call.is_none() {
        let pen = Pen {
            surface: &mut *surface,
            font_cx: &mut *font_cx,
            cache: &mut *cache,
            palette,
        };
        draw_body_grounds(pen, words, placed.body, text_column(width), inks, None);
    }
    let pen = Pen {
        surface,
        font_cx,
        cache,
        palette,
    };
    draw_row(
        pen, words, &above, &placed, width, None, pics, played, inks, None,
    );
}

/// Paint the control that brings the list back to its latest message, at
/// the foot of a viewport of `size` (`MURMURE-505`). Returns the rectangle
/// a press on it hits.
pub fn paint_jump<S: DrawSurface>(
    surface: &mut S,
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    size: Size<Px<View>>,
    palette: &Palette,
) -> Rect {
    let (width, height) = (size.width, size.height);
    let layout = shape(
        font_cx,
        cache,
        ambre_commands::shown(&JUMP_TO_LATEST),
        FONT_UI,
        width.max(Px::<View>::new(1.0)),
        ambre_canvas::Weight::Bold,
    );
    let (wide, tall) = (
        SPACE_8 * 2.0 + text_width(layout),
        SPACE_4 * 2.0 + text_height(layout),
    );
    let x = ((width - wide) / 2.0).max(Px::<View>::ZERO);
    let y = (height - tall - SPACE_8).max(Px::<View>::ZERO);
    let rect = view_rect(x, y, x + wide, y + tall);
    surface.fill_rect(rect, palette.header_bg);
    surface.stroke_rect(
        rect,
        palette.header_border,
        ambre_core::Px::<ambre_core::Surface>::new(1.0),
    );
    draw(
        surface,
        layout,
        ambre_commands::shown(&JUMP_TO_LATEST),
        ambre_core::Point::new(x + SPACE_8, y + SPACE_4),
        palette.selection,
    );
    rect
}

/// Emit every glyph run of `layout`, its top-left at `(x, y)`. `text` is
/// the string `layout` was built from (`PDF-005`).
pub(crate) fn draw<S: DrawSurface>(
    surface: &mut S,
    layout: &Layout<ParleyBrush>,
    text: &str,
    at: ambre_core::Point<Px<View>>,
    color: Color,
) {
    let (x, y) = (at.x.get(), at.y.get());
    let brush = Brush::Solid(color);
    for line in layout.lines() {
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let at = (f64::from(x + run.offset()), f64::from(y + run.baseline()));
            surface.draw_glyphs(
                &run,
                ambre_draw::LayoutText::whole(text),
                &brush,
                Affine::translate(at),
            );
        }
    }
}

/// The look of a row, beside the tests of the painter.
#[cfg(test)]
#[path = "painter_look_tests.rs"]
mod look_tests;
/// The unit tests of this module.
#[cfg(test)]
#[path = "painter_tests.rs"]
pub(crate) mod tests;
