//! The view of a message region: its lists, its scroll and its pages.

use crate::message::{Attachment, TextStyle};
use crate::message::{Murmure, UiEvent};
use crate::ui::commands::{AskedAll, MessageTarget, PendingEdit};
use crate::ui::composer::{BarPress, Composer, DraftOf};
use crate::ui::drafts::DraftShelf;
use crate::ui::list::{
    Conversations, ListOf, ListRow, MessageList, OnScreen, ReadMarks, RowKey, UnreadLine,
};
use crate::ui::markers::MarkBar;
use crate::ui::mention_list::{MentionEntry, MentionList};
use crate::ui::paint::Painted;
use crate::ui::pictures::Pictures;
use crate::ui::select::Selecting;
use crate::ui::uploads::PickedFile;
use crate::{MurmurePane, Region};
use ambre_bus::{Authored, Feed, Instant, Outbox, Port, Request};
use ambre_canvas::{InputEvent, TextInput, Theme, ThemeControl};
use ambre_core::PageLoad;
use ambre_core::id::{Channel, Document, Id, Message, Segment, User};
use ambre_core::index::{IdxVec, Pos};
use ambre_core::{Css, Px, Seq, SeqKind, Size, Vector, View};
use ambre_draw::kinetic::{Kinetic, ScrollStep};
use ambre_draw::wheel::WheelDeltaMode;
use ambre_draw::{Point, Rect};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::rc::Rc;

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
    /// Go to a pane, as the reply action of a message does: a press on a
    /// reply count opens its thread (`MURMURE-941`).
    pub open: Rc<dyn Fn(MurmurePane)>,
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
    /// Ask before a link opens whose text names another host than its
    /// target. The page opens it on the user's yes alone (`MURMURE-898`).
    pub check_link: Rc<dyn Fn(crate::ui::links::LinkCheck)>,
    /// Show the target of the link under the pointer, or under a long
    /// press; `None` hides it (`MURMURE-899`).
    #[expect(
        clippy::type_complexity,
        reason = "a borrowed target spares a clone on each move of the pointer"
    )]
    pub show_target: Rc<dyn Fn(Option<&ambre_core::LinkUrl>)>,
    /// Show the bar of a message of the region, or hide it.
    pub show_row_bar: Rc<dyn Fn(Region, Option<super::RowBar>)>,
    /// Whether the pointer is over the canvas of the region, or over the bar.
    pub pointing: Rc<dyn Fn(Region) -> super::Pointing>,
    /// The drafts the device keeps, which every region reads before a paint
    /// and writes after it (`MURMURE-210`).
    pub drafts: DraftShelf,
    /// Open the emoji picker on the composer of a region. The flag names
    /// the thread's region (`MURMURE-139`).
    pub ask_emoji: Rc<dyn Fn(Region)>,
    /// Take the emoji the picker picked for the composer. Given `true`, it
    /// takes a pick for the thread's composer alone (`MURMURE-139`).
    pub take_emoji: Rc<dyn Fn(Region) -> Option<ambre_bus::Emoji>>,
    /// Take the files the member dropped, pasted or picked in the region
    /// since the last frame, each with the draft it goes to. The composer of
    /// that region uploads them (`MURMURE-132`, `MURMURE-856`).
    pub take_files: Rc<dyn Fn(Region) -> Vec<(DraftOf, PickedFile)>>,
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
    /// How far down a banner floating over the channel region covers it, zero while none does.
    /// The list starts under it (`MURMURE-872`).
    pub covered_top: Rc<dyn Fn() -> Px<View>>,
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
pub(super) const AT_FRACTION: f32 = 0.25;

/// A draft the storage cap sent back, with its channel (`MURMURE-862`).
pub type CappedDraft = (Id<Channel>, crate::message::HeldSend);

/// The channel whose draft the storage cap holds, and the room its banner
/// takes over the composer (`MURMURE-863`).
pub type CapRoom = (Id<Channel>, Px<View>);

/// How far a focused row may pass an edge of the viewport before the list
/// moves to show it: a rounding, not a scroll.
pub(super) const REVEAL_SLACK: Px<View> = Px::<View>::new(0.5);

/// The size of a region, from the CSS pixels the page gives it. A view
/// pixel is a CSS pixel in size (`CANVAS-032`).
fn view_size(size: ambre_core::Size<ambre_core::Px<ambre_core::CanvasCss>>) -> Size<Px<View>> {
    let (width, height) = (size.width.get() as f32, size.height.get() as f32);
    Size::new(Px::<View>::new(width), Px::<View>::new(height))
}

/// The point `at` in the `f64` of the shapes the list hit-tests.
pub(super) fn on_screen(at: ambre_core::Point<Px<View>>) -> Point {
    Point::new(at.x.get().into(), at.y.get().into())
}

/// A step of `dy` pixels down the list, as the shared model takes a wheel.
pub(super) fn down(dy: Px<Css>) -> Vector<Px<Css>> {
    Vector::new(Px::<Css>::ZERO, dy)
}

/// The way a page key moves the list: up towards the oldest row, down
/// towards the latest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PageStep {
    Up,
    Down,
}

/// Where the list of a region rests (`MURMURE-189`, `MURMURE-190`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Rest {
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
pub(super) enum ListsRevision {}

impl SeqKind for ListsRevision {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ListsRevision");
}

/// The lists every region of the page reads, and a count of their changes.
#[derive(Default)]
pub(super) struct Lists {
    pub(super) conversations: Conversations,
    pub(super) revision: Seq<ListsRevision>,
}

/// How the pointer reached a message. A click opens its actions where the
/// menu falls, and a long press opens them at the finger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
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
pub(super) enum Drag {
    /// The button is down and the pointer has not moved: a release clicks.
    Held,
    /// The pointer moved with the button down: a release ends a selection.
    Moved,
}

/// The uploads of the thread's composer. The channel's region alone reads
/// the page's queue. It hands each answer to one of these uploads on to the
/// thread's region, whose composer holds it (`MURMURE-856`).
#[derive(Default)]
pub(super) struct ThreadUploads {
    pub(super) asked: HashSet<Seq<Request>>,
    pub(super) answered: Vec<UiEvent>,
}

/// The canvas view of a Murmure message region.
pub struct MurmureView {
    /// The events of the Logic thread. The content canvas holds the page's
    /// queue; the thread's cell holds none and reads the lists it fills.
    from_logic: Option<Feed<Infallible, Murmure>>,
    /// The page's one way to write to the Logic thread. The two regions share
    /// it, so a held command keeps its place before what either sends next
    /// (`BUS-011`).
    pub(super) outbox: Option<Rc<RefCell<Outbox<Infallible, Murmure>>>>,
    /// The level a held command raises, which the shell shows (`BUS-016`).
    pub(super) busy_pub: ambre_canvas::BusyPublisher,
    pub(super) reads: PageReads,
    pub(super) lists: Rc<RefCell<Lists>>,
    pub(super) region: Region,
    pub(super) marks: ReadMarks,
    pub(super) unread_line: UnreadLine,
    /// The pane and the revision of the lists this region last painted.
    pub(super) painted: (MurmurePane, Seq<ListsRevision>),
    /// What the last paint did.
    pub(super) last: Option<Painted>,
    pub(super) theme_ctl: ThemeControl,
    pub(super) theme: Theme,
    pub(super) size: Size<Px<View>>,
    /// Where the pointer last was over this region, in its own pixels. `None`
    /// before it came. The hover bar of a message reads it.
    pub(super) hover: Option<Point>,
    /// Where the pointer last was over the video region, in the region's own pixels. The tile
    /// under it shows its pin button (`MURMURE-668`).
    pub(super) call_hover: Option<Point>,
    /// The target of a link the page shows, under the pointer or a long
    /// press (`MURMURE-899`).
    pub(super) link_target: Option<ambre_core::LinkUrl>,
    /// The bar of the message under the pointer, or of the focused one.
    pub(super) bar: super::bar::BarFollow,
    /// When the finger that is down went down, for a long press.
    pub(super) touched_at: Option<Instant<PageLoad>>,
    /// Where the list rests.
    pub(super) rest: Rest,
    /// Whether the row [`Rest::Row`] names is in the list yet.
    pub(super) pending: RestRow,
    /// The first row on screen at the last paint, and its top.
    top_row: Option<(RowKey, ambre_core::Px<ambre_core::View>)>,
    /// The way the last step went: below zero towards the oldest row.
    heading: Px<View>,
    /// The scroll, through the model every application shares
    /// (`MURMURE-417`).
    pub(super) kinetic: Kinetic,
    /// The oldest segment whose predecessor this region asked for.
    pub(super) asked_older: Option<Id<Segment>>,
    /// Where the last paint drew the control back to the latest message,
    /// `None` when the latest message showed (`MURMURE-505`).
    pub(super) jump: Option<Rect>,
    /// The row that holds the focus, `None` before Up or Down
    /// (`MURMURE-205`).
    pub(super) focus: Option<RowKey>,
    /// Whether the next paint brings the row of the focus into view.
    pub(super) reveal: Reveal,
    /// The list and the latest message this region last heard, so a new one
    /// is announced once (`MURMURE-208`).
    #[expect(
        clippy::type_complexity,
        reason = "the lint scores the generics nested in the pair, and no alias may hide them"
    )]
    pub(super) heard: (Option<ListOf>, Option<(Id<Message>, Instant<Authored>)>),
    /// The text selected, and the points of a drag the next paint resolves
    /// (`MURMURE-425`).
    pub(super) selecting: Selecting,
    /// A mouse button holds a drag, and whether it moved yet.
    pub(super) drag: Option<Drag>,
    /// The composer at the foot of the region, `MURMURE-199`. The thread's
    /// region holds one of its own (`MURMURE-523`).
    pub(super) composer: Composer,
    /// The thread's composer while no thread shows. The channel's region
    /// holds it, so a draft outlives the thread's region (`MURMURE-530`).
    parked: Rc<RefCell<Option<Composer>>>,
    /// The files a click asked for, by the request that fetches each. Both
    /// regions share it, and the content canvas reads the answers.
    pub(super) fetching: Rc<RefCell<HashMap<Seq<Request>, Attachment>>>,
    /// The uploads of the thread's composer and their answers, shared by
    /// the two regions.
    pub(super) thread_uploads: Rc<RefCell<ThreadUploads>>,
    /// The pictures the previews show. Both regions share it, and the
    /// content canvas takes the answers.
    pub(super) pictures: Rc<RefCell<Pictures>>,
    /// The faces of the avatars, each drawn in place of the initials of its
    /// user (`PROFILE-003`). Both regions share it.
    pub(super) faces: Rc<RefCell<crate::ui::faces::Faces>>,
    /// When the next frame of a picture this region shows is due, `None`
    /// when none plays (`MURMURE-136`).
    pub(super) next_frame: Option<Instant<PageLoad>>,
    /// The channel on screen this region last ticked, and when.
    pub(super) ticked: Option<(Id<Channel>, Instant<PageLoad>)>,
    /// The `@` list this region last handed the page.
    pub(super) listed: Option<MentionList>,
    /// The format bar this region last handed the page.
    pub(super) barred: Option<MarkBar>,
    /// The version of the shelf the last plan read.
    pub(super) shelf_seen: Seq<crate::ui::drafts::ShelfVersion>,
    /// What the video region shows of the call, as the last plan read it (`MURMURE-620`).
    pub(super) stage: Option<crate::ui::call_videos::CallStage>,
    /// How far down a floating banner covers the region, as the last plan read it
    /// (`MURMURE-872`).
    pub(super) covered: Px<View>,
    /// The draft the storage cap sent back, while the channel's composer
    /// holds one typed since: it waits for the composer to empty
    /// (`MURMURE-862`).
    pub(super) capped: Option<CappedDraft>,
    /// Whether the content changed since the last paint.
    pub(super) dirty: Repaint,
}

ambre_core::define_flag! {
    /// Whether the content of a region changed since its last paint.
    pub(super) enum Repaint {
        /// Nothing changed: the next frame reuses the last paint.
        Clean,
        /// Something changed: the next frame paints the content again.
        Due,
    }

    /// Whether the row a list rests on is in the list yet.
    pub(super) enum RestRow {
        /// The row is in the list, or the list rests on its latest row.
        Listed,
        /// The row is not in the list yet: the list rests on its latest
        /// row until it comes.
        Awaited,
    }

    /// Whether the next paint brings the focused row into view.
    pub(super) enum Reveal {
        /// The focused row stays where it is.
        Settled,
        /// The focus moved: the next paint brings its row into view.
        Due,
    }

    /// Whether a list rests on its latest row, with that row on screen.
    pub(super) enum AtLatest {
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
            link_target: None,
            bar: super::bar::BarFollow::default(),
            touched_at: None,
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
            faces: Rc::default(),
            next_frame: None,
            ticked: None,
            listed: None,
            barred: None,
            shelf_seen: Seq::ZERO,
            stage: None,
            covered: Px::<View>::ZERO,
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
        view.faces = Rc::clone(&self.faces);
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
    pub(super) fn list_height(&self) -> Px<View> {
        (self.below().height - self.composer.band()).max(Px::<View>::ZERO)
    }

    /// Where the list starts: under the video region, and under a banner that floats over the
    /// top of the region (`MURMURE-620`, `MURMURE-872`).
    pub(super) fn list_top(&self) -> Px<View> {
        self.video_band().max(self.covered)
    }

    /// The size the list and the composer lay out in, under the video region. Each of them
    /// reads its own coordinates from the top of it.
    pub(super) fn below(&self) -> Size<Px<View>> {
        Size::new(
            self.size.width,
            (self.size.height - self.list_top()).max(Px::<View>::ZERO),
        )
    }

    /// `at` of the region, in the coordinates of the list and the composer under the video
    /// region.
    pub(super) fn lifted(&self, at: ambre_core::Point<Px<View>>) -> ambre_core::Point<Px<View>> {
        ambre_core::Point::new(at.x, at.y - self.list_top())
    }

    /// `ev` in the coordinates of the list and the composer under the video region.
    pub(super) fn lift(&self, ev: &InputEvent) -> InputEvent {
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
    pub(super) fn video_band(&self) -> Px<View> {
        crate::ui::call_videos::region_height(self.size, self.composer.band(), self.stage.as_ref())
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
        self.bar_waits();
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
    pub(super) fn page(&mut self, step: PageStep) {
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
    pub(super) fn rest_at_latest(&mut self) {
        self.rest = Rest::Latest;
        self.pending = RestRow::Listed;
        self.kinetic.stop();
        self.dirty = Repaint::Due;
    }

    /// Whether `at` falls on the control back to the latest message.
    pub(super) fn on_jump(&self, at: Point) -> bool {
        self.jump.is_some_and(|rect| rect.contains(at))
    }

    /// Rest the list where the pane shows it: at the message it names, a
    /// quarter down, or on the latest row (`MURMURE-150`).
    pub(super) fn rest_on(&mut self, pane: MurmurePane) {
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
        self.bar_leaves();
    }

    /// Keep where the paint left the list, and stop a motion that met an
    /// end of it.
    pub(super) fn settle(&mut self, painted: &Painted, keys: &IdxVec<ListRow, RowKey>) {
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
    pub(super) fn list_of(&self, pane: MurmurePane) -> Option<ListOf> {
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
    pub(super) fn shown<'a>(
        &self,
        talks: &'a Conversations,
        pane: MurmurePane,
    ) -> Option<&'a MessageList> {
        match (self.region, pane) {
            (Region::Channel, pane) => talks.channel(pane.shown_channel()?),
            (Region::Thread, MurmurePane::Thread { channel, root }) => {
                talks.thread(channel, root.message)
            }
            (Region::Thread, _) => None,
        }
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

    /// A Murmure page binds no document, so a route swap changes nothing.
    pub fn set_document(&mut self, _document_id: Id<Document>) {}
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
