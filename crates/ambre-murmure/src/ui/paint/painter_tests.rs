use crate::message::{Mention, MentionTarget, StyleMark, TextStyle, ThreadHead};
use ambre_bus::Char;
use ambre_canvas::fonts::font_context_from_bytes;
use ambre_canvas::theme::LIGHT;
use ambre_core::id::{Document, Segment};
use ambre_draw::testing::{DrawOp, RecordingSurface};

use super::super::ink::Inks;
use super::super::ink::selection_tint;
use super::super::row::body;
use super::*;
use crate::ui::list::tests::message;
use crate::ui::list::{ListRow, MessageList, OnScreen};
use crate::ui::look;
use crate::ui::pictures::Pictures;
use crate::ui::select::{Selecting, Spot};
use ambre_bus::{Authored, Instant, PageLoad};
use ambre_bus::{ContentHash, Emoji};
use ambre_canvas::TextCache;
use ambre_canvas::Theme;
use ambre_canvas::theme::{FONT_BODY, SPACE_2, SPACE_8};
use ambre_core::Validated;
use ambre_core::id::{Id, Message, User};
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Byte, Px, Size, View};
use ambre_core::{Ms, TimeSpan};
use ambre_draw::{Color, FontContext, Rect};

/// The point of the list at `(x, y)`.
fn view_at((x, y): (f32, f32)) -> ambre_core::Point<Px<View>> {
    ambre_core::Point::new(Px::<View>::new(x), Px::<View>::new(y))
}

/// The faces the page ships, read from the application's font folder.
pub(crate) fn fonts() -> FontContext {
    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");
    // The code face too, as the app ships it, so code shapes in it.
    let faces = [
        "NotoSans-Regular.ttf",
        "NotoSans-Bold.ttf",
        "DejaVuSansMono.ttf",
    ]
    .iter()
    .map(|file| std::fs::read(format!("{DIR}{file}")).expect("a shipped face"))
    .map(ambre_core::Payload::<ambre_core::FontBytes>::new);
    font_context_from_bytes(faces)
}

fn paint(list: &MessageList, height: f32) -> (RecordingSurface, Painted) {
    paint_above(list, None, height)
}

fn paint_above(
    list: &MessageList,
    unread: Option<Id<Message>>,
    height: f32,
) -> (RecordingSurface, Painted) {
    paint_from(
        Shown {
            list,
            unread,
            anchor: None,
            focus: None,
            linked: None,
            selecting: Selecting::default(),
            me: None,
            pictures: None,
            theme: Theme::Light,
            calendar: None,
            root: None,
        },
        height,
    )
}

fn paint_from(shown: Shown<'_>, height: f32) -> (RecordingSurface, Painted) {
    let (mut surface, mut font_cx) = (RecordingSurface::new(), fonts());
    let mut cache = TextCache::new();
    let painted = paint_list(
        Pen {
            surface: &mut surface,
            font_cx: &mut font_cx,
            cache: &mut cache,
            palette: &LIGHT,
        },
        shown,
        Size::new(Px::<View>::new(400.0), Px::<View>::new(height)),
        &|_| ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").ok(),
        &|_| "t".to_owned(),
    );
    (surface, painted)
}

/// Each glyph run of `color`, as its top and its glyph count, top first.
/// The chrome inks of the light theme, which the decorations of a row
/// take.
fn inks() -> Inks {
    Inks::of(Theme::Light)
}

fn runs(surface: &RecordingSurface, color: Color) -> Vec<(f64, usize)> {
    let mut runs: Vec<(f64, usize)> = surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Glyphs {
                glyph_count,
                color: Some(c),
                transform,
            } if *c == color => Some((transform.translation().y, glyph_count.get() as usize)),
            _ => None,
        })
        .collect();
    runs.sort_by(|a, b| a.0.total_cmp(&b.0));
    runs
}

/// The control back to the latest message paints its words in the
/// accent, inside the rectangle it answers, at the foot of the viewport
/// (`MURMURE-505`).
#[test]
fn the_jump_control_paints_its_words_inside_what_it_answers() {
    let (mut surface, mut font_cx) = (RecordingSurface::new(), fonts());
    let mut cache = TextCache::new();
    let rect = paint_jump(
        &mut surface,
        &mut font_cx,
        &mut cache,
        Size::new(Px::<View>::new(400.0), Px::<View>::new(300.0)),
        &LIGHT,
    );
    assert!(
        rect.x0 > 0.0 && rect.x1 < 400.0 && rect.y1 < 300.0,
        "{rect:?}"
    );
    assert!(rect.y0 > 150.0, "at the foot of the viewport: {rect:?}");
    let words = runs(&surface, LIGHT.selection);
    assert!(!words.is_empty());
    assert!(words.iter().all(|&(y, _)| y > rect.y0 && y < rect.y1));
    assert_eq!(surface.fill_colors().first(), Some(&LIGHT.header_bg));
}

/// The focused row is ringed in the accent, around its own words, and a
/// focus off screen paints no ring (`MURMURE-205`).
#[test]
fn the_focused_row_is_ringed_and_one_off_screen_is_not() {
    let ada = Id::<User>::mint();
    let mut list = MessageList::default();
    let messages = (0..100)
        .map(|i| message(ada, Instant::<Authored>::new(i * 600_000), "hello"))
        .collect();
    list.absorb(Id::<Segment>::mint(), messages);
    let focused = |focus| Shown {
        list: &list,
        unread: None,
        anchor: None,
        focus: Some(focus),
        linked: None,
        selecting: Selecting::default(),
        me: None,
        pictures: None,
        theme: Theme::Light,
        calendar: None,
        root: None,
    };
    let (surface, painted) = paint_from(focused(Pos::<ListRow>::new(98)), 300.0);
    let rings: Vec<Rect> = surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::StrokeRect { rect, color, .. } if *color == LIGHT.selection => Some(*rect),
            _ => None,
        })
        .collect();
    let [ring] = rings.as_slice() else {
        panic!("one ring: {rings:?}");
    };
    let RowBounds { top, bottom } = painted.focus.expect("the focused row is on screen");
    assert_eq!(
        (ring.y0, ring.y1),
        (surface_px(top).get(), surface_px(bottom).get())
    );
    assert!(top >= Px::<View>::ZERO && bottom <= Px::<View>::new(300.0) && bottom > top);
    assert_eq!(
        painted.bottom,
        Some(Pos::<ListRow>::new(99)),
        "the latest row is the last one"
    );
    let body = runs(&surface, LIGHT.cell_text);
    assert!(body.iter().any(|&(y, _)| y > ring.y0 && y < ring.y1));
    let (surface, painted) = paint_from(focused(Pos::<ListRow>::new(3)), 300.0);
    assert_eq!(painted.focus, None);
    assert!(
        !surface
            .ops()
            .iter()
            .any(|op| matches!(op, DrawOp::StrokeRect { color, .. } if *color == LIGHT.selection))
    );
}

/// Ten thousand messages lay out only the rows of one viewport, and the
/// latest of them is on screen (`MURMURE-187`, `MURMURE-188`).
#[test]
fn ten_thousand_messages_lay_out_only_one_viewport() {
    let ada = Id::<User>::mint();
    let mut list = MessageList::default();
    let messages = (0..10_000)
        .map(|i| message(ada, Instant::<Authored>::new(i), "hello"))
        .collect();
    list.absorb(Id::<Segment>::mint(), messages);
    let (surface, painted) = paint(&list, 200.0);
    assert_eq!(painted.latest_shown, OnScreen::Shown);
    assert!(
        painted.laid_out.get() > 1 && painted.laid_out.get() < 20,
        "{painted:?}"
    );
    assert_eq!(surface.fill_colors().first(), Some(&LIGHT.content_bg));
}

/// A list resting on a row paints from that row and says so, and one
/// at the top shows its oldest row (`MURMURE-190`, `MURMURE-191`).
#[test]
fn a_list_resting_on_a_row_paints_from_it() {
    let ada = Id::<User>::mint();
    let mut list = MessageList::default();
    let messages = (0..100)
        .map(|i| message(ada, Instant::<Authored>::new(i), "hello"))
        .collect();
    list.absorb(Id::<Segment>::mint(), messages);
    let at = |anchor| Shown {
        list: &list,
        unread: None,
        anchor: Some(anchor),
        focus: None,
        linked: None,
        selecting: Selecting::default(),
        me: None,
        pictures: None,
        theme: Theme::Light,
        calendar: None,
        root: None,
    };
    let (_, painted) = paint_from(at((Pos::<ListRow>::new(10), Px::<View>::ZERO)), 200.0);
    assert_eq!(
        painted.rest,
        Some((Pos::<ListRow>::new(10), Px::<View>::ZERO))
    );
    let shown = |painted: &Painted| (painted.oldest_shown, painted.latest_shown);
    assert_eq!(shown(&painted), (OnScreen::Hidden, OnScreen::Hidden));
    assert!(painted.laid_out.get() < 20, "{painted:?}");
    let (_, top) = paint_from(at((Pos::<ListRow>::ZERO, Px::<View>::ZERO)), 200.0);
    assert_eq!(shown(&top), (OnScreen::Shown, OnScreen::Hidden));
    let (_, bottom) = paint(&list, 200.0);
    assert_eq!(bottom.rest, None);
    assert_eq!(shown(&bottom), (OnScreen::Hidden, OnScreen::Shown));
}

/// The rows paint top to bottom in the order of the list, under one
/// header for the group (`MURMURE-182`, `MURMURE-183`).
#[test]
fn the_rows_paint_top_to_bottom_under_one_header() {
    let ada = Id::<User>::mint();
    let mut list = MessageList::default();
    let bodies = ["a", "abcd", "abcdefgh"];
    let messages = bodies
        .iter()
        .map(|b| message(ada, Instant::<Authored>::new(0), b))
        .collect();
    list.absorb(Id::<Segment>::mint(), messages);
    let (surface, painted) = paint(&list, 600.0);
    assert_eq!(painted.laid_out.get(), 3);
    let counts: Vec<usize> = runs(&surface, LIGHT.cell_text)
        .iter()
        .map(|r| r.1)
        .collect();
    assert_eq!(counts, [3, 1, 4, 8]);
    assert_eq!(runs(&surface, inks().faint).len(), 1, "one time");
}

/// A deleted body paints muted, and a reply count in the accent
/// (`MURMURE-185`).
#[test]
fn a_deleted_body_paints_muted_and_a_reply_count_in_the_accent() {
    let mut gone = message(Id::<User>::mint(), Instant::<Authored>::new(0), "");
    gone.deleted = crate::message::Deletion::Deleted;
    gone.thread = Some(ThreadHead {
        document: Id::<Document>::mint(),
        replies: ambre_core::Count::<crate::message::Replies>::new(2),
        last_replier: None,
        repliers: Vec::new(),
        last_reply: None,
    });
    let mut list = MessageList::default();
    list.absorb(Id::<Segment>::mint(), vec![gone]);
    let (surface, _) = paint(&list, 600.0);
    let author: usize = runs(&surface, LIGHT.cell_text).iter().map(|r| r.1).sum();
    assert_eq!(author, 3);
    let muted: usize = runs(&surface, LIGHT.header_text).iter().map(|r| r.1).sum();
    assert_eq!(
        muted,
        ambre_commands::shown(&crate::ui::list::DELETED)
            .chars()
            .count()
    );
    assert!(!runs(&surface, inks().accent).is_empty());
}

/// The reactions of a message paint as one pill each under its body,
/// the most chosen first, the member's own in the accent. The row grows
/// to hold them. A click on a pill names it; a deleted message shows
/// none (`MURMURE-751`).
#[test]
fn the_reactions_paint_as_chips_under_the_body() {
    use crate::message::Reaction;
    let (me, ada) = (Id::<User>::mint(), Id::<User>::mint());
    let mut reacted = message(ada, Instant::<Authored>::new(0), "hello");
    reacted.reactions = vec![
        Reaction {
            emoji: ambre_bus::Emoji::from("\u{1F44D}"),
            users: vec![ada],
        },
        Reaction {
            emoji: ambre_bus::Emoji::from("\u{1F389}"),
            users: vec![ada, me],
        },
    ];
    let mut list = MessageList::default();
    list.absorb(Id::<Segment>::mint(), vec![reacted.clone()]);
    let mut bare = MessageList::default();
    bare.absorb(
        Id::<Segment>::mint(),
        vec![message(ada, Instant::<Authored>::new(0), "hello")],
    );
    let tall = |painted: &Painted| painted.rows[0].bounds.bottom - painted.rows[0].bounds.top;
    let (_, plain) = paint(&bare, 600.0);

    let (_, at) = paint(&list, 600.0);
    let bottom = at.rows[0].bounds.bottom.get();
    let click = (TEXT_LEFT.get() + 2.0, bottom - ROW_PAD.get() - 2.0);
    let selecting = Selecting {
        click: Some(view_at(click)),
        ..Selecting::default()
    };
    let shown = Shown {
        list: &list,
        unread: None,
        anchor: None,
        focus: None,
        linked: None,
        selecting,
        me: Some(me),
        pictures: None,
        theme: Theme::Light,
        calendar: None,
        root: None,
    };
    let (surface, painted) = paint_from(shown, 600.0);
    assert!(tall(&painted) > tall(&plain), "the chips take room");
    assert_eq!(
        painted.chip,
        Some((Pos::<ListRow>::ZERO, Emoji::from("\u{1F389}"))),
        "the pill two members chose comes first"
    );
    let borders = |color: Color| -> Vec<Rect> {
        surface
            .ops()
            .iter()
            .filter_map(|op| match op {
                DrawOp::StrokePath {
                    bounds,
                    color: Some(c),
                    ..
                } if *c == color => Some(*bounds),
                _ => None,
            })
            .collect()
    };
    let theirs = borders(inks().line);
    let mine = borders(inks().accent);
    let ([theirs], [mine]) = (theirs.as_slice(), mine.as_slice()) else {
        panic!("one pill each: {theirs:?} {mine:?}");
    };
    assert!(mine.x1 < theirs.x0, "left to right, the most chosen first");
    assert_eq!(theirs.y0, mine.y0, "on one line");
    assert!(mine.y1 <= f64::from(bottom));
    let label: usize = runs(&surface, inks().accent).iter().map(|r| r.1).sum();
    assert!(label > 0, "the member's own pill writes in the accent");

    reacted.deleted = crate::message::Deletion::Deleted;
    let mut gone = MessageList::default();
    gone.absorb(Id::<Segment>::mint(), vec![reacted]);
    let (surface, _) = paint(&gone, 600.0);
    let chips = surface
        .ops()
        .iter()
        .filter(|op| matches!(op, DrawOp::StrokePath { .. }))
        .count();
    assert_eq!(chips, 0, "a deleted message shows no pill");
}

/// The files of a message paint as one chip each under its body, in the
/// ink of a link. A click on one names its file.
#[test]
fn the_files_paint_as_chips_a_click_names() {
    use crate::message::Attachment;
    use ambre_bus::{ContentHash, MediaType, Octets};
    use ambre_core::Count;
    let ada = Id::<User>::mint();
    let file = Attachment {
        media_ref: Validated::<ContentHash>::parse("0".repeat(64)).expect("an address"),
        name: "a.png".to_owned(),
        media_type: MediaType::new("image/png".to_owned()),
        size: Count::<Octets>::new(2048),
    };
    let mut carrying = message(ada, Instant::<Authored>::new(0), "hello");
    carrying.attachments = vec![file.clone()];
    let mut list = MessageList::default();
    list.absorb(Id::<Segment>::mint(), vec![carrying]);
    let mut bare = MessageList::default();
    bare.absorb(
        Id::<Segment>::mint(),
        vec![message(ada, Instant::<Authored>::new(0), "hello")],
    );
    let tall = |painted: &Painted| painted.rows[0].bounds.bottom - painted.rows[0].bounds.top;
    let (_, plain) = paint(&bare, 600.0);
    let (_, at) = paint(&list, 600.0);
    assert!(tall(&at) > tall(&plain), "the chip takes room");

    let bottom = at.rows[0].bounds.bottom.get();
    let selecting = Selecting {
        click: Some(view_at((
            TEXT_LEFT.get() + 2.0,
            bottom - ROW_PAD.get() - 2.0,
        ))),
        ..Selecting::default()
    };
    let shown = Shown {
        list: &list,
        unread: None,
        anchor: None,
        focus: None,
        linked: None,
        selecting,
        me: None,
        pictures: None,
        theme: Theme::Light,
        calendar: None,
        root: None,
    };
    let (surface, painted) = paint_from(shown, 600.0);
    assert_eq!(painted.file, Some(file));
    assert_eq!(painted.chip, None);
    assert!(!runs(&surface, LIGHT.selection).is_empty(), "link ink");
}

/// An image previews in a box of its own above its chip. Before it lands
/// the box is empty, and the row keeps its height when it does. A paint
/// draws the frame its clock reaches and names the next, so only a
/// preview painted plays (`MURMURE-131`). Under reduced motion none is
/// due.
#[test]
fn an_image_previews_in_a_box_that_keeps_its_height_and_plays() {
    use crate::message::{Attachment, Picture, PictureFrame};
    use ambre_bus::{MediaType, Octets};
    use ambre_core::Count;
    let ada = Id::<User>::mint();
    let file = Attachment {
        media_ref: Validated::<ContentHash>::parse("a".repeat(64)).expect("an address"),
        name: "a.gif".to_owned(),
        media_type: MediaType::new("image/gif".to_owned()),
        size: Count::<Octets>::new(2048),
    };
    let mut carrying = message(ada, Instant::<Authored>::new(0), "hello");
    carrying.attachments = vec![file.clone()];
    let mut list = MessageList::default();
    list.absorb(Id::<Segment>::mint(), vec![carrying]);
    let mut shelf = Pictures::default();
    let faces = crate::ui::faces::Faces::default();
    let at = |shelf: &Pictures, now, motion| {
        let shown = Shown {
            list: &list,
            unread: None,
            anchor: None,
            focus: None,
            linked: None,
            selecting: Selecting::default(),
            me: None,
            pictures: Some(Pictured {
                shelf,
                faces: &faces,
                now,
                motion,
            }),
            theme: Theme::Light,
            calendar: None,
            root: None,
        };
        paint_from(shown, 600.0)
    };
    let images = |surface: &RecordingSurface| {
        surface
            .ops()
            .iter()
            .filter(|op| matches!(op, DrawOp::DrawImage { .. }))
            .count()
    };
    let tall = |painted: &Painted| painted.rows[0].bounds.bottom - painted.rows[0].bounds.top;
    let (_, chip_only) = paint(&list, 600.0);
    let (surface, waiting) = at(
        &shelf,
        Instant::<PageLoad>::new(0.0),
        crate::ui::pictures::Motion::Full,
    );
    assert_eq!(waiting.pictures, vec![file.media_ref.clone()]);
    assert_eq!(images(&surface), 0, "not decoded yet");
    assert!(tall(&waiting) >= tall(&chip_only) + PREVIEW_TALL);

    shelf.begin_paint(crate::Region::Channel);
    assert!(shelf.want(&file.media_ref));
    let frame = |delay| PictureFrame {
        pixels: vec![0; 2 * 4].into(),
        delay,
    };
    let gif = Picture {
        size: ambre_core::Size::new(Px::new(2), Px::new(1)),
        frames: vec![
            frame(TimeSpan::<Ms>::new(100)),
            frame(TimeSpan::<Ms>::new(100)),
        ],
    };
    assert!(shelf.land(file.media_ref.clone(), Some(gif)));
    let (surface, playing) = at(
        &shelf,
        Instant::<PageLoad>::new(30.0),
        crate::ui::pictures::Motion::Full,
    );
    assert_eq!(images(&surface), 1);
    assert_eq!(tall(&playing), tall(&waiting), "the row keeps its height");
    assert_eq!(playing.next_frame, Some(Instant::<PageLoad>::new(100.0)));
    let (surface, still) = at(
        &shelf,
        Instant::<PageLoad>::new(30.0),
        crate::ui::pictures::Motion::Reduced,
    );
    assert_eq!((images(&surface), still.next_frame), (1, None));
}

/// The colour emoji face is fetched the first time a painted row holds
/// an emoji, in its body or on a chip. A list with none fetches nothing
/// (`MURMURE-138`). The count is a host hook of the cache.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_emoji_face_is_asked_for_on_first_use_only() {
    let requested = |list: &MessageList| {
        let (mut surface, mut font_cx) = (RecordingSurface::new(), fonts());
        let mut cache = TextCache::new();
        let shown = Shown {
            list,
            unread: None,
            anchor: None,
            focus: None,
            linked: None,
            selecting: Selecting::default(),
            me: None,
            pictures: None,
            theme: Theme::Light,
            calendar: None,
            root: None,
        };
        let palette = &LIGHT;
        paint_list(
            Pen {
                surface: &mut surface,
                font_cx: &mut font_cx,
                cache: &mut cache,
                palette,
            },
            shown,
            Size::new(Px::<View>::new(400.0), Px::<View>::new(600.0)),
            &|_| ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").ok(),
            &|_| "t".to_owned(),
        );
        cache.lazy_fonts_requested().get()
    };
    let ada = Id::<User>::mint();
    let mut plain = MessageList::default();
    plain.absorb(
        Id::<Segment>::mint(),
        vec![message(ada, Instant::<Authored>::new(0), "no picture here")],
    );
    assert_eq!(requested(&plain), 0, "nothing fetched at start");
    let mut said = MessageList::default();
    said.absorb(
        Id::<Segment>::mint(),
        vec![message(
            ada,
            Instant::<Authored>::new(0),
            "ship it \u{1F680}",
        )],
    );
    assert_eq!(requested(&said), 1);
    let mut reacted = message(ada, Instant::<Authored>::new(0), "ship it");
    reacted.reactions = vec![crate::message::Reaction {
        emoji: ambre_bus::Emoji::from("\u{1F389}"),
        users: vec![ada],
    }];
    let mut chipped = MessageList::default();
    chipped.absorb(Id::<Segment>::mint(), vec![reacted]);
    assert_eq!(requested(&chipped), 1, "a chip asks for it too");
}

/// A sent body draws its marks: bold shapes heavier, code sits on its
/// tint, a link takes the accent over a rule (`MURMURE-565`). A renamed
/// mention before them does not shift them.
#[test]
fn a_sent_body_draws_each_of_its_marks() {
    let mut sent = message(
        Id::<User>::mint(),
        Instant::<Authored>::new(0),
        "@bo hi bold c d",
    );
    sent.mentions = vec![Mention {
        target: MentionTarget::User(Id::<User>::mint()),
        range: Span::<Char>::from_usize_range(0..3),
    }];
    let mark = |style, range| StyleMark { style, range };
    sent.styles = vec![
        mark(
            TextStyle::Link("https://ambre.dev".into()),
            Span::<Char>::from_usize_range(14..15),
        ),
        mark(TextStyle::Bold, Span::<Char>::from_usize_range(7..11)),
        mark(TextStyle::Code, Span::<Char>::from_usize_range(12..13)),
    ];
    let mut list = MessageList::default();
    list.absorb(Id::<Segment>::mint(), vec![sent]);
    let rows = list.rows();
    let first = rows.iter().next().expect("one row");
    let row = first.words(
        |_| ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").ok(),
        |_| "t".to_owned(),
    );
    assert_eq!(row.body, "@Ada hi bold c d");
    let mut marks: Vec<(usize, usize)> = row
        .marks
        .iter()
        .map(|m| (m.bytes.start.to_usize(), m.bytes.end.to_usize()))
        .collect();
    marks.sort_unstable();
    assert_eq!(marks, [(8, 12), (13, 14), (15, 16)]);
    let (mut font_cx, mut cache) = (fonts(), TextCache::new());
    let plain = shape(
        &mut font_cx,
        &mut cache,
        &row.body,
        FONT_BODY,
        Px::<View>::new(384.0),
        ambre_canvas::Weight::Regular,
    )
    .width();
    assert!(body(&mut font_cx, &mut cache, &row, Px::<View>::new(384.0)).width() > plain);

    let (surface, _) = paint(&list, 600.0);
    let ops = surface.ops();
    let fill = |want: Color| {
        ops.iter().position(
            |op| matches!(op, DrawOp::FillRect { color, rect } if *color == want && rect.height() < 3.0),
        )
    };
    // Inline code sits on a chip framed by the line (`MURMURE-744`).
    let tint = ops
        .iter()
        .position(|op| matches!(op, DrawOp::StrokePath { color: Some(c), .. } if *c == inks().line))
        .expect("the code chip");
    let first_glyph = ops
        .iter()
        .position(|op| matches!(op, DrawOp::Glyphs { .. }))
        .expect("the words");
    assert!(tint < first_glyph, "the tint lies under the words");
    let link: usize = runs(&surface, LIGHT.selection).iter().map(|r| r.1).sum();
    assert_eq!(link, 1, "only the link takes the accent");
    assert!(fill(LIGHT.selection).is_some(), "the link has its rule");
}

/// A sent strikethrough draws one rule through its words, in their ink
/// (`MURMURE-565`, `MURMURE-867`).
#[test]
fn a_sent_strikethrough_draws_a_rule_through_its_words() {
    let rules = |styles: Vec<StyleMark>| {
        let mut sent = message(Id::<User>::mint(), Instant::<Authored>::new(0), "not this");
        sent.styles = styles;
        let mut list = MessageList::default();
        list.absorb(Id::<Segment>::mint(), vec![sent]);
        let (surface, _) = paint(&list, 600.0);
        surface
            .ops()
            .iter()
            .filter(|op| matches!(op, DrawOp::FillRect { rect, .. } if rect.height() < 3.0))
            .count()
    };
    let struck = StyleMark {
        style: TextStyle::Strike,
        range: Span::<Char>::from_usize_range(4..8),
    };
    assert_eq!(rules(vec![struck]), rules(Vec::new()) + 1);
}

/// A sent quote draws one rule in the margin, and a list one dot per
/// item, in the muted ink (`MURMURE-565`). A code block draws its tint
/// and no margin mark.
#[test]
fn a_sent_block_draws_its_margin_marks() {
    let margin = |body: &str, styles: Vec<StyleMark>| {
        let mut sent = message(Id::<User>::mint(), Instant::<Authored>::new(0), body);
        sent.styles = styles;
        let mut list = MessageList::default();
        list.absorb(Id::<Segment>::mint(), vec![sent]);
        let (surface, _) = paint(&list, 600.0);
        let indent = surface_px(TEXT_LEFT).get() + f64::from(look::BLOCK_INDENT.get());
        let marks = surface.count(|op| {
            matches!(op, DrawOp::FillRect { color, rect }
                if *color == LIGHT.header_text
                    && rect.x0 >= surface_px(TEXT_LEFT).get() && rect.x1 <= indent)
        });
        let tints = surface
            .count(|op| matches!(op, DrawOp::FillRect { color, .. } if *color == inks().sunken));
        (marks.get(), tints.get())
    };
    let mark = |style, range| StyleMark { style, range };
    let blocks = vec![
        mark(TextStyle::Quote, Span::<Char>::from_usize_range(0..5)),
        mark(TextStyle::List, Span::<Char>::from_usize_range(5..12)),
    ];
    assert_eq!(margin("said\none\ntwo", blocks), (3, 0), "a rule, two dots");
    let code = vec![mark(
        TextStyle::CodeBlock,
        Span::<Char>::from_usize_range(0..4),
    )];
    assert_eq!(margin("fn a", code), (0, 1), "a tint, no margin mark");
}

/// A quote and a list draw each of their lines past their margin mark,
/// a wrapped one too. The line after the block starts at the body's edge
/// again (`MURMURE-570`).
#[test]
fn a_sent_block_draws_its_lines_past_its_margin_mark() {
    let long = "word ".repeat(30);
    for style in [TextStyle::Quote, TextStyle::List] {
        let mut sent = message(
            Id::<User>::mint(),
            Instant::<Authored>::new(0),
            &format!("{long}\nplain"),
        );
        sent.styles = vec![StyleMark {
            style,
            range: Span::<Char>::from_usize_range(0..long.len() + 1),
        }];
        let mut list = MessageList::default();
        list.absorb(Id::<Segment>::mint(), vec![sent]);
        let (surface, _) = paint(&list, 600.0);
        let mut lines: Vec<(f64, f64)> = surface
            .ops()
            .iter()
            .filter_map(|op| match op {
                DrawOp::Glyphs {
                    color: Some(c),
                    transform,
                    ..
                } if *c == LIGHT.cell_text => {
                    let at = transform.translation();
                    Some((at.y, at.x))
                }
                _ => None,
            })
            .collect();
        lines.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The author's name comes first, then the body's lines.
        let [_, block @ .., (_, after)] = lines.as_slice() else {
            panic!("the author and the body, got {lines:?}");
        };
        let edge = surface_px(TEXT_LEFT).get();
        let indent = edge + f64::from(look::BLOCK_INDENT.get());
        assert!(block.len() >= 2, "the block wraps, got {block:?}");
        assert!(
            block.iter().all(|(_, x)| (x - indent).abs() < 0.5),
            "each line of the block starts past its mark, got {block:?}"
        );
        assert!((after - edge).abs() < 0.5, "the next line at the edge");
    }
}

/// The unread line paints in the accent between the read message and
/// the first unread one, and once (`MURMURE-184`).
#[test]
fn the_unread_line_paints_above_the_first_unread_message() {
    let ada = Id::<User>::mint();
    let mut list = MessageList::default();
    let messages: Vec<_> = ["a", "abcd"]
        .iter()
        .map(|b| message(ada, Instant::<Authored>::new(0), b))
        .collect();
    let unread = messages.get(1).map(|m| m.id);
    list.absorb(Id::<Segment>::mint(), messages);
    let (plain, _) = paint(&list, 600.0);
    assert!(runs(&plain, inks().mention).is_empty());

    let (surface, painted) = paint_above(&list, unread, 600.0);
    assert_eq!(painted.laid_out.get(), 2);
    assert_eq!(painted.line_shown, OnScreen::Shown);
    // The separator reads `New` in the mention ink (`MURMURE-750`).
    let line = runs(&surface, inks().mention);
    let [(line_y, glyphs)] = line.as_slice() else {
        panic!("one run of the line, got {line:?}");
    };
    assert_eq!(
        *glyphs,
        ambre_commands::shown(&crate::ui::list::UNREAD_LINE)
            .chars()
            .count()
    );
    let bodies = runs(&surface, LIGHT.cell_text);
    let [_, (read_y, 1), (unread_y, 4)] = bodies.as_slice() else {
        panic!("the author, then both bodies, got {bodies:?}");
    };
    assert!(read_y < line_y && line_y < unread_y);
    let rules = surface
        .fill_colors()
        .iter()
        .filter(|c| **c == inks().mention)
        .count();
    assert_eq!(rules, 1);
}

/// A band paints as one muted row, with no header, and the message
/// after it paints under a header of its own (`MURMURE-218`).
#[test]
fn a_band_paints_as_one_muted_row() {
    let ada = Id::<User>::mint();
    let mut list = MessageList::default();
    let (older, newer) = (Id::<Segment>::mint(), Id::<Segment>::mint());
    list.arrange(vec![older, newer]);
    list.absorb(
        newer,
        vec![message(ada, Instant::<Authored>::new(30), "abcd")],
    );
    let band = crate::ui::list::Band {
        cause: crate::message::Unreadable::Damaged,
        from: Instant::<Authored>::new(10),
        to: Some(Instant::<Authored>::new(30)),
    };
    list.unreadable(older, band);
    let (surface, painted) = paint(&list, 600.0);
    assert_eq!(painted.laid_out.get(), 2);
    let muted = runs(&surface, LIGHT.header_text);
    let body = runs(&surface, LIGHT.cell_text);
    let [(band_y, _), ..] = muted.as_slice() else {
        panic!("the band, got {muted:?}");
    };
    let time = runs(&surface, inks().faint);
    let [(time_y, 1)] = time.as_slice() else {
        panic!("the time of the header, got {time:?}");
    };
    let [(author_y, 3), (body_y, 4)] = body.as_slice() else {
        panic!("the author, then the body, got {body:?}");
    };
    assert!(band_y < author_y && author_y <= time_y && time_y < body_y);
}

/// `MURMURE-425`: a press and a drag resolve into a selection. It runs
/// from the first byte of one row to the end of the next, tinted behind
/// both bodies. A drag below every row ends on the last one.
#[test]
fn a_drag_selects_text_across_rows_behind_their_words() {
    let ada = Id::<User>::mint();
    let mut list = MessageList::default();
    let bodies = ["hello", "brave", "world"];
    let messages = bodies
        .iter()
        .map(|b| message(ada, Instant::<Authored>::new(0), b))
        .collect();
    list.absorb(Id::<Segment>::mint(), messages);
    let keys = list.keys();
    let (_, plain) = paint(&list, 600.0);
    let [one, two, ..] = plain.rows.as_slice() else {
        panic!("three rows: {plain:?}");
    };
    let (first, top, second) = (
        one.bounds.bottom.get(),
        two.bounds.top.get(),
        two.bounds.bottom.get(),
    );
    let drag = |press, drag| Shown {
        list: &list,
        unread: None,
        anchor: None,
        focus: None,
        linked: None,
        selecting: Selecting {
            selection: None,
            press: Some(view_at(press)),
            drag: Some(view_at(drag)),
            click: None,
        },
        me: None,
        pictures: None,
        theme: Theme::Light,
        calendar: None,
        root: None,
    };
    let press = (SPACE_8.get(), first - SPACE_2.get() - 2.0);
    let (surface, painted) = paint_from(drag(press, (399.0, (top + second) / 2.0)), 600.0);
    let selection = painted.selection.expect("a selection");
    assert_eq!(
        selection.anchor,
        Spot {
            row: keys[Pos::<ListRow>::ZERO],
            byte: Pos::<Byte>::ZERO
        }
    );
    assert_eq!(
        selection.focus,
        Spot {
            row: keys[Pos::<ListRow>::new(1)],
            byte: Pos::<Byte>::new(5)
        }
    );
    let tint = selection_tint(LIGHT.selection);
    let tints = surface
        .ops()
        .iter()
        .filter(|op| matches!(op, DrawOp::FillRect { color, .. } if *color == tint))
        .count();
    assert_eq!(tints, 2, "one band behind each body");

    let (_, below) = paint_from(drag(press, (399.0, 599.0)), 600.0);
    let focus = below.selection.expect("a selection").focus;
    assert_eq!(
        focus,
        Spot {
            row: keys[Pos::<ListRow>::new(2)],
            byte: Pos::<Byte>::new(5)
        }
    );
    let (_, none) = paint_from(drag(press, press), 600.0);
    let collapsed = none.selection.expect("a collapsed selection");
    assert_eq!(collapsed.anchor, collapsed.focus);
}

/// An empty list paints its backdrop and shows no latest message.
#[test]
fn an_empty_list_paints_only_its_backdrop() {
    let (surface, painted) = paint(&MessageList::default(), 200.0);
    assert_eq!(
        painted,
        Painted {
            laid_out: Len::<ListRow>::ZERO,
            latest_shown: OnScreen::Hidden,
            oldest_shown: OnScreen::Hidden,
            line_shown: OnScreen::Hidden,
            rest: None,
            links: Vec::new(),
            top: None,
            bottom: None,
            focus: None,
            rows: Vec::new(),
            selection: None,
            link: None,
            chip: None,
            file: None,
            join: None,
            thread: None,
            pictures: Vec::new(),
            next_frame: None,
        }
    );
    assert!(
        surface
            .ops()
            .iter()
            .all(|op| matches!(op, DrawOp::FillRect { .. }))
    );
}

/// A member who set a picture shows it beside their header, in the box of
/// the initials. One with none shows their initials, and no picture is drawn
/// (`PROFILE-003`).
#[test]
fn a_member_with_a_picture_shows_it_in_place_of_the_initials() {
    use ambre_core::{Image, Payload};
    let ada = Id::<User>::mint();
    let mut list = MessageList::default();
    list.absorb(
        Id::<Segment>::mint(),
        vec![message(ada, Instant::<Authored>::new(0), "hello")],
    );
    let shelf = Pictures::default();
    let mut faces = crate::ui::faces::Faces::default();
    let paint_with = |faces: &crate::ui::faces::Faces| {
        let shown = Shown {
            list: &list,
            unread: None,
            anchor: None,
            focus: None,
            linked: None,
            selecting: Selecting::default(),
            me: None,
            pictures: Some(Pictured {
                shelf: &shelf,
                faces,
                now: Instant::<PageLoad>::new(0.0),
                motion: crate::ui::pictures::Motion::Full,
            }),
            theme: Theme::Light,
            calendar: None,
            root: None,
        };
        paint_from(shown, 600.0).0
    };
    let pictures = |surface: &RecordingSurface| -> Vec<Rect> {
        surface
            .ops()
            .iter()
            .filter_map(|op| match op {
                DrawOp::DrawImage { dest, .. } => Some(*dest),
                _ => None,
            })
            .collect()
    };
    let initials = paint_with(&faces);
    assert!(pictures(&initials).is_empty());
    faces.land(
        ada,
        Some(ambre_bus::AvatarFace {
            avatar: Id::mint(),
            size: Size::new(Px::<Image>::new(2), Px::<Image>::new(2)),
            pixels: Payload::new(vec![255; 16]),
        }),
    );
    let pictured = paint_with(&faces);
    let drawn = pictures(&pictured);
    assert_eq!(drawn.len(), 1, "one picture, beside the header");
    assert!(
        (drawn[0].width() - drawn[0].height()).abs() < 0.01,
        "a square box"
    );
}

/// `MURMURE-985`: the message of a link is drawn over the soft accent, with a
/// bar of the accent at its left. The other rows are not.
#[test]
fn the_message_of_a_link_is_marked() {
    let ada = Id::<User>::mint();
    let mut list = MessageList::default();
    let messages = (0..3)
        .map(|i| message(ada, Instant::<Authored>::new(i * 600_000), "hello"))
        .collect();
    list.absorb(Id::<Segment>::mint(), messages);
    let linked = |linked| Shown {
        list: &list,
        unread: None,
        anchor: None,
        focus: None,
        linked,
        selecting: Selecting::default(),
        me: None,
        pictures: None,
        theme: Theme::Light,
        calendar: None,
        root: None,
    };
    let chrome = Theme::Light.chrome_palette();
    let grounds = |surface: &RecordingSurface| -> Vec<(ambre_draw::Color, Rect)> {
        surface
            .ops()
            .iter()
            .filter_map(|op| match op {
                DrawOp::FillRect { rect, color, .. }
                    if *color == chrome.accent_soft || *color == chrome.accent =>
                {
                    Some((*color, *rect))
                }
                _ => None,
            })
            .collect()
    };
    let (surface, _) = paint_from(linked(None), 400.0);
    assert!(grounds(&surface).is_empty());
    let (surface, _) = paint_from(linked(Some(Pos::<ListRow>::new(1))), 400.0);
    let [(soft, ground), (accent, bar)] = grounds(&surface)[..] else {
        panic!("one ground and one bar: {:?}", grounds(&surface));
    };
    assert_eq!((soft, accent), (chrome.accent_soft, chrome.accent));
    assert_eq!((ground.y0, ground.y1, bar.width()), (bar.y0, bar.y1, 3.0));
    let inside = runs(&surface, LIGHT.cell_text)
        .iter()
        .filter(|&&(y, _)| y > ground.y0 && y < ground.y1)
        .count();
    assert_eq!(inside, 2, "one author and one body on the ground");
}
