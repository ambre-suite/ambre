use crate::message::ThreadHead;

use super::super::row::BodyInk;
use super::super::row::HeaderWords;
use super::super::row::RowWords;
use super::super::window::OnScreen;
use super::super::window::Window;
use super::super::window::from_bottom;
use super::super::window::window;
use super::*;
use crate::message::{LogicCommand, UiEvent};
use crate::message::{MessageView, MurmureCommand, MurmureEvent, Notice, Unreadable};
use ambre_bus::Messages;
use ambre_core::Count;
use ambre_core::Flag as _;
use ambre_core::id::{self, Channel, Document, Id, Message, User};
use ambre_core::index::{Len, Pos};
use ambre_core::{Authored, Instant};
use ambre_core::{Px, View};

/// A message of `author`, written at `ts` milliseconds.
pub(crate) fn message(author: Id<User>, ts: Instant<Authored>, text: &str) -> MessageView {
    MessageView {
        id: Id::<Message>::mint(),
        author,
        ts,
        text: text.to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
        attachments: Vec::new(),
        reactions: Vec::new(),
        notice: None,
        edited: crate::message::Revision::Original,
        deleted: crate::message::Deletion::Live,
        thread: None,
        also_in_thread: None,
        call: None,
    }
}

/// The text of each row; a band reads as `#`.
fn texts(list: &MessageList) -> Vec<&str> {
    list.rows()
        .iter()
        .map(|r| r.message().map_or("#", |m| m.text.as_str()))
        .collect()
}

fn headers(list: &MessageList) -> Vec<bool> {
    list.rows()
        .iter()
        .map(|r| {
            matches!(
                r,
                Row::Message {
                    header: Header::Opens,
                    ..
                }
            )
        })
        .collect()
}

fn words(message: &MessageView, opens: bool) -> RowWords {
    let row = Row::Message {
        message,
        header: Header::from_bool(opens),
    };
    row.words(
        |_| ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").ok(),
        |ts| format!("t{}", ts.get()),
    )
}

fn band(cause: Unreadable, from: u64, to: Option<u64>) -> Band {
    Band {
        cause,
        from: Instant::<Authored>::new(from),
        to: to.map(Instant::<Authored>::new),
    }
}

fn band_body(band: &Band) -> String {
    Row::Band(band)
        .words(|_| None, |ts| format!("t{}", ts.get()))
        .body
}

/// A segment that could not open shows as one muted row, placed by its
/// span, naming the span, the cause and the remedy (`MURMURE-218`,
/// `MURMURE-220`).
#[test]
fn an_unreadable_segment_shows_as_one_band_in_its_place() {
    let author = Id::<User>::mint();
    let (older, unread, newer) = (
        Id::<id::Segment>::mint(),
        Id::<id::Segment>::mint(),
        Id::<id::Segment>::mint(),
    );
    let mut list = MessageList::default();
    list.arrange(vec![older, unread, newer]);
    list.absorb(
        newer,
        vec![message(author, Instant::<Authored>::new(30), "c")],
    );
    list.absorb(
        older,
        vec![message(author, Instant::<Authored>::new(10), "a")],
    );
    list.unreadable(unread, band(Unreadable::KeyNotReceived, 20, Some(30)));
    assert_eq!(texts(&list), ["a", "#", "c"]);
    assert_eq!(
        headers(&list),
        [true, false, true],
        "a band breaks the group"
    );
    assert_eq!(list.len(), Count::<Messages>::new(2));
    assert_eq!(list.latest().map(|m| m.text.as_str()), Some("c"));

    let keys = band(Unreadable::KeyNotReceived, 20, Some(30));
    let words = Row::Band(&keys).words(|_| None, |ts| format!("t{}", ts.get()));
    assert_eq!(
        words.body,
        format!(
            "Messages from t20 to t30: {} {}",
            ambre_commands::shown(&BAND_KEYS),
            ambre_commands::shown(&BAND_RETRY)
        )
    );
    assert_eq!(words.ink, BodyInk::Muted);
    assert!(words.header.is_none() && words.replies.is_none());
    assert_eq!(
        band_body(&band(Unreadable::Damaged, 20, None)),
        format!(
            "Messages since t20: {} {}",
            ambre_commands::shown(&BAND_DAMAGED),
            ambre_commands::shown(&BAND_RETRY)
        )
    );
    assert_eq!(
        band_body(&band(Unreadable::BeforeHistoryBoundary, 20, Some(30))),
        "The history before t30 was not shared with you."
    );
}

/// The messages of a segment take the place of its band, and a band
/// never hides messages the list holds.
#[test]
fn messages_replace_the_band_of_their_segment() {
    let author = Id::<User>::mint();
    let (segment, read) = (Id::<id::Segment>::mint(), Id::<id::Segment>::mint());
    let mut list = MessageList::default();
    list.unreadable(segment, band(Unreadable::Damaged, 10, None));
    assert!(!list.is_empty());
    assert_eq!(list.latest(), None);
    list.unreadable(segment, band(Unreadable::KeyNotReceived, 10, None));
    assert_eq!(
        list.rows().as_slice(),
        [Row::Band(&band(Unreadable::KeyNotReceived, 10, None))],
        "a later cause replaces the earlier one"
    );
    list.absorb(
        segment,
        vec![message(author, Instant::<Authored>::new(10), "a")],
    );
    assert_eq!(texts(&list), ["a"]);
    list.absorb(
        read,
        vec![message(author, Instant::<Authored>::new(20), "b")],
    );
    list.unreadable(read, band(Unreadable::Damaged, 20, None));
    assert_eq!(texts(&list), ["a", "b"]);
}

/// The messages of the closing segment and of the active one read oldest
/// at the top, whichever segment arrives first (`MURMURE-182`).
#[test]
fn segments_read_oldest_at_the_top_whatever_their_order_of_arrival() {
    let author = Id::<User>::mint();
    let (closing, active) = (Id::<id::Segment>::mint(), Id::<id::Segment>::mint());
    let mut list = MessageList::default();
    list.arrange(vec![closing, active]);
    list.absorb(
        active,
        vec![
            message(author, Instant::<Authored>::new(30), "c"),
            message(author, Instant::<Authored>::new(40), "d"),
        ],
    );
    list.absorb(
        closing,
        vec![
            message(author, Instant::<Authored>::new(10), "a"),
            message(author, Instant::<Authored>::new(20), "b"),
        ],
    );
    assert_eq!(texts(&list), ["a", "b", "c", "d"]);
    assert_eq!(list.len(), Count::<Messages>::new(4));
    assert_eq!(list.latest().map(|m| m.text.as_str()), Some("d"));
    list.absorb(
        active,
        vec![message(author, Instant::<Authored>::new(50), "e")],
    );
    assert_eq!(texts(&list), ["a", "b", "c", "d", "e"]);
}

/// The order of `meta` alone places a segment. The clocks of the authors run
/// apart, so a segment can start with a time before the segment it follows
/// (`MURMURE-958`).
#[test]
fn a_late_clock_moves_no_segment() {
    let author = Id::<User>::mint();
    let channel = Id::<Channel>::mint();
    let [first, middle, last] = std::array::from_fn(|_| Id::<id::Segment>::mint());
    let mut talks = Conversations::default();
    let said = |segment, ts, text| MurmureEvent::Messages {
        segment,
        messages: vec![message(author, Instant::<Authored>::new(ts), text)],
    };
    let ordered = |segments: &[Id<id::Segment>]| MurmureEvent::SegmentOrder {
        segments: segments.to_vec(),
    };
    let mut tell = |event| {
        let changed = talks.absorb(UiEvent::Channel {
            channel_id: channel,
            event,
        });
        let shown = talks.channel(channel).map(|list| texts(list).concat());
        (changed, shown.unwrap_or_default())
    };
    assert!(!tell(ordered(&[first, last])).0, "nothing to move yet");
    tell(said(last, 10, "c"));
    // Ten minutes ahead, and yet before.
    assert_eq!(tell(said(first, 600_010, "a")).1, "ac");
    // A segment the order does not name comes last, until it does.
    assert_eq!(tell(said(middle, 5, "b")).1, "acb");
    assert_eq!(
        tell(ordered(&[first, middle, last])),
        (true, "abc".to_owned())
    );
    assert!(!tell(ordered(&[first, middle, last])).0, "told again");
}

/// A delta replaces a message in place, and one sent under another
/// segment moves there: the list never shows it twice (`MURMURE-182`).
#[test]
fn a_changed_message_takes_its_place_and_a_moved_one_leaves_its_old_segment() {
    let author = Id::<User>::mint();
    let (old, new) = (Id::<id::Segment>::mint(), Id::<id::Segment>::mint());
    let mut list = MessageList::default();
    let first = message(author, Instant::<Authored>::new(10), "a");
    let second = message(author, Instant::<Authored>::new(20), "b");
    list.absorb(old, vec![first.clone(), second.clone()]);
    let edited = MessageView {
        text: "a2".to_owned(),
        ..first.clone()
    };
    list.absorb(old, vec![edited]);
    assert_eq!(texts(&list), ["a2", "b"]);
    list.absorb(new, vec![first.clone(), second.clone()]);
    assert_eq!(texts(&list), ["a", "b"]);
    assert_eq!(list.segments.len(), 1);
    list.absorb(new, Vec::new());
    assert!(!list.is_empty());
    assert!(MessageList::default().is_empty());
}

/// One author's messages inside the grouping span share one header; a
/// later one, another author or a notice opens a new group
/// (`MURMURE-183`).
#[test]
fn one_author_inside_the_span_shares_one_header() {
    let (ada, bob) = (Id::<User>::mint(), Id::<User>::mint());
    let mut list = MessageList::default();
    let mut notice = message(ada, Instant::<Authored>::new(2_000), "");
    notice.notice = Some(Notice::MemberAdded { member: bob });
    list.absorb(
        Id::<id::Segment>::mint(),
        vec![
            message(ada, Instant::<Authored>::new(0), "a"),
            message(ada, Instant::<Authored>::new(GROUP_SPAN.get()), "b"),
            message(ada, Instant::<Authored>::new(2 * GROUP_SPAN.get() + 1), "c"),
            message(bob, Instant::<Authored>::new(2 * GROUP_SPAN.get() + 2), "d"),
            notice,
            message(bob, Instant::<Authored>::new(2 * GROUP_SPAN.get() + 3), "e"),
        ],
    );
    assert_eq!(headers(&list), [true, false, true, true, false, true]);
}

/// A clock that runs back keeps the group: the span saturates.
#[test]
fn a_clock_running_back_keeps_the_group() {
    let ada = Id::<User>::mint();
    let mut list = MessageList::default();
    list.absorb(
        Id::<id::Segment>::mint(),
        vec![
            message(ada, Instant::<Authored>::new(1_000), "a"),
            message(ada, Instant::<Authored>::new(10), "b"),
        ],
    );
    assert_eq!(headers(&list), [true, false]);
}

/// The debug form of a row names the length of its body and of its
/// author's name, never a char of either: both are plaintext.
#[test]
fn a_row_debugs_its_lengths_alone() {
    let message = message(
        Id::<User>::mint(),
        Instant::<Authored>::new(7),
        "secret body",
    );
    let row = words(&message, true);
    let shown = format!("{row:?}");
    assert!(
        !shown.contains("secret") && !shown.contains("Ada"),
        "{shown}"
    );
    assert!(shown.contains("body: ByteCount(11)"), "{shown}");
    assert!(shown.contains("author: ByteCount(3)"), "{shown}");
}

/// A deleted message shows a muted line in place of its body
/// (`MURMURE-185`).
#[test]
fn a_deleted_message_shows_a_muted_line() {
    let mut gone = message(Id::<User>::mint(), Instant::<Authored>::new(7), "");
    gone.deleted = crate::message::Deletion::Deleted;
    let row = words(&gone, true);
    assert_eq!(row.body, ambre_commands::shown(&DELETED));
    assert_eq!(row.ink, BodyInk::Muted);
    assert_eq!(
        row.header,
        Some(HeaderWords {
            author: "Ada".to_owned(),
            time: "t7".to_owned(),
            who: row.header.as_ref().map(|h| h.who).expect("a header"),
            initials: "A".to_owned(),
        })
    );
}

/// `MURMURE-889`: the marker of an edit is a span of its own, over the
/// words after the body. A body that ends with the same words names no
/// such span, so it paints in the ink of a body.
#[test]
fn the_edit_marker_is_a_span_no_body_takes() {
    let mut edited = message(Id::<User>::mint(), Instant::<Authored>::new(0), "fixed");
    edited.edited = crate::message::Revision::Edited;
    let row = words(&edited, false);
    let span = row.edited.expect("a marker");
    assert_eq!(
        row.body.get(span.start.to_usize()..span.end.to_usize()),
        Some(ambre_commands::shown(&EDITED))
    );
    let faked = message(
        Id::<User>::mint(),
        Instant::<Authored>::new(0),
        &format!("fixed {}", ambre_commands::shown(&EDITED)),
    );
    let row = words(&faked, false);
    assert_eq!(
        row.body,
        format!("fixed {}", ambre_commands::shown(&EDITED))
    );
    assert_eq!(row.edited, None);
}

/// An edited message ends with the marker; a plain one shows its body
/// alone (`MURMURE-186`).
#[test]
fn an_edited_message_carries_the_marker() {
    let mut edited = message(Id::<User>::mint(), Instant::<Authored>::new(0), "fixed");
    edited.edited = crate::message::Revision::Edited;
    assert_eq!(
        words(&edited, false).body,
        format!("fixed {}", ambre_commands::shown(&EDITED))
    );
    let plain = words(
        &message(Id::<User>::mint(), Instant::<Authored>::new(0), "plain"),
        false,
    );
    assert_eq!(plain.body, "plain");
    assert_eq!(plain.ink, BodyInk::Plain);
    assert_eq!(plain.header, None);
}

/// A screen reader hears the author, the time and the text of a message,
/// even one under the header of another. A band says its own words
/// (`MURMURE-207`).
#[test]
fn a_message_is_announced_with_its_author_its_time_and_its_text() {
    let name_of = |_| ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").ok();
    let time_of = |ts: Instant<Authored>| format!("t{}", ts.get());
    let mut grouped = message(Id::<User>::mint(), Instant::<Authored>::new(7), "hello");
    let row = Row::Message {
        message: &grouped,
        header: Header::Joined,
    };
    assert_eq!(row.announcement(name_of, time_of), "Ada, t7: hello");
    grouped.thread = Some(ThreadHead {
        document: Id::<Document>::mint(),
        replies: ambre_core::Count::<crate::message::Replies>::new(2),
        last_replier: None,
        repliers: Vec::new(),
        last_reply: None,
    });
    let row = Row::Message {
        message: &grouped,
        header: Header::Opens,
    };
    assert_eq!(
        row.announcement(name_of, time_of),
        "Ada, t7: hello. 2 replies"
    );
    let band = band(Unreadable::Damaged, 1, None);
    let row = Row::Band(&band);
    assert_eq!(
        row.announcement(name_of, time_of),
        row.words(name_of, time_of).body
    );
}

/// A notice names the member who joins, muted, and a member the view
/// does not know reads under the stand-in name.
#[test]
fn a_notice_names_the_member_and_an_unknown_one_reads_as_a_member() {
    let mut notice = message(Id::<User>::mint(), Instant::<Authored>::new(0), "");
    notice.notice = Some(Notice::MemberAdded {
        member: Id::<User>::mint(),
    });
    let row = words(&notice, false);
    assert_eq!(row.body, "Ada joined the conversation");
    assert_eq!(row.ink, BodyInk::Muted);
    let unknown = Row::Message {
        message: &notice,
        header: Header::Opens,
    }
    .words(|_| None, |_| String::new());
    assert_eq!(
        unknown.body,
        format!(
            "{} joined the conversation",
            ambre_commands::shown(&UNKNOWN_MEMBER)
        )
    );
    assert_eq!(
        unknown.header,
        Some(HeaderWords {
            author: ambre_commands::shown(&UNKNOWN_MEMBER).to_owned(),
            time: String::new(),
            who: unknown.header.as_ref().map(|h| h.who).expect("a header"),
            initials: "AM".to_owned(),
        })
    );
}

/// A root counts its replies once its thread holds one.
#[test]
fn a_root_counts_its_replies() {
    let mut root = message(Id::<User>::mint(), Instant::<Authored>::new(0), "root");
    let head = |replies| ThreadHead {
        document: Id::<Document>::mint(),
        replies: ambre_core::Count::<crate::message::Replies>::new(replies),
        last_replier: None,
        repliers: Vec::new(),
        last_reply: None,
    };
    root.thread = Some(head(0));
    assert_eq!(words(&root, false).replies, None);
    root.thread = Some(head(1));
    assert_eq!(words(&root, false).replies.as_deref(), Some("1 reply"));
    root.thread = Some(head(3));
    assert_eq!(words(&root, false).replies.as_deref(), Some("3 replies"));
}

/// A reply also sent to the channel reads a line that names its thread,
/// and a screen reader hears it after the text (`MURMURE-532`).
#[test]
fn a_reply_sent_to_the_channel_too_names_its_thread() {
    let mut copy = message(Id::<User>::mint(), Instant::<Authored>::new(0), "ok");
    assert_eq!(words(&copy, false).replies, None);
    copy.also_in_thread = Some(Id::<Document>::mint());
    assert_eq!(
        words(&copy, false).replies.as_deref(),
        Some(ambre_commands::shown(&FROM_THREAD))
    );
    let row = Row::Message {
        message: &copy,
        header: Header::Joined,
    };
    let heard = row.announcement(
        |_| ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").ok(),
        |_| "t".to_owned(),
    );
    assert_eq!(
        heard,
        format!("Ada, t: ok. {}", ambre_commands::shown(&FROM_THREAD))
    );
}

/// Resting on the latest message, the walk measures only the rows the
/// viewport reaches: five of ten thousand (`MURMURE-187`).
#[test]
fn the_walk_from_the_bottom_measures_only_the_rows_it_reaches() {
    let mut measured = Vec::new();
    let shown = from_bottom(Len::<ListRow>::new(10_000), px(100.0), |i| {
        measured.push(i.get());
        px(20.0)
    });
    assert_eq!(measured, [9_999, 9_998, 9_997, 9_996, 9_995]);
    assert_eq!(shown.first(), Some(&(Pos::<ListRow>::new(9_999), px(80.0))));
    assert_eq!(shown.last(), Some(&(Pos::<ListRow>::new(9_995), px(0.0))));
    assert!(from_bottom(Len::<ListRow>::ZERO, px(100.0), |_| px(1.0)).is_empty());
}

/// The indices and tops of a window's rows.
fn tops(window: &Window) -> Vec<(u32, f32)> {
    window
        .rows
        .iter()
        .map(|&(i, top, _)| (i.get(), top.get()))
        .collect()
}

/// A length of the view.
fn px(value: f32) -> Px<View> {
    Px::<View>::new(value)
}

/// A list resting on a row keeps that row where it is, and rows added
/// below move nothing on screen (`MURMURE-190`).
#[test]
fn a_window_on_a_row_keeps_it_in_place_as_rows_arrive_below() {
    let rested = window(
        Len::<ListRow>::new(10),
        px(100.0),
        Some((Pos::<ListRow>::new(3), px(-5.0))),
        |_| px(20.0),
    );
    let expected = [
        (3, -5.0),
        (4, 15.0),
        (5, 35.0),
        (6, 55.0),
        (7, 75.0),
        (8, 95.0),
    ];
    assert_eq!(tops(&rested), expected);
    assert_eq!(rested.anchor, Some((Pos::<ListRow>::new(3), px(-5.0))));
    assert_eq!(
        (rested.oldest, rested.latest),
        (OnScreen::Hidden, OnScreen::Hidden)
    );
    let grown = window(
        Len::<ListRow>::new(12),
        px(100.0),
        Some((Pos::<ListRow>::new(3), px(-5.0))),
        |_| px(20.0),
    );
    assert_eq!(grown, rested);
}

/// A row pushed past the bottom rests the list on its latest row, so
/// the next message scrolls into view (`MURMURE-189`).
#[test]
fn a_window_past_the_bottom_rests_on_the_latest_row() {
    let rested = window(
        Len::<ListRow>::new(10),
        px(100.0),
        Some((Pos::<ListRow>::new(8), px(0.0))),
        |_| px(20.0),
    );
    assert_eq!(rested.anchor, None);
    assert_eq!(tops(&rested).first(), Some(&(5, 0.0)));
    assert_eq!(tops(&rested).last(), Some(&(9, 80.0)));
    assert_eq!(rested.latest, OnScreen::Shown);
    let flush = window(
        Len::<ListRow>::new(10),
        px(100.0),
        Some((Pos::<ListRow>::new(5), px(0.0))),
        |_| px(20.0),
    );
    assert_eq!(
        flush.anchor, None,
        "a last row flush with the bottom rests there"
    );
    assert_eq!(
        window(
            Len::<ListRow>::new(10),
            px(100.0),
            Some((Pos::<ListRow>::new(10), px(0.0))),
            |_| px(20.0)
        )
        .anchor,
        None
    );
    let short = window(
        Len::<ListRow>::new(2),
        px(100.0),
        Some((Pos::<ListRow>::new(0), px(0.0))),
        |_| px(20.0),
    );
    assert_eq!(
        tops(&short),
        [(0, 0.0), (1, 20.0)],
        "a short list starts at the top (MURMURE-747)"
    );
    let unanchored = window(Len::<ListRow>::new(2), px(100.0), None, |_| px(20.0));
    assert_eq!(tops(&unanchored), [(0, 0.0), (1, 20.0)]);
    assert_eq!(unanchored.latest, OnScreen::Shown);
    assert_eq!(
        (short.oldest, short.latest),
        (OnScreen::Shown, OnScreen::Shown)
    );
}

/// The oldest row pulled down past the top rests at the top.
#[test]
fn a_window_past_the_top_rests_the_oldest_row_at_the_top() {
    let rested = window(
        Len::<ListRow>::new(10),
        px(100.0),
        Some((Pos::<ListRow>::new(1), px(30.0))),
        |_| px(20.0),
    );
    assert_eq!(rested.anchor, Some((Pos::<ListRow>::new(0), px(0.0))));
    assert_eq!(tops(&rested).last(), Some(&(4, 80.0)));
    assert_eq!(
        (rested.oldest, rested.latest),
        (OnScreen::Shown, OnScreen::Hidden)
    );
    let short = window(
        Len::<ListRow>::new(4),
        px(100.0),
        Some((Pos::<ListRow>::new(1), px(30.0))),
        |_| px(20.0),
    );
    assert_eq!(
        short.anchor, None,
        "a list shorter than the viewport rests on its latest"
    );
}

/// A window far up the list measures only the rows it shows, each once,
/// and a flick that leaves rows above drops them (`MURMURE-187`).
#[test]
fn a_window_measures_only_the_rows_it_reaches_once_each() {
    let mut measured = Vec::new();
    let rested = window(
        Len::<ListRow>::new(10_000),
        px(100.0),
        Some((Pos::<ListRow>::new(5_000), px(0.0))),
        |i| {
            measured.push(i.get());
            px(20.0)
        },
    );
    assert_eq!(measured, [5_000, 5_001, 5_002, 5_003, 5_004]);
    assert_eq!(rested.rows.len(), 5);
    let flung = window(
        Len::<ListRow>::new(10_000),
        px(100.0),
        Some((Pos::<ListRow>::new(5_000), px(-45.0))),
        |_| px(20.0),
    );
    assert_eq!(flung.anchor, Some((Pos::<ListRow>::new(5_002), px(-5.0))));
}

/// Each row has a key, a band's being its segment, and the oldest
/// segment is the first the list holds, read or not (`MURMURE-191`).
#[test]
fn each_row_has_a_key_and_the_oldest_segment_leads() {
    let author = Id::<User>::mint();
    let (older, newer) = (Id::<id::Segment>::mint(), Id::<id::Segment>::mint());
    let mut list = MessageList::default();
    list.arrange(vec![older, newer]);
    assert_eq!(list.oldest_segment(), None);
    let later = message(author, Instant::<Authored>::new(30), "c");
    list.absorb(newer, vec![later.clone()]);
    assert_eq!(list.oldest_segment(), Some(newer));
    list.unreadable(older, band(Unreadable::Damaged, 10, Some(30)));
    assert_eq!(list.oldest_segment(), Some(older));
    assert_eq!(
        list.keys().as_slice(),
        [RowKey::Band(older), RowKey::Message(later.id)]
    );
}

/// Messages the storage cap sent back leave the list of their channel,
/// and the draft that holds them keeps each mention on its words
/// (`MURMURE-868`).
#[test]
fn messages_the_cap_sent_back_leave_the_list_as_one_draft() {
    let channel = Id::<Channel>::mint();
    let author = Id::<User>::mint();
    let kept = message(author, Instant::<Authored>::new(0), "kept");
    let one = message(author, Instant::<Authored>::new(1), "one");
    let mut two = message(author, Instant::<Authored>::new(2), "hi Bob");
    two.mentions = vec![crate::message::Mention {
        target: crate::message::MentionTarget::User(author),
        range: ambre_core::index::Span::<ambre_core::Char>::from_usize_range(3..6),
    }];
    let mut talks = Conversations::default();
    let ev = |event| UiEvent::Channel {
        channel_id: channel,
        event,
    };
    talks.absorb(ev(MurmureEvent::Messages {
        segment: Id::<id::Segment>::mint(),
        messages: vec![kept, one.clone(), two.clone()],
    }));
    let held = crate::message::HeldSend::joined(&[one.clone(), two.clone()]);
    assert_eq!(held.draft.text, "one\nhi Bob");
    assert_eq!(
        held.draft.mentions[0].range,
        ambre_core::index::Span::<ambre_core::Char>::from_usize_range(7..10)
    );
    assert!(talks.absorb(ev(MurmureEvent::SendCapped {
        document: Id::<Document>::mint(),
        retracted: vec![one.id, two.id],
        held,
    })));
    assert_eq!(texts(talks.channel(channel).expect("a list")), ["kept"]);
}

/// The band the Logic thread names lands in the list of its channel.
#[test]
fn an_unreadable_event_lands_as_a_band() {
    let channel = Id::<Channel>::mint();
    let mut talks = Conversations::default();
    let segment = Id::<id::Segment>::mint();
    assert!(talks.absorb(UiEvent::Channel {
        channel_id: channel,
        event: MurmureEvent::Unreadable {
            segment,
            cause: Unreadable::Damaged,
            from: Instant::<Authored>::new(5),
            to: None,
        },
    }));
    let list = talks.channel(channel).expect("a list");
    assert_eq!(
        list.rows().as_slice(),
        [Row::Band(&band(Unreadable::Damaged, 5, None))]
    );
}

/// A channel and a thread each fill their own list, and a channel left
/// drops both (`MURMURE-420`).
#[test]
fn a_thread_fills_its_own_list_and_leaving_drops_the_channel() {
    let (channel, other) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let author = Id::<User>::mint();
    let root = message(author, Instant::<Authored>::new(0), "root");
    let mut talks = Conversations::default();
    let document = Id::<Document>::mint();
    let ev = |channel_id, event| UiEvent::Channel { channel_id, event };
    assert!(talks.absorb(ev(
        channel,
        MurmureEvent::Messages {
            segment: Id::<id::Segment>::mint(),
            messages: vec![root.clone()],
        },
    )));
    assert!(talks.absorb(ev(
        channel,
        MurmureEvent::ThreadMessages {
            root: root.id,
            thread: document,
            messages: vec![message(author, Instant::<Authored>::new(1), "reply")],
            first_unread: None,
        },
    )));
    assert!(talks.absorb(ev(
        other,
        MurmureEvent::Messages {
            segment: Id::<id::Segment>::mint(),
            messages: vec![message(author, Instant::<Authored>::new(2), "elsewhere")],
        },
    )));
    assert!(!talks.absorb(ev(
        channel,
        MurmureEvent::Watchers {
            watching: Vec::new(),
            typing: Vec::new(),
            in_threads: Vec::new(),
        }
    )));
    assert!(!talks.absorb(UiEvent::ChannelActivity {
        channels: Vec::new()
    }));
    let thread = talks.thread(channel, root.id).map(texts);
    assert_eq!(thread, Some(vec!["reply"]));
    assert_eq!(talks.thread_document(channel, root.id), Some(document));
    assert_eq!(talks.channel(channel).map(texts), Some(vec!["root"]));
    assert!(talks.absorb(ev(channel, MurmureEvent::Left)));
    assert!(talks.channel(channel).is_none());
    assert!(talks.thread(channel, root.id).is_none());
    assert!(talks.channel(other).is_some());
}

/// The list marks a channel read once per new latest message it draws
/// (`MURMURE-115`).
#[test]
fn a_drawn_latest_message_marks_the_channel_read_once() {
    let channel = Id::<Channel>::mint();
    let (first, second) = (Id::<Message>::mint(), Id::<Message>::mint());
    let mut marks = ReadMarks::default();
    let read = |command: Option<LogicCommand>| {
        matches!(command, Some(LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::MarkRead,
        }) if channel_id == channel)
    };
    assert!(read(marks.drawn(channel, first)));
    assert!(marks.drawn(channel, first).is_none());
    assert!(read(marks.drawn(channel, second)));
}

/// The list marks a thread read once per new last reply it draws, and
/// apart from its channel (`MURMURE-497`).
#[test]
fn a_drawn_last_reply_marks_the_thread_read_once() {
    let (channel, thread) = (Id::<Channel>::mint(), Id::<Document>::mint());
    let (first, second) = (Id::<Message>::mint(), Id::<Message>::mint());
    let mut marks = ReadMarks::default();
    let read = |command: Option<LogicCommand>| {
        matches!(command, Some(LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::MarkThreadRead { thread: t },
        }) if channel_id == channel && t == thread)
    };
    assert!(read(marks.thread_drawn(channel, thread, first)));
    assert!(marks.thread_drawn(channel, thread, first).is_none());
    assert!(
        marks.drawn(channel, first).is_some(),
        "the channel marks apart"
    );
    assert!(read(marks.thread_drawn(channel, thread, second)));
}

/// The line keeps the first unread message the channel had when it came
/// on screen, and starts over on another channel (`MURMURE-184`).
#[test]
fn the_unread_line_holds_while_its_channel_stays_on_screen() {
    let (channel, other) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let first = Id::<Message>::mint();
    let mut talks = Conversations::default();
    let named = |talks: &mut Conversations, channel_id, message| {
        let event = MurmureEvent::FirstUnread { message };
        talks.absorb(UiEvent::Channel { channel_id, event })
    };
    let mut line = UnreadLine::default();
    assert_eq!(
        line.above(Some(ListOf::Channel(channel)), &talks),
        None,
        "nothing known yet"
    );
    assert!(named(&mut talks, channel, Some(first)));
    assert!(!named(&mut talks, channel, Some(first)), "no change");
    assert_eq!(
        line.above(Some(ListOf::Channel(channel)), &talks),
        Some(first)
    );

    assert!(named(&mut talks, channel, None));
    assert_eq!(
        line.above(Some(ListOf::Channel(channel)), &talks),
        Some(first),
        "the channel read on screen keeps its line"
    );
    assert_eq!(line.above(Some(ListOf::Channel(other)), &talks), None);
    assert_eq!(
        line.above(Some(ListOf::Channel(channel)), &talks),
        None,
        "back, all read"
    );
    assert_eq!(line.above(None, &talks), None);
}

/// A thread's replies name its first unread reply, and the line holds it
/// while the thread stays on screen, apart from its channel (`MURMURE-915`).
#[test]
fn the_unread_line_of_a_thread_holds_while_the_thread_stays_on_screen() {
    let channel = Id::<Channel>::mint();
    let (root, thread) = (Id::<Message>::mint(), Id::<Document>::mint());
    let first = Id::<Message>::mint();
    let mut talks = Conversations::default();
    let replies = |talks: &mut Conversations, first_unread| {
        let event = MurmureEvent::ThreadMessages {
            root,
            thread,
            messages: Vec::new(),
            first_unread,
        };
        talks.absorb(UiEvent::Channel {
            channel_id: channel,
            event,
        })
    };
    let (shown, in_channel) = (ListOf::Thread(channel, root), ListOf::Channel(channel));
    let mut line = UnreadLine::default();
    assert_eq!(line.above(Some(shown), &talks), None, "no replies yet");
    assert!(replies(&mut talks, Some(first)));
    assert_eq!(
        talks.first_unread(in_channel),
        None,
        "the channel keeps its own"
    );
    assert_eq!(line.above(Some(shown), &talks), Some(first));
    assert_eq!(line.held(shown), Some(first));

    assert!(replies(&mut talks, None));
    assert_eq!(
        line.above(Some(shown), &talks),
        Some(first),
        "the thread read on screen keeps its line"
    );
    assert_eq!(
        line.held(in_channel),
        None,
        "the channel shows no thread line"
    );
    assert_eq!(line.above(None, &talks), None, "the thread closes");
    assert_eq!(line.above(Some(shown), &talks), None, "reopened, all read");

    let left = UiEvent::Channel {
        channel_id: channel,
        event: MurmureEvent::Left,
    };
    assert!(talks.absorb(left));
    assert_eq!(
        talks.first_unread(shown),
        None,
        "a channel left forgets its threads"
    );
}

/// `MURMURE-239`: the line of a copy thrown away follows the newest message at
/// that time, and stays there. It names who made the copy when it can, and a
/// later copy of the segment takes its place.
#[test]
fn a_refused_copy_shows_once_under_the_newest_message() {
    let ada = Id::<User>::mint();
    let channel = Id::<Channel>::mint();
    let segment = Id::<id::Segment>::mint();
    let mut talks = Conversations::default();
    let mut tell = |event| {
        let told = UiEvent::Channel {
            channel_id: channel,
            event,
        };
        assert!(talks.absorb(told));
    };
    let first = message(ada, Instant::<Authored>::new(0), "a");
    let second = message(ada, Instant::<Authored>::new(1), "b");
    let dropped = |author| MurmureEvent::SnapshotDropped {
        segment,
        author,
        reporter: None,
    };
    tell(MurmureEvent::Messages {
        segment,
        messages: vec![first.clone()],
    });
    tell(dropped(None));
    tell(dropped(Some(ada)));
    tell(MurmureEvent::Messages {
        segment,
        messages: vec![first.clone(), second.clone()],
    });
    let list = talks.channel(channel).expect("a list");
    assert_eq!(texts(list), ["a", "#", "b"]);
    assert_eq!(headers(list), [true, false, true], "a new group after it");
    let keys = list.keys();
    assert_eq!(
        keys.get(Pos::from_usize(1)),
        Some(&RowKey::Refused(segment))
    );

    let name = |_| ambre_core::Validated::<ambre_core::DisplayName>::parse("Karim").ok();
    let rows = list.rows();
    let row = rows.get(Pos::from_usize(1)).expect("the line");
    let time = |_: Instant<Authored>| String::new();
    let named = row.words(name, time);
    assert!(named.body.starts_with("Karim's copy"), "{}", named.body);
    let details = named.action.expect("details").to_usize_range();
    assert_eq!(&named.body[details], "Details");
    let nobody = row.words(|_| None, time);
    assert!(nobody.body.starts_with("A copy of older"));
    assert_eq!(nobody.action, None);
}
