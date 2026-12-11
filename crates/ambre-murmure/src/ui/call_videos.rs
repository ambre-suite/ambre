//! The video region of a call in the channel region (the Murmure calls spec, section 3, the
//! video region).
//!
//! While the page is in a call, the channel region gives the call one of three layouts, which the
//! call picks and no menu offers:
//! * the band, a row at the top of the channel region, above the list: pages of five, or three
//!   under the phone width. The member's own tile sits apart at its end, smaller (`MURMURE-684`);
//! * the fill grid, after the fill button: pages of nine, or eight under the phone width. The
//!   own tile takes the last cell (`MURMURE-652`, `MURMURE-686`);
//! * the scene, widened with a received screen or a pin. The screen, else the pinned tile, takes
//!   the region, and a strip of four faces sits beside it, the own tile last (`MURMURE-687`).
//!
//! A tile shows the picture of its member, or its initials while no video of it arrives, with its
//! name below (`MURMURE-651`). Past the page size, arrows turn the page (`MURMURE-654`), and a
//! speaker on another page marks the arrow toward it (`MURMURE-688`). The page asks the SFU for
//! the video of each tile it shows (`MURMURE-667`), up to the count of its width (`MURMURE-704`).
//!
//! The tile of a participant who speaks is outlined (`MURMURE-653`). The own tile marks a mute
//! (`MURMURE-685`). Out of a call, the region takes no height (`MURMURE-621`). This module decides
//! the layout, the tiles and their paint. The render runtime draws the picture of each slot
//! inside its tile (`CALL-015`).
use ambre_core::id::{Id, User};
use ambre_core::index::{Axis, Len, Numbered, Pos, Shown};
use ambre_core::{
    Bounded, Count, FracMs, Instant, MeterLevel, Ordinal, OrdinalKind, PageLoad, Px, TimeSpan,
    VideoSlots, View,
};
use ambre_draw::{Point, Rect};

use crate::ui::call_controls::Microphone;
use crate::ui::paint::{surface_px, view_rect};

/// The painting of the tiles, their chips and marks, and the pager.
mod drawing;
/// The place of each tile in the band, the grid, the scene or the phone layout.
mod placing;
/// The pictures, initials, names and words of the tiles.
mod words;

use drawing::{FACE_BAND, FACE_GRID, FACE_SMALL, INDICATOR_TALL, MUTE_INSET, PIN_SIDE};
pub use drawing::{Pen, paint, paint_marks};
pub use placing::{band_height, covers_composer, place, region_height};
use words::Face;
pub use words::{
    NameOf, Picture, Said, Words, first_name, initials, initials_of, label, videos, words,
};

/// The height the band takes in a tall region: a row of tiles and its margins.
pub const VIDEO_BAND: Px<View> = Px::<View>::new(204.0);

/// The height the band takes under the phone width: a row of three tiles and its margins.
pub const PHONE_BAND: Px<View> = Px::<View>::new(150.0);

/// The height of the foot a filled call keeps under the phone width. The round call controls
/// sit there in place of the composer: a row of 52 pixels, 10 above it and 18 under it.
pub const PHONE_CONTROLS: Px<View> = Px::<View>::new(80.0);

/// The margin of the region around its tiles under the phone width.
const PHONE_MARGIN: Px<View> = Px::<View>::new(8.0);

/// The width of a tile of the strip of a phone over its height: four by five.
const PHONE_STRIP_ASPECT: f32 = 4.0 / 5.0;

/// The width of the member's own tile in the scene of a phone, under the strip.
const PHONE_OWN_WIDTH: Px<View> = Px::<View>::new(96.0);

/// The width of the own tile of a phone scene over its height: three by four.
const PHONE_OWN_ASPECT: f32 = 3.0 / 4.0;

/// The width of the screen of a phone scene over its height: sixteen by ten.
const PHONE_SCREEN_ASPECT: f32 = 16.0 / 10.0;

/// The share of the height of the region the band takes at most, so a short window keeps a list.
const BAND_SHARE: f32 = 0.4;

/// The height the band takes in a tall region while it shows a screen: text needs it.
pub const SCREEN_BAND: Px<View> = Px::<View>::new(480.0);

/// The share of the height of the region a band with a screen takes at most.
const SCREEN_BAND_SHARE: f32 = 0.6;

/// The share of a band with a screen that the row of the participants takes, below the screen.
const CAMERA_ROW_SHARE: f32 = 0.3;

/// The width of the strip of faces of a wide scene, beside the subject.
const STRIP_WIDTH: Px<View> = Px::<View>::new(176.0);

/// The gap between two tiles.
const TILE_GAP: Px<View> = Px::<View>::new(10.0);

/// The gap between two tiles of the strip of a scene.
const STRIP_GAP: Px<View> = Px::<View>::new(8.0);

/// The margin of the region above its tiles and at each side of them.
const MARGIN: Px<View> = Px::<View>::new(10.0);

/// The margin at each side of a row of tiles, past the margin of the region.
const SIDE: Px<View> = Px::<View>::new(2.0);

/// The margin of the band under its tiles, where the dots of its pages sit.
const BAND_FOOT: Px<View> = Px::<View>::new(16.0);

/// The margin of the fill grid under its tiles, where the dots of its pages sit.
const GRID_FOOT: Px<View> = Px::<View>::new(18.0);

/// The room each side of a row or a grid keeps for the arrow that turns the page.
const PAGER_ROOM: Px<View> = Px::<View>::new(30.0);

/// The width of a tile over its height: the aspect of a camera.
const TILE_ASPECT: f32 = 16.0 / 9.0;

/// A count of tiles of the region: `Count<Tiles>`.
pub enum Tiles {}

impl ambre_core::NarrowCount for Tiles {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Tiles");
}

/// A video the SFU forwards becomes the tile that draws it, one for one.
impl ambre_core::Recounts<ambre_core::ReceivedVideos> for Tiles {}

/// The share of the band's area a pinned tile takes at most, at its start (`MURMURE-668`).
const PINNED_SHARE: f32 = 0.5;

/// The largest share of the width of a pinned tile that a tile beside it takes. So the pinned one
/// stays the larger (`MURMURE-668`).
const BESIDE_PINNED: f32 = 0.5;

/// The side of the round arrow that turns the page across a row or a grid (`MURMURE-654`).
const ARROW_SIDE: Px<View> = Px::<View>::new(28.0);

/// The height of the arrow that turns the page down the strip of a scene.
const ARROW_DOWN: Px<View> = Px::<View>::new(24.0);

/// The widest a tile of the band grows.
const BAND_TILE: Px<View> = Px::<View>::new(200.0);

/// The widest the member's own tile grows in the band, so it stays small beside the others.
const OWN_WIDTH: Px<View> = Px::<View>::new(150.0);

/// The height of the member's own tile in the band at its widest: the aspect of 16 by 10.
const OWN_HEIGHT: Px<View> = Px::<View>::new(94.0);

/// The share of the width of the band the member's own tile takes at most.
const OWN_SHARE: f32 = 0.25;

/// How long a member stays outlined after its last speech. A pause between two words keeps the
/// outline (`ambre-spec-budgets.md section 1`, call speaker).
const SPEECH_HOLD: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(600.0);

/// Whether a participant speaks now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Voice {
    /// No speech of the participant arrived lately.
    #[default]
    Quiet,
    /// The participant speaks: its tile is outlined (`MURMURE-653`).
    Speaks,
}

/// The width of the page, one of the widths of the adaptive layout (`MURMURE-162`). It sets the
/// size of the pages, and the page asks for the count of videos of its width (`MURMURE-704`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Width {
    /// Under the phone width.
    Phone,
    /// The phone width or wider: a tablet or a desktop.
    #[default]
    Wider,
}

/// The layout of the video region, which the call picks: no menu offers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    /// A row above the message list, the own tile apart at its end (`MURMURE-684`).
    #[default]
    Band,
    /// The whole height above the composer, a grid that ends on the own tile (`MURMURE-686`).
    Grid,
    /// The whole height, a subject across it and a strip of faces beside it (`MURMURE-687`).
    Scene,
}

impl Layout {
    /// The layout of a call that takes `fill`, with a received screen or not and a pin or not.
    #[must_use]
    pub const fn of(fill: Fill, screen: Subject, pin: Subject) -> Self {
        match (fill, screen, pin) {
            (Fill::Band, _, _) => Self::Band,
            (Fill::Region, Subject::None, Subject::None) => Self::Grid,
            (Fill::Region, _, _) => Self::Scene,
        }
    }

    /// The most other participants a page of this layout shows at `width` (the Murmure calls
    /// spec, section 3, the video region). The fill grid of a desktop shows as many as the SFU
    /// forwards a desktop, and keeps one cell more for the own tile. That count is the call row
    /// of the budgets, written once in `ambre_core::call`. A phone shows three faces in a row,
    /// as its mockup does. The band, the strip of a scene and the strip under the speaker of a
    /// filled call each hold three (`MURMURE-829`).
    #[must_use]
    pub const fn page_size(self, width: Width) -> Count<Tiles> {
        match (self, width) {
            (Self::Band, Width::Wider) => Count::<Tiles>::new(5),
            (Self::Band, Width::Phone) => Count::<Tiles>::new(3),
            (Self::Grid, Width::Wider) => Count::<Tiles>::recount(ambre_core::VIDEOS_PER_RECEIVER),
            (Self::Grid, Width::Phone) => Count::<Tiles>::new(4),
            (Self::Scene, Width::Wider) => Count::<Tiles>::new(4),
            (Self::Scene, Width::Phone) => Count::<Tiles>::new(3),
        }
    }
}

/// Whether the call holds a subject of the scene of one kind: a received screen, or a pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    /// None of that kind.
    None,
    /// One of that kind.
    Held,
}

impl Subject {
    /// `Held` while `value` holds something.
    #[must_use]
    pub const fn of<T>(value: Option<&T>) -> Self {
        match value {
            Some(_) => Self::Held,
            None => Self::None,
        }
    }
}

/// A page of the participants of a call, counted from zero: `Pos<GridPages>` (`MURMURE-654`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GridPages {}

impl Axis for GridPages {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("GridPage");
}

/// A page of the grid as the header names it: counted from one.
impl OrdinalKind for GridPages {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("GridPageNumber");
}

/// The number the header shows for a page: its index plus one.
impl Numbered for GridPages {
    type Number = Ordinal<GridPages>;

    fn number_of(pos: Pos<GridPages>) -> Ordinal<GridPages> {
        Ordinal::<GridPages>::of_index(pos)
    }
}

/// The header shows the count of the pages.
impl Shown for GridPages {}

/// Which way a press turns the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// To the page before.
    Previous,
    /// To the page after.
    Next,
}

impl Turn {
    /// The verb of the page button of the header that turns this way, whose command names the
    /// button.
    #[must_use]
    pub const fn verb(self) -> ambre_commands::CallVerb {
        match self {
            Self::Previous => ambre_commands::CallVerb::PreviousPage,
            Self::Next => ambre_commands::CallVerb::NextPage,
        }
    }
}

/// The way a row of tiles runs: across the region, or down a strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Axis2 {
    /// Left to right: the band, the grid, and the strip of a narrow scene.
    #[default]
    Across,
    /// Top to bottom: the strip of a wide scene.
    Down,
}

/// What a press on the video region asks of the page. Neither writes into the channel
/// (`MURMURE-670`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallPress {
    /// An arrow: show the page before or after (`MURMURE-654`).
    Turn(Turn),
    /// The pin button of a participant's tile: pin it, or unpin it when it is pinned
    /// (`MURMURE-668`).
    Pin(Id<User>),
}

/// Which page shows, and how many the call holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paging {
    /// The page shown, within the pages.
    pub page: Pos<GridPages>,
    /// How many pages the call holds: one at least.
    pub pages: Len<GridPages>,
}

impl Paging {
    /// The page a turn shows: the turns stop at the first and at the last page.
    #[must_use]
    pub fn turned(self, turn: Turn) -> Pos<GridPages> {
        match turn {
            Turn::Previous => self.page.prev().unwrap_or(self.page),
            Turn::Next => self.page.next().within(self.pages),
        }
    }
}

/// The members one page shows: the pinned one apart, then the tiles of the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid {
    /// The pinned member, while it is in the call.
    pub pinned: Option<Id<User>>,
    /// The members of the tiles of the page, in the order the call admitted them.
    pub shown: Vec<Id<User>>,
    /// The page shown, and the count of pages.
    pub paging: Paging,
    /// The members on the pages before the one shown, then those on the pages after.
    pub off: Off,
}

/// The members a page leaves out, by side: a speaker among them marks its arrow
/// (`MURMURE-688`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Off {
    /// The members of the pages before.
    pub before: Vec<Id<User>>,
    /// The members of the pages after.
    pub after: Vec<Id<User>>,
}

/// The members whose video the page asks of the SFU: exactly those whose tile the page shows,
/// the pinned one first and large (`MURMURE-667`, `MURMURE-668`). The width of the page sets
/// the count of videos the choice names (`MURMURE-704`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    /// The members, in the order of the page.
    pub members: Vec<Id<User>>,
    /// The member the page shows large: the pinned one.
    pub large: Option<Id<User>>,
    /// The width of the page.
    pub width: Width,
}

/// The page `page` of `others`, the other participants in the order the call admitted them, in
/// `layout` at `width`. The pinned member is apart: in the band it takes a place of the page, and
/// in the scene it is the subject. A page past the last shows the last. A pin of a member out of
/// the call pins nobody.
#[must_use]
pub fn grid(
    others: &[Id<User>],
    pinned: Option<Id<User>>,
    page: Pos<GridPages>,
    layout: Layout,
    width: Width,
) -> Grid {
    let pinned = pinned.filter(|member| others.contains(member));
    let rest: Vec<Id<User>> = others
        .iter()
        .copied()
        .filter(|member| Some(*member) != pinned)
        .collect();
    let size = usize::try_from(layout.page_size(width).get()).unwrap_or(1);
    let taken = usize::from(pinned.is_some() && layout == Layout::Band);
    let cells = size.saturating_sub(taken).max(1);
    let pages = Len::<GridPages>::of(rest.len().div_ceil(cells).max(1));
    let page = page.within(pages);
    let start = page.to_usize() * cells;
    let shown = rest.iter().skip(start).take(cells).copied().collect();
    let off = Off {
        before: rest.iter().take(start).copied().collect(),
        after: rest.iter().skip(start + cells).copied().collect(),
    };
    Grid {
        pinned,
        shown,
        paging: Paging { page, pages },
        off,
    }
}

impl Grid {
    /// The members whose video a page of `width` asks for: the pinned one first and large, then
    /// each tile of the page (`MURMURE-667`, `MURMURE-704`).
    #[must_use]
    pub fn wanted(&self, width: Width) -> Wanted {
        Wanted {
            members: self.pinned.iter().chain(&self.shown).copied().collect(),
            large: self.pinned,
            width,
        }
    }
}

/// One other participant of the call of the page, as the video region shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Participant {
    /// The member, whose name and initials the tile shows.
    pub member: Id<User>,
    /// The video slot whose picture the tile draws, while one carries the member.
    pub video: Option<Pos<VideoSlots>>,
    /// Whether the member speaks now.
    pub voice: Voice,
}

/// The member's own tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Own {
    /// The member, whose initials the tile shows while its camera is off.
    pub member: Option<Id<User>>,
    /// The slot of the member's own camera, while it goes into the call: the tile draws it
    /// mirrored (`MURMURE-656`).
    pub video: Option<Pos<VideoSlots>>,
    /// Whether the microphone of the member sends: a muted one marks the tile.
    pub microphone: Microphone,
}

/// How much of the channel region the call takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fill {
    /// A band at the top of the channel region, above the message list.
    #[default]
    Band,
    /// The whole height above the composer: the list gives all of it up (`MURMURE-657`).
    Region,
}

impl Fill {
    /// The other way: the press of the fill button.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Band => Self::Region,
            Self::Region => Self::Band,
        }
    }

    /// The fill once the screen of the call went from `before` to `now`. The first picture of
    /// a screen widens the call into the scene (`MURMURE-692`). A screen that goes on leaves the
    /// fill alone, so a member who brought the band back keeps it until another share starts
    /// (`MURMURE-694`).
    #[must_use]
    pub const fn after_screen(self, before: Subject, now: Subject) -> Self {
        match (before, now) {
            (Subject::None, Subject::Held) => Self::Region,
            _ => self,
        }
    }

    /// The verb a press of the fill button performs, whose command names the button
    /// (`CHROME-256`).
    #[must_use]
    pub const fn verb(self) -> ambre_commands::CallVerb {
        match self {
            Self::Band => ambre_commands::CallVerb::Fill,
            Self::Region => ambre_commands::CallVerb::Shrink,
        }
    }
}

/// What the video region shows of the call of the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallStage {
    /// The other participants, in the order the call admitted them.
    pub others: Vec<Participant>,
    /// The page the member turned to (`MURMURE-654`).
    pub page: Pos<GridPages>,
    /// The participant the member pinned (`MURMURE-668`).
    pub pinned: Option<Id<User>>,
    /// The screen slot, while a received screen holds a picture.
    pub screen: Option<Pos<VideoSlots>>,
    /// The member whose screen the slot carries, once the page knows it: the scene names it.
    pub sharer: Option<Id<User>>,
    /// The member's own tile.
    pub own: Own,
    /// How much of the channel region the call takes.
    pub fill: Fill,
    /// The width of the page.
    pub width: Width,
}

impl CallStage {
    /// The layout the region takes.
    #[must_use]
    pub fn layout(&self) -> Layout {
        let pinned = self.pinned.filter(|m| self.participant(*m).is_some());
        Layout::of(
            self.fill,
            Subject::of(self.screen.as_ref()),
            Subject::of(pinned.as_ref()),
        )
    }

    /// The page the region shows.
    #[must_use]
    pub fn grid(&self) -> Grid {
        let others: Vec<Id<User>> = self.others.iter().map(|p| p.member).collect();
        grid(&others, self.pinned, self.page, self.layout(), self.width)
    }

    /// The members whose video the page asks for, and its width (`MURMURE-667`, `MURMURE-704`).
    #[must_use]
    pub fn wanted(&self) -> Wanted {
        self.grid().wanted(self.width)
    }

    /// The participant `member`, while it is in the call.
    fn participant(&self, member: Id<User>) -> Option<Participant> {
        self.others.iter().copied().find(|p| p.member == member)
    }

    /// Whether a member of `members` speaks now.
    fn speaks_among(&self, members: &[Id<User>]) -> Voice {
        let speaks = members
            .iter()
            .filter_map(|m| self.participant(*m))
            .any(|p| p.voice == Voice::Speaks);
        if speaks { Voice::Speaks } else { Voice::Quiet }
    }
}

/// Whose tile a tile is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    /// The tile of another participant.
    Member(Id<User>),
    /// The member's own tile.
    Own,
}

/// One tile of the region.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tile {
    /// Whose tile it is.
    pub who: Who,
    /// The whole tile: its picture and its name strip.
    pub frame: Rect,
    /// The box the picture or the initials take, above the name strip.
    pub picture: Rect,
    /// The video slot whose picture the tile draws.
    pub video: Option<Pos<VideoSlots>>,
    /// Whether its member speaks now.
    pub voice: Voice,
}

impl Tile {
    /// The box of the pin button, at the top right of the tile of another participant. The
    /// member's own tile has none (`MURMURE-668`).
    #[must_use]
    pub fn pin_button(&self) -> Option<Rect> {
        let Who::Member(_) = self.who else {
            return None;
        };
        let inset = surface_px(MUTE_INSET).get();
        let side = surface_px(PIN_SIDE).get();
        let (right, top) = (self.frame.x1 - inset, self.frame.y0 + inset);
        Some(Rect::new(right - side, top, right, top + side))
    }
}

/// One arrow that turns the page: its box, and whether a member of the pages it turns to speaks
/// (`MURMURE-688`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arrow {
    /// The box of the arrow.
    pub frame: Rect,
    /// `Speaks` while a member of the pages it turns to speaks: the arrow is marked.
    pub voice: Voice,
}

/// The arrows of more than one page: each one while it turns to another page (`MURMURE-654`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pager {
    /// The arrow to the page before.
    pub previous: Option<Arrow>,
    /// The arrow to the page after.
    pub next: Option<Arrow>,
    /// The way the arrows run.
    pub axis: Axis2,
}

impl Pager {
    /// Each arrow, and the way it turns.
    fn arrows(self) -> impl Iterator<Item = (Turn, Arrow)> {
        let previous = self.previous.map(|a| (Turn::Previous, a));
        let next = self.next.map(|a| (Turn::Next, a));
        previous.into_iter().chain(next)
    }

    /// The turn of the arrow at `at`, if any.
    #[must_use]
    pub fn at(self, at: Point) -> Option<Turn> {
        self.arrows()
            .find(|(_, arrow)| arrow.frame.contains(at))
            .map(|(turn, _)| turn)
    }
}

/// Where each thing of the region lies.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Placed {
    /// The layout the region takes.
    pub layout: Layout,
    /// The frame of the received screen, and its slot.
    pub screen: Option<(Pos<VideoSlots>, Rect)>,
    /// The tiles of the participants: the pinned one first, the member's own last.
    pub tiles: Vec<Tile>,
    /// The arrows that turn the page, when the call holds more than one.
    pub pager: Pager,
    /// The box of the dots and the count of the pages, when the call holds more than one
    /// (`MURMURE-654`).
    pub indicator: Option<Rect>,
}

impl Placed {
    /// What a press at `at` asks of the page: an arrow turns the page, and the pin button of
    /// another participant's tile pins it. A press elsewhere on a tile asks nothing
    /// (`MURMURE-654`, `MURMURE-668`).
    #[must_use]
    pub fn press_at(&self, at: Point) -> Option<CallPress> {
        if let Some(turn) = self.pager.at(at) {
            return Some(CallPress::Turn(turn));
        }
        self.tiles.iter().find_map(|t| match t.who {
            Who::Member(member) if t.pin_button().is_some_and(|b| b.contains(at)) => {
                Some(CallPress::Pin(member))
            }
            _ => None,
        })
    }

    /// The tile of another participant under `at`, whose pin button shows (`MURMURE-668`).
    #[must_use]
    pub fn hovered(&self, at: Option<Point>) -> Option<Id<User>> {
        let at = at?;
        self.tiles.iter().find_map(|t| match t.who {
            Who::Member(member) if t.frame.contains(at) => Some(member),
            _ => None,
        })
    }
}

/// Where the region lies in the channel region.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    /// The top of the region.
    pub top: Px<View>,
    /// The height of the region.
    pub height: Px<View>,
    /// The width of the channel region.
    pub width: Px<View>,
}

/// A box of the region, in the painter's pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Area {
    left: Px<View>,
    top: Px<View>,
    width: Px<View>,
    height: Px<View>,
}

impl Area {
    /// The box inside, `top` under its top, `side` in from each side and `foot` over its foot.
    fn inset(self, top: Px<View>, side: Px<View>, foot: Px<View>) -> Self {
        Self {
            left: self.left + side,
            top: self.top + top,
            width: (self.width - side * 2.0).max(Px::<View>::ZERO),
            height: (self.height - top - foot).max(Px::<View>::ZERO),
        }
    }

    /// The right side of the box.
    fn right(self) -> Px<View> {
        self.left + self.width
    }

    /// The foot of the box.
    fn bottom(self) -> Px<View> {
        self.top + self.height
    }

    /// The box as a rectangle of the surface.
    fn rect(self) -> Rect {
        view_rect(self.left, self.top, self.right(), self.bottom())
    }
}

/// Who spoke last, by member. The page reads the level of each received audio slot. A member
/// whose level passed the level of speech stays outlined for the hold (`MURMURE-653`). Nothing
/// of it leaves the page (`ZK-025`).
#[derive(Debug, Default)]
pub struct Voices {
    /// The instant each member last spoke, once per member.
    heard: Vec<(Id<User>, Instant<PageLoad>)>,
}

impl Voices {
    /// Reads `level`, the level of the audio slot that carries `member`, at `now`.
    pub fn hear(&mut self, member: Id<User>, level: Bounded<MeterLevel>, now: Instant<PageLoad>) {
        if level < Bounded::<MeterLevel>::SPEECH {
            return;
        }
        self.heard.retain(|(m, _)| *m != member);
        self.heard.push((member, now));
    }

    /// Whether `member` speaks at `now`.
    #[must_use]
    pub fn of(&self, member: Id<User>, now: Instant<PageLoad>) -> Voice {
        let speaks = self
            .heard
            .iter()
            .any(|(m, at)| *m == member && (now - *at) < SPEECH_HOLD);
        if speaks { Voice::Speaks } else { Voice::Quiet }
    }

    /// The member who spoke last, whether the hold of the outline still runs or not.
    #[must_use]
    pub fn latest(&self) -> Option<Id<User>> {
        self.heard.last().map(|(member, _)| *member)
    }

    /// Forgets every voice: the call ended.
    pub fn clear(&mut self) {
        self.heard.clear();
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "call_videos_tests.rs"]
mod tests;
