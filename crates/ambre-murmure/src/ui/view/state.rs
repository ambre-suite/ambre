//! The view of a message region: its lists, its scroll and its pages.

use super::page_reads::PageReads;
use crate::message::Attachment;
use crate::message::{Murmure, UiEvent};
use crate::ui::composer::Composer;
use crate::ui::list::{
    Conversations, ListOf, ListRow, MessageList, OnScreen, ReadMarks, RowKey, UnreadLine,
};
use crate::ui::markers::MarkBar;
use crate::ui::mention_list::MentionList;
use crate::ui::message_link::LinkedRow;
use crate::ui::paint::Painted;
use crate::ui::pictures::Pictures;
use crate::ui::select::Selecting;
use crate::{MurmurePane, Region};
use ambre_bus::{Authored, Feed, Instant, Outbox, Port, Request};
use ambre_canvas::{InputEvent, Theme, ThemeControl};
use ambre_core::PageLoad;
use ambre_core::id::{Channel, Document, Id, Message, Segment};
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
    /// The row of the link the page followed, as the last frame read it.
    pub(super) linked: Option<LinkedRow>,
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
    /// The room of the line that takes the place of the composer, as the last
    /// plan read it. `None` while the region takes a message (`MURMURE-990`).
    pub(super) shut: Option<Px<View>>,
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
            linked: None,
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
            shut: None,
            capped: None,
            dirty: Repaint::Due,
        }
    }

    /// Reads the rows of the channel on screen, for a test that failed. The
    /// caller keeps it past the view, which the canvas takes.
    pub fn outline(&self) -> impl Fn() -> Vec<String> + use<> {
        let (lists, pane) = (Rc::clone(&self.lists), Rc::clone(&self.reads.pane));
        move || {
            let lists = lists.borrow();
            pane()
                .shown_channel()
                .and_then(|channel| lists.conversations.channel(channel))
                .map(MessageList::outline)
                .unwrap_or_default()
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
        (self.below().height - self.composer.band() - self.shut.unwrap_or(Px::<View>::ZERO))
            .max(Px::<View>::ZERO)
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

    /// Whether the list of the channel stays where the user reads it. A thread,
    /// the members and the pins open beside the channel, or over it. Neither
    /// opening one nor closing it moves the list (`MURMURE-988`). A way back
    /// that names a message brings the list to it.
    pub(super) fn keeps_place(&self, before: MurmurePane, now: MurmurePane) -> bool {
        let beside = |pane| {
            matches!(
                pane,
                MurmurePane::Thread { .. } | MurmurePane::Members { .. } | MurmurePane::Pins { .. }
            )
        };
        self.region == Region::Channel
            && before.shown_channel() == now.shown_channel()
            && (beside(now)
                || (beside(before) && matches!(now, MurmurePane::Channel { at: None, .. })))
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
