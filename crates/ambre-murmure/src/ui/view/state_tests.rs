use ambre_bus::{Byte, Char, Octets};
use ambre_commands::ModifierFold;
use ambre_core::Count;
use ambre_core::index::Span;
use ambre_core::{Flags, Validated};
use std::cell::Cell;

use crate::message::{
    HeldReply, HeldSend, Mention, MentionTarget, MessageView, MurmureEvent, StyleMark, TextStyle,
    Unreadable,
};
use ambre_bus::conduit::local;
use ambre_bus::{ContentHash, MediaType};
use ambre_canvas::theme;
use ambre_draw::kinetic::LONG_PRESS;
use ambre_draw::testing::{DrawOp, RecordingSurface};

use super::*;
use crate::logic::watchers::TICK_PERIOD;
use crate::message::{Attachment, MessageAt, MurmureCommand, ReplyEcho};
use crate::message::{LogicCommand, UiEvent};
use crate::ui::commands::{
    AskedAll, FromThread, MessageAction, MessageTarget, PendingEdit, Writer, message_action,
};
use crate::ui::composer::{BarPress, DraftOf, also_said};
use crate::ui::drafts::DraftShelf;
use crate::ui::list::{JUMP_HINT, OnScreen, RowKey};
use crate::ui::markers::MarkBar;
use crate::ui::mention_list::MentionEntry;
use crate::ui::mention_list::MentionList;
use crate::ui::message_link::{LinkedRow, Marking};
use crate::ui::paint::Painted;
use crate::ui::uploads::PickedFile;
use crate::ui::view::{Pointing, RowBar};
use crate::{MessageRef, MurmurePane, Region};
use ambre_bus::conduit::{Receiver, Sender};
use ambre_bus::{Authored, Feed, Instant, Port, Request, RestEvent};
use ambre_canvas::{
    ContentRepaint, FrameStats, InputEvent, LayerRepaint, PointerButton, TextCache, TextInput,
    ThemeControl,
};
use ambre_commands::{ClipboardWrite, FunctionKey, Key, ModifierKeys};
use ambre_commands::{KeyChar, KeyState};
use ambre_core::PageLoad;
use ambre_core::id::{Channel, Document, Id, Message, Segment, User};
use ambre_core::index::Pos;
use ambre_core::{Px, Seq, Size, View};
use ambre_draw::{Consumed, FontContext, Point};
use std::cell::RefCell;
use std::rc::Rc;

/// The pointer at `x`, `y` of the view.
fn pointer(x: impl Into<f64>, y: impl Into<f64>) -> ambre_core::Point<Px<View>> {
    ambre_core::Point::new(
        Px::<View>::new(x.into() as f32),
        Px::<View>::new(y.into() as f32),
    )
}
use crate::ui::commands::REPLY;

// The scale, in the floats the tests compute their points with.
const FONT_BODY: Px<View> = theme::FONT_BODY;
const FONT_UI: Px<View> = theme::FONT_UI;
const SPACE_2: f32 = theme::SPACE_2.get();
const SPACE_4: f32 = theme::SPACE_4.get();
const SPACE_8: f32 = theme::SPACE_8.get();

/// Each row of a paint as its index, its top and its bottom.
fn spans(rows: &[crate::ui::paint::PaintedRow]) -> Vec<(u32, f32, f32)> {
    rows.iter()
        .map(|row| {
            (
                row.index.get(),
                row.bounds.top.get(),
                row.bounds.bottom.get(),
            )
        })
        .collect()
}

/// The top and the bottom of the focused row of a paint.
fn focus_of(painted: &Painted) -> Option<(f32, f32)> {
    painted
        .focus
        .map(|focus| (focus.top.get(), focus.bottom.get()))
}
use crate::message::ThreadHead;
use crate::ui::list::tests::message;
use ambre_core::{Ms, TimeSpan};

struct Page {
    view: MurmureView,
    pane: Rc<Cell<MurmurePane>>,
    clock: Rc<Cell<Instant<PageLoad>>>,
    /// The wall clock, when a test sets it apart from the page's clock.
    wall: Rc<Cell<Option<Instant<Authored>>>>,
    /// The motion the user asks for.
    motion: Rc<Cell<crate::ui::pictures::Motion>>,
    events: Sender<UiEvent>,
    commands: Receiver<LogicCommand>,
    /// What the view said to a screen reader, oldest first.
    said: Rc<RefCell<Vec<String>>>,
    /// Each copy thrown away whose details the view opened, oldest first.
    refused: Rc<RefCell<Vec<crate::ui::list::RefusedCopy>>>,
    /// Each target the view handed the page, oldest first.
    acted: Rc<RefCell<Vec<Option<MessageTarget>>>>,
    /// The edit the page holds for the view to take.
    editing: Rc<RefCell<Option<PendingEdit>>>,
    /// The signed-in member, `None` until a test names one.
    me: Rc<Cell<Option<Id<User>>>>,
    /// The members of every channel, as the page lists them.
    #[expect(
        clippy::type_complexity,
        reason = "each `Id<_>` names its kind, and no alias may hide it"
    )]
    members: Rc<RefCell<Vec<(Id<User>, ambre_core::Validated<ambre_core::DisplayName>)>>>,
    /// Each `@` list the view handed the page, oldest first.
    lists: Rc<RefCell<Vec<Listed>>>,
    /// The entry a click picked, for the region it names.
    #[expect(
        clippy::type_complexity,
        reason = "the axis argument of the index family lengthens a tuple shape that predates it"
    )]
    picked: Rc<Cell<Option<(Region, Pos<MentionEntry>)>>>,
    /// The send a cancelled `@channel` question gives back.
    returned: Rc<RefCell<Option<AskedAll>>>,
    /// The draft the storage cap sends back, the channel it holds with
    /// the room of its banner, and where the view last said it ends.
    capped: Rc<RefCell<Option<CappedDraft>>>,
    held: Rc<Cell<Option<CapRoom>>>,
    cap_band: Rc<Cell<Px<View>>>,
    /// Each address the view opened, oldest first.
    opened: Rc<RefCell<Vec<ambre_core::LinkUrl>>>,
    /// Each link the view asked about before it opens, oldest first.
    checked: Rc<RefCell<Vec<crate::ui::links::LinkCheck>>>,
    /// Each target the view showed or hid, oldest first.
    targets: Rc<RefCell<Vec<Option<ambre_core::LinkUrl>>>>,
    /// Each bar of a message the view showed or hid, oldest first.
    row_bars: Rc<RefCell<Vec<Option<RowBar>>>>,
    /// The row the page rests each region on, for the link it followed.
    linked: Rc<Cell<Option<(Region, LinkedRow)>>>,
    /// Whether the pointer is over the region.
    left: Rc<Cell<Pointing>>,
    /// Each format bar the view handed the page, oldest first.
    bars: Rc<RefCell<Vec<Barred>>>,
    /// The style a press on the bar asked for, for the region it names.
    press: Rc<RefCell<Option<(Region, TextStyle)>>>,
    /// Each region the view opened the emoji picker for, oldest first.
    asked_emoji: Rc<RefCell<Vec<Region>>>,
    /// The emoji the picker picked, for the region it names.
    emoji: Rc<RefCell<Option<(Region, ambre_bus::Emoji)>>>,
    /// The files dropped on the canvas or picked by an attach, each for
    /// the region it names, for the view to take.
    dropped: Rc<RefCell<Vec<(DraftOf, PickedFile)>>>,
    /// Each file the view opened or saved, and its bytes, oldest first.
    saved: Rc<RefCell<Vec<Saved>>>,
    /// Each warning the view gave the user, oldest first.
    warned: Rc<RefCell<Vec<String>>>,
    /// What the page shows of its call now, `None` out of one (`MURMURE-620`).
    call: Rc<RefCell<Option<crate::ui::call_videos::CallStage>>>,
    /// Each press the view handed the page on its video region, oldest first
    /// (`MURMURE-654`, `MURMURE-668`).
    presses: Rc<RefCell<Vec<crate::ui::call_videos::CallPress>>>,
    /// How far down a banner covers the top of the channel region (`MURMURE-872`).
    covered: Rc<Cell<Px<View>>>,
    /// The room of the line in the place of the composer, `None` while the
    /// region takes a message (`MURMURE-990`).
    shut: Rc<Cell<Option<Px<View>>>>,
    /// A press on a control of the composer, for the region it names
    /// (`MURMURE-792`, `MURMURE-793`).
    bar: Rc<RefCell<Option<(Region, BarPress)>>>,
    /// Each call a card's `Join` joined, with its channel, oldest first.
    #[expect(clippy::type_complexity, reason = "each `Id<_>` names its kind")]
    joined: Rc<RefCell<Vec<(Id<ambre_core::id::Call>, Id<Channel>)>>>,
}

/// A file the view handed the page, and its bytes.
///
/// Written out at its uses, the type fails `clippy::type_complexity`.
type Saved = (Attachment, ambre_core::Payload<ambre_core::MediaBytes>);

/// A format bar the view handed the page, and whether the thread's
/// region shows it.
type Barred = (Region, Option<MarkBar>);

/// An `@` list the view handed the page, and whether the thread's region
/// shows it.
type Listed = (Region, Option<MentionList>);

fn page() -> Page {
    page_over(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>())
}

/// A page whose queue to the Logic thread holds `slots` commands.
fn page_over(slots: ambre_core::Bounded<ambre_bus::conduit::ChannelSlots>) -> Page {
    let (events, from_logic) =
        local(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>());
    let (to_logic, commands) = local(slots);
    let pane = Rc::new(Cell::new(MurmurePane::default()));
    let shown = Rc::clone(&pane);
    let back = Rc::clone(&pane);
    let opens_pane = Rc::clone(&pane);
    let clock = Rc::new(Cell::new(Instant::<PageLoad>::new(0.0)));
    let now = Rc::clone(&clock);
    let follows = Rc::clone(&clock);
    let wall_set = Rc::new(Cell::new(None::<Instant<Authored>>));
    let wall = Rc::clone(&wall_set);
    let motion = Rc::new(Cell::new(crate::ui::pictures::Motion::Full));
    let reduced = Rc::clone(&motion);
    let said_log = Rc::new(RefCell::new(Vec::new()));
    let said = Rc::clone(&said_log);
    let refused_log = Rc::new(RefCell::new(Vec::new()));
    let refused = Rc::clone(&refused_log);
    let acted_log = Rc::new(RefCell::new(Vec::new()));
    let acted = Rc::clone(&acted_log);
    let editing = Rc::new(RefCell::new(None::<PendingEdit>));
    let asked = Rc::clone(&editing);
    let me = Rc::new(Cell::new(None));
    let signed_in = Rc::clone(&me);
    let members = Rc::new(RefCell::new(Vec::new()));
    let listed = Rc::clone(&members);
    let lists = Rc::new(RefCell::new(Vec::new()));
    let shown_lists = Rc::clone(&lists);
    let picked = Rc::new(Cell::new(None::<(Region, Pos<MentionEntry>)>));
    let pick = Rc::clone(&picked);
    let returned = Rc::new(RefCell::new(None::<AskedAll>));
    let given = Rc::clone(&returned);
    let capped = Rc::new(RefCell::new(None::<(Id<Channel>, HeldSend)>));
    let sent_back = Rc::clone(&capped);
    let held = Rc::new(Cell::new(None::<(Id<Channel>, Px<View>)>));
    let (holds, releases) = (Rc::clone(&held), Rc::clone(&held));
    let cap_band = Rc::new(Cell::new(Px::<View>::ZERO));
    let ends = Rc::clone(&cap_band);
    let opened = Rc::new(RefCell::new(Vec::new()));
    let opens = Rc::clone(&opened);
    let checked = Rc::new(RefCell::new(Vec::new()));
    let checks = Rc::clone(&checked);
    let targets = Rc::new(RefCell::new(Vec::new()));
    let shown_targets = Rc::clone(&targets);
    let row_bars = Rc::new(RefCell::new(Vec::new()));
    let shown_row_bars = Rc::clone(&row_bars);
    let linked = Rc::new(Cell::new(None::<(Region, LinkedRow)>));
    let (linked_to, left_link) = (Rc::clone(&linked), Rc::clone(&linked));
    let left = Rc::new(Cell::new(Pointing::Over));
    let leaves = Rc::clone(&left);
    let bars = Rc::new(RefCell::new(Vec::new()));
    let shown_bars = Rc::clone(&bars);
    let press = Rc::new(RefCell::new(None::<(Region, TextStyle)>));
    let pressed = Rc::clone(&press);
    let asked_emoji = Rc::new(RefCell::new(Vec::new()));
    let asks = Rc::clone(&asked_emoji);
    let emoji = Rc::new(RefCell::new(None::<(Region, ambre_bus::Emoji)>));
    let picked_emoji = Rc::clone(&emoji);
    let dropped = Rc::new(RefCell::new(Vec::<(DraftOf, PickedFile)>::new()));
    let taken = Rc::clone(&dropped);
    let saved = Rc::new(RefCell::new(Vec::new()));
    let saves = Rc::clone(&saved);
    let warned = Rc::new(RefCell::new(Vec::new()));
    let warns = Rc::clone(&warned);
    let call = Rc::new(RefCell::new(None));
    let received = Rc::clone(&call);
    let presses = Rc::new(RefCell::new(Vec::new()));
    let call_pressed = Rc::clone(&presses);
    let covered = Rc::new(Cell::new(Px::<View>::ZERO));
    let covers = Rc::clone(&covered);
    let shut = Rc::new(Cell::new(None::<Px<View>>));
    let shuts = Rc::clone(&shut);
    let bar = Rc::new(RefCell::new(None::<(Region, BarPress)>));
    let bar_pressed = Rc::clone(&bar);
    let joined = Rc::new(RefCell::new(Vec::new()));
    let joins = Rc::clone(&joined);
    let reads = PageReads {
        pane: Rc::new(move || shown.get()),
        name_of: Rc::new(|_| ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").ok()),
        time_of: Rc::new(|_| "t".to_owned()),
        // One day holds every message of a test.
        day_of: Rc::new(|_| crate::ui::paint::Day {
            start: Instant::<Authored>::new(0),
            written: "d".to_owned(),
        }),
        now: Rc::new(move || now.get()),
        // The wall clock follows the page's unless a test sets it, so a
        // step dates what it sends.
        wall_clock: Rc::new(move || {
            wall.get()
                .unwrap_or(Instant::<Authored>::new(follows.get().get() as u64))
        }),
        motion: Rc::new(move || reduced.get()),
        announce: Rc::new(move |text: &str| said.borrow_mut().push(text.to_owned())),
        act_on: Rc::new(move |target| acted.borrow_mut().push(target)),
        take_edit: Rc::new(move |in_thread| {
            let mut asked = asked.borrow_mut();
            let reply = matches!(asked.as_ref()?.at, MessageAt::Thread(_));
            if reply == (in_thread == Region::Thread) {
                asked.take()
            } else {
                None
            }
        }),
        back: Rc::new(move || back.set(back.get().back())),
        open: Rc::new(move |pane| opens_pane.set(pane)),
        me: Rc::new(move || signed_in.get()),
        pipe: TextInput::detached(),
        members_of: Rc::new(move |_| listed.borrow().clone()),
        show_mentions: Rc::new(move |in_thread, list| {
            shown_lists.borrow_mut().push((in_thread, list));
        }),
        take_pick: Rc::new(move |in_thread| match pick.get() {
            Some((region, index)) if region == in_thread => {
                pick.set(None);
                Some(index)
            }
            _ => None,
        }),
        show_bar: Rc::new(move |in_thread, bar| shown_bars.borrow_mut().push((in_thread, bar))),
        take_press: Rc::new(move |in_thread| {
            let mut pressed = pressed.borrow_mut();
            if pressed.as_ref()?.0 == in_thread {
                pressed.take().map(|(_, style)| style)
            } else {
                None
            }
        }),
        take_returned: Rc::new(move |in_thread| {
            let mut given = given.borrow_mut();
            if given.as_ref()?.region() == in_thread {
                given.take()
            } else {
                None
            }
        }),
        take_capped: Rc::new(move || sent_back.borrow_mut().take()),
        cap_line: Rc::new(move |band| {
            ends.set(band);
            holds.get()
        }),
        cap_sent: Rc::new(move |channel| {
            if releases.get().is_some_and(|(held, _)| held == channel) {
                releases.set(None);
            }
        }),
        open_link: Rc::new(move |address: &ambre_core::LinkUrl| {
            opens.borrow_mut().push(address.clone())
        }),
        check_link: Rc::new(move |check| checks.borrow_mut().push(check)),
        show_target: Rc::new(move |target: Option<&ambre_core::LinkUrl>| {
            shown_targets.borrow_mut().push(target.cloned())
        }),
        linked: Rc::new(move |region| {
            linked_to
                .get()
                .filter(|(of, _)| *of == region)
                .map(|(_, row)| row)
        }),
        leave_link: Rc::new(move || left_link.set(None)),
        show_row_bar: Rc::new(move |_, bar| shown_row_bars.borrow_mut().push(bar)),
        show_refused: Rc::new(move |copy| refused.borrow_mut().push(copy)),
        pointing: Rc::new(move |_| leaves.get()),
        drafts: DraftShelf::default(),
        ask_emoji: Rc::new(move |in_thread| asks.borrow_mut().push(in_thread)),
        take_emoji: Rc::new(move |in_thread| {
            let mut picked = picked_emoji.borrow_mut();
            if picked.as_ref()?.0 == in_thread {
                picked.take().map(|(_, emoji)| emoji)
            } else {
                None
            }
        }),
        take_files: Rc::new(move |region| {
            let (mine, others) = std::mem::take(&mut *taken.borrow_mut())
                .into_iter()
                .partition(|(of, _)| of.region() == region);
            *taken.borrow_mut() = others;
            mine
        }),
        take_bar: Rc::new(move |region| {
            let mut pressed = bar_pressed.borrow_mut();
            if pressed.as_ref()?.0 == region {
                pressed.take().map(|(_, press)| press)
            } else {
                None
            }
        }),
        channel_name: Rc::new(|_| ambre_core::Validated::<ambre_core::Name>::parse("design").ok()),
        save_file: Rc::new(move |file: &Attachment, data| {
            saves.borrow_mut().push((file.clone(), data));
        }),
        warn: Rc::new(move |text: &str| warns.borrow_mut().push(text.to_owned())),
        call: Rc::new(move || received.borrow().clone()),
        covered_top: Rc::new(move || covers.get()),
        shut: Rc::new(move |_| shuts.get()),
        press_call: Rc::new(move |press| call_pressed.borrow_mut().push(press)),
        join_call: Rc::new(move |call, channel| joins.borrow_mut().push((call, channel))),
    };
    let size = ambre_core::Size::new(ambre_core::Px::new(300), ambre_core::Px::new(400));
    let view = MurmureView::new(
        Some(Feed::direct(from_logic)),
        Some(Port::direct(to_logic)),
        ambre_canvas::BusyPublisher::new(),
        reads,
        size,
        ThemeControl::default(),
    );
    Page {
        wall: wall_set,
        view,
        pane,
        clock,
        motion,
        events,
        commands,
        said: said_log,
        refused: refused_log,
        acted: acted_log,
        editing,
        me,
        members,
        lists,
        picked,
        returned,
        capped,
        held,
        cap_band,
        opened,
        checked,
        targets,
        row_bars,
        linked,
        left,
        bars,
        press,
        asked_emoji,
        emoji,
        dropped,
        saved,
        warned,
        call,
        presses,
        covered,
        shut,
        bar,
        joined,
    }
}

/// Plan a frame and paint it when the plan asks, as the frame loop does.
fn frame(view: &mut MurmureView) -> bool {
    frame_at(view, Instant::<PageLoad>::new(0.0))
}

fn frame_at(view: &mut MurmureView, now: Instant<PageLoad>) -> bool {
    view.update();
    let plan = view.plan_repaint(now, ambre_canvas::HudTick::Idle);
    let full = matches!(plan.content, ContentRepaint::Full);
    if full {
        let (mut font_cx, mut cache) = (FontContext::new(), TextCache::new());
        let mut surface = RecordingSurface::new();
        view.paint_content(&mut surface, &mut font_cx, &mut cache, None);
    }
    full
}

fn send(page: &Page, channel_id: Id<Channel>, event: MurmureEvent) {
    let ev = UiEvent::Channel { channel_id, event };
    page.events.try_send(ev).expect("room in the queue");
}

fn list(page: &Page, channel: Id<Channel>, texts: &[&str]) -> Id<Segment> {
    let ada = Id::<User>::mint();
    let messages = texts
        .iter()
        .enumerate()
        .map(|(i, text)| message(ada, Instant::<Authored>::new(i as u64), text))
        .collect();
    let segment = Id::<Segment>::mint();
    send(page, channel, MurmureEvent::Messages { segment, messages });
    segment
}

/// The mark reads sent since the last call: the channel's, then the
/// thread's.
fn reads(page: &Page) -> (usize, usize) {
    let mut reads = (0, 0);
    while let Ok(command) = page.commands.try_recv() {
        match command {
            LogicCommand::Channel {
                command: MurmureCommand::MarkRead,
                ..
            } => reads.0 += 1,
            LogicCommand::Channel {
                command: MurmureCommand::MarkThreadRead { .. },
                ..
            } => reads.1 += 1,
            _ => {}
        }
    }
    reads
}

fn laid_out(view: &MurmureView) -> Option<u32> {
    view.last_painted().map(|p| p.laid_out.get())
}

/// Selecting a channel shows its messages in the list, and its latest
/// message shown marks it read once (`MURMURE-166`, `MURMURE-115`).
#[test]
fn the_selected_channel_shows_its_list_and_is_marked_read_once() {
    let mut page = page();
    let (shown, other) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    list(&page, shown, &["a", "b"]);
    list(&page, other, &["elsewhere"]);
    assert!(frame(&mut page.view));
    assert_eq!(laid_out(&page.view), Some(0));
    assert_eq!(reads(&page).0, 0, "the channel list shows no channel");

    page.pane.set(MurmurePane::Channel {
        channel: shown,
        at: None,
    });
    assert!(frame(&mut page.view));
    assert_eq!(laid_out(&page.view), Some(2));
    assert_eq!(reads(&page).0, 1);
    assert!(!frame(&mut page.view), "nothing changed, nothing repaints");

    list(&page, shown, &["c"]);
    assert!(frame(&mut page.view));
    assert_eq!(laid_out(&page.view), Some(3));
    assert_eq!(reads(&page).0, 1, "a new latest message moves it again");
    page.view.resize(ambre_core::Size::new(
        ambre_core::Px::new(300),
        ambre_core::Px::new(400),
    ));
    assert!(frame(&mut page.view));
    assert_eq!(reads(&page).0, 0, "the same latest message moves it once");
}

/// The thread's region shows the thread from the events the content
/// canvas drains (`MURMURE-420`). It marks the thread read once per last
/// reply (`MURMURE-497`).
#[test]
fn the_thread_region_shows_the_thread_through_the_same_list() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    let ada = Id::<User>::mint();
    let root = message(ada, Instant::<Authored>::new(0), "root");
    let segment = Id::<Segment>::mint();
    let messages = vec![root.clone()];
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    let replies =
        ["one", "two", "three"].map(|text| message(ada, Instant::<Authored>::new(1), text));
    let thread = Id::<Document>::mint();
    let ev = MurmureEvent::ThreadMessages {
        root: root.id,
        thread,
        messages: replies.to_vec(),
        first_unread: None,
    };
    send(&page, channel, ev);
    let mut thread_view = page.view.region(ambre_core::Size::new(
        ambre_core::Px::new(300),
        ambre_core::Px::new(400),
    ));
    page.pane.set(MurmurePane::Thread {
        channel,
        root: MessageRef {
            segment,
            message: root.id,
        },
    });
    assert!(frame(&mut page.view));
    assert!(frame(&mut thread_view));
    assert_eq!(laid_out(&page.view), Some(1));
    assert_eq!(laid_out(&thread_view), Some(3));
    assert_eq!(reads(&page), (1, 1), "each region moves its own cursor");
    assert!(!frame(&mut thread_view));
    assert_eq!(reads(&page), (0, 0));

    let ev = MurmureEvent::ThreadMessages {
        root: root.id,
        thread,
        messages: vec![message(ada, Instant::<Authored>::new(4), "four")],
        first_unread: None,
    };
    send(&page, channel, ev);
    page.view.update();
    assert!(frame(&mut thread_view), "the thread repaints on its reply");
    assert_eq!(laid_out(&thread_view), Some(4));
    assert_eq!(reads(&page), (0, 1), "a new last reply marks it again");
}

/// The unread line shows above the first unread message, and stays
/// after the list marks the channel read (`MURMURE-184`).
#[test]
fn the_unread_line_stays_after_the_channel_is_marked_read() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    let ada = Id::<User>::mint();
    let (read, unread) = (
        message(ada, Instant::<Authored>::new(0), "a"),
        message(ada, Instant::<Authored>::new(1), "b"),
    );
    let first = Some(unread.id);
    let segment = Id::<Segment>::mint();
    let messages = vec![read, unread];
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    send(&page, channel, MurmureEvent::FirstUnread { message: first });
    page.pane.set(MurmurePane::Channel { channel, at: None });
    let line = |view: &MurmureView| view.last_painted().map(|p| p.line_shown == OnScreen::Shown);
    assert!(frame(&mut page.view));
    assert_eq!(line(&page.view), Some(true));
    assert_eq!(reads(&page).0, 1);

    // The Logic thread answers the mark read: nothing is unread now.
    send(&page, channel, MurmureEvent::FirstUnread { message: None });
    assert!(frame(&mut page.view));
    assert_eq!(line(&page.view), Some(true), "held while on screen");

    page.pane.set(MurmurePane::ChannelList);
    assert!(frame(&mut page.view));
    page.pane.set(MurmurePane::Channel { channel, at: None });
    assert!(frame(&mut page.view));
    assert_eq!(line(&page.view), Some(false), "back, all is read");
}

/// A thread opened on new replies draws the unread line above its first
/// unread reply, and holds it once the thread is marked read. The channel
/// beside it draws no line of the thread (`MURMURE-915`).
#[test]
fn the_unread_line_of_a_thread_stays_after_the_thread_is_marked_read() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    let ada = Id::<User>::mint();
    let root = message(ada, Instant::<Authored>::new(0), "root");
    let segment = Id::<Segment>::mint();
    let messages = vec![root.clone()];
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    let replies = ["read", "new"].map(|text| message(ada, Instant::<Authored>::new(1), text));
    let thread = Id::<Document>::mint();
    let replied = |first_unread| MurmureEvent::ThreadMessages {
        root: root.id,
        thread,
        messages: replies.to_vec(),
        first_unread,
    };
    send(&page, channel, replied(Some(replies[1].id)));
    let mut thread_view = page.view.region(ambre_core::Size::new(
        ambre_core::Px::new(300),
        ambre_core::Px::new(400),
    ));
    page.pane.set(MurmurePane::Thread {
        channel,
        root: MessageRef {
            segment,
            message: root.id,
        },
    });
    let line = |view: &MurmureView| view.last_painted().map(|p| p.line_shown == OnScreen::Shown);
    assert!(frame(&mut page.view));
    assert!(frame(&mut thread_view));
    assert_eq!(line(&thread_view), Some(true));
    assert_eq!(
        line(&page.view),
        Some(false),
        "the channel keeps its own line"
    );
    assert_eq!(
        reads(&page).1,
        1,
        "the last reply shown marks the thread read"
    );

    // The Logic thread answers the mark read: nothing is unread now.
    send(&page, channel, replied(None));
    page.view.update();
    assert!(frame(&mut thread_view));
    assert_eq!(line(&thread_view), Some(true), "held while on screen");
    let up = InputEvent::Key {
        key: Key::PageUp,
        mods: ModifierKeys::SHIFT,
    };
    assert!(thread_view.handle_input(&up).is_yes());
    assert_eq!(
        thread_view.resting_on().map(|(key, _)| key),
        Some(RowKey::Message(replies[1].id)),
        "Shift+Page Up rests the thread on its line (`MURMURE-175`)"
    );

    page.pane.set(MurmurePane::Channel { channel, at: None });
    assert!(frame(&mut thread_view));
    page.pane.set(MurmurePane::Thread {
        channel,
        root: MessageRef {
            segment,
            message: root.id,
        },
    });
    assert!(frame(&mut thread_view));
    assert_eq!(line(&thread_view), Some(false), "reopened, all is read");
}

/// Plan a frame and paint it with the faces the page ships, so a point
/// falls on the bytes a reader sees there.
fn frame_with_fonts(view: &mut MurmureView) {
    view.update();
    view.plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
    let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
    let mut surface = RecordingSurface::new();
    view.paint_content(&mut surface, &mut font_cx, &mut cache, None);
}

fn mouse(view: &mut MurmureView, down: (f64, f64), up: (f64, f64)) {
    let (x, y) = down;
    let press = InputEvent::PointerDown {
        at: pointer(x, y),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    assert!(
        !view.handle_input(&press).is_yes(),
        "the press is the page's"
    );
    assert!(view.drags_text());
    let (x, y) = up;
    if up != down {
        let _ = view.handle_input(&InputEvent::PointerMove { at: pointer(x, y) });
    }
    let release = InputEvent::PointerUp {
        at: pointer(x, y),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    let _ = view.handle_input(&release);
    assert!(!view.drags_text());
}

/// `MURMURE-425` to `MURMURE-427`: a mouse drag across two messages
/// selects their text, and a copy reads each under its author and its
/// time. Neither the drag, its paints nor the copy send a command, and
/// a click clears the selection.
#[test]
fn a_drag_selects_text_that_a_copy_reads_and_sends_nothing() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    list(&page, channel, &["hello", "world"]);
    page.pane.set(MurmurePane::Channel { channel, at: None });
    frame_with_fonts(&mut page.view);
    assert_eq!(reads(&page).0, 1);
    let rows = spans(&page.view.last_painted().expect("painted").rows);
    let [(_, _, first), (_, top, second)] = rows.as_slice() else {
        panic!("two rows: {rows:?}");
    };
    let press = (f64::from(SPACE_8), f64::from(first - SPACE_2 - 2.0));
    let release = (290.0, f64::from((top + second) / 2.0));
    mouse(&mut page.view, press, release);
    frame_with_fonts(&mut page.view);
    let copied = page.view.copy();
    assert_eq!(copied.as_deref(), Some("Ada, t\nhello\n\nAda, t\nworld"));
    assert!(
        page.commands.try_recv().is_err(),
        "the selection sent nothing"
    );

    mouse(&mut page.view, press, press);
    frame_with_fonts(&mut page.view);
    assert_eq!(page.view.copy(), None, "a click clears it");
    assert!(page.commands.try_recv().is_err());
}

/// A click or a tap on a link opens its address, and sends nothing
/// (`MURMURE-567`, `MURMURE-568`). A click beside it, a drag over it and
/// an address the write rule refuses open nothing.
#[test]
fn a_click_on_a_link_opens_its_address_and_sends_nothing() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    let link = |text: &str, address: &str, range| {
        let mut sent = message(Id::<User>::mint(), Instant::<Authored>::new(0), text);
        sent.styles = vec![StyleMark {
            style: TextStyle::Link(address.into()),
            range,
        }];
        sent
    };
    let messages = vec![
        link(
            "bad x",
            "javascript:alert(1)",
            Span::<Char>::from_usize_range(0..3),
        ),
        link(
            "see site now",
            "https://ambre.dev",
            Span::<Char>::from_usize_range(4..8),
        ),
    ];
    let segment = Id::<Segment>::mint();
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    page.pane.set(MurmurePane::Channel { channel, at: None });
    frame_with_fonts(&mut page.view);
    assert_eq!(reads(&page).0, 1);
    let rows = spans(&page.view.last_painted().expect("painted").rows);
    let [(_, _, first), (_, _, second)] = rows.as_slice() else {
        panic!("two rows: {rows:?}");
    };
    let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
    let mut x_after = |text| {
        let width = crate::ui::paint::shape(
            &mut font_cx,
            &mut cache,
            text,
            FONT_BODY,
            Px::<View>::new(284.0),
            ambre_canvas::Weight::Regular,
        );
        f64::from(crate::ui::paint::TEXT_LEFT.get() + width.width())
    };
    let pad = crate::ui::paint::ROW_PAD.get();
    let on_link = (x_after("see si"), f64::from(second - pad - 6.0));
    let beside = (x_after("s"), on_link.1);
    let on_bad = (x_after("b"), f64::from(first - pad - 6.0));

    for at in [beside, on_bad] {
        mouse(&mut page.view, at, at);
        frame_with_fonts(&mut page.view);
    }
    mouse(&mut page.view, beside, on_link);
    frame_with_fonts(&mut page.view);
    assert!(page.view.copy().is_some(), "the drag selects");
    assert!(page.opened.borrow().is_empty(), "nothing opened");

    mouse(&mut page.view, on_link, on_link);
    frame_with_fonts(&mut page.view);
    page.view.touch_down(
        pointer(on_link.0 as f32, on_link.1 as f32),
        Instant::<PageLoad>::new(0.0),
    );
    assert!(page.view.touch_up(Instant::<PageLoad>::new(50.0)).is_some());
    frame_with_fonts(&mut page.view);
    let opened = page.opened.borrow().clone();
    assert_eq!(
        opened,
        [
            ambre_core::LinkUrl::from("https://ambre.dev"),
            ambre_core::LinkUrl::from("https://ambre.dev")
        ]
    );
    assert!(page.commands.try_recv().is_err(), "the opens sent nothing");
}

/// `MURMURE-898`, `MURMURE-899`: a link that reads `https://bank.example`
/// opens another host. The pointer over it shows its target, and off it hides
/// it. A click asks the page first and names that host, and opens nothing.
/// A long press on an ordinary link shows its target and opens nothing; a tap
/// on it opens it at once.
#[test]
fn a_link_shows_its_target_and_asks_before_another_host_opens() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    let link = |text: &str, address: &str| {
        let mut sent = message(Id::<User>::mint(), Instant::<Authored>::new(0), text);
        sent.styles = vec![StyleMark {
            style: TextStyle::Link(address.into()),
            range: Span::<Char>::from_usize_range(0..text.chars().count()),
        }];
        sent
    };
    let messages = vec![
        link("https://bank.example", "https://attacker.example/login"),
        link("our site", "https://ambre.dev"),
    ];
    let segment = Id::<Segment>::mint();
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    page.pane.set(MurmurePane::Channel { channel, at: None });
    frame_with_fonts(&mut page.view);
    let rows = spans(&page.view.last_painted().expect("painted").rows);
    let [(_, _, first), (_, _, second)] = rows.as_slice() else {
        panic!("two rows: {rows:?}");
    };
    let pad = crate::ui::paint::ROW_PAD.get();
    let x = f64::from(crate::ui::paint::TEXT_LEFT.get() + 6.0);
    let on_bank = (x, f64::from(first - pad - 6.0));
    let on_site = (x, f64::from(second - pad - 6.0));
    let away = (
        f64::from(crate::ui::paint::TEXT_LEFT.get() - 20.0),
        on_bank.1,
    );
    let attacker = ambre_core::LinkUrl::from("https://attacker.example/login");

    for at in [on_bank, on_bank, away] {
        let moved = page.view.handle_input(&InputEvent::PointerMove {
            at: pointer(at.0, at.1),
        });
        assert!(!moved.is_yes(), "a move is the page's too");
    }
    assert_eq!(*page.targets.borrow(), [Some(attacker.clone()), None]);

    mouse(&mut page.view, on_bank, on_bank);
    frame_with_fonts(&mut page.view);
    assert!(page.opened.borrow().is_empty(), "nothing opened");
    let checked = page.checked.borrow().clone();
    let [check] = checked.as_slice() else {
        panic!("one question: {checked:?}");
    };
    assert_eq!(check.address, attacker);
    assert_eq!(check.opens.as_str(), "attacker.example");
    assert_eq!(check.reads.as_str(), "bank.example");

    let site = ambre_core::LinkUrl::from("https://ambre.dev");
    let at = pointer(on_site.0, on_site.1);
    page.view.touch_down(at, Instant::<PageLoad>::new(1_000.0));
    assert!(
        page.view
            .touch_up(Instant::<PageLoad>::new(1_600.0))
            .is_none()
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(page.targets.borrow().last(), Some(&Some(site.clone())));
    assert!(
        page.opened.borrow().is_empty(),
        "a long press opens nothing"
    );
    page.view.touch_down(at, Instant::<PageLoad>::new(2_000.0));
    assert!(
        page.view
            .touch_up(Instant::<PageLoad>::new(2_050.0))
            .is_some()
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(*page.opened.borrow(), [site]);
    assert_eq!(
        page.checked.borrow().len(),
        1,
        "an ordinary link asks nothing"
    );
}

/// `MURMURE-746`: a click on `Join` of a call card hands the page its
/// call and its channel, once.
#[test]
fn a_click_on_join_hands_the_page_the_call_and_its_channel() {
    let mut page = page();
    let (me, lea) = (Id::<User>::mint(), Id::<User>::mint());
    page.me.set(Some(me));
    let channel = Id::<Channel>::mint();
    let call = Id::<ambre_core::id::Call>::mint();
    let mut card = message(lea, Instant::<Authored>::new(1), "");
    card.call = Some(crate::message::CallView {
        call,
        end: crate::message::CallEnd::Open,
        members: Some(ambre_bus::CallMembers::Live(vec![lea])),
    });
    let segment = Id::<Segment>::mint();
    send(
        &page,
        channel,
        MurmureEvent::Messages {
            segment,
            messages: vec![card],
        },
    );
    page.pane.set(MurmurePane::Channel { channel, at: None });
    frame_with_fonts(&mut page.view);
    let rows = spans(&page.view.last_painted().expect("painted").rows);
    let [(_, _, bottom)] = rows.as_slice() else {
        panic!("one row: {rows:?}");
    };
    // The button sits at the right of the card, half a card above the
    // foot of the row. The scan walks left until a click lands on it.
    let y = f64::from(bottom - crate::ui::paint::ROW_PAD.get() - 28.0);
    let mut x = 296.0;
    while page.joined.borrow().is_empty() && x > 0.0 {
        mouse(&mut page.view, (x, y), (x, y));
        frame_with_fonts(&mut page.view);
        x -= 6.0;
    }
    assert_eq!(page.joined.borrow().as_slice(), [(call, channel)]);
}

/// A click on a reaction chip adds the member's reaction when theirs is
/// not in it, and takes it away when it is (`MURMURE-140`).
#[test]
fn a_click_on_a_chip_adds_or_takes_away_the_members_reaction() {
    let mut page = page();
    let (me, ada) = (Id::<User>::mint(), Id::<User>::mint());
    page.me.set(Some(me));
    let channel = Id::<Channel>::mint();
    let mut reacted = message(ada, Instant::<Authored>::new(1), "hello");
    reacted.reactions = vec![
        crate::message::Reaction {
            emoji: ambre_bus::Emoji::from("\u{1F44D}"),
            users: vec![ada],
        },
        crate::message::Reaction {
            emoji: ambre_bus::Emoji::from("\u{1F389}"),
            users: vec![me],
        },
    ];
    let id = reacted.id;
    let segment = Id::<Segment>::mint();
    let messages = vec![reacted];
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    page.pane.set(MurmurePane::Channel { channel, at: None });
    frame_with_fonts(&mut page.view);
    reads(&page);
    let rows = spans(&page.view.last_painted().expect("painted").rows);
    let [(_, _, bottom)] = rows.as_slice() else {
        panic!("one row: {rows:?}");
    };
    let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
    let first = crate::ui::paint::shape(
        &mut font_cx,
        &mut cache,
        "\u{1F44D} 1",
        FONT_UI,
        Px::<View>::new(284.0),
        ambre_canvas::Weight::Bold,
    );
    use crate::ui::paint::{PILL_GAP, ROW_PAD, TEXT_LEFT};
    let y = f64::from(bottom - ROW_PAD.get() - 2.0);
    let on_first = (f64::from(TEXT_LEFT.get() + 2.0), y);
    let on_second = (
        f64::from(TEXT_LEFT.get() + first.width() + 2.0 * SPACE_4 + PILL_GAP.get() + 2.0),
        y,
    );
    let mut clicked = Vec::new();
    for at in [on_first, on_second] {
        mouse(&mut page.view, at, at);
        frame_with_fonts(&mut page.view);
        while let Ok(command) = page.commands.try_recv() {
            if let LogicCommand::Channel { command, .. } = command {
                clicked.push(command);
            }
        }
    }
    let at = MessageAt::Segment(segment);
    let [
        MurmureCommand::React {
            at: added_at,
            message: added,
            emoji: thumbs,
            ..
        },
        MurmureCommand::Unreact {
            at: removed_at,
            message: removed,
            emoji: party,
        },
    ] = clicked.as_slice()
    else {
        panic!("one reaction added, one taken away: {clicked:?}");
    };
    assert_eq!((*added_at, *added, thumbs.as_str()), (at, id, "\u{1F44D}"));
    assert_eq!(
        (*removed_at, *removed, party.as_str()),
        (at, id, "\u{1F389}")
    );
}

/// Ctrl and `;` in the composer opens the picker for its region, and a
/// pick goes in at the caret of that region alone (`MURMURE-139`).
#[test]
fn a_picked_emoji_goes_in_at_the_caret() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    type_slowly(&mut page, "ab");
    key(
        &mut page,
        Key::ArrowLeft,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    assert!(key(
        &mut page,
        Key::Char(KeyChar::new(';')),
        ModifierKeys::PRIMARY,
        Instant::<PageLoad>::new(0.0)
    ));
    assert_eq!(*page.asked_emoji.borrow(), [Region::Channel]);
    *page.emoji.borrow_mut() = Some((Region::Thread, ambre_bus::Emoji::from("\u{1F680}")));
    frame_with_fonts(&mut page.view);
    assert_eq!(page.view.composer().draft(channel).as_deref(), Some("ab"));
    *page.emoji.borrow_mut() = Some((Region::Channel, ambre_bus::Emoji::from("\u{1F680}")));
    frame_with_fonts(&mut page.view);
    assert_eq!(
        page.view.composer().draft(channel).as_deref(),
        Some("a\u{1F680}b")
    );
    assert!(page.emoji.borrow().is_none(), "the pick is taken once");
}

/// A drag past the top of the list scrolls it under the pointer, and a
/// drag inside it does not.
#[test]
fn a_drag_past_the_top_scrolls_the_list_under_it() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    list(&page, channel, &["hello"; 100]);
    page.pane.set(MurmurePane::Channel { channel, at: None });
    frame(&mut page.view);
    mouse(&mut page.view, (10.0, 200.0), (10.0, 300.0));
    frame(&mut page.view);
    assert_eq!(page.view.resting_on(), None, "still on the latest row");
    mouse(&mut page.view, (10.0, 200.0), (10.0, -50.0));
    frame(&mut page.view);
    assert!(page.view.resting_on().is_some(), "the list moved up");
}

/// `BUS-011`, `BUS-022`: a full channel holds a channel command in the
/// outbox rather than drop it. The page takes no input while it holds
/// one, and a frame after the channel drains sends it.
#[test]
fn a_full_channel_holds_a_channel_command_and_the_page_takes_no_input() {
    let (mut page, channel, _) = long_channel(200);
    frame(&mut page.view);
    while page.commands.try_recv().is_ok() {}
    let mark = || LogicCommand::Channel {
        channel_id: channel,
        command: MurmureCommand::MarkUnread {
            segment: Id::<Segment>::mint(),
            message: Id::<Message>::mint(),
        },
    };
    // The page's queue holds sixty-four commands, so the last one waits.
    for _ in 0..65 {
        page.view.send(mark());
    }
    assert!(page.view.busy(), "the last mark waits in the outbox");
    wheel(&mut page, -3.0, 1, Instant::<PageLoad>::new(10.0));
    frame(&mut page.view);
    assert_eq!(
        page.view.resting_on(),
        None,
        "the refused wheel moved nothing"
    );
    assert_eq!(
        std::iter::from_fn(|| page.commands.try_recv().ok()).count(),
        64
    );
    frame(&mut page.view);
    assert!(!page.view.busy(), "the frame sent what the outbox held");
    assert!(page.commands.try_recv().is_ok());
    wheel(&mut page, -3.0, 1, Instant::<PageLoad>::new(20.0));
    frame(&mut page.view);
    assert!(
        page.view.resting_on().is_some(),
        "a free page takes the wheel"
    );
}

/// `BUS-024`: a full channel drops a typing beat rather than hold it, so
/// the page stays free and the next key offers the beat again.
#[test]
fn a_full_channel_drops_a_typing_beat_and_holds_nothing() {
    let page = page_over(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<1>());
    let beat = || LogicCommand::Channel {
        channel_id: Id::<Channel>::mint(),
        command: MurmureCommand::Typing {
            now: Instant::<Authored>::new(0),
            thread: None,
        },
    };
    page.view.send_lossy(beat());
    page.view.send_lossy(beat());
    assert!(!page.view.busy());
    assert!(page.commands.try_recv().is_ok());
    assert!(
        page.commands.try_recv().is_err(),
        "the second beat was dropped"
    );
}

/// A wheel event at `now`, `delta_mode` as the browser names it.
fn wheel(page: &mut Page, dy: f64, delta_mode: u32, now: Instant<PageLoad>) -> bool {
    page.clock.set(now);
    let ev = InputEvent::Wheel {
        delta: ambre_canvas::WheelDelta::new(
            ambre_core::Vector::new(
                ambre_canvas::WheelAmount::new(0.0),
                ambre_canvas::WheelAmount::new(dy),
            ),
            ambre_canvas::WheelDeltaMode::from_dom(delta_mode),
        ),
        mods: ModifierKeys::NONE,
    };
    page.view.handle_input(&ev).is_yes()
}

/// `count` messages of one author, written from `from` on, in one new
/// segment of `channel`.
fn segment(page: &Page, channel: Id<Channel>, from: u64, count: u64) -> Vec<MessageView> {
    fill(page, channel, Id::<Segment>::mint(), from, count)
}

/// [`segment`], under the identifier `segment`.
fn fill(
    page: &Page,
    channel: Id<Channel>,
    segment: Id<Segment>,
    from: u64,
    count: u64,
) -> Vec<MessageView> {
    let ada = Id::<User>::mint();
    let messages: Vec<_> = (from..from + count)
        .map(|ts| message(ada, Instant::<Authored>::new(ts), "hello"))
        .collect();
    let ev = MurmureEvent::Messages {
        segment,
        messages: messages.clone(),
    };
    send(page, channel, ev);
    messages
}

/// The segments the view asked to load before, since the last call.
fn older(page: &Page) -> Vec<Id<Segment>> {
    let mut asked = Vec::new();
    while let Ok(command) = page.commands.try_recv() {
        if let LogicCommand::Channel {
            command: MurmureCommand::LoadOlder { segment },
            ..
        } = command
        {
            asked.push(segment);
        }
    }
    asked
}

fn shown(view: &MurmureView) -> Painted {
    view.last_painted().expect("a paint")
}

/// A channel of `count` messages on screen, at its latest.
fn long_channel(count: u64) -> (Page, Id<Channel>, Vec<MessageView>) {
    let page = page();
    let channel = Id::<Channel>::mint();
    let messages = segment(&page, channel, 1_000, count);
    page.pane.set(MurmurePane::Channel { channel, at: None });
    (page, channel, messages)
}

/// At the bottom, a new message scrolls into view and is read
/// (`MURMURE-189`).
#[test]
fn a_new_message_scrolls_into_view_at_the_bottom() {
    let (mut page, channel, _) = long_channel(200);
    assert!(frame(&mut page.view));
    assert_eq!(page.view.resting_on(), None);
    assert_eq!(reads(&page).0, 1);
    segment(&page, channel, 5_000, 1);
    assert!(frame(&mut page.view));
    assert_eq!(shown(&page.view).latest_shown, OnScreen::Shown);
    assert_eq!(page.view.resting_on(), None);
    assert_eq!(reads(&page).0, 1, "the new message shows, and is read");
}

/// Higher up, a new message moves nothing on screen and marks nothing
/// read (`MURMURE-190`).
#[test]
fn a_new_message_leaves_a_reader_higher_up_in_place() {
    let (mut page, channel, _) = long_channel(200);
    frame(&mut page.view);
    reads(&page);
    assert!(
        wheel(&mut page, -3.0, 1, Instant::<PageLoad>::new(10.0)),
        "the wheel is taken"
    );
    assert!(frame(&mut page.view));
    let rested = page.view.resting_on().expect("resting higher up");
    assert_eq!(shown(&page.view).latest_shown, OnScreen::Hidden);
    segment(&page, channel, 5_000, 1);
    assert!(frame(&mut page.view));
    assert_eq!(page.view.resting_on(), Some(rested));
    assert_eq!(reads(&page).0, 0, "the latest message is not on screen");
}

/// Reaching the oldest row asks for the segment before it, once per
/// segment (`MURMURE-191`). The rows it brings land above, and nothing
/// on screen moves (`MURMURE-192`).
#[test]
fn the_oldest_row_asks_for_the_segment_before_and_its_rows_move_nothing() {
    let (mut page, channel, _) = long_channel(200);
    frame(&mut page.view);
    assert_eq!(older(&page), [], "the oldest row is far above");
    wheel(&mut page, -100_000.0, 0, Instant::<PageLoad>::new(10.0));
    assert!(frame(&mut page.view));
    assert_eq!(shown(&page.view).oldest_shown, OnScreen::Shown);
    let oldest = page
        .view
        .lists
        .borrow()
        .conversations
        .channel(channel)
        .and_then(|l| l.oldest_segment());
    assert_eq!(older(&page), oldest.into_iter().collect::<Vec<_>>());
    wheel(&mut page, -50.0, 0, Instant::<PageLoad>::new(20.0));
    assert!(frame(&mut page.view));
    assert_eq!(older(&page), [], "asked once for this segment");
    let rested = page.view.resting_on().expect("resting at the top");

    let before = Id::<Segment>::mint();
    let segments = [before].into_iter().chain(oldest).collect();
    send(&page, channel, MurmureEvent::SegmentOrder { segments });
    fill(&page, channel, before, 0, 50);
    assert!(frame(&mut page.view));
    assert_eq!(
        page.view.resting_on(),
        Some(rested),
        "the rows above move nothing"
    );
    assert_eq!(shown(&page.view).oldest_shown, OnScreen::Hidden);
    wheel(&mut page, -100_000.0, 0, Instant::<PageLoad>::new(30.0));
    assert!(frame(&mut page.view));
    assert_eq!(older(&page).len(), 1, "the new oldest segment asks again");
}

/// A trackpad glide that pauses keeps the list moving through the
/// shared model; a notch never does (`MURMURE-417`).
#[test]
fn a_paused_glide_coasts_and_a_notch_never_does() {
    let (mut page, _, _) = long_channel(400);
    frame(&mut page.view);
    wheel(&mut page, -2_000.0, 0, Instant::<PageLoad>::new(10.0));
    frame_at(&mut page.view, Instant::<PageLoad>::new(10.0));
    for (i, now) in [1_000.0, 1_010.0, 1_020.0].into_iter().enumerate() {
        wheel(&mut page, -10.0, 0, Instant::<PageLoad>::new(now));
        frame_at(&mut page.view, Instant::<PageLoad>::new(now + i as f64));
    }
    let paused = page.view.resting_on();
    frame_at(&mut page.view, Instant::<PageLoad>::new(1_100.0));
    assert!(page.view.scrolling());
    frame_at(&mut page.view, Instant::<PageLoad>::new(1_116.0));
    frame_at(&mut page.view, Instant::<PageLoad>::new(1_132.0));
    assert_ne!(page.view.resting_on(), paused, "the glide coasts on");

    page.view.kinetic.stop();
    wheel(&mut page, -1.0, 1, Instant::<PageLoad>::new(2_000.0));
    frame_at(&mut page.view, Instant::<PageLoad>::new(2_000.0));
    let notched = page.view.resting_on();
    assert!(!page.view.scrolling());
    frame_at(&mut page.view, Instant::<PageLoad>::new(2_200.0));
    assert_eq!(page.view.resting_on(), notched, "a notch leaves no motion");
}

/// A motion that meets the latest row stops there.
#[test]
fn a_motion_stops_at_the_latest_row() {
    let (mut page, _, _) = long_channel(400);
    frame(&mut page.view);
    wheel(&mut page, -60.0, 0, Instant::<PageLoad>::new(10.0));
    frame_at(&mut page.view, Instant::<PageLoad>::new(10.0));
    for now in [1_000.0, 1_010.0, 1_020.0] {
        wheel(&mut page, 10.0, 0, Instant::<PageLoad>::new(now));
    }
    let mut now = 1_100.0;
    while now < 1_300.0 {
        frame_at(&mut page.view, Instant::<PageLoad>::new(now));
        now += 16.0;
    }
    assert_eq!(page.view.resting_on(), None);
    assert!(!page.view.scrolling(), "the edge stops the motion");
}

/// A key pressed at `now`, with `mods` held.
fn key(page: &mut Page, key: Key, mods: Flags<ModifierKeys>, now: Instant<PageLoad>) -> bool {
    page.clock.set(now);
    let ev = InputEvent::Key { key, mods };
    page.view.handle_input(&ev).is_yes()
}

/// Page Up rests the list where a wheel step of one page does, through
/// the same model, and Page Down brings it back (`MURMURE-504`). A key
/// with a modifier stays the browser's.
#[test]
fn page_up_and_page_down_move_the_list_by_one_viewport() {
    let (mut paged, _, paged_rows) = long_channel(400);
    let (mut wheeled, _, wheeled_rows) = long_channel(400);
    frame(&mut paged.view);
    frame(&mut wheeled.view);
    assert!(key(
        &mut paged,
        Key::PageUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(10.0)
    ));
    assert!(wheel(&mut wheeled, -1.0, 2, Instant::<PageLoad>::new(10.0)));
    frame_at(&mut paged.view, Instant::<PageLoad>::new(10.0));
    frame_at(&mut wheeled.view, Instant::<PageLoad>::new(10.0));
    // The two lists hold the same rows under other ids: compare places.
    let place = |view: &MurmureView, rows: &[MessageView]| {
        let (key, y) = view.resting_on().expect("a page up leaves the latest row");
        let index = rows.iter().position(|m| RowKey::Message(m.id) == key);
        (index.expect("a message row"), y)
    };
    assert_eq!(
        place(&paged.view, &paged_rows),
        place(&wheeled.view, &wheeled_rows)
    );
    assert!(!paged.view.scrolling(), "a page leaves no motion");

    assert!(key(
        &mut paged,
        Key::PageDown,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(20.0)
    ));
    frame_at(&mut paged.view, Instant::<PageLoad>::new(20.0));
    assert_eq!(shown(&paged.view).latest_shown, OnScreen::Shown);
    assert!(
        !key(
            &mut paged,
            Key::PageUp,
            ModifierKeys::PRIMARY,
            Instant::<PageLoad>::new(30.0)
        ),
        "the browser's chord"
    );
    assert!(!key(
        &mut paged,
        Key::Char(KeyChar::A),
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(30.0)
    ));
}

/// End, a click on the control or a tap on it brings back the latest
/// message. The control shows only while the list rests higher up
/// (`MURMURE-505`).
#[test]
fn end_or_the_control_brings_back_the_latest_message() {
    let (mut page, _, _) = long_channel(400);
    frame(&mut page.view);
    assert_eq!(page.view.jump, None, "no control at the latest message");
    let centre = |view: &MurmureView| view.jump.expect("a control").center();
    let up = |page: &mut Page| {
        key(
            page,
            Key::PageUp,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(10.0),
        );
        frame(&mut page.view);
        assert_eq!(shown(&page.view).latest_shown, OnScreen::Hidden);
    };

    up(&mut page);
    assert!(key(
        &mut page,
        Key::End,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(20.0)
    ));
    frame(&mut page.view);
    assert_eq!(shown(&page.view).latest_shown, OnScreen::Shown);
    assert_eq!(page.view.resting_on(), None);
    assert_eq!(page.view.jump, None);

    up(&mut page);
    let at = centre(&page.view);
    let click = InputEvent::PointerUp {
        at: pointer(at.x, at.y),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    assert!(
        page.view.handle_input(&click).is_yes(),
        "the click is taken"
    );
    frame(&mut page.view);
    assert_eq!(shown(&page.view).latest_shown, OnScreen::Shown);

    up(&mut page);
    let at = centre(&page.view);
    page.view.touch_down(
        pointer(at.x as f32, at.y as f32),
        Instant::<PageLoad>::new(100.0),
    );
    assert_eq!(
        page.view.touch_up(Instant::<PageLoad>::new(150.0)),
        None,
        "the tap is taken"
    );
    frame(&mut page.view);
    assert_eq!(shown(&page.view).latest_shown, OnScreen::Shown);
}

/// A jump marks read only the latest message it showed. Pages that stop
/// short of a new message mark nothing, and End marks it once it paints
/// (`MURMURE-506`).
#[test]
fn a_jump_marks_read_only_what_it_showed() {
    let (mut page, channel, _) = long_channel(400);
    frame(&mut page.view);
    assert_eq!(reads(&page).0, 1);
    for now in [10.0, 20.0, 30.0] {
        key(
            &mut page,
            Key::PageUp,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(now),
        );
        frame_at(&mut page.view, Instant::<PageLoad>::new(now));
    }
    segment(&page, channel, 5_000, 1);
    key(
        &mut page,
        Key::PageDown,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(40.0),
    );
    frame_at(&mut page.view, Instant::<PageLoad>::new(40.0));
    assert_eq!(shown(&page.view).latest_shown, OnScreen::Hidden);
    assert_eq!(
        reads(&page).0,
        0,
        "the page stopped short of the new message"
    );
    key(
        &mut page,
        Key::End,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(50.0),
    );
    assert_eq!(reads(&page).0, 0, "nothing is read before it paints");
    frame_at(&mut page.view, Instant::<PageLoad>::new(50.0));
    assert_eq!(reads(&page).0, 1, "the new message showed, and is read");
}

/// The key of the message at `index` of `rows`.
fn row(rows: &[MessageView], index: usize) -> Option<RowKey> {
    rows.get(index).map(|m| RowKey::Message(m.id))
}

/// Up and Down move the focus one message at a time, from the last row
/// on screen. A screen reader hears each one it reaches. The list
/// follows the focus up, and keeps the focused row on screen
/// (`MURMURE-205`, `MURMURE-207`).
#[test]
fn up_and_down_move_the_focus_and_say_each_message() {
    let (mut page, _, rows) = long_channel(400);
    frame(&mut page.view);
    assert_eq!(page.view.focused(), None);
    assert!(
        key(
            &mut page,
            Key::ArrowUp,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(10.0)
        ),
        "the key is taken"
    );
    assert_eq!(
        page.view.focused(),
        row(&rows, 399),
        "the last row on screen"
    );
    assert_eq!(
        page.said.borrow().last().map(String::as_str),
        Some("Ada, t: hello")
    );
    key(
        &mut page,
        Key::ArrowUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(20.0),
    );
    assert_eq!(page.view.focused(), row(&rows, 398));
    key(
        &mut page,
        Key::ArrowDown,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(30.0),
    );
    key(
        &mut page,
        Key::ArrowDown,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(40.0),
    );
    assert_eq!(
        page.view.focused(),
        row(&rows, 399),
        "the latest is the end"
    );
    assert_eq!(page.said.borrow().len(), 4, "each move is said");
    for step in 0..60 {
        key(
            &mut page,
            Key::ArrowUp,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(50.0 + f64::from(step)),
        );
        frame(&mut page.view);
        frame(&mut page.view);
        let (top, bottom) = focus_of(&shown(&page.view)).expect("the focus on screen");
        assert!(top >= -1.0 && bottom <= 401.0, "{step}: {top} {bottom}");
    }
    assert_eq!(page.view.focused(), row(&rows, 339));
    assert!(
        shown(&page.view).latest_shown == OnScreen::Hidden,
        "the list followed the focus up"
    );
}

/// Moving the focus moves no read cursor: a list higher up, short of a
/// new message, reads nothing however the focus moves (`MURMURE-206`).
#[test]
fn moving_the_focus_moves_no_read_cursor() {
    let (mut page, channel, _) = long_channel(400);
    frame(&mut page.view);
    assert_eq!(reads(&page).0, 1);
    for now in [10.0, 20.0] {
        key(
            &mut page,
            Key::PageUp,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(now),
        );
        frame_at(&mut page.view, Instant::<PageLoad>::new(now));
    }
    segment(&page, channel, 5_000, 1);
    for (step, arrow) in [
        Key::ArrowUp,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::ArrowDown,
        Key::ArrowDown,
    ]
    .into_iter()
    .enumerate()
    {
        key(
            &mut page,
            arrow,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(30.0 + step as f64),
        );
        frame(&mut page.view);
    }
    assert!(page.view.focused().is_some());
    assert_eq!(shown(&page.view).latest_shown, OnScreen::Hidden);
    assert_eq!(reads(&page).0, 0, "the focus read nothing");
}

/// At the bottom a new message is said, and the focus stays where it
/// was. The list a channel first shows is not news, and a reader higher
/// up hears no message (`MURMURE-208`, `MURMURE-209`).
#[test]
fn a_new_message_is_said_at_the_bottom_and_leaves_the_focus() {
    let (mut page, channel, _) = long_channel(50);
    frame(&mut page.view);
    assert!(page.said.borrow().is_empty(), "the first list is not news");
    key(
        &mut page,
        Key::ArrowUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(10.0),
    );
    frame(&mut page.view);
    let focus = page.view.focused();
    page.said.borrow_mut().clear();
    segment(&page, channel, 5_000, 1);
    frame(&mut page.view);
    assert_eq!(*page.said.borrow(), ["Ada, t: hello"]);
    assert_eq!(page.view.focused(), focus, "the focus did not move");
    assert_eq!(page.view.resting_on(), None);

    key(
        &mut page,
        Key::PageUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(20.0),
    );
    frame_at(&mut page.view, Instant::<PageLoad>::new(20.0));
    page.said.borrow_mut().clear();
    segment(&page, channel, 6_000, 1);
    frame(&mut page.view);
    assert!(
        page.said.borrow().is_empty(),
        "a reader higher up hears none"
    );
}

/// The control back to the latest message is said once each time it
/// shows, with the key that reaches it (`MURMURE-509`).
#[test]
fn the_control_is_said_with_its_key_each_time_it_shows() {
    let (mut page, _, _) = long_channel(400);
    frame(&mut page.view);
    assert!(page.said.borrow().is_empty());
    key(
        &mut page,
        Key::PageUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(10.0),
    );
    frame_at(&mut page.view, Instant::<PageLoad>::new(10.0));
    key(
        &mut page,
        Key::PageUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(20.0),
    );
    frame_at(&mut page.view, Instant::<PageLoad>::new(20.0));
    assert_eq!(*page.said.borrow(), [ambre_commands::shown(&JUMP_HINT)]);
    assert!(ambre_commands::shown(&JUMP_HINT).contains("End"));
    assert!(key(
        &mut page,
        Key::End,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(30.0)
    ));
    frame_at(&mut page.view, Instant::<PageLoad>::new(30.0));
    key(
        &mut page,
        Key::PageUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(40.0),
    );
    frame_at(&mut page.view, Instant::<PageLoad>::new(40.0));
    assert_eq!(
        *page.said.borrow(),
        [
            ambre_commands::shown(&JUMP_HINT),
            ambre_commands::shown(&JUMP_HINT)
        ]
    );
}

/// The thread's list takes the keys the channel's list takes, and says
/// what it reaches. Its keys leave the channel's focus alone
/// (`MURMURE-510`).
#[test]
fn the_thread_takes_the_keys_of_the_channel() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    let ada = Id::<User>::mint();
    let root = message(ada, Instant::<Authored>::new(0), "root");
    let segment = Id::<Segment>::mint();
    let messages = vec![root.clone()];
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    let thread = Id::<Document>::mint();
    let replies: Vec<_> = (1..=200)
        .map(|ts| message(ada, Instant::<Authored>::new(ts), "hello"))
        .collect();
    let ev = MurmureEvent::ThreadMessages {
        root: root.id,
        thread,
        messages: replies.clone(),
        first_unread: None,
    };
    send(&page, channel, ev);
    let at = MessageRef {
        segment,
        message: root.id,
    };
    page.pane.set(MurmurePane::Thread { channel, root: at });
    let mut view = page.view.region(ambre_core::Size::new(
        ambre_core::Px::new(300),
        ambre_core::Px::new(200),
    ));
    frame(&mut page.view);
    frame(&mut view);
    assert!(page.said.borrow().is_empty(), "the first list is not news");

    let clock = Rc::clone(&page.clock);
    let press = |view: &mut MurmureView, key: Key, now: Instant<PageLoad>| {
        clock.set(now);
        let taken = view.handle_input(&InputEvent::Key {
            key,
            mods: ModifierKeys::NONE,
        });
        frame_at(view, now);
        taken.is_yes()
    };
    assert!(press(
        &mut view,
        Key::ArrowUp,
        Instant::<PageLoad>::new(10.0)
    ));
    assert_eq!(view.focused(), row(&replies, 199), "the last reply");
    assert_eq!(*page.said.borrow(), ["Ada, t: hello"]);
    assert!(press(
        &mut view,
        Key::PageUp,
        Instant::<PageLoad>::new(20.0)
    ));
    press(&mut view, Key::PageUp, Instant::<PageLoad>::new(30.0));
    assert_eq!(
        shown(&view).latest_shown,
        OnScreen::Hidden,
        "the pages moved the thread"
    );
    assert_eq!(
        page.said.borrow().last().map(String::as_str),
        Some(ambre_commands::shown(&JUMP_HINT))
    );
    assert!(press(&mut view, Key::End, Instant::<PageLoad>::new(40.0)));
    assert_eq!(
        shown(&view).latest_shown,
        OnScreen::Shown,
        "End is back at the latest reply"
    );
    assert_eq!(page.view.focused(), None, "the channel kept its own focus");

    page.said.borrow_mut().clear();
    let ev = MurmureEvent::ThreadMessages {
        root: root.id,
        thread,
        messages: vec![message(ada, Instant::<Authored>::new(500), "hello")],
        first_unread: None,
    };
    send(&page, channel, ev);
    frame(&mut page.view);
    frame(&mut view);
    assert_eq!(
        *page.said.borrow(),
        ["Ada, t: hello"],
        "a new reply is said"
    );
}

/// A finger drags the list, and one that never left the slop is a tap
/// (`MURMURE-417`).
#[test]
fn a_finger_drags_the_list_and_a_still_one_taps() {
    let (mut page, _, _) = long_channel(200);
    frame(&mut page.view);
    page.view
        .touch_down(pointer(10.0, 100.0), Instant::<PageLoad>::new(0.0));
    assert!(
        !page
            .view
            .touch_move(pointer(10.0, 102.0), Instant::<PageLoad>::new(10.0)),
        "inside the slop"
    );
    assert!(
        page.view
            .touch_move(pointer(10.0, 300.0), Instant::<PageLoad>::new(20.0))
    );
    frame_at(&mut page.view, Instant::<PageLoad>::new(20.0));
    assert!(
        page.view.resting_on().is_some(),
        "the list followed the finger"
    );
    page.view.touch_cancel();
    assert!(!page.view.scrolling());
    page.view
        .touch_down(pointer(10.0, 100.0), Instant::<PageLoad>::new(100.0));
    assert_eq!(
        page.view.touch_up(Instant::<PageLoad>::new(150.0)),
        Some(pointer(10.0, 100.0))
    );
    page.view
        .touch_down(pointer(10.0, 100.0), Instant::<PageLoad>::new(200.0));
    page.view
        .touch_move(pointer(10.0, 300.0), Instant::<PageLoad>::new(300.0));
    assert_eq!(page.view.touch_up(Instant::<PageLoad>::new(1_000.0)), None);
}

/// The middle height of the row at `index`, as the last paint placed it.
fn middle_of(view: &MurmureView, index: u32) -> f32 {
    let painted = shown(view);
    let &(_, top, bottom) = spans(&painted.rows)
        .iter()
        .find(|&&(i, _, _)| i == index)
        .expect("the row on screen");
    (top + bottom) / 2.0
}

fn button(page: &mut Page, button: PointerButton, y: f32) -> bool {
    let ev = InputEvent::PointerDown {
        at: pointer(10.0, y),
        button,
        mods: ModifierKeys::NONE,
    };
    page.view.handle_input(&ev).is_yes()
}

/// A channel shown with a band for `cause` at its top, then two messages.
/// Returns the page, the channel and the segment of the band.
fn banded(cause: Unreadable) -> (Page, Id<Channel>, Id<Segment>) {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    let ada = Id::<User>::mint();
    let messages = vec![
        message(ada, Instant::<Authored>::new(10), "a"),
        message(ada, Instant::<Authored>::new(11), "b"),
    ];
    let segment = Id::<Segment>::mint();
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    let older = Id::<Segment>::mint();
    let segments = vec![older, segment];
    send(&page, channel, MurmureEvent::SegmentOrder { segments });
    let band = MurmureEvent::Unreadable {
        segment: older,
        cause,
        from: Instant::<Authored>::new(0),
        to: Some(Instant::<Authored>::new(10)),
    };
    send(&page, channel, band);
    page.pane.set(MurmurePane::channel(channel));
    frame(&mut page.view);
    let _ = reads(&page);
    (page, channel, older)
}

/// The segments the view asked for again since the last call.
fn retried(page: &Page) -> Vec<(Id<Channel>, Id<Segment>)> {
    let mut asked = Vec::new();
    while let Ok(command) = page.commands.try_recv() {
        if let LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::Retry { segment },
        } = command
        {
            asked.push((channel_id, segment));
        }
    }
    asked
}

/// A click, a tap or Enter on a band asks for its segment again, and a
/// click on a message asks for nothing (`MURMURE-513`).
#[test]
fn a_click_a_tap_or_enter_on_a_band_asks_for_it_again() {
    let (mut page, channel, older) = banded(Unreadable::KeyNotReceived);
    let band_y = middle_of(&page.view, 0);
    let release = |y: f32| InputEvent::PointerUp {
        at: pointer(10.0, y),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    button(&mut page, PointerButton::Primary, band_y);
    assert!(page.view.handle_input(&release(band_y)).is_yes());
    assert_eq!(retried(&page), [(channel, older)]);

    let message_y = middle_of(&page.view, 1);
    button(&mut page, PointerButton::Primary, message_y);
    assert!(!page.view.handle_input(&release(message_y)).is_yes());
    assert!(retried(&page).is_empty(), "a message is no band");

    page.view
        .touch_down(pointer(10.0, band_y), Instant::<PageLoad>::new(0.0));
    assert_eq!(
        page.view.touch_up(Instant::<PageLoad>::new(50.0)),
        None,
        "the tap is taken"
    );
    assert_eq!(retried(&page), [(channel, older)]);

    assert!(
        !key(
            &mut page,
            Key::Enter,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(0.0)
        ),
        "no focus yet"
    );
    while page.view.focused() != Some(RowKey::Band(older)) {
        assert!(key(
            &mut page,
            Key::ArrowUp,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(0.0)
        ));
        frame(&mut page.view);
    }
    let _ = reads(&page);
    assert!(key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    assert_eq!(retried(&page), [(channel, older)]);
}

/// `MURMURE-1003`: a click, a tap or Enter on the line of a copy thrown away
/// opens its details. A line that names nobody opens nothing.
#[test]
fn a_click_a_tap_or_enter_on_a_refused_copy_opens_its_details() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    let ada = Id::<User>::mint();
    let segment = Id::<Segment>::mint();
    let messages = vec![message(ada, Instant::<Authored>::new(10), "a")];
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    page.pane.set(MurmurePane::channel(channel));
    let dropped = |author| MurmureEvent::SnapshotDropped {
        segment,
        author,
        reporter: None,
    };
    send(&page, channel, dropped(Some(ada)));
    frame(&mut page.view);
    let _ = reads(&page);
    let opened = |page: &Page| page.refused.borrow_mut().drain(..).count();
    let y = middle_of(&page.view, 1);
    let up = InputEvent::PointerUp {
        at: pointer(10.0, y),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    let zero = Instant::<PageLoad>::new(0.0);
    button(&mut page, PointerButton::Primary, y);
    assert!(page.view.handle_input(&up).is_yes());
    assert_eq!(opened(&page), 1, "a click");
    page.view.touch_down(pointer(10.0, y), zero);
    assert_eq!(page.view.touch_up(Instant::<PageLoad>::new(50.0)), None);
    assert_eq!(opened(&page), 1, "a tap");
    while page.view.focused() != Some(RowKey::Refused(segment)) {
        assert!(key(&mut page, Key::ArrowUp, ModifierKeys::NONE, zero));
        frame(&mut page.view);
    }
    assert!(key(&mut page, Key::Enter, ModifierKeys::NONE, zero));
    assert_eq!(opened(&page), 1, "Enter");

    send(&page, channel, dropped(None));
    frame(&mut page.view);
    let y = middle_of(&page.view, 1);
    page.view.touch_down(pointer(10.0, y), zero);
    let _ = page.view.touch_up(Instant::<PageLoad>::new(50.0));
    assert_eq!(opened(&page), 0, "nobody to name");
}

/// A segment before the history boundary stays closed: its band asks for
/// nothing, and the tap passes on (`MURMURE-513`).
#[test]
fn a_band_before_the_history_boundary_asks_for_nothing() {
    let (mut page, _, _) = banded(Unreadable::BeforeHistoryBoundary);
    let band_y = middle_of(&page.view, 0);
    page.view
        .touch_down(pointer(10.0, band_y), Instant::<PageLoad>::new(0.0));
    assert_eq!(
        page.view.touch_up(Instant::<PageLoad>::new(50.0)),
        Some(pointer(10.0, band_y))
    );
    assert!(retried(&page).is_empty());
}

/// A right-click on a message hands the page that message, where it lies
/// and its text (`MURMURE-422`). One off any message hands none, and a
/// left click hands nothing. No command leaves (`MURMURE-424`).
#[test]
fn a_right_click_hands_the_page_its_message_and_sends_nothing() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    let ada = Id::<User>::mint();
    let segment = Id::<Segment>::mint();
    let messages = vec![
        message(ada, Instant::<Authored>::new(0), "a"),
        message(ada, Instant::<Authored>::new(1), "b"),
    ];
    let second = messages[1].id;
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    page.pane.set(MurmurePane::channel(channel));
    frame(&mut page.view);
    let _ = reads(&page);

    let y = middle_of(&page.view, 1);
    assert!(!button(&mut page, PointerButton::Secondary, y));
    let target = MessageTarget {
        channel,
        at: MessageAt::Segment(segment),
        message: second,
        author: ada,
        text: "b".to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
        writer: Writer::Member,
        deleted: crate::message::Deletion::Live,
        pressed: None,
        canvas: CHANNEL_CANVAS,
        from_thread: None,
        call: None,
    };
    assert_eq!(page.acted.borrow().as_slice(), [Some(target)]);
    // A short list starts at the top: the foot of the region is empty
    // (`MURMURE-747`).
    let below = shown(&page.view)
        .rows
        .last()
        .map_or(0.0, |r| r.bounds.bottom.get())
        + 1.0;
    assert!(
        shown(&page.view)
            .rows
            .first()
            .is_some_and(|r| r.bounds.top.get() == 0.0)
    );
    button(&mut page, PointerButton::Secondary, below);
    assert_eq!(page.acted.borrow().last(), Some(&None), "off any message");
    button(&mut page, PointerButton::Primary, y);
    assert_eq!(page.acted.borrow().len(), 2, "a left click opens nothing");
    assert!(page.commands.try_recv().is_err(), "nothing was sent");
}

/// A finger held still on a reply hands the page that reply at the
/// point it held, in the thread's canvas (`MURMURE-423`). The lift is no
/// tap, and no command leaves (`MURMURE-424`).
#[test]
fn a_long_press_hands_the_page_its_message_where_it_held() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    let ada = Id::<User>::mint();
    let root = message(ada, Instant::<Authored>::new(0), "root");
    let segment = Id::<Segment>::mint();
    let messages = vec![root.clone()];
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    let reply = message(ada, Instant::<Authored>::new(1), "one");
    let ev = MurmureEvent::ThreadMessages {
        root: root.id,
        thread: Id::<Document>::mint(),
        messages: vec![reply.clone()],
        first_unread: None,
    };
    send(&page, channel, ev);
    let mut thread_view = page.view.region(ambre_core::Size::new(
        ambre_core::Px::new(300),
        ambre_core::Px::new(400),
    ));
    page.pane.set(MurmurePane::Thread {
        channel,
        root: MessageRef {
            segment,
            message: root.id,
        },
    });
    frame(&mut page.view);
    frame(&mut thread_view);
    let _ = reads(&page);

    let y = middle_of(&thread_view, 0);
    thread_view.touch_down(pointer(10.0, y), Instant::<PageLoad>::new(0.0));
    frame_at(
        &mut thread_view,
        Instant::<PageLoad>::new(LONG_PRESS.get() - 1.0),
    );
    assert!(page.acted.borrow().is_empty(), "not yet held");
    frame_at(&mut thread_view, Instant::<PageLoad>::new(LONG_PRESS.get()));
    let target = MessageTarget {
        channel,
        at: MessageAt::Thread(root.id),
        message: reply.id,
        author: ada,
        text: "one".to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
        writer: Writer::Member,
        deleted: crate::message::Deletion::Live,
        pressed: Some(pointer(10.0, y)),
        canvas: THREAD_CANVAS,
        from_thread: None,
        call: None,
    };
    assert_eq!(page.acted.borrow().as_slice(), [Some(target)]);
    assert_eq!(
        thread_view.touch_up(Instant::<PageLoad>::new(LONG_PRESS.get() + 100.0)),
        None,
        "no tap"
    );
    frame_at(
        &mut thread_view,
        Instant::<PageLoad>::new(LONG_PRESS.get() + 200.0),
    );
    assert_eq!(page.acted.borrow().len(), 1, "said once");
    assert!(page.commands.try_recv().is_err(), "nothing was sent");
}

/// The ContextMenu key and Shift+F10 hand the page the focused message,
/// held at the foot of its row (`MURMURE-511`). With no focus they hand
/// none, a plain F10 stays the browser's, and no command leaves.
#[test]
fn the_menu_key_hands_the_page_the_focused_message_at_its_row() {
    let (mut page, channel, rows) = long_channel(400);
    frame(&mut page.view);
    assert!(key(
        &mut page,
        Key::ContextMenu,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(10.0)
    ));
    assert_eq!(page.acted.borrow().as_slice(), [None], "no focus yet");

    assert!(key(
        &mut page,
        Key::ArrowUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(20.0)
    ));
    frame(&mut page.view);
    let (_, bottom) = focus_of(&shown(&page.view)).expect("the focus on screen");
    // The paints at the bottom marked the latest message read.
    while page.commands.try_recv().is_ok() {}
    assert!(key(
        &mut page,
        Key::ContextMenu,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(30.0)
    ));
    let shift_f10 = InputEvent::Key {
        key: Key::F(FunctionKey::F10),
        mods: ModifierKeys::SHIFT,
    };
    assert!(page.view.handle_input(&shift_f10).is_yes());
    assert!(
        !key(
            &mut page,
            Key::F(FunctionKey::F10),
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(40.0)
        ),
        "a plain F10 is the browser's"
    );
    let acted = page.acted.borrow();
    assert_eq!(acted.len(), 3);
    for target in acted.iter().skip(1) {
        let target = target.as_ref().expect("the focused message");
        assert_eq!(target.channel, channel);
        assert_eq!(target.message, rows[399].id);
        assert_eq!(target.pressed, Some(pointer(0.0, bottom)));
        assert_eq!(target.canvas, CHANNEL_CANVAS);
    }
    assert!(page.commands.try_recv().is_err(), "nothing was sent");
}

/// `MURMURE-590`: the menu key acts on the focused message even when
/// the list changed since the last paint. Rows that arrive above it
/// shift its place, and the focus stays on its message.
#[test]
fn the_menu_key_acts_on_the_focused_message_after_the_list_shifts() {
    let (mut page, channel, rows) = long_channel(3);
    frame(&mut page.view);
    assert!(key(
        &mut page,
        Key::ArrowUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(20.0)
    ));
    frame(&mut page.view);
    // Older rows land above the focus, and no paint follows them.
    segment(&page, channel, 0, 2);
    page.view.update();
    let shift_f10 = InputEvent::Key {
        key: Key::F(FunctionKey::F10),
        mods: ModifierKeys::SHIFT,
    };
    assert!(page.view.handle_input(&shift_f10).is_yes());
    let acted = page.acted.borrow();
    let target = acted
        .last()
        .and_then(Option::as_ref)
        .expect("the focused message");
    assert_eq!(target.message, rows[2].id);
}

/// `MURMURE-988`: the user reads older messages. The members, the pins and a
/// thread open, and close: the list stays on the row it showed.
#[test]
fn a_panel_beside_the_channel_leaves_its_list_where_it_was() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    let messages = segment(&page, channel, 1_000, 200);
    page.pane.set(MurmurePane::channel(channel));
    assert!(frame(&mut page.view));
    wheel(&mut page, -900.0, 0, Instant::<PageLoad>::new(10.0));
    frame(&mut page.view);
    let read = page.view.resting_on();
    assert!(read.is_some(), "older messages show");
    let root = MessageRef {
        segment: Id::<Segment>::mint(),
        message: messages.first().expect("a message").id,
    };
    for pane in [
        MurmurePane::Members { channel },
        MurmurePane::Pins { channel },
        MurmurePane::channel(channel),
        MurmurePane::Thread { channel, root },
    ] {
        page.pane.set(pane);
        frame(&mut page.view);
        assert_eq!(page.view.resting_on(), read, "{pane:?}");
    }
    page.pane.set(MurmurePane::channel(Id::<Channel>::mint()));
    frame(&mut page.view);
    assert_eq!(page.view.resting_on(), None, "another channel");
}

/// The pane that names a message rests the list on it, a quarter down,
/// once the message is in the list (`MURMURE-150`).
#[test]
fn a_pane_at_a_message_rests_the_list_on_it() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    let messages = segment(&page, channel, 1_000, 200);
    let named = messages.get(20).expect("a message").id;
    let at = MessageRef {
        segment: Id::<Segment>::mint(),
        message: named,
    };
    page.pane.set(MurmurePane::Channel {
        channel,
        at: Some(at),
    });
    assert!(frame(&mut page.view));
    // The list rests on its first row on screen, a few rows above the
    // one named, a quarter down the viewport of 400.
    let Some((RowKey::Message(top), _)) = page.view.resting_on() else {
        panic!("resting on a message");
    };
    let at = messages.iter().position(|m| m.id == top);
    assert!(at.is_some_and(|i| (14..20).contains(&i)), "{at:?}");
    assert_eq!(shown(&page.view).latest_shown, OnScreen::Hidden);

    let later = message(Id::<User>::mint(), Instant::<Authored>::new(9_000), "later");
    let at = MessageRef {
        segment: Id::<Segment>::mint(),
        message: later.id,
    };
    page.pane.set(MurmurePane::Channel {
        channel,
        at: Some(at),
    });
    assert!(frame(&mut page.view));
    assert_eq!(page.view.resting_on(), None, "waiting for its message");
    let segment = Id::<Segment>::mint();
    let messages = vec![later.clone()];
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    assert!(frame(&mut page.view));
    assert_eq!(
        shown(&page.view).latest_shown,
        OnScreen::Shown,
        "it came as the latest"
    );
}

/// The region follows the pointer and consumes nothing.
#[test]
fn the_region_follows_the_pointer_and_consumes_nothing() {
    let mut page = page();
    assert_eq!(page.view.hover(), None);
    let ev = InputEvent::PointerMove {
        at: pointer(3.0, 4.0),
    };
    assert!(!page.view.handle_input(&ev).is_yes());
    assert_eq!(page.view.hover(), Some(Point::new(3.0, 4.0)));
    assert_eq!(
        page.view.size(),
        Size::new(Px::<View>::new(300.0), Px::<View>::new(400.0))
    );
}

/// A page on `channel`, painted once so the composer's band exists.
fn composing(channel: Id<Channel>) -> Page {
    let mut page = page();
    list(&page, channel, &["a"]);
    page.pane.set(MurmurePane::Channel { channel, at: None });
    frame_with_fonts(&mut page.view);
    page
}

/// A primary press in the composer's band, under its frame and clear of
/// the box of a thread.
fn press_composer(page: &mut Page) -> bool {
    press_at(page, 395.0)
}

/// The middle of the box of the thread's composer at the last paint.
fn box_at(page: &Page) -> ambre_core::Point<Px<View>> {
    page.view.composer().also_at().expect("the thread's box")
}

/// A primary press and its release in the composer's band at `y`.
fn press_at(page: &mut Page, y: f32) -> bool {
    let press = InputEvent::PointerDown {
        at: pointer(40.0, y),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    let consumed = page.view.handle_input(&press);
    let up = InputEvent::PointerUp {
        at: pointer(40.0, y),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    let _ = page.view.handle_input(&up);
    consumed.is_yes()
}

fn type_text(page: &mut Page, text: &str) -> bool {
    let ev = InputEvent::Text {
        text: text.to_owned(),
    };
    page.view.handle_input(&ev).is_yes()
}

fn plain_key(page: &mut Page, key: Key) -> bool {
    page.view
        .handle_input(&InputEvent::Key {
            key,
            mods: ModifierKeys::NONE,
        })
        .is_yes()
}

fn primary_key(page: &mut Page, pressed: Key) -> bool {
    let now = Instant::<PageLoad>::new(0.0);
    key(page, pressed, ModifierKeys::PRIMARY, now)
}

fn shift_key(page: &mut Page, key: Key) -> bool {
    let ev = InputEvent::Key {
        key,
        mods: ModifierKeys::SHIFT,
    };
    page.view.handle_input(&ev).is_yes()
}

/// The messages sent since the last call, as text and time.
fn sent(page: &Page) -> Vec<(String, u64)> {
    let mut sent = Vec::new();
    while let Ok(command) = page.commands.try_recv() {
        if let LogicCommand::Channel {
            command:
                MurmureCommand::SendMessage {
                    draft,
                    now,
                    confirmed,
                    ..
                },
            ..
        } = command
        {
            assert_eq!(
                confirmed,
                crate::message::Confirmation::Unconfirmed,
                "a plain send asks no confirmation"
            );
            assert!(draft.mentions.is_empty());
            sent.push((draft.text, now.get()));
        }
    }
    sent
}

/// Enter sends the draft at the clock's time and empties it
/// (`MURMURE-199`). Shift+Enter breaks the line and sends nothing
/// (`MURMURE-200`).
#[test]
fn enter_sends_the_draft_and_shift_enter_breaks_the_line() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    assert!(press_composer(&mut page));
    assert!(type_text(&mut page, "a"));
    assert!(shift_key(&mut page, Key::Enter));
    assert!(type_text(&mut page, "b"));
    frame_with_fonts(&mut page.view);
    assert!(sent(&page).is_empty(), "Shift+Enter sends nothing");
    assert_eq!(page.view.composer().draft(channel).as_deref(), Some("a\nb"));

    // The page's clock restarts at every load: the message is dated by the
    // wall clock, never by it.
    page.wall
        .set(Some(Instant::<Authored>::new(1_700_000_000_000)));
    assert!(key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(1_234.0)
    ));
    frame_with_fonts(&mut page.view);
    assert_eq!(sent(&page), vec![("a\nb".to_owned(), 1_700_000_000_000)]);
    assert_eq!(
        page.view.composer().draft(channel),
        None,
        "the draft is gone"
    );
}

/// `MURMURE-960`: a member types on before the page paints the send. Each
/// message holds its own letters, and the last ones stay a draft.
#[test]
fn letters_typed_before_the_send_paints_open_the_next_draft() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    page.wall.set(Some(Instant::<Authored>::new(7)));
    assert!(press_composer(&mut page));
    assert!(type_text(&mut page, "one"));
    assert!(plain_key(&mut page, Key::Enter));
    assert!(type_text(&mut page, "twp"));
    assert!(plain_key(&mut page, Key::Backspace));
    assert!(type_text(&mut page, "o"));
    assert!(plain_key(&mut page, Key::Enter));
    assert!(type_text(&mut page, "thr"));
    let texts = |page: &Page| {
        sent(page)
            .into_iter()
            .map(|(text, _)| text)
            .collect::<Vec<_>>()
    };
    frame_with_fonts(&mut page.view);
    assert_eq!(texts(&page), ["one"]);
    let idle = ambre_canvas::HudTick::Idle;
    let next = page.view.plan_repaint(Instant::<PageLoad>::new(0.0), idle);
    let asked = matches!(next.content, ContentRepaint::Full);
    assert!(asked, "the second send asks its own paint");
    frame_with_fonts(&mut page.view);
    assert_eq!(texts(&page), ["two"]);
    assert_eq!(page.view.composer().draft(channel).as_deref(), Some("thr"));
    assert!(page.view.composer().focused());
}

/// `MURMURE-960`: a paste and the word of an input method wait for the next
/// draft as typed letters do. Enter under a composition sends nothing.
#[test]
fn a_paste_and_a_composition_before_the_send_paints_open_the_next_draft() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    page.wall.set(Some(Instant::<Authored>::new(7)));
    assert!(press_composer(&mut page));
    assert!(type_text(&mut page, "one"));
    assert!(plain_key(&mut page, Key::Enter));
    page.view.paste("pasted ");
    let compose = |page: &mut Page, ev: InputEvent| page.view.handle_input(&ev);
    let text = "ka".to_owned();
    let _ = compose(&mut page, InputEvent::CompositionUpdate { text });
    assert!(!plain_key(&mut page, Key::Enter), "the input method has it");
    let text = "か".to_owned();
    let _ = compose(&mut page, InputEvent::CompositionEnd { text });
    frame_with_fonts(&mut page.view);
    assert_eq!(sent(&page), [("one".to_owned(), 7)]);
    frame_with_fonts(&mut page.view);
    assert!(sent(&page).is_empty());
    let draft = page.view.composer().draft(channel);
    assert_eq!(draft.as_deref(), Some("pasted か"));
}

/// `MURMURE-960`: a letter that waits makes its composer no blank one, and a
/// press on send before the paint sends it after the first message.
#[test]
fn send_pressed_before_the_send_paints_sends_the_next_draft() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    page.wall.set(Some(Instant::<Authored>::new(7)));
    let of = DraftOf::Channel(channel);
    assert!(press_composer(&mut page));
    frame_with_fonts(&mut page.view);
    assert!(page.view.composer().blank(of));
    assert!(plain_key(&mut page, Key::Enter));
    assert!(type_text(&mut page, "two"));
    assert!(!page.view.composer().blank(of));
    *page.bar.borrow_mut() = Some((Region::Channel, BarPress::Send));
    frame_with_fonts(&mut page.view);
    page.bar.borrow_mut().take();
    frame_with_fonts(&mut page.view);
    assert_eq!(sent(&page), [("two".to_owned(), 7)]);
}

/// `MURMURE-960`: a cut after Enter takes nothing out of the message sent.
#[test]
fn a_cut_before_the_send_paints_leaves_the_message_whole() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    page.wall.set(Some(Instant::<Authored>::new(7)));
    assert!(press_composer(&mut page));
    assert!(type_text(&mut page, "one"));
    assert!(primary_key(&mut page, Key::Char(KeyChar::A)));
    frame_with_fonts(&mut page.view);
    assert!(plain_key(&mut page, Key::Enter));
    assert_eq!(page.view.clipboard(ClipboardWrite::Cut), None);
    frame_with_fonts(&mut page.view);
    assert_eq!(sent(&page), [("one".to_owned(), 7)]);
}

/// `MURMURE-960`: what was typed after Enter goes with the
/// channel the member lost before the paint.
#[test]
fn letters_typed_after_enter_go_with_a_lost_channel() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    keep_drafts(&page, Id::<User>::mint(), &Rc::default());
    frame_with_fonts(&mut page.view);
    assert!(press_composer(&mut page));
    assert!(plain_key(&mut page, Key::Enter));
    assert!(type_text(&mut page, "secret"));
    page.view.reads.drafts.forget_channel(channel);
    frame_with_fonts(&mut page.view);
    assert_eq!(page.view.composer().draft(channel), None);
}

/// `MURMURE-960`: Escape after Enter gives the keys back to the list at once,
/// and what was typed between the two stays a draft.
#[test]
fn escape_before_the_send_paints_leaves_the_composer() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    page.wall.set(Some(Instant::<Authored>::new(7)));
    assert!(press_composer(&mut page));
    assert!(plain_key(&mut page, Key::Enter));
    assert!(type_text(&mut page, "o"));
    let of = DraftOf::Channel(channel);
    assert!(!page.view.composer().blank(of), "a letter waits");
    assert!(plain_key(&mut page, Key::Escape));
    assert!(!page.view.composer().focused());
    frame_with_fonts(&mut page.view);
    assert!(!page.view.composer().focused());
    assert_eq!(page.view.composer().draft(channel).as_deref(), Some("o"));
}

/// `MURMURE-960`: Enter on a blank draft sends nothing, so what follows it
/// joins that draft.
#[test]
fn letters_typed_after_a_refused_send_join_the_draft_that_stays() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    assert!(press_composer(&mut page));
    assert!(type_text(&mut page, "  "));
    assert!(plain_key(&mut page, Key::Enter));
    assert!(type_text(&mut page, "a"));
    frame_with_fonts(&mut page.view);
    assert!(sent(&page).is_empty());
    assert_eq!(page.view.composer().draft(channel).as_deref(), Some("  a"));
}

/// `MURMURE-960`: a key pressed before the send paints is taken, or left to
/// the page, as any other time.
#[test]
fn a_key_before_the_send_paints_is_taken_as_any_other() {
    let channel = Id::<Channel>::mint();
    let keys = [
        Key::Enter,
        Key::Escape,
        Key::Backspace,
        Key::Delete,
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::Tab,
        Key::Char(KeyChar::A),
        Key::Char(KeyChar::B),
        Key::Char(KeyChar::C),
        Key::Char(KeyChar::V),
        Key::Char(KeyChar::Y),
        Key::Char(KeyChar::Z),
    ];
    for pressed in keys {
        for mods in [
            ModifierKeys::NONE,
            ModifierKeys::SHIFT,
            ModifierKeys::PRIMARY,
        ] {
            let taken = |enter: bool| {
                let mut page = composing(channel);
                assert!(press_composer(&mut page));
                assert!(type_text(&mut page, "one"));
                if enter {
                    assert!(plain_key(&mut page, Key::Enter));
                }
                key(&mut page, pressed, mods, Instant::<PageLoad>::new(1.0))
            };
            assert_eq!(taken(true), taken(false), "{pressed:?} with {mods:?}");
        }
    }
}

const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// Drop `name` on the canvas, paint, and return the upload it asked.
fn drop_file(page: &mut Page, channel: Id<Channel>, name: &str) -> Seq<Request> {
    hand_file(page, Region::Channel, channel, name)
}

/// Hand `name` to the composer of `region`, as a drop or an attach does,
/// paint the page's view, and return the upload it asked.
fn hand_file(page: &mut Page, region: Region, channel: Id<Channel>, name: &str) -> Seq<Request> {
    let of = match (region, page.pane.get()) {
        (Region::Thread, MurmurePane::Thread { root, .. }) => {
            DraftOf::Thread(channel, root.message)
        }
        _ => DraftOf::Channel(channel),
    };
    page.dropped.borrow_mut().push((
        of,
        PickedFile {
            name: name.to_owned(),
            media_type: MediaType::new(String::new()),
            data: Ok(vec![7; 3].into()),
        },
    ));
    frame_with_fonts(&mut page.view);
    let mut uploads = Vec::new();
    while let Ok(command) = page.commands.try_recv() {
        if let LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::UploadFile { id, data },
        } = command
        {
            assert_eq!((channel_id, data.as_bytes()), (channel, &[7; 3][..]));
            uploads.push(id);
        }
    }
    let [id] = uploads.as_slice() else {
        panic!("one upload per file, got {uploads:?}");
    };
    *id
}

/// The files of each message sent since the last call.
fn sent_files(page: &Page) -> Vec<Vec<Attachment>> {
    std::iter::from_fn(|| page.commands.try_recv().ok())
        .filter_map(|command| match command {
            LogicCommand::Channel {
                command: MurmureCommand::SendMessage { attachments, .. },
                ..
            } => Some(attachments),
            _ => None,
        })
        .collect()
}

/// `MURMURE-132`: a dropped file uploads before its message leaves. The
/// draft holds while it uploads, and carries it once the relay answered.
#[test]
fn a_dropped_file_uploads_and_its_message_carries_it() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    let id = drop_file(&mut page, channel, "a.png");
    assert!(press_composer(&mut page));
    assert!(type_text(&mut page, "see"));
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert!(sent_files(&page).is_empty(), "the upload holds the send");

    let evt = RestEvent::MediaUploaded {
        document_id: Id::<Document>::mint(),
        content_hash: Validated::<ContentHash>::parse(HASH).expect("an address"),
    };
    page.events
        .try_send(UiEvent::Rest { id: Some(id), evt })
        .expect("room");
    frame_with_fonts(&mut page.view);
    let sent = sent_files(&page);
    assert_eq!(sent.len(), 1, "the one Enter sends once the file landed");
    let [file] = sent[0].as_slice() else {
        panic!("one file, got {:?}", sent[0]);
    };
    assert_eq!(
        (file.name.as_str(), file.size),
        ("a.png", Count::<Octets>::new(3))
    );
    assert_eq!(file.media_type.as_str(), "application/octet-stream");
    assert_eq!(file.media_ref.as_str(), HASH);
}

/// `MURMURE-133`: a failed upload adds nothing to the message, which
/// then leaves on its text alone, and the user is warned by the file's
/// name.
#[test]
fn a_failed_upload_adds_nothing_to_the_message() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    let id = drop_file(&mut page, channel, "a.png");
    let failed = UiEvent::ApiError {
        id: Some(id),
        request: ambre_bus::ApiRequest::UploadMedia,
        failure: ambre_bus::ApiFailure::Relay {
            status: ambre_bus::HttpStatus::new(500),
            code: None,
        },
    };
    page.events.try_send(failed).expect("room");
    assert!(press_composer(&mut page));
    assert!(type_text(&mut page, "see"));
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(sent_files(&page), vec![Vec::new()]);
    assert_eq!(
        *page.warned.borrow(),
        ["a.png could not be attached: the relay refused the request (HTTP 500)"]
    );
}

/// The relay stored the file of `id`.
fn land(page: &Page, id: Seq<Request>) {
    let evt = RestEvent::MediaUploaded {
        document_id: Id::<Document>::mint(),
        content_hash: Validated::<ContentHash>::parse(HASH).expect("an address"),
    };
    page.events
        .try_send(UiEvent::Rest { id: Some(id), evt })
        .expect("room");
}

/// Press Enter in the composer, and paint.
fn enter(page: &mut Page) {
    key(
        page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
}

/// The names of the uploaded files of the draft of `channel`.
fn files_of(page: &Page, channel: Id<Channel>) -> Vec<String> {
    page.view
        .composer()
        .uploads()
        .ready(DraftOf::Channel(channel))
        .iter()
        .map(|file| file.name.clone())
        .collect()
}

/// `MURMURE-930`: Enter during two uploads is said, and sends one message
/// once the last file landed. A draft changed meanwhile stays, and so does
/// one whose file failed.
#[test]
fn a_send_during_an_upload_leaves_once_its_files_landed() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    let (a, b) = (
        drop_file(&mut page, channel, "a.png"),
        drop_file(&mut page, channel, "b.png"),
    );
    press_composer(&mut page);
    type_text(&mut page, "see");
    enter(&mut page);
    assert_eq!(
        page.said.borrow().last().map(String::as_str),
        Some("The message leaves once its files are uploaded")
    );
    land(&page, b);
    frame_with_fonts(&mut page.view);
    assert!(sent_files(&page).is_empty(), "a.png still uploads");
    land(&page, a);
    frame_with_fonts(&mut page.view);
    let sent = sent_files(&page);
    assert_eq!(sent.iter().map(Vec::len).collect::<Vec<_>>(), [2]);
    frame_with_fonts(&mut page.view);
    assert!(sent_files(&page).is_empty(), "sent once");

    let c = drop_file(&mut page, channel, "c.png");
    type_text(&mut page, "one");
    enter(&mut page);
    type_text(&mut page, " more");
    frame_with_fonts(&mut page.view);
    land(&page, c);
    frame_with_fonts(&mut page.view);
    assert!(sent_files(&page).is_empty(), "the author still writes");
    assert_eq!(
        page.view.composer().draft(channel).as_deref(),
        Some("one more")
    );
    enter(&mut page);
    assert_eq!(sent_files(&page).len(), 1);

    let d = drop_file(&mut page, channel, "d.png");
    type_text(&mut page, "look");
    enter(&mut page);
    let failure = ambre_bus::ApiFailure::NoAnswer;
    page.events
        .try_send(UiEvent::ApiError {
            id: Some(d),
            request: ambre_bus::ApiRequest::UploadMedia,
            failure,
        })
        .expect("room");
    frame_with_fonts(&mut page.view);
    frame_with_fonts(&mut page.view);
    assert!(sent_files(&page).is_empty(), "nothing leaves without d.png");
    assert_eq!(page.view.composer().draft(channel).as_deref(), Some("look"));
    assert_eq!(
        *page.warned.borrow(),
        ["d.png could not be attached: the relay did not answer"]
    );
}

/// `MURMURE-928`: a file the page still read as the member changed channel
/// joins the draft it was given to, and its message leaves that channel.
#[test]
fn a_file_joins_the_draft_it_was_given_to_after_a_change_of_channel() {
    let (first, second) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let mut page = composing(first);
    list(&page, second, &["b"]);
    page.pane.set(MurmurePane::Channel {
        channel: second,
        at: None,
    });
    frame_with_fonts(&mut page.view);
    // `drop_file` holds the upload to the channel it is given.
    let id = drop_file(&mut page, first, "a.png");
    land(&page, id);
    frame_with_fonts(&mut page.view);
    assert_eq!(files_of(&page, first), ["a.png"]);
    assert!(files_of(&page, second).is_empty());
}

/// `MURMURE-929`: a file given during an edit uploads nothing, and the user
/// reads why. `MURMURE-578`: so does a file the page did not read.
#[test]
fn a_file_no_draft_takes_is_named_with_its_cause() {
    use crate::ui::uploads::Unread;
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    let give = |page: &mut Page, name: &str, data| {
        page.dropped.borrow_mut().push((
            DraftOf::Channel(channel),
            PickedFile {
                name: name.to_owned(),
                media_type: MediaType::new(String::new()),
                data,
            },
        ));
        frame_with_fonts(&mut page.view);
    };
    give(&mut page, "film.mov", Err(Unread::TooLarge));
    give(&mut page, "folder", Err(Unread::Refused));
    page.view.composer.start_edit(PendingEdit {
        channel,
        at: MessageAt::Segment(Id::<Segment>::mint()),
        message: Id::<Message>::mint(),
        text: "sent".to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
    });
    give(&mut page, "a.png", Ok(vec![7; 3].into()));
    assert_eq!(
        *page.warned.borrow(),
        [
            "film.mov could not be attached: it is larger than 100 MB",
            "folder could not be attached: the browser could not read it",
            "a.png could not be attached: an edit takes no file",
        ]
    );
    assert!(
        !std::iter::from_fn(|| page.commands.try_recv().ok()).any(|command| matches!(
            command,
            LogicCommand::Channel {
                command: MurmureCommand::UploadFile { .. },
                ..
            }
        )),
        "nothing uploads"
    );
}

/// `MURMURE-931`: a reload finds the uploaded files of a draft, with a text or
/// without one, and the send control sends them. A file taken off stays off,
/// and a message sent leaves no row.
#[test]
fn the_files_of_a_draft_come_back_after_a_reload() {
    let (channel, me) = (Id::<Channel>::mint(), Id::<User>::mint());
    let rows = Rc::default();
    let mut page = composing(channel);
    keep_drafts(&page, me, &rows);
    for name in ["a.png", "b.png"] {
        let id = drop_file(&mut page, channel, name);
        land(&page, id);
        frame_with_fonts(&mut page.view);
    }
    page.view
        .composer
        .uploads_mut()
        .remove(DraftOf::Channel(channel), Pos::ZERO);
    page.view.dirty = Repaint::Due;
    frame_with_fonts(&mut page.view);
    assert_eq!(rows.borrow().len(), 1, "the files are in the store");
    assert_eq!(files_of(&page, channel), ["b.png"], "a.png stays off");

    let mut again = composing(channel);
    keep_drafts(&again, me, &rows);
    frame_with_fonts(&mut again.view);
    assert_eq!(files_of(&again, channel), ["b.png"]);
    again
        .bar
        .borrow_mut()
        .replace((Region::Channel, BarPress::Send));
    frame_with_fonts(&mut again.view);
    let sent = sent_files(&again);
    assert_eq!(sent.len(), 1, "files alone leave by the send control");
    assert_eq!(sent[0][0].name, "b.png");
    assert!(rows.borrow().is_empty(), "the message took its row");

    let id = drop_file(&mut again, channel, "c.png");
    land(&again, id);
    frame_with_fonts(&mut again.view);
    again.view.reads.drafts.sign_out();
    frame_with_fonts(&mut again.view);
    assert!(
        files_of(&again, channel).is_empty(),
        "the next user sees none"
    );
}

/// `MURMURE-945`: a press on a file of the draft takes it off, so the draft
/// sends nothing of it.
#[test]
fn a_press_on_a_file_of_the_draft_takes_it_off() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    let id = drop_file(&mut page, channel, "a.png");
    let evt = RestEvent::MediaUploaded {
        document_id: Id::<Document>::mint(),
        content_hash: Validated::<ContentHash>::parse(HASH).expect("an address"),
    };
    page.events
        .try_send(UiEvent::Rest { id: Some(id), evt })
        .expect("room");
    frame_with_fonts(&mut page.view);
    let hit = (0..300)
        .flat_map(|x| (0..400).map(move |y| (x as f32, y as f32)))
        .find(|&(x, y)| page.view.composer().file_at(pointer(x, y)).is_some())
        .expect("the file shows in the composer");
    let press = InputEvent::PointerDown {
        at: pointer(hit.0, hit.1),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    let _ = page.view.handle_input(&press);
    frame_with_fonts(&mut page.view);
    assert!(
        page.view
            .composer()
            .file_at(pointer(hit.0, hit.1))
            .is_none()
    );
    assert!(press_composer(&mut page));
    assert!(type_text(&mut page, "see"));
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(sent_files(&page), vec![Vec::new()]);
}

/// `MURMURE-944`: a click on the file of a message asks the relay for it
/// under its channel. Its answer goes to the page, which opens or saves it.
#[test]
fn a_file_clicked_is_fetched_and_handed_to_the_page() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    let file = Attachment {
        media_ref: Validated::<ContentHash>::parse(HASH).expect("an address"),
        name: "a.txt".to_owned(),
        media_type: MediaType::new("text/plain".to_owned()),
        size: Count::<Octets>::new(3),
    };
    let mut carrying = message(Id::<User>::mint(), Instant::<Authored>::new(1), "hello");
    carrying.attachments = vec![file.clone()];
    let segment = Id::<Segment>::mint();
    let messages = vec![carrying];
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    frame_with_fonts(&mut page.view);
    let rows = spans(&page.view.last_painted().expect("painted").rows);
    let &(_, _, bottom) = rows.last().expect("the row of the message");
    let chip = (
        f64::from(crate::ui::paint::TEXT_LEFT.get() + 2.0),
        f64::from(bottom - crate::ui::paint::ROW_PAD.get() - 2.0),
    );
    while page.commands.try_recv().is_ok() {}
    mouse(&mut page.view, chip, chip);
    frame_with_fonts(&mut page.view);
    let fetch =
        std::iter::from_fn(|| page.commands.try_recv().ok()).find_map(|command| match command {
            LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::FetchFile { id, media_ref },
            } => Some((channel_id, id, media_ref)),
            _ => None,
        });
    let (channel_id, id, media_ref) = fetch.expect("a fetch of the file");
    assert_eq!((channel_id, media_ref.as_str()), (channel, HASH));
    let evt = RestEvent::MediaDownloaded {
        document_id: Id::<Document>::mint(),
        content_hash: Validated::<ContentHash>::parse(HASH).expect("an address"),
        data: vec![1, 2, 3].into(),
    };
    page.events
        .try_send(UiEvent::Rest { id: Some(id), evt })
        .expect("room");
    frame_with_fonts(&mut page.view);
    assert_eq!(*page.saved.borrow(), vec![(file, vec![1, 2, 3].into())]);
}

/// The pictures a paint asked the Logic thread for since the last call.
fn pictures_asked(page: &Page) -> usize {
    std::iter::from_fn(|| page.commands.try_recv().ok())
        .filter(|command| {
            matches!(
                command,
                LogicCommand::Channel {
                    command: MurmureCommand::ShowPicture { .. },
                    ..
                }
            )
        })
        .count()
}

/// A message of `texts.len()` rows whose first carries an animated image.
fn gif_list(page: &Page, channel: Id<Channel>, texts: &[&str]) -> Attachment {
    let file = Attachment {
        media_ref: Validated::<ContentHash>::parse(HASH).expect("an address"),
        name: "a.gif".to_owned(),
        media_type: MediaType::new("image/gif".to_owned()),
        size: Count::<Octets>::new(3),
    };
    let ada = Id::<User>::mint();
    let mut messages: Vec<_> = texts
        .iter()
        .enumerate()
        .map(|(i, text)| message(ada, Instant::<Authored>::new(i as u64), text))
        .collect();
    messages[0].attachments = vec![file.clone()];
    let segment = Id::<Segment>::mint();
    send(page, channel, MurmureEvent::Messages { segment, messages });
    file
}

/// `MURMURE-136`: a picture on screen is asked once. Once it lands, the
/// frame loop repaints when its next frame is due, and not before.
#[test]
fn a_picture_on_screen_is_asked_once_and_plays_its_frames() {
    use crate::message::{Picture, PictureFrame};
    let channel = Id::<Channel>::mint();
    let mut page = page();
    let file = gif_list(&page, channel, &["see"]);
    page.pane.set(MurmurePane::Channel { channel, at: None });
    frame_with_fonts(&mut page.view);
    assert_eq!(pictures_asked(&page), 1);
    frame_with_fonts(&mut page.view);
    assert_eq!(pictures_asked(&page), 0, "asked once");

    let frame = || PictureFrame {
        pixels: vec![0; 2 * 4].into(),
        delay: TimeSpan::<Ms>::new(100),
    };
    let gif = Picture {
        size: ambre_core::Size::new(ambre_core::Px::new(2), ambre_core::Px::new(1)),
        frames: vec![frame(), frame()],
    };
    let picture = Some(gif);
    let media_ref = file.media_ref.clone();
    send(&page, channel, MurmureEvent::Picture { media_ref, picture });
    frame_with_fonts(&mut page.view);
    assert_eq!(
        page.view.last_painted().and_then(|p| p.next_frame),
        Some(Instant::<PageLoad>::new(100.0))
    );
    assert!(
        !frame_at(&mut page.view, Instant::<PageLoad>::new(50.0)),
        "no frame is due yet"
    );
    page.clock.set(Instant::<PageLoad>::new(100.0));
    assert!(
        frame_at(&mut page.view, Instant::<PageLoad>::new(100.0)),
        "the next frame is due"
    );
}

/// `MURMURE-130`: under reduced motion a picture holds its first frame,
/// and the frame loop never repaints for it.
#[test]
fn under_reduced_motion_a_picture_never_asks_a_frame() {
    use crate::message::{Picture, PictureFrame};
    let channel = Id::<Channel>::mint();
    let mut page = page();
    page.motion.set(crate::ui::pictures::Motion::Reduced);
    let file = gif_list(&page, channel, &["see"]);
    page.pane.set(MurmurePane::Channel { channel, at: None });
    frame_with_fonts(&mut page.view);
    let frame = || PictureFrame {
        pixels: vec![0; 4].into(),
        delay: TimeSpan::<Ms>::new(100),
    };
    let picture = Some(Picture {
        size: ambre_core::Size::new(ambre_core::Px::new(1), ambre_core::Px::new(1)),
        frames: vec![frame(), frame()],
    });
    let media_ref = file.media_ref.clone();
    send(&page, channel, MurmureEvent::Picture { media_ref, picture });
    frame_with_fonts(&mut page.view);
    assert_eq!(page.view.last_painted().and_then(|p| p.next_frame), None);
    assert!(!frame_at(&mut page.view, Instant::<PageLoad>::new(1000.0)));
}

/// `MURMURE-131`: a picture scrolled off screen is not painted, so it is
/// neither fetched nor played.
#[test]
fn a_picture_off_screen_is_not_asked() {
    let channel = Id::<Channel>::mint();
    let mut page = page();
    let texts = vec!["row"; 60];
    gif_list(&page, channel, &texts);
    page.pane.set(MurmurePane::Channel { channel, at: None });
    frame_with_fonts(&mut page.view);
    assert_eq!(pictures_asked(&page), 0);
    assert!(
        page.view
            .last_painted()
            .is_some_and(|p| p.pictures.is_empty())
    );
}

/// An empty draft, or one of white space alone, sends nothing and
/// stays (`MURMURE-201`).
#[test]
fn an_empty_or_blank_draft_sends_nothing() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    assert!(press_composer(&mut page));
    assert!(key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    frame_with_fonts(&mut page.view);
    assert!(sent(&page).is_empty());
    type_text(&mut page, "  ");
    shift_key(&mut page, Key::Enter);
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert!(sent(&page).is_empty(), "white space is not a message");
    assert_eq!(page.view.composer().draft(channel).as_deref(), Some("  \n"));
}

/// Each channel keeps its own draft: a send in one leaves the other's
/// draft as it was (`MURMURE-195`, `MURMURE-202`).
#[test]
fn each_channel_keeps_its_own_draft() {
    let (a, b) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let mut page = composing(a);
    press_composer(&mut page);
    type_text(&mut page, "for a");
    list(&page, b, &["b"]);
    page.pane.set(MurmurePane::Channel {
        channel: b,
        at: None,
    });
    frame_with_fonts(&mut page.view);
    press_composer(&mut page);
    type_text(&mut page, "for b");
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(sent(&page), vec![("for b".to_owned(), 0)]);
    assert_eq!(page.view.composer().draft(b), None);
    // A's keys wait for the next paint of A, and land there.
    page.pane.set(MurmurePane::Channel {
        channel: a,
        at: None,
    });
    frame_with_fonts(&mut page.view);
    assert_eq!(page.view.composer().draft(a).as_deref(), Some("for a"));
    assert!(sent(&page).is_empty(), "A's draft was not sent");
}

/// What one frame of a page drew. It holds whether its list repainted and whether its
/// overlay did, then each video the overlay drew, by its slot and its tile.
type VideoFrame = (bool, bool, Vec<crate::ui::call_videos::Picture>);

/// Plans a frame of `page` and paints each layer the plan asks for into a recording surface,
/// as the frame loop does.
fn painted_videos(page: &mut Page) -> VideoFrame {
    page.view.update();
    let plan = page
        .view
        .plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
    let full = matches!(plan.content, ContentRepaint::Full);
    let overlay = plan.overlay == LayerRepaint::Redraw;
    let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
    let mut surface = RecordingSurface::new();
    if full {
        page.view
            .paint_content(&mut surface, &mut font_cx, &mut cache, None);
    }
    if overlay {
        page.view.paint_overlay(
            &mut surface,
            &mut font_cx,
            &mut cache,
            &FrameStats::default(),
        );
    }
    let drawn = if overlay {
        page.view.video_tiles()
    } else {
        Vec::new()
    };
    (full, overlay, drawn)
}

/// A call of `count` other participants, the first `videos` of them each with a video.
fn in_call(count: u32, videos: u32) -> crate::ui::call_videos::CallStage {
    use crate::ui::call_videos::{CallStage, Own, Participant, Voice};
    CallStage {
        others: (0..count)
            .map(|i| Participant {
                member: Id::<User>::mint(),
                video: (i < videos).then(|| Pos::<ambre_core::VideoSlots>::new(i)),
                voice: Voice::Quiet,
            })
            .collect(),
        page: Pos::<crate::ui::call_videos::GridPages>::new(0),
        pinned: None,
        screen: None,
        sharer: None,
        own: Own {
            member: None,
            video: None,
            microphone: crate::ui::call_controls::Microphone::Live,
        },
        fill: crate::ui::call_videos::Fill::Band,
        width: crate::ui::call_videos::Width::Wider,
    }
}

/// `MURMURE-657`: a filled call takes the whole height above the composer, the list keeps
/// none, and the composer still takes a press. A band gives the list its height back.
#[test]
fn a_filled_call_leaves_the_list_no_height_and_keeps_the_composer() {
    use crate::ui::call_videos::Fill;
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    let composer = page.view.composer().band().get();
    let mut stage = in_call(3, 1);
    stage.fill = Fill::Region;
    *page.call.borrow_mut() = Some(stage.clone());
    let (full, _, drawn) = painted_videos(&mut page);
    assert!(full, "the list gives up its height");
    assert_eq!(page.view.list_height().get(), 0.0);
    assert!(
        page.view.jump.is_none(),
        "no control back to the latest message over the composer"
    );
    for tile in drawn.iter().map(|p| p.dest) {
        assert!(
            tile.y1 <= f64::from(400.0 - composer),
            "{tile:?} over the composer"
        );
    }
    assert!(
        page.view
            .in_composer(Px::<View>::new(400.0 - composer / 2.0))
    );
    stage.fill = Fill::Band;
    *page.call.borrow_mut() = Some(stage);
    let (full, _, _) = painted_videos(&mut page);
    assert!(full, "the band gives the list its height back");
    assert!(page.view.list_height().get() > 0.0);
}

/// `MURMURE-832`: under the phone width, a filled call takes the place of the composer. The
/// composer keeps no band and takes no draft, and the region gives the call its whole
/// height. A band gives the composer back.
#[test]
fn a_filled_phone_call_takes_the_place_of_the_composer() {
    use crate::ui::call_videos::{Fill, Width};
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    assert!(page.view.composer().band().get() > 0.0);
    let mut stage = in_call(3, 1);
    (stage.fill, stage.width) = (Fill::Region, Width::Phone);
    *page.call.borrow_mut() = Some(stage.clone());
    let _ = painted_videos(&mut page);
    assert_eq!(page.view.writes_in(), None, "no draft under the call");
    assert_eq!(page.view.composer().band().get(), 0.0);
    assert_eq!(page.view.list_height().get(), 0.0);
    assert_eq!(
        page.view.video_band().get(),
        400.0,
        "the call takes the whole height"
    );
    stage.fill = Fill::Band;
    *page.call.borrow_mut() = Some(stage);
    let _ = painted_videos(&mut page);
    assert_eq!(page.view.writes_in(), Some(DraftOf::Channel(channel)));
    assert!(page.view.composer().band().get() > 0.0);
}

/// `MURMURE-620`: while the page receives videos, the channel region draws each one in a
/// band at its top, above the list. Its overlay repaints at each frame. The list gives up the
/// height of the band and lays out under it, with the composer at the foot of the region.
#[test]
fn a_received_video_draws_in_a_band_above_the_list() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    let composer = page.view.composer().band().get();
    let stage = in_call(2, 2);
    *page.call.borrow_mut() = Some(stage.clone());
    let (full, _, drawn) = painted_videos(&mut page);
    assert!(full, "the band takes its height from the list");
    let band = crate::ui::call_videos::band_height(page.view.size(), Some(&stage)).get();
    assert!(band > 0.0);
    assert_eq!(page.view.list_height().get(), 400.0 - composer - band);
    assert_eq!(
        drawn.iter().map(|p| p.slot).collect::<Vec<_>>(),
        [Pos::new(0), Pos::new(1)]
    );
    for tile in drawn.iter().map(|p| p.dest) {
        assert!(
            tile.y0 >= 0.0 && tile.y1 <= f64::from(band),
            "{tile:?} outside the band"
        );
    }
    // Each frame draws the current picture on the overlay, and the list keeps its paint.
    let (full, overlay, again) = painted_videos(&mut page);
    assert!(overlay && !full, "the overlay repaints alone");
    assert_eq!(again, drawn);
    // The list and the composer paint under the band.
    let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
    let mut surface = RecordingSurface::new();
    page.view
        .paint_content(&mut surface, &mut font_cx, &mut cache, None);
    assert_eq!(
        surface.ops().first(),
        Some(&ambre_draw::testing::DrawOp::PushTransform {
            transform: ambre_draw::Affine::translate((0.0, f64::from(band))),
        }),
        "the content lies under the band"
    );
    // A press at the foot of the region reaches the composer; one in the band does not.
    let lifted = |y: f32| {
        page.view.lift(&InputEvent::PointerDown {
            at: ambre_core::Point::new(Px::<View>::new(10.0), Px::<View>::new(y)),
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE,
        })
    };
    let InputEvent::PointerDown { at, .. } = lifted(400.0 - composer / 2.0) else {
        panic!("a press");
    };
    assert!(page.view.in_composer(at.y), "the foot is the composer");
    let InputEvent::PointerDown { at, .. } = lifted(band / 2.0) else {
        panic!("a press");
    };
    assert!(!page.view.in_composer(at.y), "the band is no composer");
    // The thread region shows no video region.
    page.pane.set(MurmurePane::ChannelList);
    assert!(
        painted_videos(&mut page).2.is_empty(),
        "no channel, no video"
    );
}

/// `MURMURE-872`: a banner over the top of the channel region pushes the list under it. So the
/// first line of the list shows whole. A press under the banner reaches the
/// list at the same place. The banner gone, the list takes the whole height again.
#[test]
fn a_banner_over_the_channel_pushes_the_list_under_it() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    let whole = page.view.list_height().get();
    page.covered.set(Px::<View>::new(48.0));
    let (full, _, _) = painted_videos(&mut page);
    assert!(full, "the list lays out again under the banner");
    assert_eq!(page.view.list_height().get(), whole - 48.0);
    let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
    let mut surface = RecordingSurface::new();
    page.view
        .paint_content(&mut surface, &mut font_cx, &mut cache, None);
    assert_eq!(
        surface.ops().first(),
        Some(&ambre_draw::testing::DrawOp::PushTransform {
            transform: ambre_draw::Affine::translate((0.0, 48.0)),
        }),
        "the content lies under the banner"
    );
    let InputEvent::PointerDown { at, .. } = page.view.lift(&InputEvent::PointerDown {
        at: ambre_core::Point::new(Px::<View>::new(10.0), Px::<View>::new(60.0)),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    }) else {
        panic!("a press");
    };
    assert_eq!(at.y.get(), 12.0, "a press reads the list under the banner");
    page.covered.set(Px::<View>::ZERO);
    let (full, _, _) = painted_videos(&mut page);
    assert!(full, "the list takes its height back");
    assert_eq!(page.view.list_height().get(), whole);
}

/// `MURMURE-990`: a direct message nobody else reads draws no composer, and takes
/// no key. Its list ends over the line in that place. Someone back in it
/// brings the composer back.
#[test]
fn a_direct_message_nobody_else_reads_takes_no_message() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    let whole = page.view.list_height();
    let tall = Px::<View>::new(400.0);
    assert!(whole < tall, "the composer takes its band");
    page.shut.set(Some(Px::<View>::new(60.0)));
    assert!(frame(&mut page.view), "the region paints again");
    frame_with_fonts(&mut page.view);
    assert!(!frame(&mut page.view), "once");
    assert_eq!(page.view.composer().band(), Px::<View>::ZERO);
    assert_eq!(page.view.list_height(), tall - Px::<View>::new(60.0));
    assert_eq!(page.view.writes_in(), None);
    page.shut.set(None);
    frame_with_fonts(&mut page.view);
    frame_with_fonts(&mut page.view);
    assert_eq!(page.view.list_height(), whole);
    assert_eq!(page.view.writes_in(), Some(DraftOf::Channel(channel)));
}

/// `MURMURE-621`, `MURMURE-651`: out of a call, the channel region shows no video region and
/// its list keeps the whole height above the composer. A call with every camera off shows
/// its region, which repaints once per change alone. The end of the call gives the height
/// back.
#[test]
fn no_video_shows_no_video_region() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    let composer = page.view.composer().band().get();
    let (_, overlay, drawn) = painted_videos(&mut page);
    assert!(drawn.is_empty() && !overlay, "no call, no overlay");
    assert_eq!(page.view.list_height().get(), 400.0 - composer);
    *page.call.borrow_mut() = Some(in_call(2, 0));
    let (full, overlay, drawn) = painted_videos(&mut page);
    assert!(full && overlay, "a call with no camera takes its band");
    assert!(drawn.is_empty(), "no picture to draw");
    assert!(page.view.list_height().get() < 400.0 - composer);
    let (full, overlay, _) = painted_videos(&mut page);
    assert!(
        !full && !overlay,
        "an unchanged call with no video reuses its paint"
    );
    if let Some(stage) = page.call.borrow_mut().as_mut() {
        stage.own.microphone = crate::ui::call_controls::Microphone::Muted;
    }
    let (full, overlay, _) = painted_videos(&mut page);
    assert!(!full && overlay, "a mute repaints the overlay alone");
    *page.call.borrow_mut() = None;
    let (full, overlay, drawn) = painted_videos(&mut page);
    assert!(full && overlay, "both layers repaint once the call ends");
    assert!(drawn.is_empty());
    assert_eq!(page.view.list_height().get(), 400.0 - composer);
    let (full, overlay, _) = painted_videos(&mut page);
    assert!(!full && !overlay, "an idle region reuses its paint");
}

/// `MURMURE-668`: a press on an arrow asks the page for the next page. A press
/// on the tile of a participant asks for its pin. Neither sends a command
/// to the Logic thread.
#[test]
fn a_press_on_an_arrow_turns_the_page_and_a_press_on_a_pin_button_pins_it() {
    use crate::ui::call_videos::{CallPress, Turn, Who};
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    let stage = in_call(12, 0);
    *page.call.borrow_mut() = Some(stage);
    painted_videos(&mut page);
    let placed = page
        .view
        .placed()
        .unwrap_or_else(|| panic!("the call is placed"));
    let next = placed
        .pager
        .next
        .unwrap_or_else(|| panic!("an arrow to the next page"));
    let tile = placed
        .tiles
        .first()
        .copied()
        .unwrap_or_else(|| panic!("a tile"));
    let Who::Member(member) = tile.who else {
        panic!("the first tile is another participant's");
    };
    let press = |at: Point| InputEvent::PointerDown {
        at: ambre_core::Point::new(Px::<View>::new(at.x as f32), Px::<View>::new(at.y as f32)),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    while page.commands.try_recv().is_ok() {}
    assert_eq!(
        page.view.handle_input(&press(next.frame.center())),
        Consumed::Yes
    );
    let button = tile.pin_button().unwrap_or_else(|| panic!("a pin button"));
    assert_eq!(
        page.view.handle_input(&press(button.center())),
        Consumed::Yes
    );
    assert_eq!(
        *page.presses.borrow(),
        [CallPress::Turn(Turn::Next), CallPress::Pin(member)]
    );
    assert!(
        page.commands.try_recv().is_err(),
        "a press sends no command to the Logic thread"
    );
}

/// `MURMURE-865`: the tile of another participant shows its pin button as the
/// pointer moves over it. The button leaves with the pointer.
#[test]
fn a_tile_shows_its_pin_button_while_the_pointer_is_over_it() {
    let mut page = composing(Id::<Channel>::mint());
    *page.call.borrow_mut() = Some(in_call(3, 0));
    painted_videos(&mut page);
    let placed = page.view.placed().expect("the call is placed");
    let tile = placed.tiles.first().copied().expect("a tile");
    let mut marks = |at: Point| {
        let _ = page.view.handle_input(&InputEvent::PointerMove {
            at: pointer(at.x, at.y),
        });
        let mut surface = RecordingSurface::new();
        let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
        page.view
            .paint_marks(&mut surface, &mut font_cx, &mut cache);
        surface.ops().len()
    };
    let away = marks(Point::new(1.0, 399.0));
    // The button is one fill and one stroked glyph.
    assert_eq!(marks(tile.frame.center()), away + 2);
    assert_eq!(marks(Point::new(1.0, 399.0)), away);
}

/// `MURMURE-196`, `MURMURE-787`: the band paints its fill, then one
/// rounded frame. The frame lies on the surface ink, under the strong
/// line. No other shape shows: no button and no toolbar. The frame stops over the margin under
/// it, and its foot holds no shape, for the controls the page lays there.
/// The empty draft reads in the faint ink of the chrome.
#[test]
fn the_band_holds_a_rounded_frame_and_no_toolbar() {
    use ambre_draw::testing::DrawOp;
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    let band = page.view.composer().band().get();
    assert!(band > 0.0, "a channel region shows the composer");
    assert_eq!(page.view.list_height().get(), 400.0 - band);
    page.view.update();
    page.view
        .plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
    let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
    let mut surface = RecordingSurface::new();
    page.view
        .paint_content(&mut surface, &mut font_cx, &mut cache, None);
    let top = f64::from(400.0 - band);
    let ops = surface.ops();
    let at = ops
        .iter()
        .position(|op| matches!(op, DrawOp::FillRect { rect, .. } if rect.y0 >= top))
        .expect("the band's fill");
    let band_ops = &ops[at..];
    let rects = band_ops
        .iter()
        .filter(|op| matches!(op, DrawOp::FillRect { .. } | DrawOp::StrokeRect { .. }));
    assert_eq!(rects.count(), 1, "the band's fill, and no box");
    let palette = ambre_canvas::Theme::default().palette();
    let fills: Vec<_> = band_ops
        .iter()
        .filter_map(|op| match op {
            DrawOp::FillPath { color } => *color,
            _ => None,
        })
        .collect();
    assert_eq!(fills, [palette.content_bg], "one frame, on the surface ink");
    let frames: Vec<_> = band_ops
        .iter()
        .filter_map(|op| match op {
            DrawOp::StrokePath { color, bounds, .. } => Some((*color, *bounds)),
            _ => None,
        })
        .collect();
    let [(color, frame)] = frames[..] else {
        panic!("one outline: {frames:?}");
    };
    assert_eq!(color, Some(palette.header_border), "the strong line");
    assert_eq!((frame.x0, frame.x1), (16.0, 300.0 - 16.0));
    assert_eq!(frame.y1, 400.0 - 14.0, "the margin under the frame");
    let faint = ambre_canvas::Theme::default().chrome_palette().text_faint;
    assert!(
        band_ops
            .iter()
            .any(|op| matches!(op, DrawOp::Glyphs { color, .. } if *color == Some(faint))),
        "the hint, in the faint ink"
    );

    page.pane.set(MurmurePane::ChannelList);
    frame_with_fonts(&mut page.view);
    assert_eq!(
        page.view.composer().band().get(),
        0.0,
        "no channel, no composer"
    );
}

/// `MURMURE-800`, `MURMURE-801`: a thread's composer draws the frame of a
/// channel's, on the surface ink under the strong line. Its empty draft
/// reads `Reply` and an ellipsis in the faint ink. A box opens the row of the
/// controls, under the same line, and its words name the channel:
/// `Also send to #design`.
#[test]
fn the_threads_composer_frames_its_draft_and_names_its_channel() {
    use ambre_draw::testing::DrawOp;
    let channel = Id::<Channel>::mint();
    let (mut page, _channel_view, _, _) = threaded(channel);
    page.view.resize(ambre_core::Size::new(
        ambre_core::Px::new(600),
        ambre_core::Px::new(400),
    ));
    frame_with_fonts(&mut page.view);
    let band = page.view.composer().band().get();
    page.view.update();
    page.view
        .plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
    let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
    let mut surface = RecordingSurface::new();
    page.view
        .paint_content(&mut surface, &mut font_cx, &mut cache, None);
    let top = f64::from(400.0 - band);
    let ops = surface.ops();
    let at = ops
        .iter()
        .position(|op| matches!(op, DrawOp::FillRect { rect, .. } if rect.y0 >= top))
        .expect("the band's fill");
    let band_ops = &ops[at..];
    let palette = ambre_canvas::Theme::default().palette();
    let outlines: Vec<_> = band_ops
        .iter()
        .filter_map(|op| match op {
            DrawOp::StrokePath { color, bounds, .. } => Some((*color, *bounds)),
            _ => None,
        })
        .collect();
    let [(frame_ink, frame), (box_ink, square)] = outlines[..] else {
        panic!("the frame, then the box: {outlines:?}");
    };
    assert_eq!(frame_ink, Some(palette.header_border), "the strong line");
    assert_eq!(box_ink, Some(palette.header_border));
    assert_eq!((frame.x0, frame.x1), (16.0, 600.0 - 16.0));
    assert_eq!(frame.y1, 400.0 - 14.0, "the margin under the frame");
    assert!((square.width() - 14.0).abs() < 2.0, "{square:?}");
    assert!(
        square.y0 > frame.y0 && square.y1 < frame.y1,
        "inside the frame"
    );
    let glyphs = |ink: ambre_draw::Color| -> Vec<usize> {
        band_ops
            .iter()
            .filter_map(|op| match op {
                DrawOp::Glyphs {
                    color: Some(c),
                    glyph_count,
                    ..
                } if *c == ink => Some(glyph_count.get() as usize),
                _ => None,
            })
            .collect()
    };
    let faint = ambre_canvas::Theme::default().chrome_palette().text_faint;
    assert_eq!(glyphs(faint), ["Reply\u{2026}".chars().count()]);
    assert_eq!(
        glyphs(palette.header_text),
        ["Also send to #design".chars().count()]
    );
    assert_eq!(
        crate::ui::composer::also_words(None),
        "Also send to the channel",
        "a channel the page has no name for"
    );
}

/// A press in the band gives the pipe the keyboard and is consumed.
/// The keys then go to the draft, never to the list, until Escape
/// (`MURMURE-430`).
#[test]
fn the_composer_takes_the_pipe_until_escape() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    assert_eq!(page.view.reads.pipe.focus_requests().get(), 0);
    assert!(press_composer(&mut page), "the press is the composer's");
    assert_eq!(page.view.reads.pipe.focus_requests().get(), 1);
    assert!(page.view.composer().focused());
    type_text(&mut page, "ab");
    assert!(key(
        &mut page,
        Key::ArrowLeft,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    assert!(shift_key(&mut page, Key::ArrowLeft));
    assert!(
        key(
            &mut page,
            Key::ArrowUp,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(0.0)
        ),
        "the caret takes it"
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(
        *page.said.borrow(),
        ["ab"],
        "the composer said its line, and the list announced nothing"
    );
    assert!(
        !key(
            &mut page,
            Key::F(FunctionKey::F5),
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(0.0)
        ),
        "a key it does not use stays the page's"
    );

    assert!(key(
        &mut page,
        Key::Escape,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    assert!(!page.view.composer().focused());
    assert!(
        key(
            &mut page,
            Key::ArrowUp,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(0.0)
        ),
        "the list takes it again"
    );
    frame_with_fonts(&mut page.view);
    assert!(!page.said.borrow().is_empty(), "the list moved its focus");
}

/// A paste lands in the draft, and a copy or a cut reads the draft's
/// selection while the composer holds the focus (`MURMURE-430`).
#[test]
fn paste_copy_and_cut_go_through_the_draft() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    page.view.paste("hello");
    assert!(
        key(
            &mut page,
            Key::Char(KeyChar::A),
            ModifierKeys::PRIMARY,
            Instant::<PageLoad>::new(0.0)
        ),
        "Ctrl+A selects the draft"
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(
        page.view.clipboard(ClipboardWrite::Copy).as_deref(),
        Some("hello")
    );
    assert_eq!(
        page.view.clipboard(ClipboardWrite::Cut).as_deref(),
        Some("hello")
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(page.view.composer().draft(channel).as_deref(), Some(""));

    key(
        &mut page,
        Key::Escape,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    assert_eq!(
        page.view.clipboard(ClipboardWrite::Cut),
        None,
        "the list's text stays"
    );
}

/// A `Ctrl` chord, with Shift when `shift`.
fn chord(page: &mut Page, key: Key, mods: Flags<ModifierKeys>) -> bool {
    let ev = InputEvent::Key { key, mods };
    page.view.handle_input(&ev).is_yes()
}

/// A `Cmd` chord, as macOS reports it: the host folds the command key,
/// with no control, into the primary accelerator.
fn command(page: &mut Page, key: Key) -> bool {
    let ev = InputEvent::Key {
        key,
        mods: ModifierKeys::NONE
            .ctrl_if(KeyState::Released)
            .meta_if(KeyState::Held),
    };
    page.view.handle_input(&ev).is_yes()
}

/// `UI-THREAD-028`: on macOS the composer's chords are the command key's.
/// `Cmd+B` styles the selection, `Cmd+Z` takes a word back, and `Cmd+;`
/// opens the picker, as `Ctrl` does elsewhere.
#[test]
fn the_command_key_holds_the_composer_chords() {
    use crate::message::TextStyle::Bold;
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    type_slowly(&mut page, "hi yo");
    for _ in 0..2 {
        shift_key(&mut page, Key::ArrowLeft);
    }
    frame_with_fonts(&mut page.view);
    assert!(
        command(&mut page, Key::Char(KeyChar::B)),
        "the composer takes Cmd+B"
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(page.view.composer().styles(channel), [styled(Bold, 3..5)]);

    key(
        &mut page,
        Key::End,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    assert!(
        command(&mut page, Key::Char(KeyChar::Z)),
        "the composer takes Cmd+Z"
    );
    assert_eq!(painted(&mut page, channel).as_deref(), Some("hi "));

    assert!(
        command(&mut page, Key::Char(KeyChar::new(';'))),
        "the composer takes Cmd+;"
    );
    assert_eq!(*page.asked_emoji.borrow(), [Region::Channel]);
}

/// Type `text` one key per frame, as a member does.
fn type_slowly(page: &mut Page, text: &str) {
    for c in text.chars() {
        type_text(page, &c.to_string());
        frame_with_fonts(&mut page.view);
    }
}

/// The draft of a channel or a thread once the keys before it landed.
fn painted(page: &mut Page, of: impl Into<DraftOf>) -> Option<String> {
    frame_with_fonts(&mut page.view);
    page.view.composer().draft(of)
}

/// `Ctrl+Z` takes back a word at a time, and `Ctrl+Shift+Z` or `Ctrl+Y`
/// brings it again. A run of deletions is one step, a paste is one, and
/// an edit drops what a redo held (`MURMURE-433`).
#[test]
fn undo_and_redo_walk_the_draft_a_word_at_a_time() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    type_slowly(&mut page, "hi yo");
    assert!(
        chord(&mut page, Key::Char(KeyChar::Z), ModifierKeys::PRIMARY),
        "the composer takes the chord"
    );
    assert_eq!(painted(&mut page, channel).as_deref(), Some("hi "));
    chord(&mut page, Key::Char(KeyChar::Z), ModifierKeys::PRIMARY);
    assert_eq!(painted(&mut page, channel).as_deref(), Some(""));
    chord(&mut page, Key::Char(KeyChar::Z), ModifierKeys::PRIMARY);
    assert_eq!(
        painted(&mut page, channel).as_deref(),
        Some(""),
        "nothing left to undo"
    );
    assert!(chord(
        &mut page,
        Key::Char(KeyChar::Z),
        ModifierKeys::PRIMARY_SHIFT
    ));
    assert_eq!(painted(&mut page, channel).as_deref(), Some("hi "));
    assert!(chord(
        &mut page,
        Key::Char(KeyChar::Y),
        ModifierKeys::PRIMARY
    ));
    assert_eq!(painted(&mut page, channel).as_deref(), Some("hi yo"));

    for _ in 0..2 {
        key(
            &mut page,
            Key::Backspace,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(0.0),
        );
        frame_with_fonts(&mut page.view);
    }
    assert_eq!(painted(&mut page, channel).as_deref(), Some("hi "));
    chord(&mut page, Key::Char(KeyChar::Z), ModifierKeys::PRIMARY);
    assert_eq!(
        painted(&mut page, channel).as_deref(),
        Some("hi yo"),
        "two deletions are one step"
    );

    page.view.paste("there");
    assert_eq!(painted(&mut page, channel).as_deref(), Some("hi yothere"));
    chord(&mut page, Key::Char(KeyChar::Z), ModifierKeys::PRIMARY);
    assert_eq!(painted(&mut page, channel).as_deref(), Some("hi yo"));
    type_slowly(&mut page, "x");
    chord(
        &mut page,
        Key::Char(KeyChar::Z),
        ModifierKeys::PRIMARY_SHIFT,
    );
    assert_eq!(
        painted(&mut page, channel).as_deref(),
        Some("hi yox"),
        "the edit dropped the redo"
    );
}

/// A send ends the history: an undo after it brings back no message
/// sent, and sends nothing (`MURMURE-434`).
#[test]
fn an_undo_after_a_send_reaches_no_message() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    type_slowly(&mut page, "hello");
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(sent(&page).len(), 1);
    chord(&mut page, Key::Char(KeyChar::Z), ModifierKeys::PRIMARY);
    assert_eq!(painted(&mut page, channel).as_deref(), Some(""));
    chord(
        &mut page,
        Key::Char(KeyChar::Z),
        ModifierKeys::PRIMARY_SHIFT,
    );
    assert_eq!(painted(&mut page, channel).as_deref(), Some(""));
    assert!(sent(&page).is_empty(), "no undo reaches the sent message");
}

/// The edits sent since the last call, and how many new messages.
fn edits(
    page: &Page,
) -> (
    Vec<(MessageAt, Id<Message>, crate::message::MessageDraft)>,
    usize,
) {
    let (mut edits, mut messages) = (Vec::new(), 0);
    while let Ok(command) = page.commands.try_recv() {
        match command {
            LogicCommand::Channel {
                command:
                    MurmureCommand::EditMessage {
                        at, message, draft, ..
                    },
                ..
            } => edits.push((at, message, draft)),
            LogicCommand::Channel {
                command: MurmureCommand::SendMessage { .. },
                ..
            } => messages += 1,
            _ => {}
        }
    }
    (edits, messages)
}

/// An edit of `message`, reading `text`, as the actions of a message
/// hand it to the page.
fn ask_edit(page: &Page, channel: Id<Channel>, message: Id<Message>, text: &str) -> MessageAt {
    let at = MessageAt::Segment(Id::<Segment>::mint());
    let ada = crate::message::Mention {
        target: crate::message::MentionTarget::User(Id::<User>::mint()),
        range: Span::<Char>::from_usize_range(3..7),
    };
    *page.editing.borrow_mut() = Some(PendingEdit {
        channel,
        at,
        message,
        text: text.to_owned(),
        mentions: vec![ada],
        styles: Vec::new(),
    });
    at
}

/// The edit loads the message into the composer, with the draft put
/// aside. Enter sends an edit of that message and no new one, and the
/// draft comes back. A blank edit sends nothing, and an unchanged one
/// ends sending nothing (`MURMURE-203`).
#[test]
fn an_edit_loads_the_message_and_sends_an_edit_never_a_new_one() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    type_slowly(&mut page, "draft");
    let message = Id::<Message>::mint();
    let at = ask_edit(&page, channel, message, "hi @ada there");
    assert_eq!(
        painted(&mut page, channel).as_deref(),
        Some("hi @ada there")
    );
    assert!(page.view.composer().editing(channel));
    for _ in 0.."there".len() {
        key(
            &mut page,
            Key::Backspace,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(0.0),
        );
    }
    type_text(&mut page, "you");
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    assert_eq!(painted(&mut page, channel).as_deref(), Some("draft"));
    let (sent_edits, messages) = edits(&page);
    assert_eq!(messages, 0, "an edit sends no new message");
    let [(edit_at, edited, draft)] = &sent_edits[..] else {
        panic!("one edit, got {sent_edits:?}");
    };
    assert_eq!((*edit_at, *edited), (at, message));
    assert_eq!(draft.text, "hi @ada you");
    assert_eq!(draft.mentions.len(), 1, "the mention the edit left stays");
    assert!(!page.view.composer().editing(channel));

    ask_edit(&page, channel, message, "hi");
    frame_with_fonts(&mut page.view);
    key(
        &mut page,
        Key::Char(KeyChar::A),
        ModifierKeys::PRIMARY,
        Instant::<PageLoad>::new(0.0),
    );
    key(
        &mut page,
        Key::Backspace,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert!(page.view.composer().editing(channel), "a blank edit stays");
    type_text(&mut page, "hi");
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    assert_eq!(painted(&mut page, channel).as_deref(), Some("draft"));
    assert_eq!(
        edits(&page),
        (Vec::new(), 0),
        "nothing changed, nothing sent"
    );
}

/// Escape ends an edit and sends nothing, and the draft comes back. The
/// composer keeps the keys until a second Escape (`MURMURE-204`).
#[test]
fn escape_cancels_an_edit_and_leaves_the_message() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    type_slowly(&mut page, "draft");
    ask_edit(&page, channel, Id::<Message>::mint(), "hello");
    frame_with_fonts(&mut page.view);
    type_text(&mut page, " world");
    frame_with_fonts(&mut page.view);
    assert!(key(
        &mut page,
        Key::Escape,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    assert_eq!(painted(&mut page, channel).as_deref(), Some("draft"));
    assert!(!page.view.composer().editing(channel));
    assert!(
        page.view.composer().focused(),
        "the composer keeps the keys"
    );
    assert_eq!(edits(&page), (Vec::new(), 0), "nothing sent");
    key(
        &mut page,
        Key::Escape,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    assert!(!page.view.composer().focused());
}

/// Shift+Page Up brings the unread line into view, and moves no read
/// cursor. With no line, the list stays (`MURMURE-175`).
#[test]
fn shift_page_up_brings_the_list_to_the_unread_line() {
    let (mut page, channel, rows) = long_channel(400);
    let first = rows[100].id;
    send(
        &page,
        channel,
        MurmureEvent::FirstUnread {
            message: Some(first),
        },
    );
    frame(&mut page.view);
    assert_eq!(
        shown(&page.view).line_shown,
        OnScreen::Hidden,
        "the line is far up"
    );
    assert_eq!(reads(&page).0, 1);
    assert!(shift_key(&mut page, Key::PageUp), "the list takes the key");
    frame(&mut page.view);
    let painted = shown(&page.view);
    assert_eq!(
        (painted.line_shown, painted.latest_shown),
        (OnScreen::Shown, OnScreen::Hidden)
    );
    assert_eq!(reads(&page), (0, 0), "a jump reads nothing");

    let (mut quiet, _, _) = long_channel(400);
    frame(&mut quiet.view);
    assert!(shift_key(&mut quiet, Key::PageUp));
    frame(&mut quiet.view);
    assert_eq!(quiet.view.resting_on(), None, "no line, no jump");
}

/// Escape in the list marks the channel read, high up as well. In the
/// composer it gives the keys back, and marks nothing (`MURMURE-522`).
#[test]
fn escape_in_the_list_marks_the_channel_read() {
    let (mut page, _, _) = long_channel(400);
    frame(&mut page.view);
    assert!(key(
        &mut page,
        Key::PageUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(10.0)
    ));
    frame_at(&mut page.view, Instant::<PageLoad>::new(10.0));
    assert_eq!(reads(&page).0, 1, "the first paint read the latest");
    assert!(key(
        &mut page,
        Key::Escape,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(20.0)
    ));
    assert_eq!(reads(&page).0, 1, "Escape marks the channel read");

    let channel = Id::<Channel>::mint();
    let mut composing = composing(channel);
    reads(&composing);
    press_composer(&mut composing);
    assert!(key(
        &mut composing,
        Key::Escape,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    assert!(!composing.view.composer().focused());
    assert_eq!(
        reads(&composing),
        (0, 0),
        "the composer's Escape reads nothing"
    );

    let thread_view = composing.view.region(ambre_core::Size::new(
        ambre_core::Px::new(300),
        ambre_core::Px::new(400),
    ));
    let mut thread = Page {
        view: thread_view,
        ..composing
    };
    assert!(
        !key(
            &mut thread,
            Key::Escape,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(0.0)
        ),
        "the thread leaves it"
    );
}

/// Messages of `me` and of another member, in one segment of `channel`
/// on screen: the member's own, one of theirs deleted, then another's.
fn mixed_channel(channel: Id<Channel>) -> (Page, Id<Segment>, Id<Message>) {
    let mut page = page();
    let (me, bob) = (Id::<User>::mint(), Id::<User>::mint());
    page.me.set(Some(me));
    let own = message(me, Instant::<Authored>::new(0), "mine");
    let deleted = MessageView {
        deleted: crate::message::Deletion::Deleted,
        text: String::new(),
        ..message(me, Instant::<Authored>::new(1), "gone")
    };
    let messages = vec![
        own.clone(),
        deleted,
        message(bob, Instant::<Authored>::new(2), "theirs"),
    ];
    let segment = Id::<Segment>::mint();
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    page.pane.set(MurmurePane::Channel { channel, at: None });
    frame_with_fonts(&mut page.view);
    (page, segment, own.id)
}

/// Up in an empty composer opens the latest message of the member for
/// edit, past a deleted one and another's. Up in a draft moves its
/// caret (`MURMURE-178`).
#[test]
fn up_in_an_empty_composer_edits_the_last_own_message() {
    let channel = Id::<Channel>::mint();
    let (mut page, segment, own) = mixed_channel(channel);
    press_composer(&mut page);
    type_text(&mut page, "x");
    assert!(key(
        &mut page,
        Key::ArrowUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    assert_eq!(painted(&mut page, channel).as_deref(), Some("x"));
    assert!(!page.view.composer().editing(channel), "a draft keeps Up");
    // Up on the only line puts the caret at its start, as a textarea does.
    key(
        &mut page,
        Key::Delete,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);

    assert!(key(
        &mut page,
        Key::ArrowUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    assert_eq!(painted(&mut page, channel).as_deref(), Some("mine"));
    assert!(page.view.composer().editing(channel));
    type_text(&mut page, " too");
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    let (sent_edits, messages) = edits(&page);
    let [(at, message, draft)] = &sent_edits[..] else {
        panic!("one edit, got {sent_edits:?}");
    };
    assert_eq!((*at, *message), (MessageAt::Segment(segment), own));
    assert_eq!((draft.text.as_str(), messages), ("mine too", 0));
}

/// Up never opens a message of another member: with none of the
/// member's own, or no member signed in, it opens nothing
/// (`MURMURE-179`).
#[test]
fn up_never_opens_another_members_message() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    page.me.set(Some(Id::<User>::mint()));
    press_composer(&mut page);
    assert!(
        key(
            &mut page,
            Key::ArrowUp,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(0.0)
        ),
        "the caret takes it"
    );
    assert_eq!(painted(&mut page, channel).as_deref(), Some(""));
    assert!(!page.view.composer().editing(channel));

    let (mut signed_out, _, _) = mixed_channel(channel);
    signed_out.me.set(None);
    press_composer(&mut signed_out);
    key(
        &mut signed_out,
        Key::ArrowUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut signed_out.view);
    assert!(!signed_out.view.composer().editing(channel));
    assert_eq!(edits(&signed_out), (Vec::new(), 0));
}

/// The answer of a mark-all-read clears the unread line's source and
/// leaves the draft as it was, unsent (`MURMURE-181`).
#[test]
fn marking_everything_read_keeps_the_draft() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    type_slowly(&mut page, "draft");
    sent(&page);
    send(&page, channel, MurmureEvent::FirstUnread { message: None });
    send(
        &page,
        Id::<Channel>::mint(),
        MurmureEvent::FirstUnread { message: None },
    );
    assert_eq!(painted(&mut page, channel).as_deref(), Some("draft"));
    assert!(
        page.view.composer().focused(),
        "the composer keeps the keys"
    );
    assert!(sent(&page).is_empty(), "nothing was sent");
}

/// A tap in the band puts the caret there and gives the pipe the
/// keyboard; a press in the list takes it back (`MURMURE-430`).
#[test]
fn a_tap_in_the_band_focuses_the_composer() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    page.view
        .touch_down(pointer(40.0, 395.0), Instant::<PageLoad>::new(0.0));
    assert_eq!(
        page.view.touch_up(Instant::<PageLoad>::new(50.0)),
        None,
        "the tap is taken"
    );
    assert_eq!(page.view.reads.pipe.focus_requests().get(), 1);
    assert!(page.view.composer().focused());
    let press = InputEvent::PointerDown {
        at: pointer(40.0, 20.0),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    let _ = page.view.handle_input(&press);
    assert!(!page.view.composer().focused(), "the list has it back");
}

/// The typing samples and the ticks sent since the last call.
fn samples(page: &Page) -> (usize, usize) {
    let mut sent = (0, 0);
    while let Ok(command) = page.commands.try_recv() {
        match command {
            LogicCommand::Channel {
                command: MurmureCommand::Typing { .. },
                ..
            } => sent.0 += 1,
            LogicCommand::Channel {
                command: MurmureCommand::Tick { .. },
                ..
            } => sent.1 += 1,
            _ => {}
        }
    }
    sent
}

/// A key that changes the draft refreshes the typing indicator
/// (`MURMURE-515`). A move of the caret or a selection sends nothing
/// (`MURMURE-518`).
#[test]
fn a_key_that_changes_the_draft_sends_a_typing_sample() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    samples(&page);
    type_text(&mut page, "ab");
    assert_eq!(samples(&page).0, 1, "a typed key");
    key(
        &mut page,
        Key::ArrowLeft,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    shift_key(&mut page, Key::ArrowLeft);
    key(
        &mut page,
        Key::Char(KeyChar::A),
        ModifierKeys::PRIMARY,
        Instant::<PageLoad>::new(0.0),
    );
    key(
        &mut page,
        Key::End,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    assert_eq!(
        samples(&page).0,
        0,
        "the caret and the selection type nothing"
    );
    key(
        &mut page,
        Key::Backspace,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    assert_eq!(samples(&page).0, 1, "a deleted character");
    shift_key(&mut page, Key::Enter);
    assert_eq!(samples(&page).0, 1, "a line break");
    page.view.paste("pasted");
    assert_eq!(samples(&page).0, 1, "a paste");
    key(
        &mut page,
        Key::Char(KeyChar::A),
        ModifierKeys::PRIMARY,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    samples(&page);
    assert!(page.view.clipboard(ClipboardWrite::Copy).is_some());
    assert_eq!(samples(&page).0, 0, "a copy changes nothing");
    assert!(page.view.clipboard(ClipboardWrite::Cut).is_some());
    assert_eq!(samples(&page).0, 1, "a cut");
}

/// The channel on screen ticks once per tick period, and a channel new
/// on screen at once. The thread's region never ticks, nor a pane with
/// no channel (`MURMURE-516`).
#[test]
fn the_channel_on_screen_ticks_once_per_period() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    assert_eq!(samples(&page).1, 1, "the first paint ticks");
    page.clock.set(Instant::<PageLoad>::new(
        TICK_PERIOD.to_fractional().get() - 1.0,
    ));
    frame(&mut page.view);
    assert_eq!(samples(&page).1, 0, "inside the period");
    page.clock
        .set(Instant::<PageLoad>::new(TICK_PERIOD.to_fractional().get()));
    frame(&mut page.view);
    assert_eq!(samples(&page).1, 1, "one period later");

    let other = Id::<Channel>::mint();
    page.pane.set(MurmurePane::Channel {
        channel: other,
        at: None,
    });
    frame(&mut page.view);
    assert_eq!(samples(&page).1, 1, "a channel new on screen ticks at once");
    let mut thread_view = page.view.region(ambre_core::Size::new(
        ambre_core::Px::new(300),
        ambre_core::Px::new(400),
    ));
    page.clock.set(Instant::<PageLoad>::new(
        10.0 * TICK_PERIOD.to_fractional().get(),
    ));
    frame(&mut thread_view);
    assert_eq!(samples(&page).1, 0, "the thread's region ticks nothing");
    page.pane.set(MurmurePane::ChannelList);
    frame(&mut page.view);
    assert_eq!(samples(&page).1, 0, "no channel, no tick");
}

/// The glyph runs painted in the strip above the field.
fn strip_runs(page: &mut Page) -> Vec<usize> {
    page.view.update();
    page.view
        .plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
    let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
    let mut surface = RecordingSurface::new();
    page.view
        .paint_content(&mut surface, &mut font_cx, &mut cache, None);
    // A channel names who types in the row of its controls, and a
    // thread in the strip over its field. Both use the muted ink, above
    // the box of a thread.
    let top = f64::from(400.0 - page.view.composer().band().get());
    let under = match (page.pane.get(), page.view.composer().also_at()) {
        // The box of a thread shares the row of the controls: the line
        // of who types ends at the frame.
        (MurmurePane::Thread { .. }, Some(_)) => {
            top + f64::from(crate::ui::composer::TYPING_HEIGHT.get())
        }
        _ => f64::from(400.0 - (theme::FONT_UI.get() + SPACE_8)),
    };
    let ink = page.view.theme.palette().header_text;
    surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            ambre_draw::testing::DrawOp::Glyphs {
                glyph_count,
                transform,
                color,
            } => {
                let y = transform.translation().y;
                (y >= top && y < under && *color == Some(ink)).then_some(glyph_count.get() as usize)
            }
            _ => None,
        })
        .collect()
}

/// The band names the members typing in the channel while their
/// indicator lasts, and the line leaves when they stop (`MURMURE-517`).
#[test]
fn the_band_names_who_types() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    let band = page.view.composer().band().get();
    assert!(strip_runs(&mut page).is_empty(), "nobody types");
    let (ada, bob) = (Id::<User>::mint(), Id::<User>::mint());
    let watchers = |typing: Vec<Id<User>>| MurmureEvent::Watchers {
        watching: vec![ada, bob],
        typing,
        in_threads: Vec::new(),
    };
    send(&page, channel, watchers(vec![ada]));
    assert_eq!(strip_runs(&mut page), vec!["Ada is typing".len()]);
    assert_eq!(
        page.view.composer().band().get(),
        band,
        "the list did not move"
    );
    send(&page, channel, watchers(vec![ada, bob]));
    assert_eq!(strip_runs(&mut page), vec!["Ada and Ada are typing".len()]);
    send(&page, channel, watchers(vec![]));
    assert!(strip_runs(&mut page).is_empty(), "the indicator expired");
    let elsewhere = Id::<Channel>::mint();
    send(&page, elsewhere, watchers(vec![ada]));
    assert!(strip_runs(&mut page).is_empty(), "another channel's typing");
    let in_a_thread = MurmureEvent::Watchers {
        watching: vec![ada],
        typing: Vec::new(),
        in_threads: vec![(Id::<Message>::mint(), vec![ada])],
    };
    send(&page, channel, in_a_thread);
    assert!(strip_runs(&mut page).is_empty(), "a thread's typing");
}

/// The thread's strip names who types in that thread, and nobody who
/// types in the channel or in another thread (`MURMURE-537`).
#[test]
fn the_threads_strip_names_who_types_there() {
    let channel = Id::<Channel>::mint();
    let (mut page, mut channel_view, root, _) = threaded(channel);
    let (ada, bob) = (Id::<User>::mint(), Id::<User>::mint());
    let watchers = |in_threads| MurmureEvent::Watchers {
        watching: vec![ada, bob],
        typing: vec![bob],
        in_threads,
    };
    let elsewhere = vec![(Id::<Message>::mint(), vec![bob])];
    send(&page, channel, watchers(elsewhere));
    // The channel's region drains the queue into the shared lists.
    frame_with_fonts(&mut channel_view);
    assert!(strip_runs(&mut page).is_empty(), "nobody types here");
    send(&page, channel, watchers(vec![(root, vec![ada])]));
    frame_with_fonts(&mut channel_view);
    assert_eq!(strip_runs(&mut page), vec!["Ada is typing".len()]);
}

/// A key in a thread's composer sends a typing sample that names the
/// thread's root, in its channel (`MURMURE-536`).
#[test]
fn a_key_in_a_threads_composer_names_its_root() {
    let channel = Id::<Channel>::mint();
    let (mut page, _channel_view, root, _) = threaded(channel);
    assert!(press_composer(&mut page));
    while page.commands.try_recv().is_ok() {}
    type_text(&mut page, "a");
    let typed: Vec<_> = std::iter::from_fn(|| page.commands.try_recv().ok())
        .filter_map(|command| match command {
            LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::Typing { thread, .. },
            } => Some((channel_id, thread)),
            _ => None,
        })
        .collect();
    assert_eq!(typed, [(channel, Some(root))]);
}

/// A thread under a root of `channel`, shown in the panel. Its region
/// stands in `page.view`, and the channel's region, which drains the
/// queue, comes back beside it. The thread holds a reply of the member,
/// then one of another member. Answers the root and the own reply.
fn threaded(channel: Id<Channel>) -> (Page, MurmureView, Id<Message>, Id<Message>) {
    let mut page = page();
    let (me, bob) = (Id::<User>::mint(), Id::<User>::mint());
    page.me.set(Some(me));
    let root = message(me, Instant::<Authored>::new(0), "root");
    let segment = Id::<Segment>::mint();
    let messages = vec![root.clone()];
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    let own = message(me, Instant::<Authored>::new(1), "mine");
    let ev = MurmureEvent::ThreadMessages {
        root: root.id,
        thread: Id::<Document>::mint(),
        messages: vec![
            own.clone(),
            message(bob, Instant::<Authored>::new(2), "theirs"),
        ],
        first_unread: None,
    };
    send(&page, channel, ev);
    let at = MessageRef {
        segment,
        message: root.id,
    };
    page.pane.set(MurmurePane::Thread { channel, root: at });
    let thread = page.view.region(ambre_core::Size::new(
        ambre_core::Px::new(300),
        ambre_core::Px::new(400),
    ));
    let mut channel_view = std::mem::replace(&mut page.view, thread);
    frame_with_fonts(&mut channel_view);
    frame_with_fonts(&mut page.view);
    (page, channel_view, root.id, own.id)
}

/// The replies sent since the last call, as root, text and time. A
/// message sent to the channel fails the test.
fn replies(page: &Page) -> Vec<(Id<Message>, String, u64)> {
    let mut replies = Vec::new();
    while let Ok(command) = page.commands.try_recv() {
        let LogicCommand::Channel { command, .. } = command else {
            continue;
        };
        match command {
            MurmureCommand::Reply {
                root,
                draft,
                attachments: _,
                also_in_channel,
                now,
                confirmed,
            } => {
                assert!(
                    also_in_channel == ReplyEcho::ThreadOnly,
                    "the reply stays in its thread"
                );
                assert_eq!(
                    confirmed,
                    crate::message::Confirmation::Unconfirmed,
                    "a plain reply asks no confirmation"
                );
                replies.push((root, draft.text, now.get()));
            }
            MurmureCommand::SendMessage { .. } => panic!("a message in the channel"),
            _ => {}
        }
    }
    replies
}

/// The thread's region shows a composer of its own. Enter there sends
/// the draft as a reply to the root, at the clock's time, and posts
/// nothing in the channel (`MURMURE-523`).
#[test]
fn enter_in_a_thread_sends_a_reply_to_its_root() {
    let channel = Id::<Channel>::mint();
    let (mut page, _channel_view, root, _) = threaded(channel);
    assert!(
        page.view.composer().band().get() > 0.0,
        "the thread has a composer"
    );
    assert!(press_composer(&mut page));
    type_slowly(&mut page, "ok");
    assert!(key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(1_234.0)
    ));
    frame_with_fonts(&mut page.view);
    assert_eq!(replies(&page), [(root, "ok".to_owned(), 1_234)]);
    let of = DraftOf::Thread(channel, root);
    assert_eq!(page.view.composer().draft(of), None, "the draft is gone");
}

/// Each thread keeps a draft of its own, apart from its channel's. A
/// reply sent leaves the channel's draft and another thread's
/// (`MURMURE-524`, `MURMURE-525`).
#[test]
fn a_thread_keeps_its_own_draft_apart_from_the_channels() {
    let channel = Id::<Channel>::mint();
    let (mut page, mut channel_view, root, own) = threaded(channel);
    std::mem::swap(&mut page.view, &mut channel_view);
    press_composer(&mut page);
    type_slowly(&mut page, "in channel");
    std::mem::swap(&mut page.view, &mut channel_view);
    press_composer(&mut page);
    type_slowly(&mut page, "in thread");
    let of = DraftOf::Thread(channel, root);
    assert_eq!(painted(&mut page, of).as_deref(), Some("in thread"));
    assert_eq!(
        page.view.composer().draft(channel),
        None,
        "not the channel's"
    );

    // Another thread of the channel opens on a draft of its own.
    let pane = page.pane.get();
    let MurmurePane::Thread { root: at, .. } = pane else {
        panic!("a thread is shown");
    };
    let other = MessageRef { message: own, ..at };
    page.pane.set(MurmurePane::Thread {
        channel,
        root: other,
    });
    let elsewhere = DraftOf::Thread(channel, own);
    assert_eq!(painted(&mut page, elsewhere), None, "an empty draft");
    type_slowly(&mut page, "aside");
    page.pane.set(pane);
    assert_eq!(painted(&mut page, of).as_deref(), Some("in thread"));

    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(replies(&page).len(), 1);
    let kept = page.view.composer().draft(elsewhere);
    assert_eq!(kept.as_deref(), Some("aside"), "the other thread's stays");
    frame_with_fonts(&mut channel_view);
    let draft = channel_view.composer().draft(channel);
    assert_eq!(draft.as_deref(), Some("in channel"), "the channel's stays");
}

/// The edit action on a reply of the member loads it into the thread's
/// composer, never the channel's. Enter sends an edit of the reply in
/// its thread, and no new message (`MURMURE-526`).
#[test]
fn the_edit_of_a_reply_loads_the_threads_composer() {
    let channel = Id::<Channel>::mint();
    let (mut page, mut channel_view, root, own) = threaded(channel);
    *page.editing.borrow_mut() = Some(PendingEdit {
        channel,
        at: MessageAt::Thread(root),
        message: own,
        text: "mine".to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
    });
    frame_with_fonts(&mut channel_view);
    assert!(
        !channel_view.composer().editing(channel),
        "the channel leaves it"
    );
    assert!(page.editing.borrow().is_some(), "still asked");
    let of = DraftOf::Thread(channel, root);
    assert_eq!(painted(&mut page, of).as_deref(), Some("mine"));
    assert!(page.view.composer().editing(of));
    assert!(page.view.composer().focused(), "the thread takes the keys");

    type_text(&mut page, "!");
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    let (sent_edits, messages) = edits(&page);
    let [(at, message, draft)] = &sent_edits[..] else {
        panic!("one edit, got {sent_edits:?}");
    };
    assert_eq!((*at, *message), (MessageAt::Thread(root), own));
    assert_eq!((draft.text.as_str(), messages), ("mine!", 0));
}

/// Up in the thread's empty composer opens the member's latest reply for
/// edit, past another member's. The channel's composer stays as it was
/// (`MURMURE-527`).
#[test]
fn up_in_a_threads_empty_composer_edits_the_last_own_reply() {
    let channel = Id::<Channel>::mint();
    let (mut page, channel_view, root, _) = threaded(channel);
    press_composer(&mut page);
    frame_with_fonts(&mut page.view);
    assert!(key(
        &mut page,
        Key::ArrowUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    let of = DraftOf::Thread(channel, root);
    assert_eq!(painted(&mut page, of).as_deref(), Some("mine"));
    assert!(page.view.composer().editing(of));
    assert!(!channel_view.composer().editing(channel));
}

/// Escape in the thread's list shows its channel at the root, as the
/// back control does. In the composer it gives the keys back first
/// (`MURMURE-528`).
#[test]
fn escape_in_a_threads_list_closes_the_thread() {
    let channel = Id::<Channel>::mint();
    let (mut page, _channel_view, root, _) = threaded(channel);
    press_composer(&mut page);
    assert!(key(
        &mut page,
        Key::Escape,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    assert!(!page.view.composer().focused());
    assert!(matches!(page.pane.get(), MurmurePane::Thread { .. }));
    assert!(key(
        &mut page,
        Key::Escape,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    let MurmurePane::Channel { channel: shown, at } = page.pane.get() else {
        panic!("the channel shows, got {:?}", page.pane.get());
    };
    assert_eq!(shown, channel);
    assert_eq!(at.map(|at| at.message), Some(root), "at the root");
    frame_with_fonts(&mut page.view);
    assert!(
        !key(
            &mut page,
            Key::Escape,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(0.0)
        ),
        "no thread left to close"
    );
}

/// Closing a thread with Escape marks neither the channel nor the
/// thread read (`MURMURE-529`).
#[test]
fn closing_a_thread_with_escape_marks_nothing_read() {
    let channel = Id::<Channel>::mint();
    let (mut page, _channel_view, _, _) = threaded(channel);
    reads(&page);
    assert!(key(
        &mut page,
        Key::Escape,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    frame_with_fonts(&mut page.view);
    assert_eq!(reads(&page), (0, 0), "the Escape reads nothing");
}

/// A thread's draft outlives its region: the panel closed and opened
/// again shows it, unfocused (`MURMURE-530`).
#[test]
fn a_threads_draft_survives_the_thread_closing() {
    let channel = Id::<Channel>::mint();
    let (mut page, channel_view, root, _) = threaded(channel);
    press_composer(&mut page);
    type_slowly(&mut page, "later");
    let pane = page.pane.get();
    key(
        &mut page,
        Key::Escape,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    key(
        &mut page,
        Key::Escape,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    drop(std::mem::replace(&mut page.view, channel_view));
    page.view = page.view.region(ambre_core::Size::new(
        ambre_core::Px::new(300),
        ambre_core::Px::new(400),
    ));
    page.pane.set(pane);
    let of = DraftOf::Thread(channel, root);
    assert_eq!(painted(&mut page, of).as_deref(), Some("later"));
    assert!(!page.view.composer().focused(), "the keys stay put");
}

/// Whether each reply sent since the last call asked for a copy in the
/// channel.
fn copies(page: &Page) -> Vec<bool> {
    let mut copies = Vec::new();
    while let Ok(command) = page.commands.try_recv() {
        if let LogicCommand::Channel {
            command: MurmureCommand::Reply {
                also_in_channel, ..
            },
            ..
        } = command
        {
            copies.push(also_in_channel == ReplyEcho::AlsoInChannel);
        }
    }
    copies
}

/// A press on the box under the thread's field checks it and leaves the
/// keys in the field. Enter then sends the reply to the channel too, and
/// the box unchecks (`MURMURE-531`). The channel's band has no box.
#[test]
fn the_box_sends_the_reply_to_the_channel_too_once() {
    let channel = Id::<Channel>::mint();
    let (mut page, channel_view, root, _) = threaded(channel);
    let of = DraftOf::Thread(channel, root);
    assert!(press_composer(&mut page));
    let at = box_at(&page);
    let press = InputEvent::PointerDown {
        at,
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    assert!(
        page.view.handle_input(&press).is_yes(),
        "the press on the box is taken"
    );
    frame(&mut page.view);
    assert!(page.view.composer().also_in_channel(of) == ReplyEcho::AlsoInChannel);
    assert!(page.view.composer().focused(), "the field keeps the keys");
    type_slowly(&mut page, "ok");
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(copies(&page), [true]);
    assert!(
        page.view.composer().also_in_channel(of) == ReplyEcho::ThreadOnly,
        "unchecked"
    );
    type_slowly(&mut page, "again");
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(copies(&page), [false], "the next reply stays");
    assert!(!channel_view.composer().on_also(at), "no box there");
}

/// A tap on the box checks it too, and a second one unchecks it
/// (`MURMURE-531`).
#[test]
fn a_tap_on_the_box_checks_it() {
    let channel = Id::<Channel>::mint();
    let (mut page, _channel_view, root, _) = threaded(channel);
    let of = DraftOf::Thread(channel, root);
    let at = box_at(&page);
    for checked in [true, false] {
        page.view.touch_down(at, Instant::<PageLoad>::new(0.0));
        assert_eq!(
            page.view.touch_up(Instant::<PageLoad>::new(20.0)),
            None,
            "the tap is taken"
        );
        assert_eq!(
            page.view.composer().also_in_channel(of) == ReplyEcho::AlsoInChannel,
            checked
        );
    }
}

fn alt_enter(page: &mut Page) -> bool {
    let ev = InputEvent::Key {
        key: Key::Enter,
        mods: ModifierKeys::ALT,
    };
    page.view.handle_input(&ev).is_yes()
}

/// Alt+Enter in a thread's composer checks the box and sends nothing.
/// A second one unchecks it (`MURMURE-534`).
#[test]
fn alt_enter_turns_the_box() {
    let channel = Id::<Channel>::mint();
    let (mut page, _channel_view, root, _) = threaded(channel);
    let of = DraftOf::Thread(channel, root);
    assert!(press_composer(&mut page));
    type_slowly(&mut page, "ok");
    assert!(alt_enter(&mut page));
    frame_with_fonts(&mut page.view);
    assert!(page.view.composer().also_in_channel(of) == ReplyEcho::AlsoInChannel);
    assert!(copies(&page).is_empty(), "nothing sent");
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(copies(&page), [true]);
    assert!(alt_enter(&mut page));
    assert!(alt_enter(&mut page));
    assert!(
        page.view.composer().also_in_channel(of) == ReplyEcho::ThreadOnly,
        "unchecked"
    );
}

/// Every run of glyphs the view paints, as glyph counts.
fn glyph_runs(page: &mut Page) -> Vec<usize> {
    page.view.update();
    page.view
        .plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
    let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
    let mut surface = RecordingSurface::new();
    page.view
        .paint_content(&mut surface, &mut font_cx, &mut cache, None);
    surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            ambre_draw::testing::DrawOp::Glyphs { glyph_count, .. } => {
                Some(glyph_count.get() as usize)
            }
            _ => None,
        })
        .collect()
}

/// The box of a thread's composer names Alt+Enter at the desktop width
/// only, and drops it again below. A row with no room past the words
/// drops it too (`MURMURE-544`).
#[test]
fn the_box_names_its_chord_at_the_desktop_width_only() {
    let channel = Id::<Channel>::mint();
    let (mut page, _channel_view, _, _) = threaded(channel);
    assert!(press_composer(&mut page));
    let cramped = glyph_runs(&mut page);
    page.view.set_width(WindowWidth::Desktop);
    assert_eq!(glyph_runs(&mut page), cramped, "no room for the chord");
    page.view.set_width(WindowWidth::Narrow);
    page.view.resize(ambre_core::Size::new(
        ambre_core::Px::new(600),
        ambre_core::Px::new(400),
    ));
    let narrow = glyph_runs(&mut page);
    page.view.set_width(WindowWidth::Desktop);
    let mut wide = glyph_runs(&mut page);
    let at = wide
        .iter()
        .zip(narrow.iter().chain(std::iter::repeat(&0)))
        .position(|(w, n)| w != n)
        .expect("one more run at the desktop width");
    let chord = crate::ui::composer::ALSO_CHORD.to_string();
    assert_eq!(chord, "Alt+Enter");
    assert_eq!(wide.remove(at), chord.chars().count());
    assert_eq!(wide, narrow, "only the chord is added");
    page.view.set_width(WindowWidth::Narrow);
    assert_eq!(glyph_runs(&mut page), narrow);
}

/// What the band draws in a page `height` pixels tall. That is the runs of
/// glyphs in the muted ink, and the keycaps it fills in the strong line.
fn box_row(page: &mut Page, height: f32) -> (Vec<usize>, usize) {
    use ambre_draw::testing::DrawOp;
    frame_with_fonts(&mut page.view);
    let band = page.view.composer().band().get();
    page.view.update();
    page.view
        .plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
    let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
    let mut surface = RecordingSurface::new();
    page.view
        .paint_content(&mut surface, &mut font_cx, &mut cache, None);
    let top = f64::from(height - band);
    let ops = surface.ops();
    let at = ops
        .iter()
        .position(|op| matches!(op, DrawOp::FillRect { rect, .. } if rect.y0 >= top))
        .expect("the band's fill");
    let palette = ambre_canvas::Theme::default().palette();
    let runs = ops[at..]
        .iter()
        .filter_map(|op| match op {
            DrawOp::Glyphs {
                color: Some(c),
                glyph_count,
                ..
            } if *c == palette.header_text => Some(glyph_count.get() as usize),
            _ => None,
        })
        .collect();
    let caps = ops[at..]
        .iter()
        .filter(
            |op| matches!(op, DrawOp::FillPath { color: Some(c) } if *c == palette.header_border),
        )
        .count();
    (runs, caps)
}

/// In a region 359 pixels wide, the words of the box take two lines. So
/// the chord keeps its room past attach, emoji, mention and send. A
/// region too narrow for two lines drops the chord (`MURMURE-853`).
#[test]
fn the_box_wraps_its_words_before_it_drops_its_chord() {
    let channel = Id::<Channel>::mint();
    let (mut page, _channel_view, _, _) = threaded(channel);
    let words = "Also send to #design".chars().count();
    let chord = crate::ui::composer::ALSO_CHORD.to_string().chars().count();
    page.view.resize(ambre_core::Size::new(
        ambre_core::Px::new(359),
        ambre_core::Px::new(400),
    ));
    page.view.set_width(WindowWidth::Narrow);
    assert_eq!(
        box_row(&mut page, 400.0),
        (vec![words], 0),
        "one line, no chord"
    );
    page.view.set_width(WindowWidth::Desktop);
    let (mut runs, caps) = box_row(&mut page, 400.0);
    assert_eq!(caps, 1, "the chord's keycap");
    assert_eq!(runs.pop(), Some(chord), "the chord after the words");
    assert_eq!(runs.len(), 2, "the words on two lines: {runs:?}");
    let shown: usize = runs.iter().sum();
    assert!(
        shown == words || shown + 1 == words,
        "every glyph of the words, less the space a wrap may end on: {runs:?}"
    );

    page.view.resize(ambre_core::Size::new(
        ambre_core::Px::new(310),
        ambre_core::Px::new(400),
    ));
    let (_, caps) = box_row(&mut page, 400.0);
    assert_eq!(caps, 0, "no room for two lines and the chord");
}

/// The chord reads in a keycap: one fill under the strong line, the
/// letters in the muted ink of the words beside it (`MURMURE-854`).
#[test]
fn the_chord_reads_in_a_keycap() {
    let channel = Id::<Channel>::mint();
    let (mut page, _channel_view, _, _) = threaded(channel);
    page.view.resize(ambre_core::Size::new(
        ambre_core::Px::new(600),
        ambre_core::Px::new(400),
    ));
    page.view.set_width(WindowWidth::Desktop);
    let (runs, caps) = box_row(&mut page, 400.0);
    assert_eq!(caps, 1);
    assert_eq!(
        runs,
        [
            "Also send to #design".chars().count(),
            "Alt+Enter".chars().count()
        ],
        "the words, then the chord, in one ink"
    );
    page.view.set_width(WindowWidth::Narrow);
    assert_eq!(
        box_row(&mut page, 400.0).1,
        0,
        "no keycap below the desktop width"
    );
}

/// A thread in the panel of a desktop, 329 pixels wide inside its border,
/// has no room for the chord beside its words. The words keep one line, and
/// the chord reads in a keycap on the line under them (`MURMURE-874`).
#[test]
fn the_box_of_a_thread_in_the_panel_shows_its_chord() {
    let channel = Id::<Channel>::mint();
    let (mut page, _channel_view, _, _) = threaded(channel);
    page.view.resize(ambre_core::Size::new(
        ambre_core::Px::new(329),
        ambre_core::Px::new(400),
    ));
    page.view.set_width(WindowWidth::Desktop);
    let (runs, caps) = box_row(&mut page, 400.0);
    assert_eq!(caps, 1, "the chord's keycap: {runs:?}");
    assert_eq!(
        runs,
        [
            "Also send to #design".chars().count(),
            "Alt+Enter".chars().count()
        ],
        "the words on one line, then the chord"
    );
}

/// The files of each reply sent since the last call, with the copy it
/// asks for. A message sent to the channel fails the test.
fn replied_files(page: &Page) -> Vec<(Vec<Attachment>, ReplyEcho)> {
    std::iter::from_fn(|| page.commands.try_recv().ok())
        .filter_map(|command| match command {
            LogicCommand::Channel {
                command:
                    MurmureCommand::Reply {
                        attachments,
                        also_in_channel,
                        ..
                    },
                ..
            } => Some((attachments, also_in_channel)),
            LogicCommand::Channel {
                command: MurmureCommand::SendMessage { .. },
                ..
            } => panic!("a message in the channel"),
            _ => None,
        })
        .collect()
}

/// `MURMURE-856`, `MURMURE-857`, `MURMURE-858`: a file handed to the
/// thread's composer uploads for the thread's draft alone, and the
/// channel's region takes none of it. The reply waits for the upload,
/// then carries the file, and the box asks for the copy that carries it.
#[test]
fn a_file_handed_to_the_thread_uploads_and_its_reply_carries_it() {
    let channel = Id::<Channel>::mint();
    let (mut page, mut channel_view, root, _) = threaded(channel);
    while page.commands.try_recv().is_ok() {}
    page.dropped.borrow_mut().push((
        DraftOf::Thread(channel, root),
        PickedFile {
            name: "a.png".to_owned(),
            media_type: MediaType::new(String::new()),
            data: Ok(vec![7; 3].into()),
        },
    ));
    frame_with_fonts(&mut channel_view);
    assert!(
        !std::iter::from_fn(|| page.commands.try_recv().ok()).any(|command| matches!(
            command,
            LogicCommand::Channel {
                command: MurmureCommand::UploadFile { .. },
                ..
            }
        )),
        "the channel's region takes no file of the thread"
    );
    assert_eq!(
        page.dropped.borrow().len(),
        1,
        "the file waits for the thread"
    );
    page.dropped.borrow_mut().clear();
    let id = hand_file(&mut page, Region::Thread, channel, "a.png");
    assert!(press_composer(&mut page));
    assert!(type_text(&mut page, "see"));
    assert!(alt_enter(&mut page), "the box takes the copy");
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert!(
        replied_files(&page).is_empty(),
        "the upload holds the reply"
    );

    let evt = RestEvent::MediaUploaded {
        document_id: Id::<Document>::mint(),
        content_hash: Validated::<ContentHash>::parse(HASH).expect("an address"),
    };
    page.events
        .try_send(UiEvent::Rest { id: Some(id), evt })
        .expect("room");
    // The channel's region reads the page's queue, and hands the answer
    // on to the thread's region.
    frame_with_fonts(&mut channel_view);
    frame_with_fonts(&mut page.view);
    assert!(
        page.view
            .composer()
            .uploads()
            .ready(DraftOf::Channel(channel))
            .is_empty(),
        "the channel's draft carries nothing of the thread's"
    );
    let replied = replied_files(&page);
    let [(files, echo)] = replied.as_slice() else {
        panic!("one reply, got {replied:?}");
    };
    assert_eq!(*echo, ReplyEcho::AlsoInChannel, "the copy carries them too");
    let [file] = files.as_slice() else {
        panic!("one file, got {files:?}");
    };
    assert_eq!(
        (file.name.as_str(), file.size, file.media_ref.as_str()),
        ("a.png", Count::<Octets>::new(3), HASH)
    );
}

/// `MURMURE-860`: a reply shows its image as a message does. The thread's
/// region asks its preview once, and paints it.
#[test]
fn a_reply_shows_its_files_as_a_message_does() {
    let channel = Id::<Channel>::mint();
    let mut page = page();
    let (me, ada) = (Id::<User>::mint(), Id::<User>::mint());
    page.me.set(Some(me));
    let root = message(me, Instant::<Authored>::new(0), "root");
    let segment = Id::<Segment>::mint();
    let messages = vec![root.clone()];
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    let file = Attachment {
        media_ref: Validated::<ContentHash>::parse(HASH).expect("an address"),
        name: "a.png".to_owned(),
        media_type: MediaType::new("image/png".to_owned()),
        size: Count::<Octets>::new(3),
    };
    let mut reply = message(ada, Instant::<Authored>::new(1), "see");
    reply.attachments = vec![file.clone()];
    let ev = MurmureEvent::ThreadMessages {
        root: root.id,
        thread: Id::<Document>::mint(),
        messages: vec![reply],
        first_unread: None,
    };
    send(&page, channel, ev);
    let at = MessageRef {
        segment,
        message: root.id,
    };
    page.pane.set(MurmurePane::Thread { channel, root: at });
    let thread = page.view.region(ambre_core::Size::new(
        ambre_core::Px::new(300),
        ambre_core::Px::new(400),
    ));
    let mut channel_view = std::mem::replace(&mut page.view, thread);
    frame_with_fonts(&mut channel_view);
    while page.commands.try_recv().is_ok() {}
    frame_with_fonts(&mut page.view);
    assert_eq!(pictures_asked(&page), 1, "the reply's preview");
    assert!(
        page.view
            .last_painted()
            .is_some_and(|painted| painted.pictures.contains(&file.media_ref)),
        "the thread paints it"
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(pictures_asked(&page), 0, "asked once");
}

/// `MURMURE-934`: each row paints inside the height of the list, under a
/// banner and above the composer. A channel and a thread hold it alike. The
/// composer paints past that clip.
#[test]
fn a_row_paints_inside_the_list_alone() {
    let (mut page, mut channel_view, _root, _) = threaded(Id::<Channel>::mint());
    page.covered.set(ambre_core::Px::new(30.0));
    for view in [&mut channel_view, &mut page.view] {
        frame_with_fonts(view);
        view.plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
        let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
        let mut surface = RecordingSurface::new();
        view.paint_content(&mut surface, &mut font_cx, &mut cache, None);
        let ops = surface.ops();
        let list = ambre_draw::Rect::new(
            0.0,
            0.0,
            f64::from(view.size.width.get()),
            f64::from(view.list_height().get()),
        );
        let top = f64::from(view.list_top().get());
        assert_eq!(
            ops[..2],
            [
                DrawOp::PushTransform {
                    transform: ambre_draw::Affine::translate((0.0, top)),
                },
                DrawOp::PushClip { rect: list },
            ]
        );
        let end = ops
            .iter()
            .position(|op| *op == DrawOp::PopClip)
            .expect("the clip ends");
        let band = |op: &DrawOp| matches!(op, DrawOp::FillRect { rect, .. } if rect.y0 >= list.y1);
        assert!(
            ops[..end]
                .iter()
                .any(|op| matches!(op, DrawOp::Glyphs { .. }))
        );
        assert!(!ops[..end].iter().any(band), "no band of the composer");
        assert!(ops[end..].iter().any(band), "the composer paints after");
        assert!(surface.clips_balanced());
    }
}

/// Alt+Enter in a channel's composer sends, as Enter does, since a
/// channel's draft has no box (`MURMURE-534`).
#[test]
fn alt_enter_in_a_channel_sends() {
    let mut page = composing(Id::<Channel>::mint());
    assert!(press_composer(&mut page));
    type_text(&mut page, "hi");
    assert!(alt_enter(&mut page));
    frame_with_fonts(&mut page.view);
    assert_eq!(sent(&page).len(), 1);
}

/// Each turn of the box by a key is said with its state, since the box
/// is drawn on the canvas (`MURMURE-535`).
#[test]
fn a_turn_of_the_box_by_a_key_is_said() {
    let channel = Id::<Channel>::mint();
    let (mut page, _channel_view, _root, _) = threaded(channel);
    assert!(press_composer(&mut page));
    page.said.borrow_mut().clear();
    alt_enter(&mut page);
    alt_enter(&mut page);
    assert_eq!(
        *page.said.borrow(),
        [
            also_said(ReplyEcho::AlsoInChannel),
            also_said(ReplyEcho::ThreadOnly)
        ]
    );
}

/// The reply action on a reply also sent to the channel opens its
/// thread at the root the list holds (`MURMURE-533`).
#[test]
fn the_reply_on_a_copy_opens_its_thread() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    let ada = Id::<User>::mint();
    let thread = Id::<Document>::mint();
    let root = MessageView {
        thread: Some(ThreadHead {
            document: thread,
            replies: ambre_core::Count::<crate::message::Replies>::new(1),
            last_replier: Some(ada),
            repliers: vec![ada],
            last_reply: None,
        }),
        ..message(ada, Instant::<Authored>::new(0), "root")
    };
    let copy = MessageView {
        also_in_thread: Some(thread),
        ..message(ada, Instant::<Authored>::new(1), "ok")
    };
    let segment = Id::<Segment>::mint();
    let messages = vec![root.clone(), copy];
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    page.pane.set(MurmurePane::channel(channel));
    frame_with_fonts(&mut page.view);
    let _ = reads(&page);

    let y = middle_of(&page.view, 1);
    button(&mut page, PointerButton::Secondary, y);
    let acted = page.acted.borrow_mut().pop().flatten();
    let target = acted.expect("the copy is the target");
    let at = MessageRef {
        segment,
        message: root.id,
    };
    assert_eq!(target.from_thread, Some(FromThread::Root(at)));
    let Some(MessageAction::Open(pane)) = message_action(REPLY, &target, None) else {
        panic!("the reply opens a thread");
    };
    assert_eq!(pane, MurmurePane::Thread { channel, root: at });
}

/// A channel that shows a root with one reply, then the copy of a reply also
/// sent to the channel. The copy names `copied`. Answers the page and the root.
fn a_root_and_a_copy(copied: impl FnOnce(Id<Document>) -> Id<Document>) -> (Page, MurmurePane) {
    let mut page = page();
    let (channel, ada) = (Id::<Channel>::mint(), Id::<User>::mint());
    let thread = Id::<Document>::mint();
    let root = MessageView {
        thread: Some(ThreadHead {
            document: thread,
            replies: ambre_core::Count::<crate::message::Replies>::new(1),
            last_replier: Some(ada),
            repliers: vec![ada],
            last_reply: None,
        }),
        ..message(ada, Instant::<Authored>::new(0), "root")
    };
    let copy = MessageView {
        also_in_thread: Some(copied(thread)),
        ..message(ada, Instant::<Authored>::new(1), "ok")
    };
    let segment = Id::<Segment>::mint();
    let opened = MurmurePane::Thread {
        channel,
        root: MessageRef {
            segment,
            message: root.id,
        },
    };
    let messages = vec![root, copy];
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    page.pane.set(MurmurePane::channel(channel));
    frame_with_fonts(&mut page.view);
    let _ = reads(&page);
    (page, opened)
}

/// A point on the last line of the row `index`: its thread summary, or the
/// line a copy carries.
fn last_line_of(page: &Page, index: u32) -> (f64, f64) {
    let painted = shown(&page.view);
    let &(_, _, bottom) = spans(&painted.rows)
        .iter()
        .find(|&&(i, _, _)| i == index)
        .expect("the row on screen");
    let x = crate::ui::paint::TEXT_LEFT.get() + 12.0;
    let y = bottom - crate::ui::paint::ROW_PAD.get() - 6.0;
    (f64::from(x), f64::from(y))
}

/// `MURMURE-941`: a click on the thread summary of a root opens its thread,
/// and so does one on the line of a copy. A click right of the words, or on
/// the body, opens nothing.
#[test]
fn a_click_on_the_reply_count_opens_the_thread() {
    for row in [0, 1] {
        let (mut page, opened) = a_root_and_a_copy(|thread| thread);
        let channel = page.pane.get();
        let (x, y) = last_line_of(&page, row);
        for beside in [(290.0, y), (x, y - 34.0)] {
            mouse(&mut page.view, beside, beside);
            frame_with_fonts(&mut page.view);
            assert_eq!(
                page.pane.get(),
                channel,
                "row {row}: {beside:?} opens nothing"
            );
        }
        mouse(&mut page.view, (x, y), (x, y));
        frame_with_fonts(&mut page.view);
        assert_eq!(page.pane.get(), opened, "row {row}");
    }
}

/// `MURMURE-941`: a tap on the thread summary opens the thread.
#[test]
fn a_tap_on_the_reply_count_opens_the_thread() {
    let (mut page, opened) = a_root_and_a_copy(|thread| thread);
    let (x, y) = last_line_of(&page, 0);
    page.view
        .touch_down(pointer(x, y), Instant::<PageLoad>::new(0.0));
    let _ = page.view.touch_up(Instant::<PageLoad>::new(20.0));
    frame_with_fonts(&mut page.view);
    assert_eq!(page.pane.get(), opened);
}

/// `MURMURE-941`: the root of a copy is not loaded. A click on the line of
/// that copy asks the Logic thread to seek it, and leaves the pane.
#[test]
fn a_click_on_the_line_of_a_far_copy_seeks_its_root() {
    let far = Id::<Document>::mint();
    let (mut page, _) = a_root_and_a_copy(|_| far);
    let channel = page.pane.get();
    let at = last_line_of(&page, 1);
    mouse(&mut page.view, at, at);
    frame_with_fonts(&mut page.view);
    assert_eq!(page.pane.get(), channel);
    let sought = std::iter::from_fn(|| page.commands.try_recv().ok()).any(|sent| {
        matches!(
            sent,
            LogicCommand::Channel { command: MurmureCommand::SeekRoot { thread }, .. } if thread == far
        )
    });
    assert!(sought, "the root is sought");
}

/// A composer on `channel`, whose members are Ada (the writer), Bob and
/// Carol, with the keys in its field.
fn mentioning(channel: Id<Channel>) -> (Page, Id<User>, Id<User>) {
    let mut page = composing(channel);
    let (ada, bob, carol) = (Id::<User>::mint(), Id::<User>::mint(), Id::<User>::mint());
    page.me.set(Some(ada));
    *page.members.borrow_mut() = vec![
        (
            carol,
            ambre_core::Validated::<ambre_core::DisplayName>::parse("Carol").unwrap(),
        ),
        (
            ada,
            ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").unwrap(),
        ),
        (
            bob,
            ambre_core::Validated::<ambre_core::DisplayName>::parse("Bob").unwrap(),
        ),
    ];
    assert!(press_composer(&mut page));
    (page, bob, carol)
}

/// `MURMURE-792`, `MURMURE-793`, `MURMURE-795`: a press on mention types
/// `@` at the caret, gives the composer the keys and opens the `@` list,
/// and sends nothing. A press on send then sends the draft as Enter does,
/// and a second one on the empty draft sends nothing.
#[test]
fn mention_types_an_at_and_send_sends_as_enter_does() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    *page.members.borrow_mut() = vec![(
        Id::<User>::mint(),
        ambre_core::Validated::<ambre_core::DisplayName>::parse("Bob").unwrap(),
    )];
    assert!(!page.view.composer().focused());
    *page.bar.borrow_mut() = Some((Region::Channel, BarPress::Mention));
    frame_with_fonts(&mut page.view);
    assert!(
        page.view.composer().focused(),
        "the composer takes the keys"
    );
    assert_eq!(page.view.composer().draft(channel).as_deref(), Some("@"));
    assert_eq!(
        listed(&page),
        Some(vec!["@channel".to_owned(), "@Bob".to_owned()])
    );
    assert!(sent(&page).is_empty(), "a mention sends nothing");

    // A press for the thread's region leaves the channel's draft.
    *page.bar.borrow_mut() = Some((Region::Thread, BarPress::Send));
    frame_with_fonts(&mut page.view);
    assert!(
        sent(&page).is_empty(),
        "the thread's press is not the channel's"
    );
    page.bar.borrow_mut().take();

    page.wall
        .set(Some(Instant::<Authored>::new(1_700_000_000_000)));
    *page.bar.borrow_mut() = Some((Region::Channel, BarPress::Send));
    frame_with_fonts(&mut page.view);
    assert_eq!(sent(&page), vec![("@".to_owned(), 1_700_000_000_000)]);
    assert_eq!(
        page.view.composer().draft(channel),
        None,
        "the draft is gone"
    );

    *page.bar.borrow_mut() = Some((Region::Channel, BarPress::Send));
    frame_with_fonts(&mut page.view);
    assert!(sent(&page).is_empty(), "an empty draft sends nothing");
}

/// The entries of the `@` list the page holds now, `None` when closed.
fn listed(page: &Page) -> Option<Vec<String>> {
    let lists = page.lists.borrow();
    lists.last().and_then(|(_, list)| {
        list.as_ref()
            .map(|l| l.entries.iter().map(|e| e.written.clone()).collect())
    })
}

/// The entry the `@` list chose, as the page holds it.
fn chosen(page: &Page) -> Option<usize> {
    let lists = page.lists.borrow();
    lists
        .last()
        .and_then(|(_, list)| list.as_ref().map(|l| l.chosen.to_usize()))
}

/// The drafts sent since the last call.
fn drafts_sent(page: &Page) -> Vec<crate::message::MessageDraft> {
    let mut drafts = Vec::new();
    while let Ok(command) = page.commands.try_recv() {
        if let LogicCommand::Channel {
            command: MurmureCommand::SendMessage { draft, .. },
            ..
        } = command
        {
            drafts.push(draft);
        }
    }
    drafts
}

/// An `@` that starts a word opens the members of the channel, with
/// `@channel` first and never the writer. What follows filters them, and
/// a space closes the list (`MURMURE-551`).
#[test]
fn an_at_opens_the_members_with_the_channel_first() {
    let channel = Id::<Channel>::mint();
    let (mut page, ..) = mentioning(channel);
    type_text(&mut page, "hi @");
    frame_with_fonts(&mut page.view);
    let all = ["@channel", "@Bob", "@Carol"].map(str::to_owned);
    assert_eq!(listed(&page), Some(all.to_vec()));
    let (in_thread, list) = page.lists.borrow().last().cloned().expect("a list");
    assert_eq!(in_thread, Region::Channel, "the channel's region hangs it");
    assert!(
        list.expect("open").at.x > Px::<View>::ZERO,
        "it hangs from the caret"
    );
    type_text(&mut page, "c");
    frame_with_fonts(&mut page.view);
    let kept = ["@channel", "@Carol"].map(str::to_owned);
    assert_eq!(listed(&page), Some(kept.to_vec()));
    type_text(&mut page, " ");
    frame_with_fonts(&mut page.view);
    assert_eq!(listed(&page), None, "a space ends the query");
    type_text(&mut page, "mail@x");
    frame_with_fonts(&mut page.view);
    assert_eq!(listed(&page), None, "an @ inside a word opens nothing");
}

/// A pick writes the name over the query, then a space, and the message
/// carries a mention over the name. Tab picks as Enter does, and sends
/// nothing (`MURMURE-552`).
#[test]
fn a_pick_writes_the_name_and_sends_its_mention() {
    let channel = Id::<Channel>::mint();
    let (mut page, bob, carol) = mentioning(channel);
    type_text(&mut page, "@b");
    frame_with_fonts(&mut page.view);
    assert!(key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    frame_with_fonts(&mut page.view);
    assert!(drafts_sent(&page).is_empty(), "the pick sent nothing");
    assert_eq!(
        page.view.composer().draft(channel).as_deref(),
        Some("@Bob ")
    );
    type_text(&mut page, "and @car");
    frame_with_fonts(&mut page.view);
    assert!(key(
        &mut page,
        Key::Tab,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    frame_with_fonts(&mut page.view);
    type_text(&mut page, "hi");
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    let sent = drafts_sent(&page);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].text, "@Bob and @Carol hi");
    let mentions: Vec<_> = sent[0]
        .mentions
        .iter()
        .map(|m| (m.target, m.range.to_usize_range()))
        .collect();
    let (bob, carol) = (MentionTarget::User(bob), MentionTarget::User(carol));
    assert_eq!(mentions, vec![(bob, 0..4), (carol, 9..15)]);
}

/// Text typed before a mention moves it, and a key that cuts into the
/// name drops it. The message never names a member over other text
/// (`MURMURE-553`).
#[test]
fn an_edit_of_the_draft_keeps_the_mentions_it_leaves_whole() {
    let channel = Id::<Channel>::mint();
    let (mut page, bob, _) = mentioning(channel);
    type_text(&mut page, "@bo");
    frame_with_fonts(&mut page.view);
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    key(
        &mut page,
        Key::Home,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    type_text(&mut page, "é ");
    frame_with_fonts(&mut page.view);
    key(
        &mut page,
        Key::End,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    type_text(&mut page, "@channel");
    frame_with_fonts(&mut page.view);
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(
        page.view.composer().draft(channel).as_deref(),
        Some("é @Bob @channel ")
    );
    // Two keys back cut the space and a char of `@channel`.
    key(
        &mut page,
        Key::Backspace,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    key(
        &mut page,
        Key::Backspace,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    let sent = drafts_sent(&page);
    assert_eq!(sent.len(), 1, "a broken query opened no list");
    assert_eq!(sent[0].text, "é @Bob @channe");
    let mentions: Vec<_> = sent[0]
        .mentions
        .iter()
        .map(|m| (m.target, m.range.to_usize_range()))
        .collect();
    assert_eq!(mentions, vec![(MentionTarget::User(bob), 2..6)]);
}

fn styled(
    style: crate::message::TextStyle,
    range: std::ops::Range<usize>,
) -> crate::message::StyleMark {
    crate::message::StyleMark {
        style,
        range: Span::<Char>::from_usize_range(range),
    }
}

/// A marker becomes its mark the moment it closes, and its chars leave
/// the draft. One undo gives them back, and the message sent carries the
/// mark (`MURMURE-197`).
#[test]
fn a_closed_marker_becomes_its_mark_and_an_undo_gives_it_back() {
    use crate::message::{TextStyle::Bold, TextStyle::Italic};
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    type_slowly(&mut page, "say **done**");
    assert_eq!(painted(&mut page, channel).as_deref(), Some("say done"));
    assert_eq!(page.view.composer().styles(channel), [styled(Bold, 4..8)]);

    chord(&mut page, Key::Char(KeyChar::Z), ModifierKeys::PRIMARY);
    assert_eq!(painted(&mut page, channel).as_deref(), Some("say **done**"));
    assert_eq!(page.view.composer().styles(channel), []);
    key(
        &mut page,
        Key::End,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    type_slowly(&mut page, " _now_");
    assert_eq!(
        painted(&mut page, channel).as_deref(),
        Some("say **done** now"),
        "the next marker closes alone, and the undone one stays text"
    );
    type_slowly(&mut page, "!");
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    let sent = drafts_sent(&page);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].text, "say **done** now!");
    assert_eq!(
        sent[0].styles,
        [styled(Italic, 13..16)],
        "text typed past a mark stays out of it"
    );

    // A marker closed in the frame of Enter becomes its mark first.
    type_text(&mut page, "**go*");
    type_text(&mut page, "*");
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    let sent = drafts_sent(&page);
    assert_eq!(sent.len(), 1);
    assert_eq!(
        (sent[0].text.as_str(), sent[0].styles.as_slice()),
        ("go", [styled(Bold, 0..2)].as_slice())
    );
}

/// The field draws each mark as it is typed. Bold is heavier, code is
/// mono on a tint, and a link is underlined in the link ink. A range
/// counts bytes, past a wide char (`MURMURE-564`).
#[test]
fn the_field_draws_each_mark_as_it_is_typed() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    type_slowly(&mut page, "é **b** `c` [d](https://ambre.dev)");
    assert_eq!(painted(&mut page, channel).as_deref(), Some("é b c d"));
    let palette = page.view.theme.palette();
    let spans: Vec<_> = page
        .view
        .composer()
        .spans(channel)
        .into_iter()
        .map(|span| {
            let look = (
                span.weight
                    .map(ambre_core::Bounded::<ambre_core::FontWeight>::get),
                span.italic,
                span.family,
                span.color,
            );
            (
                span.range.to_usize_range(),
                look,
                span.underline,
                span.background,
            )
        })
        .collect();
    let code = Some(ambre_core::FontFamily::Mono);
    use ambre_core::Slant::Upright;
    use ambre_core::Underline::{Plain, Underlined};
    assert_eq!(
        spans,
        [
            (3..4, (Some(700), Upright, None, None), Plain, None),
            (
                5..6,
                (None, Upright, code, None),
                Plain,
                Some(palette.header_hover)
            ),
            (
                7..8,
                (None, Upright, None, Some(palette.selection)),
                Underlined,
                None
            ),
        ]
    );
    type_slowly(&mut page, " _e_");
    let spans = page.view.composer().spans(channel);
    assert_eq!(spans.len(), 4);
    assert_eq!(spans[3].italic, ambre_core::Slant::Italic);
    assert_eq!(spans[3].range, Span::<Byte>::from_usize_range(9..10));
    // A draft with no mark draws none.
    for _ in 0.."é b c d e".chars().count() {
        key(
            &mut page,
            Key::Backspace,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(0.0),
        );
    }
    frame_with_fonts(&mut page.view);
    assert_eq!(page.view.composer().spans(channel), []);
}

/// A marker typed inside inline code stays text (`MURMURE-198`).
#[test]
fn a_marker_typed_in_code_stays_text() {
    use crate::message::TextStyle::Code;
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    type_slowly(&mut page, "`a b`");
    assert_eq!(painted(&mut page, channel).as_deref(), Some("a b"));
    assert_eq!(page.view.composer().styles(channel), [styled(Code, 0..3)]);
    key(
        &mut page,
        Key::ArrowLeft,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    type_slowly(&mut page, "**x**");
    assert_eq!(painted(&mut page, channel).as_deref(), Some("a **x**b"));
    assert_eq!(
        page.view.composer().styles(channel),
        [styled(Code, 0..8)],
        "the marker is text in the code"
    );
}

/// The marks the field draws in the indent of a block, in the muted ink:
/// a quote's rule and a list's dots.
fn margin_marks(page: &mut Page) -> u32 {
    page.view.update();
    page.view
        .plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
    let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
    let mut surface = RecordingSurface::new();
    page.view
        .paint_content(&mut surface, &mut font_cx, &mut cache, None);
    let ink = crate::ui::look::margin_ink(page.view.theme.palette());
    let top = f64::from(400.0 - page.view.composer().band().get());
    let edge = f64::from(page.view.composer().field_left().get());
    let indent = edge + f64::from(crate::ui::look::BLOCK_INDENT.get());
    surface
        .count(|op| {
            matches!(op, ambre_draw::testing::DrawOp::FillRect { rect, color }
            if *color == ink && rect.y0 >= top
                && rect.x0 >= edge && rect.x1 <= indent)
        })
        .get()
}

/// A block marker at the start of a line becomes its mark as it closes
/// (`MURMURE-563`). A quote and a list item close on their line break or
/// on the send, a code block on its closing fence. A marker under an
/// open fence stays text. The field draws a rule and a dot in its margin, and
/// code on its tint (`MURMURE-564`).
#[test]
fn a_block_marker_becomes_its_mark_and_the_field_draws_it() {
    use crate::message::{TextStyle::CodeBlock, TextStyle::List, TextStyle::Quote};
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    type_slowly(&mut page, "> said");
    shift_key(&mut page, Key::Enter);
    type_slowly(&mut page, "- one");
    shift_key(&mut page, Key::Enter);
    type_slowly(&mut page, "- two");
    assert_eq!(
        painted(&mut page, channel).as_deref(),
        Some("said\none\n- two")
    );
    assert_eq!(
        page.view.composer().styles(channel),
        [styled(Quote, 0..5), styled(List, 5..9)]
    );
    assert_eq!(margin_marks(&mut page), 2, "a rule and one dot");
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    let sent = drafts_sent(&page);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].text, "said\none\ntwo");
    assert_eq!(
        sent[0].styles,
        [styled(Quote, 0..5), styled(List, 5..12)],
        "the send closes the last item, and the items read as one list"
    );

    type_slowly(&mut page, "```");
    shift_key(&mut page, Key::Enter);
    type_slowly(&mut page, "> x");
    shift_key(&mut page, Key::Enter);
    assert_eq!(
        page.view.composer().styles(channel),
        [],
        "under an open fence"
    );
    type_slowly(&mut page, "```");
    assert_eq!(painted(&mut page, channel).as_deref(), Some("> x"));
    assert_eq!(
        page.view.composer().styles(channel),
        [styled(CodeBlock, 0..3)]
    );
    let palette = page.view.theme.palette();
    let spans = page.view.composer().spans(channel);
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].family, Some(ambre_core::FontFamily::Mono));
    assert_eq!(spans[0].background, Some(palette.header_hover));
    assert_eq!(margin_marks(&mut page), 0, "code draws no margin mark");
}

/// A quote in the field draws each of its lines past its rule, a wrapped
/// one too. The line after it starts at the field's edge again
/// (`MURMURE-570`).
#[test]
fn the_field_draws_a_blocks_lines_past_its_margin_mark() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    let long = "word ".repeat(20);
    type_slowly(&mut page, &format!("> {long}"));
    shift_key(&mut page, Key::Enter);
    type_slowly(&mut page, "plain");
    page.view.update();
    page.view
        .plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
    let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
    let mut surface = RecordingSurface::new();
    page.view
        .paint_content(&mut surface, &mut font_cx, &mut cache, None);
    let ink = page.view.theme.palette().cell_text;
    let top = f64::from(400.0 - page.view.composer().band().get());
    let mut lines: Vec<(f64, f64)> = surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            ambre_draw::testing::DrawOp::Glyphs {
                color: Some(c),
                transform,
                ..
            } if *c == ink && transform.translation().y >= top => {
                let at = transform.translation();
                Some((at.y, at.x))
            }
            _ => None,
        })
        .collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    let [block @ .., (_, after)] = lines.as_slice() else {
        panic!("the draft's lines, got {lines:?}");
    };
    let edge = f64::from(page.view.composer().field_left().get());
    let indent = edge + f64::from(crate::ui::look::BLOCK_INDENT.get());
    assert!(block.len() >= 2, "the quote wraps, got {block:?}");
    assert!(
        block.iter().all(|(_, x)| (x - indent).abs() < 0.5),
        "each line of the quote starts past its rule, got {block:?}"
    );
    assert!((after - edge).abs() < 0.5, "the next line at the edge");
}

/// `Ctrl+B` puts bold on the selection and takes it off again. With no
/// selection the chord changes nothing (`MURMURE-431`). The style is a
/// mark over the draft of the inline editor, sent with it (`MURMURE-193`).
#[test]
fn a_chord_puts_its_style_on_the_selection() {
    use crate::message::{TextStyle::Bold, TextStyle::Italic};
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    type_slowly(&mut page, "one two");
    assert!(
        chord(&mut page, Key::Char(KeyChar::B), ModifierKeys::PRIMARY),
        "no selection: the chord is taken"
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(page.view.composer().styles(channel), []);
    for _ in 0..3 {
        shift_key(&mut page, Key::ArrowLeft);
    }
    frame_with_fonts(&mut page.view);
    chord(&mut page, Key::Char(KeyChar::B), ModifierKeys::PRIMARY);
    chord(&mut page, Key::Char(KeyChar::I), ModifierKeys::PRIMARY);
    frame_with_fonts(&mut page.view);
    assert_eq!(
        page.view.composer().styles(channel),
        [styled(Bold, 4..7), styled(Italic, 4..7)]
    );
    chord(&mut page, Key::Char(KeyChar::B), ModifierKeys::PRIMARY);
    frame_with_fonts(&mut page.view);
    assert_eq!(page.view.composer().styles(channel), [styled(Italic, 4..7)]);
    assert!(
        !chord(&mut page, Key::Char(KeyChar::Q), ModifierKeys::PRIMARY),
        "no style takes `q`"
    );
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    let sent = drafts_sent(&page);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].styles, [styled(Italic, 4..7)]);
}

/// A selection in the composer shows the format bar, with the Murmure
/// marks alone, and the bar leaves with the selection. A press toggles
/// its style as the chord does (`MURMURE-432`).
#[test]
fn a_selection_shows_the_format_bar_and_a_press_toggles_its_style() {
    use crate::message::{TextStyle::Bold, TextStyle::Code, TextStyle::Italic};
    use crate::ui::markers::Cover;
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    type_slowly(&mut page, "one two");
    let last = |page: &Page| page.bars.borrow().last().cloned();
    assert_eq!(last(&page), None, "no selection, no bar");
    for _ in 0..3 {
        shift_key(&mut page, Key::ArrowLeft);
    }
    frame_with_fonts(&mut page.view);
    let (in_thread, bar) = last(&page).expect("a bar was handed over");
    let bar = bar.expect("the selection shows it");
    assert_eq!(in_thread, Region::Channel);
    let none = [
        (Bold, Cover::None),
        (Italic, Cover::None),
        (crate::message::TextStyle::Strike, Cover::None),
        (Code, Cover::None),
    ];
    assert_eq!(bar.controls, none);
    *page.press.borrow_mut() = Some((Region::Thread, Bold));
    frame_with_fonts(&mut page.view);
    assert_eq!(
        page.view.composer().styles(channel),
        [],
        "the thread's press stays"
    );
    *page.press.borrow_mut() = Some((Region::Channel, Bold));
    frame_with_fonts(&mut page.view);
    frame_with_fonts(&mut page.view);
    assert_eq!(page.view.composer().styles(channel), [styled(Bold, 4..7)]);
    let (_, bar) = last(&page).expect("the bar follows the press");
    let whole = [
        (Bold, Cover::Whole),
        (Italic, Cover::None),
        (crate::message::TextStyle::Strike, Cover::None),
        (Code, Cover::None),
    ];
    assert_eq!(bar.map(|b| b.controls), Some(whole.to_vec()));
    key(
        &mut page,
        Key::ArrowRight,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(
        last(&page),
        Some((Region::Channel, None)),
        "the bar leaves with the selection"
    );
    let shown = page.bars.borrow().len();
    frame_with_fonts(&mut page.view);
    assert_eq!(
        page.bars.borrow().len(),
        shown,
        "a bar unchanged is not handed again"
    );
}

/// The draft is said to a screen reader as the keys land on it. The
/// focus, a move, a delete, a selection and an undo say it, and a typed
/// key does not (`MURMURE-571` to `MURMURE-575`).
#[test]
fn the_keys_on_the_draft_are_said_once_they_land() {
    let mut page = composing(Id::<Channel>::mint());
    let last = |page: &Page| page.said.borrow().last().cloned();
    press_composer(&mut page);
    frame_with_fonts(&mut page.view);
    assert_eq!(last(&page).as_deref(), Some("blank"), "the focus says it");
    type_slowly(&mut page, "one two");
    assert_eq!(last(&page).as_deref(), Some("blank"), "a typed key is not");
    key(
        &mut page,
        Key::ArrowLeft,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(last(&page).as_deref(), Some("o"));
    chord(&mut page, Key::ArrowLeft, ModifierKeys::PRIMARY);
    frame_with_fonts(&mut page.view);
    assert_eq!(last(&page).as_deref(), Some("two"));
    key(
        &mut page,
        Key::Backspace,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(last(&page).as_deref(), Some("space"));
    shift_key(&mut page, Key::ArrowLeft);
    frame_with_fonts(&mut page.view);
    assert_eq!(last(&page).as_deref(), Some("e, selected"));
    chord(&mut page, Key::Char(KeyChar::Z), ModifierKeys::PRIMARY);
    frame_with_fonts(&mut page.view);
    assert_eq!(last(&page).as_deref(), Some("one two"));
    let count = page.said.borrow().len();
    frame_with_fonts(&mut page.view);
    assert_eq!(page.said.borrow().len(), count, "a key is said once");
}

/// A line move on a draft wider than the field says the line it draws.
/// That line is one wrapped part of a draft with no break (`MURMURE-576`).
#[test]
fn a_line_move_on_a_wrapped_draft_says_the_line_drawn() {
    let mut page = composing(Id::<Channel>::mint());
    let last = |page: &Page| page.said.borrow().last().cloned();
    press_composer(&mut page);
    // Shorter than an announcement holds, so a clip cannot pass for a line.
    let draft = ["word"; 30].join(" ");
    page.view.paste(&draft);
    frame_with_fonts(&mut page.view);
    key(
        &mut page,
        Key::Home,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    let line = last(&page).expect("the line said");
    assert!(line.starts_with("word"), "a line of the draft: {line}");
    assert!(
        line.len() < draft.len(),
        "the whole draft, not the line drawn"
    );
}

/// Give the page's shelf `me` and a store of `rows`, as the launcher does
/// once the session and the store are ready. The store keeps the rows by
/// key.
fn keep_drafts(
    page: &Page,
    me: Id<User>,
    rows: &Rc<
        RefCell<
            std::collections::BTreeMap<
                ambre_bus::DraftKey,
                ambre_core::Opaque<crate::ui::drafts::DraftRows>,
            >,
        >,
    >,
) {
    use crate::ui::drafts::DraftWrite;
    let store = Rc::clone(rows);
    page.view.reads.drafts.set_sink(Rc::new(move |write| {
        let mut store = store.borrow_mut();
        match write {
            DraftWrite::Put { key, row } => {
                store.insert(key, row);
            }
            DraftWrite::Delete { key } => {
                store.remove(&key);
            }
            DraftWrite::DeleteRange { lower, upper } => {
                store.retain(|key, _| !(&lower..=&upper).contains(&key));
            }
        }
    }));
    let kept = rows.borrow().clone().into_iter().collect();
    page.view.reads.drafts.load(me, kept);
}

/// A draft typed and not sent is in the store. A page built anew shows it
/// in its composer once the rows are read, with no key pressed.
/// No command carried it meanwhile (`MURMURE-210`, `MURMURE-211`).
#[test]
fn a_draft_comes_back_after_a_reload() {
    let (channel, me) = (Id::<Channel>::mint(), Id::<User>::mint());
    let rows = Rc::default();
    let mut page = composing(channel);
    keep_drafts(&page, me, &rows);
    press_composer(&mut page);
    page.view.paste("not sent yet");
    frame_with_fonts(&mut page.view);
    assert_eq!(rows.borrow().len(), 1, "the draft is in the store");
    while let Ok(command) = page.commands.try_recv() {
        let command = format!("{command:?}");
        assert!(
            !command.contains("not sent yet"),
            "the draft left: {command}"
        );
    }

    let mut again = composing(channel);
    assert_eq!(again.view.composer().draft(channel), None);
    keep_drafts(&again, me, &rows);
    frame_with_fonts(&mut again.view);
    assert_eq!(
        again.view.composer().draft(channel).as_deref(),
        Some("not sent yet")
    );
    assert!(
        !again.view.composer().focused(),
        "the keys stay where they are"
    );
}

/// A message sent takes its row out of the store, and an empty draft
/// keeps none (`MURMURE-212`).
#[test]
fn a_sent_draft_leaves_the_store() {
    let (channel, me) = (Id::<Channel>::mint(), Id::<User>::mint());
    let rows = Rc::default();
    let mut page = composing(channel);
    keep_drafts(&page, me, &rows);
    press_composer(&mut page);
    page.view.paste("hello");
    frame_with_fonts(&mut page.view);
    assert_eq!(rows.borrow().len(), 1);
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(drafts_sent(&page).len(), 1, "the message left");
    assert!(rows.borrow().is_empty(), "its draft went with it");
}

/// A channel lost takes its draft from the store and from the composer.
/// The composer writes it back no more; another channel keeps its own
/// (`MURMURE-215`, `MURMURE-217`).
#[test]
fn a_lost_channel_takes_its_draft_from_the_composer() {
    let (lost, kept, me) = (
        Id::<Channel>::mint(),
        Id::<Channel>::mint(),
        Id::<User>::mint(),
    );
    let rows = Rc::default();
    let mut page = composing(kept);
    keep_drafts(&page, me, &rows);
    press_composer(&mut page);
    page.view.paste("stays");
    frame_with_fonts(&mut page.view);
    list(&page, lost, &["b"]);
    page.pane.set(MurmurePane::Channel {
        channel: lost,
        at: None,
    });
    frame_with_fonts(&mut page.view);
    press_composer(&mut page);
    page.view.paste("goes");
    frame_with_fonts(&mut page.view);
    assert_eq!(rows.borrow().len(), 2);
    page.view.reads.drafts.forget_channel(lost);
    frame_with_fonts(&mut page.view);
    assert_eq!(page.view.composer().draft(lost), None);
    let left: Vec<String> = rows
        .borrow()
        .values()
        .map(|row| row.as_str().to_owned())
        .collect();
    assert_eq!(left.len(), 1, "one draft left: {left:?}");
    assert!(left[0].contains("stays"));
    assert_eq!(page.view.composer().draft(kept).as_deref(), Some("stays"));
}

/// An edit loads the styles of its message. One that changes the styles
/// alone is sent, and one that changes nothing is not (`MURMURE-562`).
#[test]
fn an_edit_of_the_styles_alone_is_sent() {
    use crate::message::TextStyle::Bold;
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    press_composer(&mut page);
    let message = Id::<Message>::mint();
    let edit = |page: &Page| {
        *page.editing.borrow_mut() = Some(PendingEdit {
            channel,
            at: MessageAt::Segment(Id::<Segment>::mint()),
            message,
            text: "hi you".to_owned(),
            mentions: Vec::new(),
            styles: vec![styled(Bold, 0..2)],
        });
    };
    edit(&page);
    frame_with_fonts(&mut page.view);
    assert_eq!(page.view.composer().styles(channel), [styled(Bold, 0..2)]);
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(edits(&page), (Vec::new(), 0), "nothing changed");

    edit(&page);
    frame_with_fonts(&mut page.view);
    chord(&mut page, Key::Char(KeyChar::A), ModifierKeys::PRIMARY);
    chord(&mut page, Key::Char(KeyChar::B), ModifierKeys::PRIMARY);
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    let (sent, messages) = edits(&page);
    assert_eq!(messages, 0);
    let [(_, edited, draft)] = &sent[..] else {
        panic!("one edit, got {sent:?}");
    };
    assert_eq!(*edited, message);
    assert_eq!(draft.text, "hi you");
    assert_eq!(draft.styles, [styled(Bold, 0..6)]);
}

/// While the list shows, Up and Down move its choice round it and say
/// the entry. Escape closes it and keeps the draft and the focus, and the
/// list stays closed until its query ends (`MURMURE-554`). None of it
/// changes the draft or sends it (`MURMURE-556`).
#[test]
fn the_list_takes_its_keys_and_escape_closes_it_until_the_query_ends() {
    let channel = Id::<Channel>::mint();
    let (mut page, ..) = mentioning(channel);
    type_text(&mut page, "@");
    frame_with_fonts(&mut page.view);
    assert_eq!(chosen(&page), Some(0));
    assert!(key(
        &mut page,
        Key::ArrowDown,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    frame_with_fonts(&mut page.view);
    assert_eq!(chosen(&page), Some(1));
    assert_eq!(page.said.borrow().last().map(String::as_str), Some("@Bob"));
    key(
        &mut page,
        Key::ArrowUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    key(
        &mut page,
        Key::ArrowUp,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(chosen(&page), Some(2), "Up from the first wraps");
    assert!(key(
        &mut page,
        Key::Escape,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0)
    ));
    frame_with_fonts(&mut page.view);
    assert_eq!(listed(&page), None);
    assert!(page.view.composer().focused(), "Escape kept the keys");
    assert_eq!(page.view.composer().draft(channel).as_deref(), Some("@"));
    type_text(&mut page, "b");
    frame_with_fonts(&mut page.view);
    assert_eq!(listed(&page), None, "the query Escape closed stays closed");
    type_text(&mut page, " @");
    frame_with_fonts(&mut page.view);
    assert!(listed(&page).is_some(), "a new query opens it again");
    assert!(drafts_sent(&page).is_empty());
}

/// A click the page took on an entry picks it at the next frame, in the
/// region it names alone (`MURMURE-555`).
#[test]
fn a_click_on_an_entry_picks_it_in_its_region() {
    let channel = Id::<Channel>::mint();
    let (mut page, ..) = mentioning(channel);
    type_text(&mut page, "@");
    frame_with_fonts(&mut page.view);
    page.picked
        .set(Some((Region::Thread, Pos::<MentionEntry>::new(1))));
    frame_with_fonts(&mut page.view);
    assert_eq!(page.view.composer().draft(channel).as_deref(), Some("@"));
    assert!(page.picked.get().is_some(), "the thread's pick waits");
    page.picked
        .set(Some((Region::Channel, Pos::<MentionEntry>::new(1))));
    frame_with_fonts(&mut page.view);
    frame_with_fonts(&mut page.view);
    assert_eq!(
        page.view.composer().draft(channel).as_deref(),
        Some("@Bob ")
    );
    assert_eq!(listed(&page), None, "the pick closed the list");
    assert!(page.view.composer().focused());
}

/// A send the storage cap refused gives the channel's composer its draft
/// back once that holds no other, under the room of its banner. Enter
/// sends it as any draft, and the hold ends (`MURMURE-862`,
/// `MURMURE-863`).
#[test]
fn a_draft_the_cap_sent_back_returns_to_the_composer_and_leaves_on_retry() {
    let channel = Id::<Channel>::mint();
    let mut page = composing(channel);
    frame_with_fonts(&mut page.view);
    let plain = page.view.composer().band();
    let room = Px::<View>::new(30.0);
    page.held.set(Some((channel, room)));
    type_text(&mut page, "later");
    *page.capped.borrow_mut() = Some((
        channel,
        HeldSend {
            draft: crate::message::MessageDraft {
                text: "one\ntwo".to_owned(),
                mentions: Vec::new(),
                styles: Vec::new(),
            },
            attachments: Vec::new(),
            reply: None,
        },
    ));
    frame_with_fonts(&mut page.view);
    assert_eq!(
        page.view.composer().draft(channel).as_deref(),
        Some("later"),
        "a draft typed since stays"
    );
    assert!(
        page.capped.borrow().is_none(),
        "the view keeps it meanwhile"
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(
        page.view.composer().band(),
        plain + room,
        "the banner has room"
    );
    assert_eq!(page.cap_band.get(), plain, "the banner ends over the frame");

    for _ in 0.."later".len() {
        key(
            &mut page,
            Key::Backspace,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(0.0),
        );
    }
    frame_with_fonts(&mut page.view);
    frame_with_fonts(&mut page.view);
    assert_eq!(
        page.view.composer().draft(channel).as_deref(),
        Some("one\ntwo")
    );
    // The frame of the draft given back reads unsent, under its room.
    let (mut font_cx, mut cache) = (crate::ui::paint::tests::fonts(), TextCache::new());
    let mut surface = RecordingSurface::new();
    page.view
        .paint_content(&mut surface, &mut font_cx, &mut cache, None);
    let danger = ambre_canvas::Theme::default().palette().cell_error;
    let frames: Vec<_> = surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            ambre_draw::testing::DrawOp::StrokePath { color, bounds, .. } => {
                Some((*color, bounds.y0))
            }
            _ => None,
        })
        .collect();
    let band = f64::from(page.view.composer().band().get());
    assert!(
        frames
            .iter()
            .any(|&(color, top)| color == Some(danger) && top >= 400.0 - band + 30.0),
        "the frame in the danger colour, under the room: {frames:?}"
    );
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    let texts: Vec<String> = sent(&page).into_iter().map(|(text, _)| text).collect();
    assert_eq!(texts, ["one\ntwo"]);
    assert_eq!(page.held.get(), None, "Retry was an ordinary send");
}

/// A cancelled `@channel` gives the channel's composer its draft back,
/// mentions and all, so the next Enter sends it whole. A draft typed
/// since stays (`MURMURE-558`).
#[test]
fn a_cancelled_at_channel_gives_its_draft_back() {
    let channel = Id::<Channel>::mint();
    let (mut page, bob, _) = mentioning(channel);
    let draft = crate::message::MessageDraft {
        text: "@channel @Bob hi".to_owned(),
        styles: Vec::new(),
        mentions: vec![
            Mention {
                target: MentionTarget::Channel,
                range: Span::<Char>::from_usize_range(0..8),
            },
            Mention {
                target: MentionTarget::User(bob),
                range: Span::<Char>::from_usize_range(9..13),
            },
        ],
    };
    let asked = AskedAll {
        channel,
        members: ambre_core::Count::<ambre_core::Members>::new(12),
        held: HeldSend {
            draft: draft.clone(),
            attachments: Vec::new(),
            reply: None,
        },
    };
    // A draft typed since keeps its place.
    type_text(&mut page, "later");
    *page.returned.borrow_mut() = Some(asked.clone());
    frame_with_fonts(&mut page.view);
    assert!(page.returned.borrow().is_none(), "taken once");
    assert_eq!(
        page.view.composer().draft(channel).as_deref(),
        Some("later")
    );
    // An empty composer takes it back.
    for _ in 0.."later".len() {
        key(
            &mut page,
            Key::Backspace,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(0.0),
        );
    }
    frame_with_fonts(&mut page.view);
    // A reply's return waits for the thread's region.
    let reply = AskedAll {
        held: HeldSend {
            reply: Some(HeldReply {
                root: Id::<Message>::mint(),
                also_in_channel: ReplyEcho::ThreadOnly,
            }),
            ..asked.held.clone()
        },
        ..asked.clone()
    };
    *page.returned.borrow_mut() = Some(reply);
    frame_with_fonts(&mut page.view);
    assert!(
        page.returned.borrow().is_some(),
        "the thread's return waits"
    );
    *page.returned.borrow_mut() = Some(asked);
    frame_with_fonts(&mut page.view);
    assert_eq!(
        page.view.composer().draft(channel).as_deref(),
        Some(draft.text.as_str())
    );
    assert!(page.view.composer().focused());
    key(
        &mut page,
        Key::Enter,
        ModifierKeys::NONE,
        Instant::<PageLoad>::new(0.0),
    );
    frame_with_fonts(&mut page.view);
    assert_eq!(drafts_sent(&page), vec![draft]);
}

/// The bar of the main actions of a message.
#[path = "bar_tests.rs"]
mod bar;

/// The pairs of opposite actions of a channel, each taken back.
#[path = "opposites_tests.rs"]
mod opposites;

/// `MURMURE-354`, `MURMURE-985`: a link rests the list on its
/// message and marks it. Nothing on screen is read, though the latest message
/// shows, until the next press.
#[test]
fn a_link_marks_its_message_and_reads_nothing_until_a_press() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    let ada = Id::<User>::mint();
    let messages = vec![
        message(ada, Instant::<Authored>::new(0), "a"),
        message(ada, Instant::<Authored>::new(1), "b"),
    ];
    let named = messages.first().expect("a message").id;
    page.pane.set(MurmurePane::channel(channel));
    page.linked.set(Some((
        Region::Channel,
        LinkedRow {
            message: named,
            marking: Marking::Marked,
            asked: ambre_bus::next_request(),
        },
    )));
    assert!(frame(&mut page.view));
    let segment = Id::<Segment>::mint();
    send(&page, channel, MurmureEvent::Messages { segment, messages });
    assert!(frame(&mut page.view));
    assert_eq!(shown(&page.view).latest_shown, OnScreen::Shown);
    assert_eq!(reads(&page).0, 0, "a link reads nothing");
    let marked = |page: &Page| {
        let lists = page.view.lists.borrow();
        let list = lists.conversations.channel(channel).expect("a list");
        page.view.marked_row(&list.keys())
    };
    assert_eq!(marked(&page), Some(Pos::<ListRow>::ZERO));

    let away = InputEvent::PointerDown {
        at: ambre_core::Point::new(Px::<View>::new(200.0), Px::<View>::new(300.0)),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    let _ = page.view.handle_input(&away);
    assert_eq!(page.linked.get(), None, "the page hears of the press");
    assert!(frame(&mut page.view));
    assert_eq!(marked(&page), None, "the mark goes");
    assert_eq!(reads(&page).0, 1, "and what shows is read");
}

/// `MURMURE-351`: a message far above comes to rest a quarter down. One that
/// is not loaded is waited for, until a press.
#[test]
fn a_link_waits_for_a_message_that_is_not_loaded() {
    let mut page = page();
    let channel = Id::<Channel>::mint();
    let messages = segment(&page, channel, 1_000, 200);
    page.pane.set(MurmurePane::channel(channel));
    let link_to = |message| {
        Some((
            Region::Channel,
            LinkedRow {
                message,
                marking: Marking::Marked,
                asked: ambre_bus::next_request(),
            },
        ))
    };
    page.linked
        .set(link_to(messages.get(20).expect("a message").id));
    assert!(frame(&mut page.view));
    assert_eq!(shown(&page.view).latest_shown, OnScreen::Hidden);
    let Some((RowKey::Message(top), _)) = page.view.resting_on() else {
        panic!("resting on a message");
    };
    let at = messages.iter().position(|m| m.id == top);
    assert!(at.is_some_and(|i| (14..20).contains(&i)), "{at:?}");

    page.linked.set(link_to(Id::<Message>::mint()));
    assert!(frame(&mut page.view));
    assert_eq!(page.view.resting_on(), None, "waiting for its message");
    page.view.touch_down(
        ambre_core::Point::new(Px::<View>::new(10.0), Px::<View>::new(10.0)),
        Instant::<PageLoad>::new(0.0),
    );
    assert!(frame(&mut page.view));
    assert_eq!(page.view.rest, Rest::Latest);
}
