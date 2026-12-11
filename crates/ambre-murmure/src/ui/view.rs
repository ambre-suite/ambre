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
use std::collections::{HashMap, HashSet};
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
    /// Take the draft the storage cap sent back, with its channel, which
    /// the channel's composer gets back (`MURMURE-862`).
    pub take_capped: Rc<dyn Fn() -> Option<CappedDraft>>,
    /// Hand the page where the banner of the cap ends, from the foot of the
    /// channel's region. Answers the channel whose draft the storage cap
    /// holds, framed as unsent until a send leaves it, and the room its
    /// banner takes (`MURMURE-863`).
    pub cap_line: Rc<dyn Fn(Px<View>) -> Option<CapRoom>>,
    /// A send left the channel's composer of that channel.
    pub cap_sent: Rc<dyn Fn(Id<Channel>)>,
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
    /// Take the files the member dropped on the channel's canvas, or picked
    /// by the attach of the region's composer, since the last frame. The
    /// composer of that region uploads them (`MURMURE-132`, `MURMURE-856`).
    pub take_files: Rc<dyn Fn(Region) -> Vec<PickedFile>>,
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

/// A draft the storage cap sent back, with its channel (`MURMURE-862`).
pub type CappedDraft = (Id<Channel>, crate::message::HeldSend);

/// The channel whose draft the storage cap holds, and the room its banner
/// takes over the composer (`MURMURE-863`).
pub type CapRoom = (Id<Channel>, Px<View>);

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

/// The uploads of the thread's composer. The channel's region alone reads
/// the page's queue. It hands each answer to one of these uploads on to the
/// thread's region, whose composer holds it (`MURMURE-856`).
#[derive(Default)]
struct ThreadUploads {
    asked: HashSet<Seq<Request>>,
    answered: Vec<UiEvent>,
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
    /// Where the pointer last was over the video region, in the region's own pixels. The tile
    /// under it shows its pin button (`MURMURE-668`).
    call_hover: Option<Point>,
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
    /// The uploads of the thread's composer and their answers, shared by
    /// the two regions.
    thread_uploads: Rc<RefCell<ThreadUploads>>,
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
    /// The draft the storage cap sent back, while the channel's composer
    /// holds one typed since: it waits for the composer to empty
    /// (`MURMURE-862`).
    capped: Option<CappedDraft>,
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
            call_hover: None,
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
            thread_uploads: Rc::default(),
            pictures: Rc::default(),
            next_frame: None,
            ticked: None,
            listed: None,
            barred: None,
            shelf_seen: Seq::ZERO,
            stage: None,
            capped: None,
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
        view.thread_uploads = Rc::clone(&self.thread_uploads);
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
        if self.region == Region::Thread {
            let answered = std::mem::take(&mut self.thread_uploads.borrow_mut().answered);
            for ev in answered {
                self.answer_file(ev);
            }
        }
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
        if self.region == Region::Channel {
            let answers = match &ev {
                UiEvent::Rest {
                    id: Some(id),
                    evt: RestEvent::MediaUploaded { .. },
                }
                | UiEvent::ApiError { id: Some(id), .. } => Some(*id),
                _ => None,
            };
            let mut thread = self.thread_uploads.borrow_mut();
            if answers.is_some_and(|id| thread.asked.remove(&id)) {
                thread.answered.push(ev);
                return None;
            }
        }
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
    /// region's draft: the channel's, or the thread's (`MURMURE-856`). Each
    /// one goes under the channel's `meta`, so a reply's file is sealed as a
    /// message's is (`MURMURE-128`).
    fn upload_files(&mut self) {
        let files = (self.reads.take_files)(self.region);
        let Some(of) = self.writes_in() else {
            return;
        };
        let channel_id = of.channel();
        for file in files {
            let id = ambre_bus::next_request();
            let (media_type, size) = (file.media_type(), file.data.len());
            if !self
                .composer
                .uploads_mut()
                .begin(id, of, file.name, media_type, size)
            {
                continue;
            }
            if self.region == Region::Thread {
                self.thread_uploads.borrow_mut().asked.insert(id);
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
        // A send the storage cap refused gives its draft back to the
        // channel's composer, once that holds no other (`MURMURE-862`).
        if self.region == Region::Channel {
            self.take_capped();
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
        if self.region == Region::Channel {
            let held = (self.reads.cap_line)(self.composer.frame_band());
            self.composer
                .hold(held.map(|(channel, room)| (DraftOf::Channel(channel), room)));
        }
        let sent = self.composer.flush(font_cx, writes_in, size, palette);
        self.composer.shelve(&self.reads.drafts);
        if let Some(sent) = sent {
            if let Some(DraftOf::Channel(channel)) = sent.message_to() {
                (self.reads.cap_sent)(channel);
            }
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

    /// Give the draft the storage cap sent back to the composer of its
    /// channel with its files. A composer that holds a draft typed since
    /// keeps it, and the one sent back waits until it empties
    /// (`MURMURE-862`).
    fn take_capped(&mut self) {
        let Some((channel, mut held)) = self.capped.take().or_else(|| (self.reads.take_capped)())
        else {
            return;
        };
        let of = DraftOf::Channel(channel);
        if !self.composer.blank(of) {
            self.capped = Some((channel, held));
            return;
        }
        self.composer
            .uploads_mut()
            .restore(of, std::mem::take(&mut held.attachments));
        self.composer.restore(of, held.draft, ReplyEcho::ThreadOnly);
        self.reads.pipe.focus();
        self.dirty = Repaint::Due;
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
            self.call_hover,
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

    /// What a press at `at` asks of the call. An arrow turns the page, and the pin button of a
    /// participant's tile pins it (`MURMURE-654`, `MURMURE-668`).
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
        // A new tile under the pointer shows its pin button instead (`MURMURE-668`).
        if let InputEvent::PointerMove { at } = *ev {
            let at = Some(on_screen(at));
            if let Some(placed) = self.placed()
                && placed.hovered(at) != placed.hovered(self.call_hover)
            {
                self.dirty = Repaint::Due;
            }
            self.call_hover = at;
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

#[cfg(test)]
mod tests {
    use ambre_bus::{Byte, Char, Octets};
    use ambre_commands::ModifierFold;
    use ambre_core::Count;
    use ambre_core::index::Span;
    use ambre_core::{Flags, Validated};
    use std::cell::Cell;

    use crate::message::{
        HeldReply, HeldSend, Mention, MentionTarget, MessageView, MurmureEvent, StyleMark,
        TextStyle, Unreadable,
    };
    use ambre_bus::conduit::local;
    use ambre_bus::{ContentHash, MediaType};
    use ambre_canvas::theme;
    use ambre_draw::kinetic::LONG_PRESS;
    use ambre_draw::testing::RecordingSurface;

    use super::*;
    use ambre_bus::conduit::{Receiver, Sender};
    use ambre_commands::{KeyChar, KeyState};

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
    use ambre_bus::Authored;
    use ambre_core::{Instant, Ms, PageLoad, TimeSpan};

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
        dropped: Rc<RefCell<Vec<(Region, PickedFile)>>>,
        /// Each file the view opened or saved, and its bytes, oldest first.
        saved: Rc<RefCell<Vec<Saved>>>,
        /// Each warning the view gave the user, oldest first.
        warned: Rc<RefCell<Vec<String>>>,
        /// What the page shows of its call now, `None` out of one (`MURMURE-620`).
        call: Rc<RefCell<Option<crate::ui::call_videos::CallStage>>>,
        /// Each press the view handed the page on its video region, oldest first
        /// (`MURMURE-654`, `MURMURE-668`).
        presses: Rc<RefCell<Vec<crate::ui::call_videos::CallPress>>>,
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
        let clock = Rc::new(Cell::new(Instant::<PageLoad>::new(0.0)));
        let now = Rc::clone(&clock);
        let follows = Rc::clone(&clock);
        let wall_set = Rc::new(Cell::new(None::<Instant<Authored>>));
        let wall = Rc::clone(&wall_set);
        let motion = Rc::new(Cell::new(crate::ui::pictures::Motion::Full));
        let reduced = Rc::clone(&motion);
        let said_log = Rc::new(RefCell::new(Vec::new()));
        let said = Rc::clone(&said_log);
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
        let bars = Rc::new(RefCell::new(Vec::new()));
        let shown_bars = Rc::clone(&bars);
        let press = Rc::new(RefCell::new(None::<(Region, TextStyle)>));
        let pressed = Rc::clone(&press);
        let asked_emoji = Rc::new(RefCell::new(Vec::new()));
        let asks = Rc::clone(&asked_emoji);
        let emoji = Rc::new(RefCell::new(None::<(Region, ambre_bus::Emoji)>));
        let picked_emoji = Rc::clone(&emoji);
        let dropped = Rc::new(RefCell::new(Vec::new()));
        let taken = Rc::clone(&dropped);
        let saved = Rc::new(RefCell::new(Vec::new()));
        let saves = Rc::clone(&saved);
        let warned = Rc::new(RefCell::new(Vec::new()));
        let warns = Rc::clone(&warned);
        let call = Rc::new(RefCell::new(None));
        let received = Rc::clone(&call);
        let presses = Rc::new(RefCell::new(Vec::new()));
        let call_pressed = Rc::clone(&presses);
        let bar = Rc::new(RefCell::new(None::<(Region, BarPress)>));
        let bar_pressed = Rc::clone(&bar);
        let joined = Rc::new(RefCell::new(Vec::new()));
        let joins = Rc::clone(&joined);
        let reads = PageReads {
            pane: Rc::new(move || shown.get()),
            name_of: Rc::new(|_| {
                ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").ok()
            }),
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
                    .partition::<Vec<_>, _>(|(of, _)| *of == region);
                *taken.borrow_mut() = others;
                mine.into_iter().map(|(_, file)| file).collect()
            }),
            take_bar: Rc::new(move |region| {
                let mut pressed = bar_pressed.borrow_mut();
                if pressed.as_ref()?.0 == region {
                    pressed.take().map(|(_, press)| press)
                } else {
                    None
                }
            }),
            channel_name: Rc::new(|_| {
                ambre_core::Validated::<ambre_core::Name>::parse("design").ok()
            }),
            save_file: Rc::new(move |file: &Attachment, data| {
                saves.borrow_mut().push((file.clone(), data));
            }),
            warn: Rc::new(move |text: &str| warns.borrow_mut().push(text.to_owned())),
            call: Rc::new(move || received.borrow().clone()),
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
            bars,
            press,
            asked_emoji,
            emoji,
            dropped,
            saved,
            warned,
            call,
            presses,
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
        let line =
            |view: &MurmureView| view.last_painted().map(|p| p.line_shown == OnScreen::Shown);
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
        let ada = Id::<User>::mint();
        let messages: Vec<_> = (from..from + count)
            .map(|ts| message(ada, Instant::<Authored>::new(ts), "hello"))
            .collect();
        let ev = MurmureEvent::Messages {
            segment: Id::<Segment>::mint(),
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

        segment(&page, channel, 0, 50);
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

    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    /// Drop `name` on the canvas, paint, and return the upload it asked.
    fn drop_file(page: &mut Page, channel: Id<Channel>, name: &str) -> Seq<Request> {
        hand_file(page, Region::Channel, channel, name)
    }

    /// Hand `name` to the composer of `region`, as a drop or an attach does,
    /// paint the page's view, and return the upload it asked.
    fn hand_file(
        page: &mut Page,
        region: Region,
        channel: Id<Channel>,
        name: &str,
    ) -> Seq<Request> {
        page.dropped.borrow_mut().push((
            region,
            PickedFile {
                name: name.to_owned(),
                media_type: MediaType::new(String::new()),
                data: vec![7; 3].into(),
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
        key(
            &mut page,
            Key::Enter,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(0.0),
        );
        frame_with_fonts(&mut page.view);
        let sent = sent_files(&page);
        assert_eq!(sent.len(), 1);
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
        assert_eq!(*page.warned.borrow(), ["a.png could not be attached"]);
    }

    /// A press on a file of the draft takes it off, so the draft sends
    /// nothing of it.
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

    /// A clicked file is asked of the relay under its channel. Its answer
    /// goes to the page, which opens or saves it.
    #[test]
    fn a_file_clicked_is_fetched_and_handed_to_the_page() {
        let channel = Id::<Channel>::mint();
        let mut page = composing(channel);
        let file = Attachment {
            media_ref: Validated::<ContentHash>::parse(HASH).expect("an address"),
            name: "a.png".to_owned(),
            media_type: MediaType::new("image/png".to_owned()),
            size: Count::<Octets>::new(3),
        };
        let pane = MurmurePane::Channel { channel, at: None };
        while page.commands.try_recv().is_ok() {}
        page.view.fetch_file(pane, file.clone());
        let Ok(LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::FetchFile { id, media_ref },
        }) = page.commands.try_recv()
        else {
            panic!("a fetch of the file");
        };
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
                    (y >= top && y < under && *color == Some(ink))
                        .then_some(glyph_count.get() as usize)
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
                command:
                    MurmureCommand::Reply {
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
            .filter(|op| matches!(op, DrawOp::FillPath { color: Some(c) } if *c == palette.header_border))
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
        let (mut page, mut channel_view, _root, _) = threaded(channel);
        while page.commands.try_recv().is_ok() {}
        page.dropped.borrow_mut().push((
            Region::Thread,
            PickedFile {
                name: "a.png".to_owned(),
                media_type: MediaType::new(String::new()),
                data: vec![7; 3].into(),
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
        key(
            &mut page,
            Key::Enter,
            ModifierKeys::NONE,
            Instant::<PageLoad>::new(0.0),
        );
        frame_with_fonts(&mut page.view);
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
        lists
            .last()
            .and_then(|(_, list)| list.as_ref().map(|l| l.entries.as_slice().to_vec()))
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
                DraftWrite::DeleteAll => store.clear(),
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
}
