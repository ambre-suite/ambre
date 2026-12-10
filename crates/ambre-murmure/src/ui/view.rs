//! The canvas view of a Murmure message region (the Murmure message list
//! spec).
//!
//! It paints the message list of what the pane shows, on any drawing
//! surface. It opens no document: the channel the sidebar selects binds what
//! it shows. The channel is the content canvas, and the thread is a canvas of
//! its own in the panel. Both read one set of lists, which the content canvas
//! fills from the page's queue.
//!
//! The page hands it the pane, the name of a member and the time as closures.
//! So the view holds no signal, and a host test drives it with plain values.

use ambre_core::index::{Delta, IdxVec, Pos};
use std::cell::RefCell;
use std::collections::HashMap;
use std::convert::Infallible;
use std::rc::Rc;

use crate::message::{
    Attachment, MessageAt, MessageView, MurmureCommand, MurmureEvent, ReplyEcho, TextStyle,
};
use crate::message::{LogicCommand, Murmure, UiEvent};
use ambre_bus::{
    Authored, Emoji, Feed, Instant, LossyOutcome, Outbox, Port, Request, RestEvent, SendOutcome,
};
use ambre_canvas::{
    BusyLevel, ContentRepaint, FrameStats, InputEvent, LayerRepaint, PointerButton, RepaintPlan,
    TextCache, TextInput, Theme, ThemeControl,
};
use ambre_commands::{ClipboardWrite, FunctionKey, Key, KeyBinding, ModifierKeys};
use ambre_core::id::{Channel, Document, Id, Message, Segment, User};
use ambre_core::{Css, Px, Seq, SeqKind, Size, Vector, View};
use ambre_draw::kinetic::{Kinetic, Release, ScrollStep};
use ambre_draw::wheel::WheelDeltaMode;
use ambre_draw::{Consumed, DrawSurface, FontContext, Point, Rect};

use crate::logic::watchers::TICK_PERIOD;
use crate::ui::commands::{
    AskedAll, EDIT, EMOJI_KEY, FromThread, MessageAction, MessageTarget, PendingEdit, Writer,
    message_action,
};
use crate::ui::composer::{
    BarPress, Composer, Composition, DraftOf, EDITING_LINE, also_said, typing_line,
};
use crate::ui::drafts::DraftShelf;
use crate::ui::list::{
    Conversations, JUMP_HINT, ListRow, MessageList, OnScreen, ReadMarks, Row, RowKey, UnreadLine,
    row_of,
};
use crate::ui::markers::MarkBar;
use crate::ui::mention_list::MentionEntry;
use crate::ui::mention_list::MentionList;
use crate::ui::paint::{Painted, Pen, Pictured, RowBounds, Shown, paint_jump, paint_list};
use crate::ui::pictures::Pictures;
use crate::ui::select::Selecting;
use crate::ui::uploads::{PickedFile, Uploaded};
use crate::{MessageRef, MurmurePane, Region};
use ambre_core::Flag as _;
use ambre_core::PageLoad;

/// The id of the thread's canvas, in the panel. The shell names it, and the
/// host binds a cell to it while it is in the page.
pub const THREAD_CANVAS: ambre_core::StaticKey<ambre_core::Canvases> =
    ambre_core::StaticKey::<ambre_core::Canvases>::new("murmure-thread-canvas");

/// What the page tells a region: the pane, a member's name, a time.
#[derive(Clone)]
pub struct PageReads {
    /// The pane the shell shows now.
    pub pane: Rc<dyn Fn() -> MurmurePane>,
    /// The name of a member, `None` when the page knows none.
    pub name_of: Rc<dyn Fn(Id<User>) -> Option<ambre_core::Validated<ambre_core::DisplayName>>>,
    /// A time, in the reader's language and zone (`MURMURE-418`).
    pub time_of: Rc<dyn Fn(Instant<Authored>) -> String>,
    /// The day of an instant in the reader's zone, which a day divider
    /// names (`MURMURE-749`).
    pub day_of: Rc<dyn Fn(Instant<Authored>) -> crate::ui::paint::Day>,
    /// The page's monotonic clock: the wheel and the pictures read it.
    pub now: Rc<dyn Fn() -> Instant<PageLoad>>,
    /// The user's wall clock: it dates a message, an edit, a reaction and a
    /// typing sample. The page's clock restarts at every load, so it never
    /// dates anything a peer reads.
    pub wall_clock: Rc<dyn Fn() -> Instant<Authored>>,
    /// The motion the user asks for: under reduced motion an animated
    /// picture holds its first frame (`MURMURE-130`).
    pub motion: Rc<dyn Fn() -> crate::ui::pictures::Motion>,
    /// Say a text to a screen reader, through the polite live region of the
    /// content (`CHROME-023`). It holds no element that takes the focus.
    pub announce: Rc<dyn Fn(&str)>,
    /// Hand the page the message a right-click or a long press fell on,
    /// `None` off any message. The page opens its actions; nothing is sent
    /// (`MURMURE-424`).
    pub act_on: Rc<dyn Fn(Option<MessageTarget>)>,
    /// Take the edit the member asked for from the actions of a message,
    /// which the channel's composer loads (`MURMURE-203`). Given `true`, it
    /// takes a reply alone, for the thread's composer (`MURMURE-526`).
    pub take_edit: Rc<dyn Fn(Region) -> Option<PendingEdit>>,
    /// Go to the pane before this one, as the back control of the header
    /// does: Escape in a thread's list closes it (`MURMURE-528`).
    pub back: Rc<dyn Fn()>,
    /// The signed-in member, whose last message the up arrow edits
    /// (`MURMURE-178`).
    pub me: Rc<dyn Fn() -> Option<Id<User>>>,
    /// The page's input pipe. A press in the composer gives it the keyboard
    /// focus, and its caret follows the composer's (`MURMURE-430`).
    pub pipe: TextInput,
    /// The members of a channel by name, as the Logic thread last listed
    /// them. The `@` list offers them (`MURMURE-551`).
    #[expect(
        clippy::type_complexity,
        reason = "each `Id<_>` names its kind, and no alias may hide it"
    )]
    pub members_of:
        Rc<dyn Fn(Id<Channel>) -> Vec<(Id<User>, ambre_core::Validated<ambre_core::DisplayName>)>>,
    /// Hand the page the `@` list to draw, or `None` to close it. The flag
    /// names the thread's region (`MURMURE-555`).
    pub show_mentions: Rc<dyn Fn(Region, Option<MentionList>)>,
    /// Take the entry a click picked in the `@` list. Given `true`, it takes
    /// a pick in the thread's list alone (`MURMURE-555`).
    pub take_pick: Rc<dyn Fn(Region) -> Option<Pos<MentionEntry>>>,
    /// Hand the page the format bar to draw over a selection, or `None` to
    /// close it. The flag names the thread's region (`MURMURE-432`).
    pub show_bar: Rc<dyn Fn(Region, Option<MarkBar>)>,
    /// Take the style a press on the format bar asked for. Given `true`, it
    /// takes a press on the thread's bar alone (`MURMURE-432`).
    pub take_press: Rc<dyn Fn(Region) -> Option<TextStyle>>,
    /// Take the send its author cancelled at the `@channel` question, which
    /// the composer gets back. Given `true`, it takes a reply alone
    /// (`MURMURE-558`).
    pub take_returned: Rc<dyn Fn(Region) -> Option<AskedAll>>,
    /// Open the address of a link a click landed on, in a fresh tab with no
    /// opener (`MURMURE-567`).
    pub open_link: Rc<dyn Fn(&ambre_core::LinkUrl)>,
    /// The drafts the device keeps, which every region reads before a paint
    /// and writes after it (`MURMURE-210`).
    pub drafts: DraftShelf,
    /// Open the emoji picker on the composer of a region. The flag names
    /// the thread's region (`MURMURE-139`).
    pub ask_emoji: Rc<dyn Fn(Region)>,
    /// Take the emoji the picker picked for the composer. Given `true`, it
    /// takes a pick for the thread's composer alone (`MURMURE-139`).
    pub take_emoji: Rc<dyn Fn(Region) -> Option<ambre_bus::Emoji>>,
    /// Take the files the member dropped on the channel's canvas since the
    /// last frame. The channel's composer uploads them (`MURMURE-132`).
    pub take_files: Rc<dyn Fn() -> Vec<PickedFile>>,
    /// Take what a press on a control of the composer asked of the region:
    /// a mention or a send (`MURMURE-792`, `MURMURE-793`).
    pub take_bar: Rc<dyn Fn(Region) -> Option<BarPress>>,
    /// The name of a channel, `None` when the page knows none. An empty
    /// composer names its channel (`MURMURE-787`).
    pub channel_name: Rc<dyn Fn(Id<Channel>) -> Option<ambre_core::Validated<ambre_core::Name>>>,
    /// Hand the page a file a click on its chip fetched: an image opens at
    /// full size, any other file is saved.
    pub save_file: SaveFile,
    /// Warn the user, in a toast: an upload failed (`MURMURE-133`).
    pub warn: Rc<dyn Fn(&str)>,
    /// What the video region shows of the call of the page, `None` out of a call. The channel
    /// region draws it above its composer (`MURMURE-620`, `MURMURE-651`).
    pub call: Rc<dyn Fn() -> Option<crate::ui::call_videos::CallStage>>,
    /// Hand the page a press on the video region. An arrow turns the page of the grid, and the
    /// tile of a participant pins it (`MURMURE-654`, `MURMURE-668`).
    pub press_call: Rc<dyn Fn(crate::ui::call_videos::CallPress)>,
    /// Join the call of a call card whose `Join` a click or a tap pressed,
    /// in its channel, as the `Join call` action does (`MURMURE-746`).
    pub join_call: Rc<dyn Fn(Id<ambre_core::id::Call>, Id<Channel>)>,
}

/// What the page does with a file fetched, and its bytes.
///
/// Written out at its uses, the type fails `clippy::type_complexity`.
pub type SaveFile = Rc<dyn Fn(&Attachment, ambre_core::Payload<ambre_core::MediaBytes>)>;

/// The id of the content canvas, which the channel's region paints. The
/// shell names it.
pub const CHANNEL_CANVAS: ambre_core::StaticKey<ambre_core::Canvases> =
    ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT;

/// How far down the viewport a message the pane names comes to rest.
const AT_FRACTION: f32 = 0.25;

/// How far a focused row may pass an edge of the viewport before the list
/// moves to show it: a rounding, not a scroll.
const REVEAL_SLACK: Px<View> = Px::<View>::new(0.5);

/// The size of a region, from the CSS pixels the page gives it. A view
/// pixel is a CSS pixel in size (`CANVAS-032`).
fn view_size(size: ambre_core::Size<ambre_core::Px<ambre_core::CanvasCss>>) -> Size<Px<View>> {
    let (width, height) = (size.width.get() as f32, size.height.get() as f32);
    Size::new(Px::<View>::new(width), Px::<View>::new(height))
}

/// The point `at` in the `f64` of the shapes the list hit-tests.
fn on_screen(at: ambre_core::Point<Px<View>>) -> Point {
    Point::new(at.x.get().into(), at.y.get().into())
}

/// A step of `dy` pixels down the list, as the shared model takes a wheel.
fn down(dy: Px<Css>) -> Vector<Px<Css>> {
    Vector::new(Px::<Css>::ZERO, dy)
}

/// The way a page key moves the list: up towards the oldest row, down
/// towards the latest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PageStep {
    Up,
    Down,
}

/// Where the list of a region rests (`MURMURE-189`, `MURMURE-190`).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Rest {
    /// On the latest row: a new message scrolls into view.
    Latest,
    /// With a row at a height, which rows loaded above or below leave in
    /// place (`MURMURE-192`).
    Row {
        key: RowKey,
        anchor_y: ambre_core::Px<ambre_core::View>,
    },
}

/// The changes the lists of a page went through: what a region repaints for
/// when it moves.
enum ListsRevision {}

impl SeqKind for ListsRevision {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ListsRevision");
}

/// The lists every region of the page reads, and a count of their changes.
#[derive(Default)]
struct Lists {
    conversations: Conversations,
    revision: Seq<ListsRevision>,
}

/// The list a region shows: a channel, or the thread under one of its
/// messages. Two threads of one channel are two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ListOf {
    Channel(Id<Channel>),
    Thread(Id<Channel>, Id<Message>),
}

/// How the pointer reached a message. A click opens its actions where the
/// menu falls, and a long press opens them at the finger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Click,
    Held,
}

/// Whether the window is as wide as a desktop (`MURMURE-544`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowWidth {
    #[default]
    Narrow,
    Desktop,
}

impl WindowWidth {
    /// [`WindowWidth::Desktop`] when `desktop` holds.
    pub fn desktop_if(desktop: bool) -> Self {
        if desktop {
            WindowWidth::Desktop
        } else {
            WindowWidth::Narrow
        }
    }
}

/// Where a press of the main button on the list stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drag {
    /// The button is down and the pointer has not moved: a release clicks.
    Held,
    /// The pointer moved with the button down: a release ends a selection.
    Moved,
}

/// The canvas view of a Murmure message region.
pub struct MurmureView {
    /// The events of the Logic thread. The content canvas holds the page's
    /// queue; the thread's cell holds none and reads the lists it fills.
    from_logic: Option<Feed<Infallible, Murmure>>,
    /// The page's one way to write to the Logic thread. The two regions share
    /// it, so a held command keeps its place before what either sends next
    /// (`BUS-011`).
    outbox: Option<Rc<RefCell<Outbox<Infallible, Murmure>>>>,
    /// The level a held command raises, which the shell shows (`BUS-016`).
    busy_pub: ambre_canvas::BusyPublisher,
    reads: PageReads,
    lists: Rc<RefCell<Lists>>,
    region: Region,
    marks: ReadMarks,
    unread_line: UnreadLine,
    /// The pane and the revision of the lists this region last painted.
    painted: (MurmurePane, Seq<ListsRevision>),
    /// What the last paint did.
    last: Option<Painted>,
    theme_ctl: ThemeControl,
    theme: Theme,
    size: Size<Px<View>>,
    /// Where the pointer last was over this region, in its own pixels. `None`
    /// before it came. The hover bar of a message reads it.
    hover: Option<Point>,
    /// Where the list rests.
    rest: Rest,
    /// Whether the row [`Rest::Row`] names is in the list yet.
    pending: RestRow,
    /// The first row on screen at the last paint, and its top.
    top_row: Option<(RowKey, ambre_core::Px<ambre_core::View>)>,
    /// The way the last step went: below zero towards the oldest row.
    heading: Px<View>,
    /// The scroll, through the model every application shares
    /// (`MURMURE-417`).
    kinetic: Kinetic,
    /// The oldest segment whose predecessor this region asked for.
    asked_older: Option<Id<Segment>>,
    /// Where the last paint drew the control back to the latest message,
    /// `None` when the latest message showed (`MURMURE-505`).
    jump: Option<Rect>,
    /// The row that holds the focus, `None` before Up or Down
    /// (`MURMURE-205`).
    focus: Option<RowKey>,
    /// Whether the next paint brings the row of the focus into view.
    reveal: Reveal,
    /// The list and the latest message this region last heard, so a new one
    /// is announced once (`MURMURE-208`).
    #[expect(
        clippy::type_complexity,
        reason = "the lint scores the generics nested in the pair, and no alias may hide them"
    )]
    heard: (Option<ListOf>, Option<(Id<Message>, Instant<Authored>)>),
    /// The text selected, and the points of a drag the next paint resolves
    /// (`MURMURE-425`).
    selecting: Selecting,
    /// A mouse button holds a drag, and whether it moved yet.
    drag: Option<Drag>,
    /// The composer at the foot of the region, `MURMURE-199`. The thread's
    /// region holds one of its own (`MURMURE-523`).
    composer: Composer,
    /// The thread's composer while no thread shows. The channel's region
    /// holds it, so a draft outlives the thread's region (`MURMURE-530`).
    parked: Rc<RefCell<Option<Composer>>>,
    /// The files a click asked for, by the request that fetches each. Both
    /// regions share it, and the content canvas reads the answers.
    fetching: Rc<RefCell<HashMap<Seq<Request>, Attachment>>>,
    /// The pictures the previews show. Both regions share it, and the
    /// content canvas takes the answers.
    pictures: Rc<RefCell<Pictures>>,
    /// When the next frame of a picture this region shows is due, `None`
    /// when none plays (`MURMURE-136`).
    next_frame: Option<Instant<PageLoad>>,
    /// The channel on screen this region last ticked, and when.
    ticked: Option<(Id<Channel>, Instant<PageLoad>)>,
    /// The `@` list this region last handed the page.
    listed: Option<MentionList>,
    /// The format bar this region last handed the page.
    barred: Option<MarkBar>,
    /// The version of the shelf the last plan read.
    shelf_seen: Seq<crate::ui::drafts::ShelfVersion>,
    /// What the video region shows of the call, as the last plan read it (`MURMURE-620`).
    stage: Option<crate::ui::call_videos::CallStage>,
    /// Whether the content changed since the last paint.
    dirty: Repaint,
}

ambre_core::define_flag! {
    /// Whether the content of a region changed since its last paint.
    enum Repaint {
        /// Nothing changed: the next frame reuses the last paint.
        Clean,
        /// Something changed: the next frame paints the content again.
        Due,
    }

    /// Whether the row a list rests on is in the list yet.
    enum RestRow {
        /// The row is in the list, or the list rests on its latest row.
        Listed,
        /// The row is not in the list yet: the list rests on its latest
        /// row until it comes.
        Awaited,
    }

    /// Whether the next paint brings the focused row into view.
    enum Reveal {
        /// The focused row stays where it is.
        Settled,
        /// The focus moved: the next paint brings its row into view.
        Due,
    }

    /// Whether a list rests on its latest row, with that row on screen.
    enum AtLatest {
        /// The list rests higher up, or its latest row is off screen.
        Away,
        /// The list rests at the bottom, its latest row on screen: a new
        /// message is announced (`MURMURE-208`).
        Resting,
    }
}

impl Drop for MurmureView {
    /// The thread's region hands its composer back to the channel's, which
    /// gives it to the next thread's region (`MURMURE-530`).
    fn drop(&mut self) {
        if self.listed.is_some() {
            (self.reads.show_mentions)(self.region, None);
        }
        if self.barred.is_some() {
            (self.reads.show_bar)(self.region, None);
        }
        if self.region == Region::Thread {
            let mut composer = std::mem::take(&mut self.composer);
            composer.blur();
            *self.parked.borrow_mut() = Some(composer);
        }
    }
}

impl MurmureView {
    pub fn new(
        from_logic: Option<Feed<Infallible, Murmure>>,
        to_logic: Option<Port<Infallible, Murmure>>,
        busy_pub: ambre_canvas::BusyPublisher,
        reads: PageReads,
        size: ambre_core::Size<ambre_core::Px<ambre_core::CanvasCss>>,
        theme_ctl: ThemeControl,
    ) -> Self {
        let theme = theme_ctl.get();
        Self {
            from_logic,
            outbox: to_logic.map(|port| Rc::new(RefCell::new(Outbox::new(port)))),
            busy_pub,
            reads,
            lists: Rc::default(),
            region: Region::Channel,
            marks: ReadMarks::default(),
            unread_line: UnreadLine::default(),
            painted: (MurmurePane::default(), Seq::ZERO),
            last: None,
            theme_ctl,
            theme,
            size: view_size(size),
            hover: None,
            rest: Rest::Latest,
            pending: RestRow::Listed,
            top_row: None,
            heading: Px::<View>::ZERO,
            kinetic: Kinetic::default(),
            asked_older: None,
            jump: None,
            focus: None,
            reveal: Reveal::Settled,
            heard: (None, None),
            selecting: Selecting::default(),
            drag: None,
            composer: Composer::default(),
            parked: Rc::default(),
            fetching: Rc::default(),
            pictures: Rc::default(),
            next_frame: None,
            ticked: None,
            listed: None,
            barred: None,
            shelf_seen: Seq::ZERO,
            stage: None,
            dirty: Repaint::Due,
        }
    }

    /// The view of the thread's region: the same theme and the same lists,
    /// and no queue of its own (`MURMURE-420`).
    pub fn region(&self, size: ambre_core::Size<ambre_core::Px<ambre_core::CanvasCss>>) -> Self {
        let (busy_pub, reads) = (self.busy_pub.clone(), self.reads.clone());
        let theme_ctl = self.theme_ctl.clone();
        let mut view = Self::new(None, None, busy_pub, reads, size, theme_ctl);
        view.outbox = self.outbox.clone();
        view.lists = Rc::clone(&self.lists);
        view.region = Region::Thread;
        view.parked = Rc::clone(&self.parked);
        view.fetching = Rc::clone(&self.fetching);
        view.pictures = Rc::clone(&self.pictures);
        if let Some(composer) = view.parked.borrow_mut().take() {
            view.composer = composer;
        }
        view
    }

    /// The size this region lays out in, in logical pixels.
    pub fn size(&self) -> Size<Px<View>> {
        self.size
    }

    /// The height the list lays out in: the region, less the video region and the composer.
    fn list_height(&self) -> Px<View> {
        (self.below().height - self.composer.band()).max(Px::<View>::ZERO)
    }

    /// The size the list and the composer lay out in, under the video region. Each of them
    /// reads its own coordinates from the top of it.
    fn below(&self) -> Size<Px<View>> {
        Size::new(
            self.size.width,
            (self.size.height - self.video_band()).max(Px::<View>::ZERO),
        )
    }

    /// `at` of the region, in the coordinates of the list and the composer under the video
    /// region.
    fn lifted(&self, at: ambre_core::Point<Px<View>>) -> ambre_core::Point<Px<View>> {
        ambre_core::Point::new(at.x, at.y - self.video_band())
    }

    /// `ev` in the coordinates of the list and the composer under the video region.
    fn lift(&self, ev: &InputEvent) -> InputEvent {
        match *ev {
            InputEvent::PointerDown { at, button, mods } => InputEvent::PointerDown {
                at: self.lifted(at),
                button,
                mods,
            },
            InputEvent::PointerMove { at } => InputEvent::PointerMove {
                at: self.lifted(at),
            },
            InputEvent::PointerUp { at, button, mods } => InputEvent::PointerUp {
                at: self.lifted(at),
                button,
                mods,
            },
            InputEvent::DoubleClick { at } => InputEvent::DoubleClick {
                at: self.lifted(at),
            },
            ref other => other.clone(),
        }
    }

    /// The height of the video region, at the top of the channel region, above the list. Out of
    /// a call it takes none (`MURMURE-620`, `MURMURE-621`).
    fn video_band(&self) -> Px<View> {
        crate::ui::call_videos::region_height(self.size, self.composer.band(), self.stage.as_ref())
    }

    /// The channel on screen in the channel's region, `None` in the thread's
    /// region or with no channel on screen.
    fn composer_channel(&self) -> Option<Id<Channel>> {
        let pane = (self.reads.pane)();
        pane.shown_channel()
            .filter(|_| self.region == Region::Channel)
    }

    /// The draft the composer of this region shows: the channel's, or the
    /// thread's in the panel. `None` with nothing on screen. `None` too in a
    /// call that fills the channel region of a phone, where the round call
    /// controls take the place of the composer (`MURMURE-832`).
    fn writes_in(&self) -> Option<DraftOf> {
        match self.list_of((self.reads.pane)())? {
            ListOf::Channel(_)
                if self
                    .stage
                    .as_ref()
                    .is_some_and(crate::ui::call_videos::covers_composer) =>
            {
                None
            }
            ListOf::Channel(channel) => Some(DraftOf::Channel(channel)),
            ListOf::Thread(channel, root) => Some(DraftOf::Thread(channel, root)),
        }
    }

    /// Whether the height `y` falls in the composer's band.
    fn in_composer(&self, y: Px<View>) -> bool {
        self.composer.band() > Px::<View>::ZERO && y >= self.list_height()
    }

    /// The composer, for the page and for tests.
    pub fn composer(&self) -> &Composer {
        &self.composer
    }

    /// Where the pointer last was over this region.
    pub fn hover(&self) -> Option<Point> {
        self.hover
    }

    /// What the last paint did, `None` before the first.
    pub fn last_painted(&self) -> Option<Painted> {
        self.last.clone()
    }

    /// Drain the inbound queue into the lists, so a full queue never stalls
    /// the Logic thread.
    pub fn update(&mut self) {
        let Some(from_logic) = &self.from_logic else {
            return;
        };
        let mut events = Vec::new();
        while let Ok(ev) = from_logic.try_recv() {
            events.push(ev);
        }
        for ev in events {
            let Some(ev) = self.answer_file(ev) else {
                continue;
            };
            let mut lists = self.lists.borrow_mut();
            if lists.conversations.absorb(ev) {
                lists.revision = lists.revision.next();
            }
        }
    }

    /// Take the answer to an upload or a fetch of a file, and give back any
    /// other event. An upload answered joins its draft (`MURMURE-132`). A
    /// failed one adds nothing, and the page told the user of the error
    /// (`MURMURE-133`).
    fn answer_file(&mut self, ev: UiEvent) -> Option<UiEvent> {
        match ev {
            UiEvent::Rest {
                id: Some(id),
                evt:
                    RestEvent::MediaUploaded {
                        ref content_hash, ..
                    },
            } => match self.composer.uploads_mut().uploaded(id, content_hash) {
                None => return Some(ev),
                Some(Uploaded::Failed { name, .. }) => {
                    (self.reads.warn)(&ambre_commands::trf!(
                        "{name} could not be attached",
                        "{name} n'a pas pu \u{ea}tre joint"
                    ));
                }
                Some(Uploaded::Ready(_)) => {}
            },
            UiEvent::Rest {
                id: Some(id),
                evt: RestEvent::MediaDownloaded { data, .. },
            } if self.fetching.borrow().contains_key(&id) => {
                if let Some(file) = self.fetching.borrow_mut().remove(&id) {
                    (self.reads.save_file)(&file, data);
                }
            }
            UiEvent::ApiError { id: Some(id), .. } => {
                let upload = self.composer.uploads_mut().failed(id);
                let fetch = self.fetching.borrow_mut().remove(&id).is_some();
                if let Some(Uploaded::Failed { name, .. }) = &upload {
                    (self.reads.warn)(&ambre_commands::trf!(
                        "{name} could not be attached",
                        "{name} n'a pas pu \u{ea}tre joint"
                    ));
                }
                if upload.is_none() && !fetch {
                    return Some(ev);
                }
            }
            UiEvent::Channel {
                event: MurmureEvent::Picture { media_ref, picture },
                ..
            } => {
                // Both regions repaint: either may show the picture.
                if self.pictures.borrow_mut().land(media_ref, picture) {
                    let mut lists = self.lists.borrow_mut();
                    lists.revision = lists.revision.next();
                }
            }
            ev => return Some(ev),
        }
        self.dirty = Repaint::Due;
        None
    }

    /// Where the list rests: the row at the top and its top, `None` on the
    /// latest row.
    pub fn resting_on(&self) -> Option<(RowKey, ambre_core::Px<ambre_core::View>)> {
        match self.rest {
            Rest::Row { key, anchor_y } if self.pending == RestRow::Listed => Some((key, anchor_y)),
            _ => None,
        }
    }

    /// Move the list by a step of the shared model: a positive step goes
    /// towards the latest row (`MURMURE-417`). The next paint holds it to
    /// the ends of the list.
    pub fn scroll_by(&mut self, step: ScrollStep) {
        let from = match self.rest {
            Rest::Row { key, anchor_y } if self.pending == RestRow::Listed => Some((key, anchor_y)),
            _ => self.top_row,
        };
        let Some((key, anchor_y)) = from else {
            return;
        };
        self.rest = Rest::Row {
            key,
            anchor_y: anchor_y - step.y(),
        };
        self.pending = RestRow::Listed;
        self.heading = step.y();
        self.dirty = Repaint::Due;
    }

    /// Move the list by one viewport the way `step` names. The model takes
    /// it as a wheel step of a page (`MURMURE-504`).
    fn page(&mut self, step: PageStep) {
        let now = (self.reads.now)();
        let height = self.list_height();
        let dy = match step {
            PageStep::Up => -height,
            PageStep::Down => height,
        };
        let step = self
            .kinetic
            .wheel(down(dy.on_page(Px::<Css>::ZERO)), WheelDeltaMode::Page, now);
        self.scroll_by(step);
    }

    /// Bring the list back to its latest message (`MURMURE-505`). The next
    /// paint shows it, and only then is it read (`MURMURE-506`).
    fn rest_at_latest(&mut self) {
        self.rest = Rest::Latest;
        self.pending = RestRow::Listed;
        self.kinetic.stop();
        self.dirty = Repaint::Due;
    }

    /// Whether `at` falls on the control back to the latest message.
    fn on_jump(&self, at: Point) -> bool {
        self.jump.is_some_and(|rect| rect.contains(at))
    }

    /// The message under `(x, y)` at the last paint, as the target of its
    /// actions. A [`Press::Held`] keeps the point, where a long press opens
    /// them. `None` on a band, between rows, or on the control to the latest.
    fn target_at(&self, at: ambre_core::Point<Px<View>>, press: Press) -> Option<MessageTarget> {
        if self.on_jump(on_screen(at)) || self.in_composer(at.y) {
            return None;
        }
        let i = self.last.as_ref()?.row_at(at.y)?;
        let mut target = self.target_of_row(i)?;
        target.pressed = (press == Press::Held).then_some(at);
        Some(target)
    }

    /// The message of the row `i` of the list on screen, as the target of
    /// its actions. `None` on a band.
    fn target_of_row(&self, i: Pos<ListRow>) -> Option<MessageTarget> {
        let pane = (self.reads.pane)();
        let lists = self.lists.borrow();
        let list = self.shown(&lists.conversations, pane)?;
        let message = list.rows().get(i)?.message()?;
        let (channel, at) = match (self.region, pane) {
            (Region::Thread, MurmurePane::Thread { channel, root }) => {
                (channel, MessageAt::Thread(root.message))
            }
            (Region::Channel, pane) => (
                pane.shown_channel()?,
                MessageAt::Segment(list.segment_of(message.id)?),
            ),
            (Region::Thread, _) => return None,
        };
        Some(self.target_of(channel, at, message))
    }

    /// A click on the chip `emoji` of the row `i`: the member's own reaction
    /// leaves (`MURMURE-096`), or theirs joins the others (`MURMURE-092`).
    /// Ask the relay for a file a click fell on. Its answer opens or saves
    /// it (`MURMURE-134`).
    fn fetch_file(&self, pane: MurmurePane, file: Attachment) {
        let channel_id = match self.list_of(pane) {
            Some(ListOf::Channel(channel) | ListOf::Thread(channel, _)) => channel,
            None => return,
        };
        let id = ambre_bus::next_request();
        let media_ref = file.media_ref.clone();
        self.fetching.borrow_mut().insert(id, file);
        self.send(LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::FetchFile { id, media_ref },
        });
    }

    /// Ask the Logic thread for each picture the paint drew and the shelf
    /// lacks, and note when the next frame is due. Only the previews painted
    /// are on screen, so only they are fetched and play (`MURMURE-131`).
    fn show_pictures(&mut self, pane: MurmurePane, painted: &Painted) {
        self.next_frame = painted.next_frame;
        let channel_id = match self.list_of(pane) {
            Some(ListOf::Channel(channel) | ListOf::Thread(channel, _)) => channel,
            None => return,
        };
        let wanted: Vec<_> = {
            let mut shelf = self.pictures.borrow_mut();
            painted
                .pictures
                .iter()
                .filter(|media_ref| shelf.want(media_ref))
                .cloned()
                .collect()
        };
        for media_ref in wanted {
            self.send(LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::ShowPicture { media_ref },
            });
        }
    }

    /// Ask the Logic thread to upload each file the page took for this
    /// region's draft. A thread's draft takes none (`MURMURE-128`).
    fn upload_files(&mut self) {
        if self.region != Region::Channel {
            return;
        }
        let files = (self.reads.take_files)();
        let Some(DraftOf::Channel(channel_id)) = self.writes_in() else {
            return;
        };
        for file in files {
            let id = ambre_bus::next_request();
            let (media_type, size) = (file.media_type(), file.data.len());
            let of = DraftOf::Channel(channel_id);
            if !self
                .composer
                .uploads_mut()
                .begin(id, of, file.name, media_type, size)
            {
                continue;
            }
            self.send(LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::UploadFile {
                    id,
                    data: file.data,
                },
            });
            self.dirty = Repaint::Due;
        }
    }

    fn press_chip(&self, i: Pos<ListRow>, emoji: Emoji) {
        let (Some(me), Some(target)) = ((self.reads.me)(), self.target_of_row(i)) else {
            return;
        };
        let mine = {
            let pane = (self.reads.pane)();
            let lists = self.lists.borrow();
            let message = self
                .shown(&lists.conversations, pane)
                .and_then(|list| list.rows().get(i)?.message());
            message.is_some_and(|m| {
                m.reactions
                    .iter()
                    .any(|r| r.emoji == emoji && r.users.contains(&me))
            })
        };
        let (at, message) = (target.at, target.message);
        let command = if mine {
            MurmureCommand::Unreact { at, message, emoji }
        } else {
            MurmureCommand::React {
                at,
                message,
                emoji,
                now: self.now(),
            }
        };
        self.send(LogicCommand::Channel {
            channel_id: target.channel,
            command,
        });
    }

    /// `message`, lying at `at` in `channel`, as the target of its actions.
    fn target_of(
        &self,
        channel: Id<Channel>,
        at: MessageAt,
        message: &MessageView,
    ) -> MessageTarget {
        MessageTarget {
            channel,
            at,
            message: message.id,
            author: message.author,
            text: message.text.clone(),
            mentions: message.mentions.clone(),
            styles: message.styles.clone(),
            writer: if message.notice.is_some() {
                Writer::Channel
            } else {
                Writer::Member
            },
            deleted: message.deleted,
            pressed: None,
            canvas: match self.region {
                Region::Channel => CHANNEL_CANVAS,
                Region::Thread => THREAD_CANVAS,
            },
            from_thread: message
                .also_in_thread
                .map(|thread| self.root_of(channel, thread)),
            call: message.call.clone(),
        }
    }

    /// Where the root of `thread` lies in the list of `channel`, so the
    /// reply action on its copy opens it (`MURMURE-533`).
    fn root_of(&self, channel: Id<Channel>, thread: Id<Document>) -> FromThread {
        let lists = self.lists.borrow();
        let Some(list) = lists.conversations.channel(channel) else {
            return FromThread::Unloaded(thread);
        };
        let rows = list.rows();
        rows.iter()
            .filter_map(|row| row.message())
            .find(|message| {
                message
                    .thread
                    .as_ref()
                    .is_some_and(|t| t.document == thread)
            })
            .and_then(|root| {
                let segment = list.segment_of(root.id)?;
                Some(FromThread::Root(MessageRef {
                    segment,
                    message: root.id,
                }))
            })
            .unwrap_or(FromThread::Unloaded(thread))
    }

    /// The edit of the latest message of the member in the channel or the
    /// thread `of`, that the edit action takes, `None` with none. Another
    /// member's message, a notice and a deleted message are passed over
    /// (`MURMURE-179`). In a thread, the latest reply (`MURMURE-527`).
    fn last_own_edit(&self, of: DraftOf) -> Option<PendingEdit> {
        let me = (self.reads.me)()?;
        let lists = self.lists.borrow();
        let talks = &lists.conversations;
        let list = match of {
            DraftOf::Channel(channel) => talks.channel(channel)?,
            DraftOf::Thread(channel, root) => talks.thread(channel, root)?,
        };
        let rows = list.rows();
        rows.iter()
            .rev()
            .filter_map(|row| row.message())
            .filter(|message| message.author == me)
            .find_map(|message| {
                let at = match of {
                    DraftOf::Channel(_) => MessageAt::Segment(list.segment_of(message.id)?),
                    DraftOf::Thread(_, root) => MessageAt::Thread(root),
                };
                let target = self.target_of(of.channel(), at, message);
                match message_action(EDIT, &target, Some(me)) {
                    Some(MessageAction::Edit(edit)) => Some(edit),
                    _ => None,
                }
            })
    }

    /// Mark the channel on screen read, as Escape in its list asks
    /// (`MURMURE-522`). `false` in the thread's region, which leaves the key.
    fn mark_shown_read(&self) -> bool {
        let Some(channel_id) = self.composer_channel() else {
            return false;
        };
        self.send(LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::MarkRead,
        });
        true
    }

    /// Close the thread the thread's region shows, back to its channel at
    /// the root, and mark nothing read (`MURMURE-528`, `MURMURE-529`).
    /// Answers whether a thread closed.
    fn close_thread(&self) -> bool {
        let shown = matches!((self.reads.pane)(), MurmurePane::Thread { .. });
        if self.region != Region::Thread || !shown {
            return false;
        }
        (self.reads.back)();
        true
    }

    /// Bring the list to the message the unread line sits above, a quarter
    /// down (`MURMURE-175`). With no line, the list stays.
    fn rest_at_first_unread(&mut self) {
        let Some(message) = self
            .composer_channel()
            .and_then(|channel| self.unread_line.held(channel))
        else {
            return;
        };
        self.rest = Rest::Row {
            key: RowKey::Message(message),
            anchor_y: self.list_height() * AT_FRACTION,
        };
        self.pending = RestRow::Listed;
        self.kinetic.stop();
        self.dirty = Repaint::Due;
    }

    /// Ask again for the segment of the band under `y` at the last paint, if
    /// its cause may clear (`MURMURE-513`). Answers whether one was asked.
    fn retry_at(&self, y: Px<View>) -> bool {
        let Some(i) = self.last.as_ref().and_then(|painted| painted.row_at(y)) else {
            return false;
        };
        self.retry_row(|_| Some(i))
    }

    /// Ask again for the segment of the focused band (`MURMURE-513`).
    fn retry_focus(&self) -> bool {
        let Some(focus) = self.focus else {
            return false;
        };
        self.retry_row(|keys| row_of(keys, focus))
    }

    /// Ask again for the row `pick` finds among the keys of the list shown,
    /// when it is a band whose cause may clear. Only the channel region shows
    /// bands.
    fn retry_row(&self, pick: impl Fn(&IdxVec<ListRow, RowKey>) -> Option<Pos<ListRow>>) -> bool {
        let pane = (self.reads.pane)();
        let Some(channel_id) = pane
            .shown_channel()
            .filter(|_| self.region == Region::Channel)
        else {
            return false;
        };
        let lists = self.lists.borrow();
        let Some(list) = self.shown(&lists.conversations, pane) else {
            return false;
        };
        let keys = list.keys();
        let Some(i) = pick(&keys) else {
            return false;
        };
        let (Some(RowKey::Band(segment)), Some(Row::Band(band))) =
            (keys.get(i).copied(), list.rows().get(i).copied())
        else {
            return false;
        };
        if !band.retries() {
            return false;
        }
        self.send(LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::Retry { segment },
        });
        true
    }

    /// The focused message as the target of its actions, held at the foot
    /// of its row, where the menu opens below it (`MURMURE-511`). The row
    /// is found by its key, never by the last paint, so rows that arrived
    /// since that paint do not move the target (`MURMURE-590`). `None`
    /// with no focus on screen, or on a band.
    fn target_of_focus(&self) -> Option<MessageTarget> {
        let key = self.focus?;
        let RowBounds { bottom, .. } = self.last.as_ref()?.focus?;
        let i = {
            let lists = self.lists.borrow();
            let list = self.shown(&lists.conversations, (self.reads.pane)())?;
            row_of(&list.keys(), key)?
        };
        let mut target = self.target_of_row(i)?;
        target.pressed = Some(ambre_core::Point::new(Px::<View>::ZERO, bottom));
        Some(target)
    }

    /// The row that holds the focus, `None` before Up or Down.
    pub fn focused(&self) -> Option<RowKey> {
        self.focus
    }

    /// Move the focus by `by` rows, towards the latest for a positive one,
    /// and announce the row it reaches (`MURMURE-205`, `MURMURE-207`). A
    /// focus off screen starts again from the last row on screen. No read
    /// cursor moves: only a paint that shows a message reads it
    /// (`MURMURE-206`).
    fn move_focus(&mut self, by: Delta<ListRow>) {
        let lists = Rc::clone(&self.lists);
        let lists = lists.borrow();
        let Some(list) = self.shown(&lists.conversations, (self.reads.pane)()) else {
            return;
        };
        let keys = list.keys();
        // A focus just moved is on its way into view.
        let on_screen = self.reveal == Reveal::Due
            || self
                .last
                .as_ref()
                .is_some_and(|painted| painted.focus.is_some());
        let from = self.focus.and_then(|key| row_of(&keys, key));
        let last = keys.len().last();
        let at = match from {
            Some(i) if on_screen => i
                .checked_offset(by)
                .filter(|&next| next < keys.len().as_end())
                .unwrap_or(i),
            _ => match (self.last.as_ref().and_then(|painted| painted.bottom), last) {
                (Some(bottom), Some(last)) => bottom.min(last),
                (Some(_), None) => Pos::<ListRow>::ZERO,
                (None, _) => return,
            },
        };
        let (Some(&key), Some(row)) = (keys.get(at), list.rows().get(at).copied()) else {
            return;
        };
        self.focus = Some(key);
        self.reveal = Reveal::Due;
        self.dirty = Repaint::Due;
        (self.reads.announce)(&row.announcement(&*self.reads.name_of, &*self.reads.time_of));
    }

    /// Bring the focused row into view, once the paint placed it. A row off
    /// screen comes to rest at the top, and the next paint checks it again.
    fn reveal_focus(
        &mut self,
        painted: &Painted,
        at: Option<Pos<ListRow>>,
        keys: &IdxVec<ListRow, RowKey>,
    ) {
        let Some(key) = at.and_then(|i| keys.get(i).copied()) else {
            self.reveal = Reveal::Settled;
            return;
        };
        let Some(RowBounds { top, bottom }) = painted.focus else {
            self.rest = Rest::Row {
                key,
                anchor_y: ambre_core::Px::<ambre_core::View>::ZERO,
            };
            self.pending = RestRow::Listed;
            self.dirty = Repaint::Due;
            return;
        };
        self.reveal = Reveal::Settled;
        let over = if top < -REVEAL_SLACK {
            top
        } else if bottom > self.list_height() + REVEAL_SLACK {
            (bottom - self.list_height()).min(top)
        } else {
            return;
        };
        let now = (self.reads.now)();
        let step = self.kinetic.wheel(
            down(over.on_page(Px::<Css>::ZERO)),
            WheelDeltaMode::Page,
            now,
        );
        self.scroll_by(step);
    }

    /// A finger went down: it stops any motion left.
    pub fn touch_down(&mut self, at: ambre_core::Point<Px<View>>, now: Instant<PageLoad>) {
        let at = self.lifted(at);
        self.kinetic.press(at, now);
    }

    /// A finger moved: past the tap slop the list follows it. Answers
    /// whether the list moved.
    pub fn touch_move(&mut self, at: ambre_core::Point<Px<View>>, now: Instant<PageLoad>) -> bool {
        let at = self.lifted(at);
        let Some(step) = self.kinetic.sample(at, now) else {
            return false;
        };
        self.scroll_by(step);
        true
    }

    /// A finger lifted: a pan released with speed leaves a flick. Answers
    /// the point of a tap, save one the view takes. A tap on the control back
    /// to the latest message presses it, and one on a band asks for its
    /// segment again (`MURMURE-513`). A tap in the composer puts its caret
    /// there and gives it the keys.
    pub fn touch_up(&mut self, now: Instant<PageLoad>) -> Option<ambre_core::Point<Px<View>>> {
        let tap = match self.kinetic.release(now) {
            Release::Tap { at } => Some(at),
            Release::Fling | Release::Rest => None,
        };
        match tap {
            Some(at) if self.on_jump(on_screen(at)) => {
                self.rest_at_latest();
                None
            }
            Some(at) if self.composer.on_also(at) => {
                if let Some(of) = self.writes_in() {
                    self.composer.toggle_also(of);
                    self.dirty = Repaint::Due;
                }
                None
            }
            Some(at) if self.composer.file_at(at).is_some() => {
                if let (Some(of), Some(index)) = (self.writes_in(), self.composer.file_at(at)) {
                    self.composer.uploads_mut().remove(of, index);
                    self.dirty = Repaint::Due;
                }
                None
            }
            Some(at) if self.in_composer(at.y) => {
                if let Some(of) = self.writes_in() {
                    self.composer.press(of, at);
                    // The tap already took the finger; the release only ends
                    // the drag the press began.
                    let _ = self.composer.release();
                    self.reads.pipe.focus();
                    self.dirty = Repaint::Due;
                }
                None
            }
            Some(at) if self.retry_at(at.y) => None,
            Some(at) => {
                self.selecting.click = Some(at);
                self.dirty = Repaint::Due;
                Some(at)
            }
            None => None,
        }
    }

    /// The browser took the finger: no tap and no flick.
    pub fn touch_cancel(&mut self) {
        self.kinetic.cancel();
    }

    /// Whether a flick or a glide is still moving the list.
    pub fn scrolling(&self) -> bool {
        self.kinetic.moving()
    }

    /// Whether a finger holds the list.
    pub fn finger_down(&self) -> bool {
        self.kinetic.pressed()
    }

    /// Whether a mouse button holds a drag across the text. The page keeps
    /// its moves past the canvas edge, where the list scrolls under it.
    pub fn drags_text(&self) -> bool {
        self.drag.is_some()
    }

    /// Another region of the page took the keys: they go back to the list,
    /// and the caret leaves the composer.
    pub fn leave_composer(&mut self) {
        if self.composer.focused() {
            self.composer.blur();
            self.dirty = Repaint::Due;
        }
    }

    /// The text a copy puts on the clipboard: each selected message under
    /// its author and its time, `None` with nothing selected
    /// (`MURMURE-426`).
    pub fn copy(&self) -> Option<String> {
        let selection = self.selecting.selection?;
        let lists = self.lists.borrow();
        let list = self.shown(&lists.conversations, (self.reads.pane)())?;
        selection.copied(list, &*self.reads.name_of, &*self.reads.time_of)
    }

    /// A drag past the top or the bottom edge scrolls the list by how far
    /// it passed.
    fn drag_past_edge(&mut self, y: Px<View>) {
        let bottom = self.list_height();
        let over = if y < Px::<View>::ZERO {
            y
        } else {
            (y - bottom).max(Px::<View>::ZERO)
        };
        if over != Px::<View>::ZERO {
            let now = (self.reads.now)();
            let step = self
                .kinetic
                .wheel(down(over.css_length()), WheelDeltaMode::Page, now);
            self.scroll_by(step);
        }
    }

    pub fn plan_repaint(
        &mut self,
        now: Instant<PageLoad>,
        _hud_tick: ambre_canvas::HudTick,
    ) -> RepaintPlan {
        self.flush_outbox();
        let theme = self.theme_ctl.get();
        if theme != self.theme {
            self.theme = theme;
            self.dirty = Repaint::Due;
        }
        let shown = ((self.reads.pane)(), self.lists.borrow().revision);
        if shown.0 != self.painted.0 {
            self.rest_on(shown.0);
        }
        if shown != self.painted {
            self.painted = shown;
            self.dirty = Repaint::Due;
        }
        // A picture on screen reached its next frame (`MURMURE-136`).
        if self.next_frame.is_some_and(|at| now >= at) {
            self.dirty = Repaint::Due;
        }
        // Rows read back after a reload, or a loss, change what the composer
        // shows: the next paint reads the shelf (`MURMURE-210`).
        let shelved = self.reads.drafts.version();
        if shelved != self.shelf_seen {
            self.shelf_seen = shelved;
            self.dirty = Repaint::Due;
        }
        // The channel region shows the call on its overlay, and each paint draws the current
        // picture of each video. So the overlay repaints at each frame while it shows a video.
        // It repaints once more at each change of the call, a voice or a mute included. The
        // list repaints only when the band changes its height (`MURMURE-620`, `MURMURE-621`).
        let stage = match self.region {
            Region::Channel if shown.0.shown_channel().is_some() => (self.reads.call)(),
            Region::Channel | Region::Thread => None,
        };
        let shows_video = |stage: &Option<crate::ui::call_videos::CallStage>| {
            stage.as_ref().is_some_and(|s| {
                s.screen.is_some()
                    || s.own.video.is_some()
                    || s.others.iter().any(|p| p.video.is_some())
            })
        };
        let overlay = if stage == self.stage && !shows_video(&stage) {
            LayerRepaint::Reuse
        } else {
            LayerRepaint::Redraw
        };
        let before = self.video_band();
        self.stage = stage;
        if self.video_band() != before {
            self.dirty = Repaint::Due;
        }
        if let Some(step) = self.kinetic.tick(now)
            && step.y() != Px::<View>::ZERO
        {
            self.scroll_by(step);
        }
        if let Some(at) = self.kinetic.held(now) {
            // A finger held still: the actions of its message open where it
            // went down (`MURMURE-423`).
            (self.reads.act_on)(self.target_at(at, Press::Held));
        }
        self.tick();
        // An edit asked from the actions of a message loads the channel's
        // composer, or the thread's for a reply, which takes the keys
        // (`MURMURE-203`, `MURMURE-526`).
        if let Some(edit) = (self.reads.take_edit)(self.region) {
            self.composer.start_edit(edit);
            self.reads.pipe.focus();
            self.dirty = Repaint::Due;
        }
        // A click in the `@` list picks its entry, and the keys stay in the
        // composer (`MURMURE-555`).
        if let Some(index) = (self.reads.take_pick)(self.region)
            && let Some(of) = self.writes_in()
        {
            self.composer.pick(of, index);
            self.typed();
            self.dirty = Repaint::Due;
        }
        // An emoji picked for the composer lands at its caret, as a paste
        // does, and the keys come back to it (`MURMURE-139`).
        if let Some(emoji) = (self.reads.take_emoji)(self.region)
            && let Some(of) = self.writes_in()
        {
            self.composer.text(of, emoji.as_str());
            self.reads.pipe.focus();
            self.typed();
            self.dirty = Repaint::Due;
        }
        // A press on mention types `@` and gives the composer the keys; one
        // on send sends as Enter does (`MURMURE-792`, `MURMURE-793`).
        if let Some(press) = (self.reads.take_bar)(self.region)
            && let Some(of) = self.writes_in()
        {
            match press {
                BarPress::Mention => {
                    self.composer.text(of, "@");
                    self.reads.pipe.focus();
                    self.typed();
                }
                BarPress::Send => self.composer.ask_send(of),
            }
            self.dirty = Repaint::Due;
        }
        // A press on the format bar toggles its style as its chord does, and
        // the keys stay in the composer (`MURMURE-432`).
        if let Some(style) = (self.reads.take_press)(self.region)
            && let Some(of) = self.writes_in()
        {
            self.composer.toggle(of, style);
            self.typed();
            self.dirty = Repaint::Due;
        }
        // A file dropped on the canvas uploads, and joins the draft once
        // the relay answers (`MURMURE-132`).
        self.upload_files();
        // A cancelled `@channel` gives its draft back, mentions and all
        // (`MURMURE-558`).
        if let Some(asked) = (self.reads.take_returned)(self.region) {
            let of = match &asked.held.reply {
                Some(reply) => DraftOf::Thread(asked.channel, reply.root),
                None => DraftOf::Channel(asked.channel),
            };
            let also = asked
                .held
                .reply
                .as_ref()
                .map_or(ReplyEcho::ThreadOnly, |r| r.also_in_channel);
            let mut held = asked.held;
            self.composer
                .uploads_mut()
                .restore(of, std::mem::take(&mut held.attachments));
            if self.composer.restore(of, held.draft, also) {
                self.reads.pipe.focus();
                self.dirty = Repaint::Due;
            }
        }
        let dirty = std::mem::take(&mut self.dirty);
        RepaintPlan {
            content: match dirty {
                Repaint::Due => ContentRepaint::Full,
                Repaint::Clean => ContentRepaint::Reuse,
            },
            content_strip: None,
            overlay,
            backdrop: self.theme.palette().content_bg,
        }
    }

    /// Paint the list this region shows, and move the read cursor once its
    /// latest message shows (`MURMURE-115`, `MURMURE-497`).
    pub fn paint_content<S: DrawSurface>(
        &mut self,
        surface: &mut S,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
        _strip: Option<Rect>,
    ) {
        let pane = (self.reads.pane)();
        let writes_in = self.writes_in();
        let (size, palette) = (self.below(), self.theme.palette());
        // A draft kept on the device comes back on its paint, and the draft
        // painted is kept (`MURMURE-210`, `MURMURE-212`).
        self.composer.unshelve(writes_in, &self.reads.drafts);
        let sent = self.composer.flush(font_cx, writes_in, size, palette);
        self.composer.shelve(&self.reads.drafts);
        if let Some(sent) = sent {
            // The view stamps the time of the message or the edit
            // (`MURMURE-199`, `MURMURE-203`).
            let now = self.now();
            self.send(sent.command(now));
        }
        // The draft is drawn, so what the last key did is said
        // (`MURMURE-571` to `MURMURE-574`).
        if let Some(text) = self.composer.take_said() {
            (self.reads.announce)(&text);
        }
        let list_size = Size::new(self.size.width, self.list_height());
        // The list and the composer lie under the video region (`MURMURE-620`).
        surface.push_transform(ambre_draw::Affine::translate((
            0.0,
            f64::from(self.video_band().get()),
        )));
        let lists = Rc::clone(&self.lists);
        let lists = lists.borrow();
        let empty = MessageList::default();
        let list = self.shown(&lists.conversations, pane).unwrap_or(&empty);
        // A thread shows its root at the head of its replies (`MURMURE-806`).
        let root = match (self.region, pane) {
            (Region::Thread, MurmurePane::Thread { channel, root }) => lists
                .conversations
                .channel(channel)
                .and_then(|list| list.message(root.message)),
            _ => None,
        };
        let on_screen = match self.region {
            Region::Channel => pane.shown_channel(),
            Region::Thread => None,
        };
        let unread = self.unread_line.above(on_screen, &lists.conversations);
        let keys = list.keys();
        let anchor = match self.rest {
            Rest::Row { key, anchor_y } => row_of(&keys, key).map(|i| (i, anchor_y)),
            Rest::Latest => None,
        };
        self.pending = if matches!(self.rest, Rest::Row { .. }) && anchor.is_none() {
            RestRow::Awaited
        } else {
            RestRow::Listed
        };
        let at_bottom = self.rest == Rest::Latest;
        let focus = self.focus.and_then(|key| row_of(&keys, key));
        if focus.is_none() {
            self.focus = None;
        }
        self.pictures.borrow_mut().begin_paint(self.region);
        let shelf = Rc::clone(&self.pictures);
        let shelf = shelf.borrow();
        let pen = Pen {
            surface: &mut *surface,
            font_cx: &mut *font_cx,
            cache: &mut *text_cache,
            palette: self.theme.palette(),
        };
        let painted = paint_list(
            pen,
            Shown {
                list,
                unread,
                anchor,
                focus,
                selecting: self.selecting,
                me: (self.reads.me)(),
                pictures: Some(Pictured {
                    shelf: &shelf,
                    now: (self.reads.now)(),
                    motion: (self.reads.motion)(),
                }),
                theme: self.theme,
                calendar: Some(crate::ui::paint::Calendar {
                    now: self.now(),
                    day_of: &*self.reads.day_of,
                }),
                root,
            },
            list_size,
            &*self.reads.name_of,
            &*self.reads.time_of,
        );
        drop(shelf);
        self.show_pictures(pane, &painted);
        self.last = Some(painted.clone());
        if let Some(address) = &painted.link {
            (self.reads.open_link)(address);
        }
        if let Some((i, emoji)) = painted.chip.clone() {
            self.press_chip(i, emoji);
        }
        if let Some(file) = painted.file.clone() {
            self.fetch_file(pane, file);
        }
        if let Some((i, call)) = painted.join
            && let Some(target) = self.target_of_row(i)
        {
            (self.reads.join_call)(call, target.channel);
        }
        // A selection moves no read cursor: only what the paint shows does
        // (`MURMURE-427`).
        self.selecting = Selecting {
            selection: painted.selection,
            ..Selecting::default()
        };
        self.settle(&painted, &keys);
        if self.reveal == Reveal::Due {
            self.reveal_focus(&painted, focus, &keys);
        }
        let latest_shown = painted.latest_shown == OnScreen::Shown;
        // A filled call leaves the list no height, and so no control back to its latest message.
        let higher_up = !latest_shown && !list.is_empty() && list_size.height > Px::<View>::ZERO;
        let palette = self.theme.palette();
        let shown_before = self.jump.is_some();
        self.jump = higher_up.then(|| paint_jump(surface, font_cx, text_cache, list_size, palette));
        // Who types where this region writes, by name: the channel, or the
        // thread (`MURMURE-517`, `MURMURE-537`).
        let names: Vec<Option<ambre_core::Validated<ambre_core::DisplayName>>> = match writes_in {
            Some(DraftOf::Channel(channel)) => lists.conversations.typing(channel, None),
            Some(DraftOf::Thread(channel, root)) => lists.conversations.typing(channel, Some(root)),
            None => &[],
        }
        .iter()
        .map(|user| (self.reads.name_of)(*user))
        .collect();
        // An edit names itself in the strip, and how to leave it.
        let typing = match writes_in {
            Some(of) if self.composer.editing(of) => {
                Some(ambre_commands::shown(&EDITING_LINE).to_owned())
            }
            _ => typing_line(&names),
        };
        let pen = Pen {
            surface,
            font_cx,
            cache: text_cache,
            palette,
        };
        // An empty composer of a channel names it (`MURMURE-787`), and the
        // box of a thread names its channel (`MURMURE-801`).
        let name = match writes_in {
            Some(DraftOf::Channel(channel) | DraftOf::Thread(channel, _)) => {
                (self.reads.channel_name)(channel)
            }
            None => None,
        };
        let words = crate::ui::composer::channel_hint(name.as_ref());
        let also = crate::ui::composer::also_words(name.as_ref());
        let hint = crate::ui::composer::Hint {
            words: &words,
            also: &also,
            ink: self.theme.chrome_palette().text_faint,
        };
        let caret = self
            .composer
            .paint(pen, writes_in, typing.as_deref(), hint, size);
        surface.pop_transform();
        // The caret, the mention list and the format bar sit in the region, under the video
        // region.
        let top = self.video_band();
        let caret = caret.map(|mut caret| {
            caret.at = ambre_core::Point::new(caret.at.x, caret.at.y + top);
            caret
        });
        if let Some(caret) = caret {
            // The input method opens where the caret is (`MURMURE-430`).
            self.reads
                .pipe
                .set_caret(caret.at, caret.tall.max(Px::<View>::new(1.0)));
        }
        self.list_mentions(caret.map(|caret| caret.at));
        // The format bar hangs over a selection, and leaves with it.
        let bar = caret
            .zip(writes_in)
            .and_then(|(caret, of)| self.composer.mark_bar(of, caret.at, self.region));
        if bar != self.barred {
            self.barred.clone_from(&bar);
            (self.reads.show_bar)(self.region, bar);
        }
        if higher_up && !shown_before {
            // The control shows: End reaches it from the keyboard
            // (`MURMURE-509`).
            (self.reads.announce)(ambre_commands::shown(&JUMP_HINT));
        }
        let rest = AtLatest::from_bool(at_bottom && latest_shown);
        self.hear_latest(self.list_of(pane), list, rest);
        if self.region == Region::Channel
            && painted.oldest_shown == OnScreen::Shown
            && let Some((channel, oldest)) = on_screen.zip(list.oldest_segment())
            && self.asked_older.replace(oldest) != Some(oldest)
        {
            // The oldest row is on screen: the segment before it loads, once
            // per segment (`MURMURE-191`).
            self.send(LogicCommand::Channel {
                channel_id: channel,
                command: MurmureCommand::LoadOlder { segment: oldest },
            });
        }
        let Some(latest) = list.latest().map(|m| m.id).filter(|_| latest_shown) else {
            return;
        };
        let command = match (self.region, pane) {
            (Region::Channel, pane) => pane
                .shown_channel()
                .and_then(|channel| self.marks.drawn(channel, latest)),
            (Region::Thread, MurmurePane::Thread { channel, root }) => lists
                .conversations
                .thread_document(channel, root.message)
                .and_then(|thread| self.marks.thread_drawn(channel, thread, latest)),
            (Region::Thread, _) => None,
        };
        if let Some(command) = command {
            self.send(command);
        }
    }

    /// Announce a message newer than the latest one this region heard. Only
    /// a list at rest on its latest row announces, as `rest` says
    /// (`MURMURE-208`). The first list a channel shows is not news, and the
    /// focus stays where it was (`MURMURE-209`).
    fn hear_latest(&mut self, of: Option<ListOf>, list: &MessageList, rest: AtLatest) {
        let at_bottom = rest == AtLatest::Resting;
        let latest = list.latest().map(|m| (m.id, m.ts));
        let (heard_in, heard) = std::mem::replace(&mut self.heard, (of, latest));
        let news = match (heard, latest) {
            (Some((old, old_ts)), Some((new, ts))) => old != new && ts >= old_ts,
            _ => false,
        };
        if !(news && at_bottom && heard_in == of) {
            return;
        }
        let rows = list.rows();
        let Some(row) = rows.iter().rev().find(|row| row.message().is_some()) else {
            return;
        };
        (self.reads.announce)(&row.announcement(&*self.reads.name_of, &*self.reads.time_of));
    }

    /// Offer the open `@` list the members of its channel, and hand the page
    /// what changed of it, hung from the `caret` (`MURMURE-551`,
    /// `MURMURE-555`). The entry chosen is said to a screen reader.
    fn list_mentions(&mut self, caret: Option<ambre_core::Point<Px<View>>>) {
        if let Some(channel) = self.composer.asks_members_of() {
            let members = (self.reads.members_of)(channel);
            self.composer.offer(&members, (self.reads.me)());
        }
        let list = caret.and_then(|at| self.composer.mention_list(at, self.region));
        if list == self.listed {
            return;
        }
        let chosen = |list: &Option<MentionList>| {
            list.as_ref().and_then(|l| l.entries.get(l.chosen).cloned())
        };
        let said = chosen(&list);
        if let Some(text) = &said
            && said != chosen(&self.listed)
        {
            (self.reads.announce)(text);
        }
        self.listed.clone_from(&list);
        (self.reads.show_mentions)(self.region, list);
    }

    /// Hand a lossless `command` to the Logic thread. A full channel holds
    /// it in the outbox for a later frame (`BUS-011`), and the page refuses
    /// input until the channel drains (`BUS-022`).
    fn send(&self, command: LogicCommand) {
        let Some(outbox) = &self.outbox else {
            return;
        };
        match outbox.borrow_mut().send(command) {
            SendOutcome::Sent => {}
            SendOutcome::Held => tracing::warn!("Murmure: the Logic channel is full, command held"),
            SendOutcome::Refused => tracing::error!("Murmure: the outbox is full, command refused"),
            SendOutcome::Disconnected => tracing::error!("Murmure: the Logic channel is gone"),
        }
    }

    /// Hand a lossy `command` to the Logic thread. A full channel drops it,
    /// and the view offers it again on a later tick or key (`BUS-024`).
    fn send_lossy(&self, command: LogicCommand) {
        let Some(outbox) = &self.outbox else {
            return;
        };
        match outbox.borrow().send_lossy(command) {
            LossyOutcome::Sent => {}
            LossyOutcome::Dropped => tracing::warn!("Murmure: the Logic channel is full, dropped"),
            LossyOutcome::Refused => {
                tracing::error!("Murmure: a lossless command was offered to the lossy class");
            }
            LossyOutcome::Disconnected => tracing::error!("Murmure: the Logic channel is gone"),
        }
    }

    /// Whether the outbox holds a command the Logic thread has not taken.
    fn busy(&self) -> bool {
        self.outbox
            .as_ref()
            .is_some_and(|outbox| outbox.borrow().is_busy())
    }

    /// Offer the held commands to the channel, then publish the level the
    /// shell reads (`BUS-016`).
    fn flush_outbox(&self) {
        let Some(outbox) = &self.outbox else {
            return;
        };
        let mut outbox = outbox.borrow_mut();
        if outbox.flush() == SendOutcome::Disconnected {
            tracing::error!("Murmure: the Logic channel is gone");
        }
        self.busy_pub
            .publish(BusyLevel::from_busy(outbox.is_busy()));
    }

    /// The wall clock, as the engine dates a sample or a message.
    fn now(&self) -> Instant<Authored> {
        (self.reads.wall_clock)()
    }

    /// Tick the channel on screen once per tick period: the engine sends
    /// the user's watching sample and drops the samples past their expiry
    /// (`MURMURE-516`). A channel new on screen ticks at once.
    fn tick(&mut self) {
        let Some(channel_id) = self.composer_channel() else {
            self.ticked = None;
            return;
        };
        let now = (self.reads.now)();
        let due = self.ticked.is_none_or(|(ticked, at)| {
            ticked != channel_id || now - at >= TICK_PERIOD.to_fractional()
        });
        if due {
            self.ticked = Some((channel_id, now));
            let now = self.now();
            self.send_lossy(LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::Tick { now },
            });
        }
    }

    /// A key changed the draft: the engine refreshes the user's typing
    /// indicator, once per typing period (`MURMURE-515`). A thread's draft
    /// names its root (`MURMURE-536`).
    fn typed(&mut self) {
        if !self.composer.take_typed() {
            return;
        }
        let (channel_id, thread) = match self.writes_in() {
            Some(DraftOf::Channel(channel)) => (channel, None),
            Some(DraftOf::Thread(channel, root)) => (channel, Some(root)),
            None => return,
        };
        let now = self.now();
        self.send_lossy(LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::Typing { now, thread },
        });
    }

    /// Rest the list where the pane shows it: at the message it names, a
    /// quarter down, or on the latest row (`MURMURE-150`).
    fn rest_on(&mut self, pane: MurmurePane) {
        self.rest = match (self.region, pane) {
            (Region::Channel, MurmurePane::Channel { at: Some(at), .. }) => Rest::Row {
                key: RowKey::Message(at.message),
                anchor_y: self.list_height() * AT_FRACTION,
            },
            _ => Rest::Latest,
        };
        self.top_row = None;
        self.asked_older = None;
        self.focus = None;
        self.reveal = Reveal::Settled;
        self.selecting = Selecting::default();
        self.drag = None;
        self.kinetic.stop();
    }

    /// Keep where the paint left the list, and stop a motion that met an
    /// end of it.
    fn settle(&mut self, painted: &Painted, keys: &IdxVec<ListRow, RowKey>) {
        let key_of = |(i, y): (Pos<ListRow>, ambre_core::Px<ambre_core::View>)| {
            keys.get(i).map(|&key| (key, y))
        };
        self.top_row = painted.top.and_then(key_of);
        if self.pending == RestRow::Listed {
            self.rest = painted
                .rest
                .and_then(key_of)
                .map_or(Rest::Latest, |(key, anchor_y)| Rest::Row { key, anchor_y });
        }
        let at_latest = painted.rest.is_none();
        let at_oldest = painted.rest.is_some_and(|(i, y)| {
            i == Pos::<ListRow>::ZERO && y >= ambre_core::Px::<ambre_core::View>::ZERO
        });
        let edge = if self.heading > Px::<View>::ZERO {
            at_latest
        } else {
            at_oldest || (at_latest && painted.oldest_shown == OnScreen::Shown)
        };
        if self.heading != Px::<View>::ZERO && edge {
            self.kinetic.stop();
        }
        self.heading = Px::<View>::ZERO;
    }

    /// Which list the pane shows in this region, `None` when it shows none.
    fn list_of(&self, pane: MurmurePane) -> Option<ListOf> {
        match (self.region, pane) {
            (Region::Channel, pane) => pane.shown_channel().map(ListOf::Channel),
            (Region::Thread, MurmurePane::Thread { channel, root }) => {
                Some(ListOf::Thread(channel, root.message))
            }
            (Region::Thread, _) => None,
        }
    }

    /// The list of what the pane shows in this region: the channel's in the
    /// content canvas, the thread's in the panel.
    fn shown<'a>(&self, talks: &'a Conversations, pane: MurmurePane) -> Option<&'a MessageList> {
        match (self.region, pane) {
            (Region::Channel, pane) => talks.channel(pane.shown_channel()?),
            (Region::Thread, MurmurePane::Thread { channel, root }) => {
                talks.thread(channel, root.message)
            }
            (Region::Thread, _) => None,
        }
    }

    pub fn paint_overlay<S: DrawSurface>(
        &mut self,
        surface: &mut S,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
        _stats: &FrameStats,
    ) {
        // The video region of the call, which the list gave up (`MURMURE-620`).
        let mut pen = crate::ui::call_videos::Pen {
            font_cx,
            cache: text_cache,
            palette: self.theme.palette(),
            chrome: self.theme.chrome_palette(),
        };
        crate::ui::call_videos::paint(
            surface,
            &mut pen,
            self.stage.as_ref(),
            self.band(),
            &*self.reads.name_of,
        );
    }

    /// Paint the marks of the video region over the pictures the render runtime drew. They are
    /// the name chips, the mark of a mute, the ring of a speaker and the arrows of the pages
    /// (`MURMURE-651`, `CALL-015`).
    pub fn paint_marks<S: DrawSurface>(
        &mut self,
        surface: &mut S,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
    ) {
        let mut pen = crate::ui::call_videos::Pen {
            font_cx,
            cache: text_cache,
            palette: self.theme.palette(),
            chrome: self.theme.chrome_palette(),
        };
        crate::ui::call_videos::paint_marks(
            surface,
            &mut pen,
            self.stage.as_ref(),
            self.band(),
            &*self.reads.name_of,
        );
    }

    /// Where the video region lies: at the top of the channel region, above the list.
    fn band(&self) -> crate::ui::call_videos::Band {
        crate::ui::call_videos::Band {
            top: Px::<View>::ZERO,
            height: self.video_band(),
            width: self.size.width,
        }
    }

    /// The video of each slot the region shows, in its tile, for the render runtime to draw
    /// over the overlay (`MURMURE-620`, `CALL-015`). Empty while no video arrives.
    pub fn video_tiles(&self) -> Vec<crate::ui::call_videos::Picture> {
        self.placed()
            .map(|placed| crate::ui::call_videos::videos(&placed))
            .unwrap_or_default()
    }

    /// Where each tile of the call lies, `None` out of a call.
    fn placed(&self) -> Option<crate::ui::call_videos::Placed> {
        let stage = self.stage.as_ref()?;
        Some(crate::ui::call_videos::place(self.band(), stage))
    }

    /// What a press at `at` asks of the call. An arrow turns the page, and the tile of a
    /// participant pins it (`MURMURE-654`, `MURMURE-668`).
    fn call_press(&self, at: Point) -> Option<crate::ui::call_videos::CallPress> {
        self.placed()?.press_at(at)
    }

    /// The region now lays out at `size` logical pixels (`CANVAS-044`).
    pub fn resize(&mut self, size: ambre_core::Size<ambre_core::Px<ambre_core::CanvasCss>>) {
        self.size = view_size(size);
        self.dirty = Repaint::Due;
    }

    /// The window is as wide as a desktop, or no longer is. The box under a
    /// thread's composer names its chord only then (`MURMURE-544`).
    pub fn set_width(&mut self, width: WindowWidth) {
        if self.composer.show_chords(width) {
            self.dirty = Repaint::Due;
        }
    }

    /// The stylesheet sets the margins of a channel's frame at this width
    /// (`MURMURE-788`).
    pub fn set_margins(&mut self, margins: crate::ui::composer::FrameMargins) {
        if self.composer.set_margins(margins) {
            self.dirty = Repaint::Due;
        }
    }

    /// The region follows the pointer, and the wheel scrolls it. A trackpad
    /// glide that pauses coasts on; a notch never does (`KINETIC-002`). The
    /// pinch chord is the page's zoom, so the list leaves it. Page Up, Page
    /// Down and End jump through the list. Up and Down move the focus, and a
    /// key with a modifier is the browser's (`MURMURE-504`, `MURMURE-505`,
    /// `MURMURE-205`). The ContextMenu key and Shift+F10 open the actions of
    /// the focused message (`MURMURE-511`).
    ///
    /// Shift+Page Up goes to the unread line (`MURMURE-175`), and Escape
    /// marks the channel read (`MURMURE-522`).
    ///
    /// A click on a band, or Enter on a focused one, asks for its segment
    /// again (`MURMURE-513`).
    ///
    /// A drag of the main button selects text, and leaves the press to the
    /// page, so the canvas takes the focus (`MURMURE-425`).
    ///
    /// The composer takes the text of the pipe, and a press in its band. Once
    /// it holds the focus, it takes the keys it edits with. Page Up and Page
    /// Down still move the list.
    pub fn handle_input(&mut self, ev: &InputEvent) -> Consumed {
        // A command waits in the outbox, so the page refuses input until it
        // drains (`BUS-022`). Consuming the event is what makes the refusal
        // visible, as on the page, the board and the grid.
        if self.busy() {
            return Consumed::Yes;
        }
        // The video region lies at the top of the region, in its own coordinates.
        if let InputEvent::PointerDown {
            at,
            button: PointerButton::Primary,
            ..
        } = *ev
            && let Some(press) = self.call_press(on_screen(at))
        {
            // The page turns or pins, and writes nothing into the channel (`MURMURE-670`).
            (self.reads.press_call)(press);
            return Consumed::Yes;
        }
        let ev = &self.lift(ev);
        if let Some(consumed) = self.composer_input(ev) {
            self.typed();
            self.dirty = Repaint::Due;
            return consumed;
        }
        match *ev {
            InputEvent::PointerDown {
                at: pointer,
                button,
                ..
            } => {
                let at = on_screen(pointer);
                self.hover = Some(at);
                // A press in the list gives the keys back to it.
                if self.composer.focused() {
                    self.composer.blur();
                    self.dirty = Repaint::Due;
                }
                if button == PointerButton::Secondary {
                    // The page's menu event follows, and opens the actions of
                    // the message found here (`MURMURE-422`).
                    (self.reads.act_on)(self.target_at(pointer, Press::Click));
                } else if button == PointerButton::Primary && !self.on_jump(at) {
                    self.selecting = Selecting {
                        press: Some(pointer),
                        ..Selecting::default()
                    };
                    self.drag = Some(Drag::Held);
                    self.dirty = Repaint::Due;
                }
            }
            InputEvent::PointerMove { at } => {
                self.hover = Some(on_screen(at));
                if let Some(drag) = self.drag.as_mut() {
                    *drag = Drag::Moved;
                    self.selecting.drag = Some(at);
                    self.dirty = Repaint::Due;
                    self.drag_past_edge(at.y);
                }
            }
            InputEvent::PointerUp { at: pointer, .. } => {
                let at = on_screen(pointer);
                self.hover = Some(at);
                let drag = self.drag.take();
                if drag == Some(Drag::Moved) {
                    self.selecting.drag = Some(pointer);
                    self.dirty = Repaint::Due;
                    return Consumed::No;
                }
                if self.on_jump(at) {
                    self.rest_at_latest();
                    return Consumed::Yes;
                }
                // A click of the main button on a band asks for its segment
                // again (`MURMURE-513`).
                if drag == Some(Drag::Held) && self.retry_at(pointer.y) {
                    return Consumed::Yes;
                }
                // A click that moved nothing may land on a link, which the
                // next paint finds under it (`MURMURE-567`).
                if drag == Some(Drag::Held) {
                    self.selecting.click = Some(pointer);
                    self.dirty = Repaint::Due;
                }
            }
            InputEvent::Key {
                key,
                mods: mods @ (ModifierKeys::NONE | ModifierKeys::SHIFT),
            } => {
                let shift = mods.contains(ModifierKeys::SHIFT);
                match key {
                    Key::ContextMenu => (self.reads.act_on)(self.target_of_focus()),
                    Key::F(FunctionKey::F10) if shift => {
                        (self.reads.act_on)(self.target_of_focus())
                    }
                    Key::PageUp if shift => self.rest_at_first_unread(),
                    Key::PageDown => self.page(PageStep::Down),
                    Key::PageUp => self.page(PageStep::Up),
                    Key::End => self.rest_at_latest(),
                    Key::ArrowDown => self.move_focus(Delta::<ListRow>::new(1)),
                    Key::ArrowUp => self.move_focus(Delta::<ListRow>::new(-1)),
                    Key::Enter if self.retry_focus() => {}
                    Key::Escape if self.mark_shown_read() || self.close_thread() => {}
                    _ => return Consumed::No,
                }
                return Consumed::Yes;
            }
            InputEvent::Wheel {
                delta,
                mods: ModifierKeys::NONE,
            } => {
                let line = ambre_canvas::WHEEL_LINE;
                let page = self.list_height().on_page(Px::<Css>::ZERO);
                let px = delta.to_px(Vector::new(line, line), Vector::new(page, page));
                let now = (self.reads.now)();
                let step = self.kinetic.wheel(down(px.dy), delta.mode(), now);
                self.scroll_by(step);
                return Consumed::Yes;
            }
            _ => {}
        }
        Consumed::No
    }

    /// The share of `ev` the composer takes, and whether its default is
    /// prevented. `None` leaves it to the list.
    fn composer_input(&mut self, ev: &InputEvent) -> Option<Consumed> {
        let channel = self.writes_in()?;
        match *ev {
            InputEvent::Text { ref text } => self.composer.text(channel, text),
            InputEvent::CompositionUpdate { ref text } => {
                self.composer.compose(channel, text, Composition::Preview);
            }
            InputEvent::CompositionEnd { ref text } => {
                self.composer.compose(channel, text, Composition::Final)
            }
            // A press on the box under a thread's field checks it, and
            // leaves the keys where they were (`MURMURE-531`).
            InputEvent::PointerDown { at, button, .. }
                if button == PointerButton::Primary && self.composer.on_also(at) =>
            {
                self.composer.toggle_also(channel);
            }
            InputEvent::DoubleClick { at } if self.composer.on_also(at) => {}
            // A press on a file of the draft takes it off (`MURMURE-132`).
            InputEvent::PointerDown { at, button, .. }
                if button == PointerButton::Primary && self.composer.file_at(at).is_some() =>
            {
                if let Some(index) = self.composer.file_at(at) {
                    self.composer.uploads_mut().remove(channel, index);
                }
            }
            InputEvent::PointerDown { at, button, .. } if self.in_composer(at.y) => {
                self.hover = Some(on_screen(at));
                if button != PointerButton::Primary {
                    // No message is under the band.
                    (self.reads.act_on)(None);
                    return Some(Consumed::No);
                }
                self.composer.press(channel, at);
                // The pipe takes the keys. The press is consumed, so the
                // canvas does not take the focus back.
                self.reads.pipe.focus();
            }
            InputEvent::PointerMove { at } if self.composer.drag_to(channel, at).is_yes() => {
                self.hover = Some(on_screen(at));
            }
            InputEvent::PointerUp { .. } if self.composer.release().is_yes() => {}
            InputEvent::DoubleClick { at } if self.in_composer(at.y) => {
                self.composer.word_at(channel, at);
            }
            InputEvent::Key { key, mods } if self.composer.focused() => {
                // The host folds the control and the command keys into one
                // accelerator, so the composer's chords hold on every
                // platform (`UI-THREAD-028`).
                let pressed = Some(key);
                // Up in an empty composer edits the member's latest message,
                // or reply in a thread (`MURMURE-178`, `MURMURE-527`). With
                // none, it moves the caret as ever.
                if pressed == Some(Key::ArrowUp)
                    && mods == ModifierKeys::NONE
                    && self.composer.blank(channel)
                    && let Some(edit) = self.last_own_edit(channel)
                {
                    self.composer.start_edit(edit);
                    return Some(Consumed::Yes);
                }
                if pressed.map(|key| KeyBinding::new(mods, key)) == Some(EMOJI_KEY) {
                    (self.reads.ask_emoji)(self.region);
                    return Some(Consumed::Yes);
                }
                if !pressed.is_some_and(|key| self.composer.key(channel, key, mods).is_yes()) {
                    return None;
                }
                // The box is drawn, so its turn by Alt+Enter is said
                // (`MURMURE-535`).
                if pressed == Some(Key::Enter)
                    && mods.contains(ModifierKeys::ALT)
                    && !mods.contains(ModifierKeys::SHIFT)
                    && matches!(channel, DraftOf::Thread(..))
                {
                    let checked = self.composer.also_in_channel(channel);
                    (self.reads.announce)(&also_said(checked));
                }
            }
            _ => return None,
        }
        Some(Consumed::Yes)
    }

    /// The text a copy or a cut puts on the clipboard. The composer's
    /// selection, while it holds the focus, else the list's (`MURMURE-426`).
    /// A cut takes the text out of the draft. The list's text stays.
    pub fn clipboard(&mut self, write: ClipboardWrite) -> Option<String> {
        if let Some(channel) = self.writes_in()
            && self.composer.focused()
        {
            if write == ClipboardWrite::Copy {
                return self.composer.selected(channel);
            }
            let text = self.composer.cut(channel);
            self.typed();
            self.dirty = Repaint::Due;
            return text;
        }
        self.copy().filter(|_| write == ClipboardWrite::Copy)
    }

    /// A paste lands in the composer of the region, as text.
    pub fn paste(&mut self, text: &str) {
        if let Some(channel) = self.writes_in()
            && !text.is_empty()
        {
            self.composer.text(channel, text);
            self.typed();
            self.dirty = Repaint::Due;
        }
    }

    /// A Murmure page binds no document, so a route swap changes nothing.
    pub fn set_document(&mut self, _document_id: Id<Document>) {}
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
