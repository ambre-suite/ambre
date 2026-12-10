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

use ambre_canvas::TextCache;
use ambre_canvas::theme::{FONT_BODY, FONT_HERO, FONT_SMALL, FONT_XS};
use ambre_canvas::video::{Facing, Fit};
use ambre_core::id::{Id, User};
use ambre_core::index::{Axis, Len, Numbered, Pos, Shown};
use ambre_core::{
    Bounded, Count, DisplayName, FracMs, Instant, MeterLevel, Ordinal, OrdinalKind, PageLoad, Px,
    Size, Surface, TimeSpan, Validated, VideoSlots, View,
};
use ambre_draw::{
    Affine, BezPath, Brush, Color, DrawSurface, FontContext, Point, Rect, Stroke, peer_color,
};

use crate::ui::call_controls::Microphone;
use crate::ui::paint::{
    draw, fill_rounded, painter_px, rounded, shape, surface_px, text_height, text_width, view_rect,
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

/// The radius of the corners of a tile.
const TILE_CORNER: Px<View> = Px::<View>::new(14.0);

/// The radius of the corners of the frame of a screen.
const SCREEN_CORNER: Px<View> = Px::<View>::new(12.0);

/// The distance of the name chip of a tile from its corner.
const CHIP_INSET: Px<View> = Px::<View>::new(8.0);

/// The height of the name chip of a tile.
const CHIP_TALL: Px<View> = Px::<View>::new(20.0);

/// The space at each end of the words of a chip.
const CHIP_PAD: Px<View> = Px::<View>::new(8.0);

/// The width a chip lays its words in: wider than any tile, so a name never wraps.
const CHIP_LINE: Px<View> = Px::<View>::new(4096.0);

/// The radius of the corners of a chip.
const CHIP_CORNER: Px<View> = Px::<View>::new(7.0);

/// The width of the ring of a tile whose member speaks.
const SPEAKER_OUTLINE: Px<View> = Px::<View>::new(2.5);

/// How far the halo of a speaker reaches past its tile.
const SPEAKER_HALO: Px<View> = Px::<View>::new(6.0);

/// The side of the mark of a mute on the member's own tile.
const MUTE_SIDE: Px<View> = Px::<View>::new(22.0);

/// The distance of the mark of a mute from the corner of the tile.
const MUTE_INSET: Px<View> = Px::<View>::new(7.0);

/// The side of the round face of a tile without video, in the band.
const FACE_BAND: Px<View> = Px::<View>::new(64.0);

/// The side of the round face of a tile without video, in the fill grid.
const FACE_GRID: Px<View> = Px::<View>::new(96.0);

/// The side of the round face of a small tile without video: the own tile and the strip.
const FACE_SMALL: Px<View> = Px::<View>::new(40.0);

/// The side of a dot of the page indicator.
const DOT: Px<View> = Px::<View>::new(6.0);

/// The height of the page indicator.
const INDICATOR_TALL: Px<View> = Px::<View>::new(20.0);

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
    /// The tile of a participant: pin it, or unpin it when it is pinned (`MURMURE-668`).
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
    /// What a press at `at` asks of the page: an arrow turns the page, and the tile of another
    /// participant pins it (`MURMURE-654`, `MURMURE-668`).
    #[must_use]
    pub fn press_at(&self, at: Point) -> Option<CallPress> {
        if let Some(turn) = self.pager.at(at) {
            return Some(CallPress::Turn(turn));
        }
        self.tiles
            .iter()
            .find(|t| t.frame.contains(at))
            .and_then(|t| match t.who {
                Who::Member(member) => Some(CallPress::Pin(member)),
                Who::Own => None,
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

/// The height of the band in a region of `size` that shows `stage`: none out of a call
/// (`MURMURE-621`).
pub fn band_height(size: Size<Px<View>>, stage: Option<&CallStage>) -> Px<View> {
    let Some(stage) = stage else {
        return Px::<View>::ZERO;
    };
    if stage.screen.is_some() {
        return SCREEN_BAND.min(size.height * SCREEN_BAND_SHARE);
    }
    let band = match stage.width {
        Width::Phone => PHONE_BAND,
        Width::Wider => VIDEO_BAND,
    };
    band.min(size.height * BAND_SHARE)
}

/// Whether the call of `stage` takes the place of the composer. A filled call does so under the
/// phone width, and its round call controls sit at the foot of the region (`MURMURE-832`).
#[must_use]
pub fn covers_composer(stage: &CallStage) -> bool {
    stage.width == Width::Phone && stage.layout() != Layout::Band
}

/// The height of the video region in a region of `size`, whose composer takes `composer`. A
/// filled call takes the whole height above the composer (`MURMURE-657`), and a band its own.
pub fn region_height(
    size: Size<Px<View>>,
    composer: Px<View>,
    stage: Option<&CallStage>,
) -> Px<View> {
    match stage.map(|s| s.fill) {
        Some(Fill::Region) => (size.height - composer).max(Px::<View>::ZERO),
        Some(Fill::Band) | None => band_height(size, stage),
    }
}

/// How cells may lie: in one row, or in three rows at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lanes {
    /// One row: the band and the strip of a narrow scene.
    Row,
    /// The fill grid: two columns up to four tiles, three up to six, four past six, as the
    /// mockup lays them (`MURMURE-686`).
    Grid,
}

/// Where each thing of `stage` lies in the region `at`, by its layout.
pub fn place(at: Band, stage: &CallStage) -> Placed {
    if at.height <= Px::<View>::ZERO {
        return Placed::default();
    }
    let area = Area {
        left: Px::<View>::ZERO,
        top: at.top,
        width: at.width,
        height: at.height,
    };
    let grid = stage.grid();
    let layout = stage.layout();
    // A filled call of a phone keeps its foot for the round call controls (`MURMURE-832`).
    let area = match (stage.width, layout) {
        (Width::Phone, Layout::Grid | Layout::Scene) => Area {
            height: (area.height - PHONE_CONTROLS).max(Px::<View>::ZERO),
            ..area
        },
        _ => area,
    };
    let placed = match (layout, stage.width) {
        (Layout::Band, _) => place_band(area, stage, &grid),
        (Layout::Grid, Width::Wider) => place_grid(area, stage, &grid),
        (Layout::Grid, Width::Phone) => {
            let shown = shown_of(stage, &grid);
            let speaker = shown
                .iter()
                .find(|p| p.voice == Voice::Speaks)
                .or(shown.first())
                .copied();
            place_speaker(area, stage, &grid, speaker)
        }
        (Layout::Scene, _) => place_scene(area, stage, &grid),
    };
    Placed { layout, ..placed }
}

/// The band: a row of tiles above the list, a received screen above the row
/// (`MURMURE-629`). The own tile takes the right end, smaller, on the foot of the row
/// (`MURMURE-684`). A pinned participant takes a larger tile at the start of the row
/// (`MURMURE-668`). Past one page, an arrow takes each end of the row, and the dots of the
/// pages its foot (`MURMURE-654`).
fn place_band(area: Area, stage: &CallStage, grid: &Grid) -> Placed {
    // A phone draws the band of its mockup: a row of three across the width. The own tile
    // stays out, so the faces of the others take its room (`MURMURE-830`).
    let (inner, cap) = match stage.width {
        Width::Wider => (area.inset(MARGIN, MARGIN + SIDE, BAND_FOOT), BAND_TILE),
        Width::Phone => (
            area.inset(PHONE_MARGIN, PHONE_MARGIN, PHONE_MARGIN),
            area.width,
        ),
    };
    let (screen, people) = match stage.screen {
        Some(slot) => {
            let row = inner.height * CAMERA_ROW_SHARE;
            let screen = Area {
                height: (inner.height - row - TILE_GAP).max(Px::<View>::ZERO),
                ..inner
            };
            let people = Area {
                top: inner.bottom() - row,
                height: row,
                ..inner
            };
            (Some((slot, screen.rect())), people)
        }
        None => (None, inner),
    };
    let (own_frame, row) = match stage.width {
        Width::Wider => own_corner(people),
        Width::Phone => (None, people),
    };
    let mut tiles = Vec::new();
    let (row, widest) = match grid.pinned.and_then(|m| stage.participant(m)) {
        Some(pinned) => {
            let (frame, rest) = pinned_side(row);
            let widest = frame.map(|f| painter_px(Px::<Surface>::new(f.width())) * BESIDE_PINNED);
            if let Some(frame) = frame {
                tiles.push(tile(
                    Who::Member(pinned.member),
                    frame,
                    pinned.video,
                    pinned.voice,
                ));
            }
            (rest, widest)
        }
        None => (row, None),
    };
    let (pager, row, indicator) = pager(row, stage, grid, Axis2::Across);
    let shown = shown_of(stage, grid);
    // Beside a pinned tile, each tile stays smaller than it, both ways.
    let (widest, row) = match widest {
        Some(w) => {
            let tall = (w / TILE_ASPECT).min(row.height);
            let row = Area {
                top: row.top + (row.height - tall) / 2.0,
                height: tall,
                ..row
            };
            (w.min(cap), row)
        }
        None => (cap, row),
    };
    let frames = row_cells(row, Count::<Tiles>::of(shown.len()), widest);
    tiles.extend(
        shown
            .iter()
            .zip(&frames)
            .map(|(p, frame)| tile(Who::Member(p.member), *frame, p.video, p.voice)),
    );
    if let Some(frame) = own_frame {
        tiles.push(tile(Who::Own, frame, stage.own.video, Voice::Quiet));
    }
    Placed {
        screen,
        tiles,
        pager,
        indicator,
        ..Placed::default()
    }
}

/// The fill grid: the tiles of the page, then the own tile in the last cell, at the size of every
/// cell. The count of the tiles sets the columns, and the cells fill the region
/// (`MURMURE-652`, `MURMURE-686`).
fn place_grid(area: Area, stage: &CallStage, grid: &Grid) -> Placed {
    let inner = area.inset(MARGIN, MARGIN + SIDE, GRID_FOOT);
    // The grid keeps the room of the arrows on one page too, so a turn moves no tile.
    let (pager, _, indicator) = pager(inner, stage, grid, Axis2::Across);
    let area = inner.inset(Px::<View>::ZERO, PAGER_ROOM, Px::<View>::ZERO);
    let shown = shown_of(stage, grid);
    let frames = cells(area, Count::<Tiles>::of(shown.len() + 1), Lanes::Grid);
    let mut tiles: Vec<Tile> = shown
        .iter()
        .zip(&frames)
        .map(|(p, frame)| tile(Who::Member(p.member), *frame, p.video, p.voice))
        .collect();
    if let Some(frame) = frames.get(shown.len()) {
        tiles.push(tile(Who::Own, *frame, stage.own.video, Voice::Quiet));
    }
    Placed {
        tiles,
        pager,
        indicator,
        ..Placed::default()
    }
}

/// The scene: the screen, else the pinned tile, across the region in a frame. A strip of faces
/// sits beside it, or under it on a phone, the own tile last (`MURMURE-687`, `MURMURE-652`).
fn place_scene(area: Area, stage: &CallStage, grid: &Grid) -> Placed {
    if stage.width == Width::Phone {
        return match stage.screen {
            Some(slot) => place_phone_screen(area, stage, grid, slot),
            None => {
                let pinned = grid.pinned.and_then(|m| stage.participant(m));
                place_speaker(area, stage, grid, pinned)
            }
        };
    }
    let inner = area.inset(MARGIN, MARGIN, MARGIN);
    let side = STRIP_WIDTH.min(inner.width * OWN_SHARE);
    let subject = Area {
        width: (inner.width - side - TILE_GAP).max(Px::<View>::ZERO),
        ..inner
    };
    let strip = Area {
        left: inner.right() - side,
        width: side,
        ..inner
    };
    let axis = Axis2::Down;
    let mut tiles = Vec::new();
    let screen = match stage.screen {
        Some(slot) => Some((slot, subject.rect())),
        None => {
            if let Some(pinned) = grid.pinned.and_then(|m| stage.participant(m)) {
                tiles.push(tile(
                    Who::Member(pinned.member),
                    subject.rect(),
                    pinned.video,
                    pinned.voice,
                ));
            }
            None
        }
    };
    let (pager, strip, indicator) = pager(strip, stage, grid, axis);
    let shown = shown_of(stage, grid);
    let frames = strip_cells(strip, Count::<Tiles>::of(shown.len() + 1), axis);
    tiles.extend(
        shown
            .iter()
            .zip(&frames)
            .map(|(p, frame)| tile(Who::Member(p.member), *frame, p.video, p.voice)),
    );
    if let Some(frame) = frames.get(shown.len()) {
        tiles.push(tile(Who::Own, *frame, stage.own.video, Voice::Quiet));
    }
    Placed {
        screen,
        tiles,
        pager,
        indicator,
        ..Placed::default()
    }
}

/// The filled call of a phone, as its mockup draws it: `subject` large across the region. A
/// strip of three faces under it holds the other tiles of the page. The own tile shows nowhere, so
/// the faces of the others take its room. The subject is the pinned participant, else the one
/// who speaks, else the first of the page (`MURMURE-831`).
fn place_speaker(
    area: Area,
    stage: &CallStage,
    grid: &Grid,
    subject: Option<Participant>,
) -> Placed {
    let inner = area.inset(PHONE_MARGIN, PHONE_MARGIN, PHONE_MARGIN);
    let rest: Vec<Participant> = shown_of(stage, grid)
        .into_iter()
        .filter(|p| subject.is_none_or(|s| s.member != p.member))
        .collect();
    let strip_tall = phone_strip_tall(inner.width);
    let (big, strip) = if rest.is_empty() && grid.paging.pages <= Len::<GridPages>::ONE {
        (inner, None)
    } else {
        let strip = Area {
            top: inner.bottom() - strip_tall,
            height: strip_tall,
            ..inner
        };
        let big = Area {
            height: (inner.height - strip_tall - STRIP_GAP).max(Px::<View>::ZERO),
            ..inner
        };
        (big, Some(strip))
    };
    let mut tiles = Vec::new();
    if let Some(s) = subject {
        tiles.push(tile(Who::Member(s.member), big.rect(), s.video, s.voice));
    }
    let Some(strip) = strip else {
        return Placed {
            tiles,
            ..Placed::default()
        };
    };
    let (pager, strip, indicator) = pager(strip, stage, grid, Axis2::Across);
    let frames = phone_strip(strip, Count::<Tiles>::of(rest.len()));
    tiles.extend(
        rest.iter()
            .zip(&frames)
            .map(|(p, frame)| tile(Who::Member(p.member), *frame, p.video, p.voice)),
    );
    Placed {
        tiles,
        pager,
        indicator,
        ..Placed::default()
    }
}

/// The scene of a phone with a received screen, as its mockup draws it. The screen lies across
/// the top at sixteen by ten, with a strip of three faces under it. The own tile lies under the
/// strip, at the right (`MURMURE-833`).
fn place_phone_screen(area: Area, stage: &CallStage, grid: &Grid, slot: Pos<VideoSlots>) -> Placed {
    let inner = area.inset(PHONE_MARGIN, PHONE_MARGIN, PHONE_MARGIN);
    let screen = Area {
        height: (inner.width / PHONE_SCREEN_ASPECT).min(inner.height),
        ..inner
    };
    let strip = Area {
        top: screen.bottom() + STRIP_GAP,
        height: phone_strip_tall(inner.width)
            .min((inner.bottom() - screen.bottom() - STRIP_GAP).max(Px::<View>::ZERO)),
        ..inner
    };
    let (pager, row, indicator) = pager(strip, stage, grid, Axis2::Across);
    let shown = shown_of(stage, grid);
    let frames = phone_strip(row, Count::<Tiles>::of(shown.len()));
    let mut tiles: Vec<Tile> = shown
        .iter()
        .zip(&frames)
        .map(|(p, frame)| tile(Who::Member(p.member), *frame, p.video, p.voice))
        .collect();
    let own_top = strip.bottom() + STRIP_GAP;
    let own_tall = PHONE_OWN_WIDTH / PHONE_OWN_ASPECT;
    if own_top + own_tall <= inner.bottom() {
        let right = inner.right();
        let frame = view_rect(right - PHONE_OWN_WIDTH, own_top, right, own_top + own_tall);
        tiles.push(tile(Who::Own, frame, stage.own.video, Voice::Quiet));
    }
    Placed {
        screen: Some((slot, screen.rect())),
        tiles,
        pager,
        indicator,
        ..Placed::default()
    }
}

/// The height of the strip of a phone across `width`: three tiles of four by five and their
/// gaps.
fn phone_strip_tall(width: Px<View>) -> Px<View> {
    phone_strip_wide(width) / PHONE_STRIP_ASPECT
}

/// The width of a tile of the strip of a phone across `width`.
fn phone_strip_wide(width: Px<View>) -> Px<View> {
    ((width - STRIP_GAP * 2.0) / 3.0).max(Px::<View>::ZERO)
}

/// `count` tiles of the strip of a phone in `area`, from its left. Each tile takes a third of
/// the strip, and its whole height.
fn phone_strip(area: Area, count: Count<Tiles>) -> Vec<Rect> {
    let wide = phone_strip_wide(area.width);
    let Ok(count) = u16::try_from(count.get()) else {
        return Vec::new();
    };
    if wide <= Px::<View>::ZERO || area.height <= Px::<View>::ZERO {
        return Vec::new();
    }
    (0..count)
        .map(|i| {
            let x = area.left + (wide + STRIP_GAP) * f32::from(i);
            view_rect(x, area.top, x + wide, area.bottom())
        })
        .collect()
}

/// The participants of the tiles of the page, in its order.
fn shown_of(stage: &CallStage, grid: &Grid) -> Vec<Participant> {
    grid.shown
        .iter()
        .filter_map(|m| stage.participant(*m))
        .collect()
}

/// The tile of a pinned participant at the left of `area`, and the area the row keeps beside
/// it (`MURMURE-668`).
fn pinned_side(area: Area) -> (Option<Rect>, Area) {
    let side = Area {
        width: area.width * PINNED_SHARE,
        ..area
    };
    let frame = cells(side, Count::<Tiles>::new(1), Lanes::Row)
        .first()
        .copied();
    let taken = frame.map_or(Px::<View>::ZERO, |f| {
        painter_px(Px::<Surface>::new(f.x1)) - area.left + TILE_GAP
    });
    let rest = Area {
        left: area.left + taken,
        width: (area.width - taken).max(Px::<View>::ZERO),
        ..area
    };
    (frame, rest)
}

/// The arrows of more than one page at each end of `area` along `axis`. It answers them, the
/// area the tiles keep between them, and the box of the dots of the pages. An arrow shows while
/// it turns to another page (`MURMURE-654`). A member who speaks on those pages marks it
/// (`MURMURE-688`).
fn pager(area: Area, stage: &CallStage, grid: &Grid, axis: Axis2) -> (Pager, Area, Option<Rect>) {
    let paging = grid.paging;
    let room = match axis {
        Axis2::Across => area.width,
        Axis2::Down => area.height,
    };
    let reserved = match axis {
        Axis2::Across => PAGER_ROOM,
        Axis2::Down => ARROW_DOWN + STRIP_GAP,
    };
    if paging.pages <= Len::<GridPages>::ONE || room <= reserved * 2.0 {
        let pager = Pager {
            axis,
            ..Pager::default()
        };
        return (pager, area, None);
    }
    let (previous, next, rest) = match axis {
        Axis2::Across => {
            let middle = area.top + area.height / 2.0;
            let (top, bottom) = (middle - ARROW_SIDE / 2.0, middle + ARROW_SIDE / 2.0);
            // A phone lays its arrows over the ends of its row, so its three faces keep the
            // width of the mockup (`MURMURE-834`).
            let (left, right, rest) = match stage.width {
                Width::Wider => (
                    area.left - SIDE,
                    area.right() + SIDE,
                    area.inset(Px::<View>::ZERO, PAGER_ROOM, Px::<View>::ZERO),
                ),
                Width::Phone => (area.left + SIDE, area.right() - SIDE, area),
            };
            (
                view_rect(left, top, left + ARROW_SIDE, bottom),
                view_rect(right - ARROW_SIDE, top, right, bottom),
                rest,
            )
        }
        Axis2::Down => (
            view_rect(area.left, area.top, area.right(), area.top + ARROW_DOWN),
            view_rect(
                area.left,
                area.bottom() - ARROW_DOWN,
                area.right(),
                area.bottom(),
            ),
            area.inset(reserved, Px::<View>::ZERO, reserved),
        ),
    };
    let arrow = |frame: Rect, members: &[Id<User>]| Arrow {
        frame,
        voice: stage.speaks_among(members),
    };
    let pager = Pager {
        previous: (paging.turned(Turn::Previous) != paging.page)
            .then(|| arrow(previous, &grid.off.before)),
        next: (paging.turned(Turn::Next) != paging.page).then(|| arrow(next, &grid.off.after)),
        axis,
    };
    // The dots sit on the foot of the tiles, centred across them. A strip keeps none.
    let indicator = (axis == Axis2::Across).then(|| {
        let middle = area.left + area.width / 2.0;
        let wide = INDICATOR_TALL * 6.0;
        let foot = area.bottom();
        view_rect(
            middle - wide / 2.0,
            foot - INDICATOR_TALL / 2.0,
            middle + wide / 2.0,
            foot + INDICATOR_TALL / 2.0,
        )
    });
    (pager, rest, indicator)
}

/// The tile of `who` in `frame`: its picture takes the whole tile, under its name chip.
fn tile(who: Who, frame: Rect, video: Option<Pos<VideoSlots>>, voice: Voice) -> Tile {
    Tile {
        who,
        frame,
        picture: frame,
        video,
        voice,
    }
}

/// The member's own tile, at the bottom right of `area`, and the area the row keeps beside it.
fn own_corner(area: Area) -> (Option<Rect>, Area) {
    let width = OWN_WIDTH
        .min(area.width * OWN_SHARE)
        .min(area.height * (OWN_WIDTH / OWN_HEIGHT));
    let height = width * (OWN_HEIGHT / OWN_WIDTH);
    if width <= Px::<View>::ZERO || height <= Px::<View>::ZERO {
        return (None, area);
    }
    let (right, bottom) = (area.right(), area.bottom());
    let frame = view_rect(right - width, bottom - height, right, bottom);
    let row = Area {
        width: (area.width - width - TILE_GAP).max(Px::<View>::ZERO),
        ..area
    };
    (Some(frame), row)
}

/// `count` tiles across `area`, each as tall as the row and `widest` wide at most, centred
/// across it: the row of the band.
fn row_cells(area: Area, count: Count<Tiles>, widest: Px<View>) -> Vec<Rect> {
    let Ok(count) = u16::try_from(count.get()) else {
        return Vec::new();
    };
    if count == 0 {
        return Vec::new();
    }
    let n = f32::from(count);
    let width = ((area.width - TILE_GAP * (n - 1.0)) / n).min(widest);
    if width <= Px::<View>::ZERO || area.height <= Px::<View>::ZERO {
        return Vec::new();
    }
    let line = width * n + TILE_GAP * (n - 1.0);
    let left = area.left + (area.width - line) / 2.0;
    (0..count)
        .map(|i| {
            let x = left + (width + TILE_GAP) * f32::from(i);
            view_rect(x, area.top, x + width, area.bottom())
        })
        .collect()
}

/// `count` tiles of the strip of a scene, along `axis`, each of one size, filling the strip.
fn strip_cells(area: Area, count: Count<Tiles>, axis: Axis2) -> Vec<Rect> {
    let Ok(count) = u16::try_from(count.get()) else {
        return Vec::new();
    };
    if count == 0 {
        return Vec::new();
    }
    let n = f32::from(count);
    let along = match axis {
        Axis2::Down => area.height,
        Axis2::Across => area.width,
    };
    let step = (along - STRIP_GAP * (n - 1.0)) / n;
    if step <= Px::<View>::ZERO {
        return Vec::new();
    }
    (0..count)
        .map(|i| {
            let at = (step + STRIP_GAP) * f32::from(i);
            match axis {
                Axis2::Down => {
                    view_rect(area.left, area.top + at, area.right(), area.top + at + step)
                }
                Axis2::Across => view_rect(
                    area.left + at,
                    area.top,
                    area.left + at + step,
                    area.bottom(),
                ),
            }
        })
        .collect()
}

/// `count` cells inside `area`, row by row, within `lanes`. In a row, the cells take the count of
/// columns that gives the largest picture of a camera. A cell of a row keeps the aspect of a camera
/// and sits centred. The fill grid takes its columns from the count of its tiles. Its cells then
/// fill the area, the last row from its left.
fn cells(area: Area, count: Count<Tiles>, lanes: Lanes) -> Vec<Rect> {
    let Ok(count) = u16::try_from(count.get()) else {
        return Vec::new();
    };
    if count == 0 {
        return Vec::new();
    }
    let gap = TILE_GAP.get();
    let fit = |columns: u16| {
        let rows = count.div_ceil(columns);
        let (c, r) = (f32::from(columns), f32::from(rows));
        let across = (area.width.get() - (c - 1.0) * gap) / c;
        let down = (area.height.get() - (r - 1.0) * gap) / r;
        (across.min(down * TILE_ASPECT), columns, rows)
    };
    let chosen = match lanes {
        Lanes::Row => (1..=count)
            .filter(|columns| count.div_ceil(*columns) == 1)
            .map(fit)
            .max_by(|a, b| a.0.total_cmp(&b.0)),
        // The count of the tiles sets the columns, as the mockup does: the cells keep one shape
        // whatever the size of the window (`MURMURE-686`).
        Lanes::Grid => Some(fit(match count {
            1 => 1,
            2..=4 => 2,
            5 | 6 => 3,
            _ => 4,
        })),
    };
    let Some((largest, columns, rows)) = chosen else {
        return Vec::new();
    };
    let (c, r) = (f32::from(columns), f32::from(rows));
    let (width, height) = match lanes {
        Lanes::Grid => (
            (area.width.get() - (c - 1.0) * gap) / c,
            (area.height.get() - (r - 1.0) * gap) / r,
        ),
        Lanes::Row => (largest, largest / TILE_ASPECT),
    };
    if width <= 0.0 || height <= 0.0 {
        return Vec::new();
    }
    let block = r * height + (r - 1.0) * gap;
    let top = area.top.get() + (area.height.get() - block) / 2.0;
    (0..count)
        .map(|i| {
            let (row, column) = (i / columns, i % columns);
            let left = match lanes {
                Lanes::Grid => area.left.get(),
                Lanes::Row => {
                    let in_row = f32::from((count - row * columns).min(columns));
                    let line = in_row * width + (in_row - 1.0) * gap;
                    area.left.get() + (area.width.get() - line) / 2.0
                }
            };
            let x = left + f32::from(column) * (width + gap);
            let y = top + f32::from(row) * (height + gap);
            view_rect(
                Px::<View>::new(x),
                Px::<View>::new(y),
                Px::<View>::new(x + width),
                Px::<View>::new(y + height),
            )
        })
        .collect()
}

/// One picture the render runtime draws: its slot, its box, and the way it faces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picture {
    /// The slot whose video it is.
    pub slot: Pos<VideoSlots>,
    /// The box it takes, its aspect kept inside.
    pub dest: Rect,
    /// Mirrored for the member's own camera, as sent for every other (`MURMURE-656`).
    pub facing: Facing,
    /// A face covers its box, and a shared screen shows whole inside it (`MURMURE-843`).
    pub fit: Fit,
}

/// The video of each slot the region shows, in its box, for the render runtime. The screen
/// comes first, then the picture of each tile that has one.
pub fn videos(placed: &Placed) -> Vec<Picture> {
    let screen = placed.screen.map(|(slot, dest)| Picture {
        slot,
        dest,
        facing: Facing::AsSent,
        fit: Fit::Contain,
    });
    let tiles = placed.tiles.iter().filter_map(|t| {
        let facing = match t.who {
            Who::Own => Facing::Mirrored,
            Who::Member(_) => Facing::AsSent,
        };
        t.video.map(|slot| Picture {
            slot,
            dest: t.picture,
            facing,
            fit: Fit::Cover,
        })
    });
    screen.into_iter().chain(tiles).collect()
}

/// The initials of `name`: the first letter of its first two words, in capitals. A name of no
/// letter gives none.
pub fn initials(name: Option<&Validated<DisplayName>>) -> String {
    initials_of(name.map(Validated::as_str).unwrap_or_default())
}

/// The initials of the words `text`: the first letter of its first two words, in capitals. The
/// mark of a space reads them too.
pub fn initials_of(text: &str) -> String {
    text.split_whitespace()
        .filter_map(|word| word.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

/// The words of the chip of a tile: the name of its member, or "You" on the own tile. A mark
/// shows the mute of the member (`MURMURE-685`). A member the page cannot name yet reads as a
/// participant.
pub fn label(who: Who, name: Option<&Validated<DisplayName>>) -> String {
    match who {
        Who::Member(_) => name
            .map_or(
                ambre_commands::tr!("A participant", "Un participant"),
                Validated::as_str,
            )
            .to_owned(),
        Who::Own => ambre_commands::tr!("You", "Vous").to_owned(),
    }
}

/// The first word of `name`, as the mockup names a member on a shared screen and on the follow
/// banner: `Ines` for `Ines Roux`. A name of one word stays whole.
pub fn first_name(name: &Validated<DisplayName>) -> Validated<DisplayName> {
    name.as_str()
        .split_whitespace()
        .next()
        .and_then(|first| Validated::<DisplayName>::parse(first).ok())
        .unwrap_or_else(|| name.clone())
}

/// Reads of `name_of` for each member of the region: the page's directory of the spaces.
pub type NameOf<'n> = &'n dyn Fn(Id<User>) -> Option<Validated<DisplayName>>;

/// The paint context of the region: the shaped text and the palettes.
pub struct Pen<'p> {
    /// The fonts the text shapes with.
    pub font_cx: &'p mut FontContext,
    /// The shaped texts, kept across paints.
    pub cache: &'p mut TextCache,
    /// The colours of the content of the theme.
    pub palette: &'p ambre_canvas::Palette,
    /// The colours of the chrome of the theme: the stage, the tiles, the chips and the marks.
    pub chrome: &'p ambre_canvas::theme::ChromePalette,
}

/// Where the words of a [`Words`] sit in their box, and the ink they take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    /// The initials of a tile without video, centred on its round face.
    Initials,
    /// The name of a tile on a chip at the left of its foot.
    Name,
    /// "You" on a chip at the right of the foot of the own tile, which the camera mirrors.
    Own,
    /// Whose screen the scene shows, on a chip at the left of the foot of its frame.
    Screen,
    /// The rank of the participants of the page among all of them, beside the dots.
    Pages,
}

/// One text the region draws in its box.
#[derive(Debug, Clone, PartialEq)]
pub struct Words {
    /// What the text says.
    pub text: String,
    /// The box the text sits in: a face, a tile, a frame or the dots of the pages.
    pub inside: Rect,
    /// The size of its font.
    pub size: Px<View>,
    /// Where the text sits in its box, and its ink.
    pub said: Said,
}

/// The round face of a tile without video: its side and the size of its initials.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Face {
    /// The member's own tile, which stays small.
    Small,
    /// A tile of the band or of the strip.
    Band,
    /// A tile of the fill grid.
    Grid,
}

impl Face {
    /// The face of `tile` in `layout` at `width`. A phone fills its call with one large tile
    /// and a strip of small ones, so the height of a tile there picks its face.
    fn of(tile: &Tile, layout: Layout, width: Width) -> Self {
        let tall = painter_px(Px::<Surface>::new(tile.picture.height()));
        match (tile.who, layout, width) {
            (Who::Own, _, _) => Self::Small,
            (Who::Member(_), Layout::Grid | Layout::Scene, Width::Phone) => {
                if tall >= FACE_GRID * 2.0 {
                    Self::Grid
                } else {
                    Self::Small
                }
            }
            (Who::Member(_), Layout::Grid, Width::Wider) => Self::Grid,
            (Who::Member(_), Layout::Band, _) | (Who::Member(_), Layout::Scene, Width::Wider) => {
                Self::Band
            }
        }
    }

    /// The side of the round face.
    const fn side(self) -> Px<View> {
        match self {
            Self::Small => FACE_SMALL,
            Self::Band => FACE_BAND,
            Self::Grid => FACE_GRID,
        }
    }

    /// The size of the initials on the face.
    const fn font(self) -> Px<View> {
        match self {
            Self::Small => FONT_BODY,
            Self::Band => Px::<View>::new(22.0),
            Self::Grid => FONT_HERO,
        }
    }

    /// The round face in the middle of `picture`, no taller than half of it.
    fn in_tile(self, picture: Rect) -> Rect {
        let tall = painter_px(Px::<Surface>::new(picture.height()));
        let side = surface_px(self.side().min(tall / 2.0)).get();
        let (cx, cy) = (picture.center().x, picture.center().y);
        let half = side / 2.0;
        Rect::new(cx - half, cy - half, cx + half, cy + half)
    }
}

/// The words beside the dots of the pages. They rank the first and the last participant of the
/// page, and count all of them (`MURMURE-654`).
fn pages_words(stage: &CallStage) -> String {
    let grid = stage.grid();
    let first = grid.off.before.len() + 1;
    let last = grid.off.before.len() + grid.shown.len();
    let all = grid.off.before.len() + grid.shown.len() + grid.off.after.len();
    ambre_commands::trf!(
        "{}\u{2013}{} of {}",
        "{}\u{2013}{} sur {}",
        first,
        last,
        all
    )
}

/// The texts of the region, in the order the paint draws them. Each tile with no picture gives
/// its initials, then each tile its name. The screen of a scene names whose it is, and the dots
/// of the pages name the participants of the page (`MURMURE-651`, `MURMURE-654`).
pub fn words(stage: &CallStage, placed: &Placed, name_of: NameOf<'_>) -> Vec<Words> {
    let mut out = Vec::new();
    for tile in &placed.tiles {
        let member = match tile.who {
            Who::Member(member) => Some(member),
            Who::Own => stage.own.member,
        };
        let name = member.and_then(name_of);
        let name = name.as_ref();
        if tile.video.is_none() {
            let face = Face::of(tile, placed.layout, stage.width);
            out.push(Words {
                text: initials(name),
                inside: face.in_tile(tile.picture),
                size: face.font(),
                said: Said::Initials,
            });
        }
        let said = match tile.who {
            Who::Member(_) => Said::Name,
            Who::Own => Said::Own,
        };
        out.push(Words {
            text: label(tile.who, name),
            inside: tile.frame,
            size: FONT_SMALL,
            said,
        });
    }
    if let Some((_, frame)) = placed.screen {
        let text = match stage.sharer.and_then(name_of) {
            Some(name) => {
                let first = first_name(&name);
                ambre_commands::trf!("{}'s screen", "\u{c9}cran de {}", first.as_str())
            }
            None => ambre_commands::tr!("A shared screen", "Un \u{e9}cran partag\u{e9}").to_owned(),
        };
        out.push(Words {
            text,
            inside: frame,
            size: FONT_SMALL,
            said: Said::Screen,
        });
    }
    if let Some(indicator) = placed.indicator {
        out.push(Words {
            text: pages_words(stage),
            inside: indicator,
            size: FONT_XS,
            said: Said::Pages,
        });
    }
    out.retain(|w| !w.text.is_empty());
    out
}

/// The ground of a chip over a picture: the ink of the shadow, mostly opaque.
const CHIP_OPACITY: ambre_core::Bounded<ambre_core::Opacity> =
    ambre_core::Bounded::<ambre_core::Opacity>::clamped(0.72);

/// The share of the success ink in the halo of a speaker.
const HALO_OPACITY: ambre_core::Bounded<ambre_core::Opacity> =
    ambre_core::Bounded::<ambre_core::Opacity>::clamped(0.22);

/// An icon the region strokes, in the 24 px box of the icon set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Icon {
    /// A microphone the member muted.
    MicOff,
    /// A screen.
    Screen,
    /// The chevron of the arrow to the page before, across a row.
    Left,
    /// The chevron of the arrow to the page after, across a row.
    Right,
    /// The chevron of the arrow to the page before, down a strip.
    Up,
    /// The chevron of the arrow to the page after, down a strip.
    Down,
}

impl Icon {
    /// The SVG path data of the icon.
    const fn svg(self) -> &'static str {
        match self {
            Self::MicOff => concat!(
                "M2 2l20 20M18.9 13.2A7 7 0 0 0 19 12v-2M5 10v2a7 7 0 0 0 12 5",
                "M15 9.3V5a3 3 0 0 0-5.7-1.3M9 9v3a3 3 0 0 0 5.1 2.1M12 19v3"
            ),
            Self::Screen => "M4 4h16v11H4zM8 20h8M12 15v5",
            Self::Left => "M15 18l-6-6 6-6",
            Self::Right => "M9 18l6-6-6-6",
            Self::Up => "M18 15l-6-6-6 6",
            Self::Down => "M6 9l6 6 6-6",
        }
    }
}

impl Turn {
    /// The chevron of the arrow that turns this way, across a row or down a strip.
    const fn chevron(self, axis: Axis2) -> Icon {
        match (self, axis) {
            (Self::Previous, Axis2::Across) => Icon::Left,
            (Self::Next, Axis2::Across) => Icon::Right,
            (Self::Previous, Axis2::Down) => Icon::Up,
            (Self::Next, Axis2::Down) => Icon::Down,
        }
    }
}

/// Strokes `icon`, `side` wide, centred on `centre`.
fn glyph<S: DrawSurface>(surface: &mut S, icon: Icon, centre: Point, side: Px<View>, ink: Color) {
    let Ok(mut path) = BezPath::from_svg(icon.svg()) else {
        return;
    };
    let side = surface_px(side).get();
    let scale = side / 24.0;
    path.apply_affine(
        Affine::translate((centre.x - side / 2.0, centre.y - side / 2.0)) * Affine::scale(scale),
    );
    // The icon set strokes 2 units of its 24 px box.
    surface.stroke_path(&path, &Brush::Solid(ink), &Stroke::new(2.0 * scale));
}

/// Paints the region `at` of `stage` under the pictures. It paints the stage, the frame of a
/// screen, the ground of each tile and the face of each tile without video. The render runtime
/// then draws each picture over its tile (`CALL-015`), and [`paint_marks`] the marks over them.
/// A video is screen state, which no primitive of the drawing surface takes (`CANVAS-056`).
pub fn paint<S: DrawSurface>(
    surface: &mut S,
    pen: &mut Pen<'_>,
    stage: Option<&CallStage>,
    at: Band,
    name_of: NameOf<'_>,
) {
    let Some(stage) = stage else {
        return;
    };
    if at.height <= Px::<View>::ZERO {
        return;
    }
    let chrome = pen.chrome;
    let region = view_rect(Px::<View>::ZERO, at.top, at.width, at.top + at.height);
    surface.fill_rect(region, chrome.stage);
    let placed = place(at, stage);
    if placed.layout == Layout::Band {
        let foot = at.top + at.height - Px::<View>::new(1.0);
        surface.fill_rect(
            view_rect(
                Px::<View>::ZERO,
                foot,
                at.width,
                foot + Px::<View>::new(1.0),
            ),
            chrome.border,
        );
    }
    if let Some((_, frame)) = placed.screen {
        fill_rounded(
            surface,
            frame,
            surface_px(SCREEN_CORNER),
            chrome.surface,
            Some(chrome.border),
        );
    }
    for tile in &placed.tiles {
        // The own tile of the fill grid takes a stronger line, so it reads apart.
        let line = match (tile.who, placed.layout) {
            (Who::Own, Layout::Grid) => chrome.border_strong,
            _ => chrome.border,
        };
        fill_rounded(
            surface,
            tile.frame,
            surface_px(TILE_CORNER),
            chrome.surface_2,
            Some(line),
        );
        if tile.video.is_some() {
            continue;
        }
        let face = Face::of(tile, placed.layout, stage.width).in_tile(tile.picture);
        let ground = match tile.who {
            Who::Member(member) => peer_color(&member),
            Who::Own => stage.own.member.map_or(chrome.accent, |m| peer_color(&m)),
        };
        fill_rounded(
            surface,
            face,
            Px::<Surface>::new(face.width() / 2.0),
            ground,
            None,
        );
    }
    let white = Color::from_rgba8(255, 255, 255, 255);
    for words in words(stage, &placed, name_of)
        .iter()
        .filter(|w| w.said == Said::Initials)
    {
        centred(surface, pen, words, white);
    }
}

/// Paints the marks of the region over the pictures. It paints the chip of each name and of the
/// screen, the mark of a mute and the ring of a speaker (`MURMURE-651`, `MURMURE-653`,
/// `MURMURE-685`). The arrows and the dots of the pages come last (`MURMURE-654`,
/// `MURMURE-688`).
pub fn paint_marks<S: DrawSurface>(
    surface: &mut S,
    pen: &mut Pen<'_>,
    stage: Option<&CallStage>,
    at: Band,
    name_of: NameOf<'_>,
) {
    let Some(stage) = stage else {
        return;
    };
    if at.height <= Px::<View>::ZERO {
        return;
    }
    let chrome = pen.chrome;
    let placed = place(at, stage);
    let white = Color::from_rgba8(255, 255, 255, 255);
    let chip_ground = pen.palette.shadow.with_alpha(CHIP_OPACITY.get());
    for words in words(stage, &placed, name_of) {
        match words.said {
            Said::Initials => {}
            Said::Name | Said::Own | Said::Screen => {
                let icon = (words.said == Said::Screen).then_some(Icon::Screen);
                chip(surface, pen, &words, icon, chip_ground, white);
            }
            Said::Pages => dots(surface, pen, &words, &stage.grid().paging),
        }
    }
    for tile in &placed.tiles {
        if tile.who == Who::Own && stage.own.microphone == Microphone::Muted {
            let inset = surface_px(MUTE_INSET).get();
            let side = surface_px(MUTE_SIDE).get();
            let (x, y) = (tile.frame.x0 + inset, tile.frame.y0 + inset);
            let badge = Rect::new(x, y, x + side, y + side);
            fill_rounded(surface, badge, surface_px(CHIP_CORNER), chrome.error, None);
            glyph(
                surface,
                Icon::MicOff,
                badge.center(),
                Px::<View>::new(13.0),
                white,
            );
        }
        if tile.voice == Voice::Speaks {
            let halo = surface_px(SPEAKER_HALO).get();
            let ring = surface_px(SPEAKER_OUTLINE).get();
            let corner = surface_px(TILE_CORNER);
            let outer = tile.frame.inflate(halo / 2.0, halo / 2.0);
            let path = rounded(outer, corner + surface_px(SPEAKER_HALO / 2.0));
            let soft = chrome.success.with_alpha(HALO_OPACITY.get());
            surface.stroke_path(&path, &Brush::Solid(soft), &Stroke::new(halo));
            let path = rounded(tile.frame, corner);
            surface.stroke_path(&path, &Brush::Solid(chrome.success), &Stroke::new(ring));
        }
    }
    let axis = placed.pager.axis;
    for (turn, arrow) in placed.pager.arrows() {
        let corner = match axis {
            Axis2::Across => Px::<Surface>::new(arrow.frame.height() / 2.0),
            Axis2::Down => surface_px(CHIP_CORNER),
        };
        fill_rounded(
            surface,
            arrow.frame,
            corner,
            chrome.surface,
            Some(chrome.border),
        );
        // An arrow toward a speaker on another page takes the ring of a speaker
        // (`MURMURE-688`).
        if arrow.voice == Voice::Speaks {
            let path = rounded(arrow.frame, corner);
            let ring = surface_px(SPEAKER_OUTLINE).get();
            surface.stroke_path(&path, &Brush::Solid(chrome.success), &Stroke::new(ring));
        }
        glyph(
            surface,
            turn.chevron(axis),
            arrow.frame.center(),
            Px::<View>::new(16.0),
            chrome.text,
        );
    }
}

/// Draws `words` on a chip at the foot of their box, at its left or at its right. The `icon`,
/// when one is given, comes before them.
fn chip<S: DrawSurface>(
    surface: &mut S,
    pen: &mut Pen<'_>,
    words: &Words,
    icon: Option<Icon>,
    ground: Color,
    ink: Color,
) {
    let inside = words.inside;
    let inset = surface_px(CHIP_INSET).get();
    let room = painter_px(Px::<Surface>::new(inside.width() - inset * 2.0));
    if room <= CHIP_PAD * 2.0 {
        return;
    }
    let icon_room = icon.map_or(Px::<View>::ZERO, |_| Px::<View>::new(18.0));
    // A name keeps one line, and the chip clips what its tile has no room for, as the mockup
    // clips it (`MURMURE-837`).
    let layout = shape(
        pen.font_cx,
        pen.cache,
        &words.text,
        words.size,
        CHIP_LINE,
        ambre_canvas::Weight::Bold,
    );
    let (wide, tall) = (text_width(layout), text_height(layout));
    let chip_wide = surface_px((wide + icon_room + CHIP_PAD * 2.0).min(room)).get();
    let chip_tall = surface_px(CHIP_TALL).get();
    let bottom = inside.y1 - inset;
    let left = match words.said {
        Said::Own => inside.x1 - inset - chip_wide,
        _ => inside.x0 + inset,
    };
    let frame = Rect::new(left, bottom - chip_tall, left + chip_wide, bottom);
    fill_rounded(surface, frame, surface_px(CHIP_CORNER), ground, None);
    let x = painter_px(Px::<Surface>::new(frame.x0)) + CHIP_PAD;
    if let Some(icon) = icon {
        let centre = Point::new(surface_px(x + Px::<View>::new(7.0)).get(), frame.center().y);
        glyph(surface, icon, centre, Px::<View>::new(14.0), ink);
    }
    let y = painter_px(Px::<Surface>::new(frame.y0)) + (CHIP_TALL - tall) / 2.0;
    surface.push_clip(frame);
    draw(
        surface,
        layout,
        &words.text,
        ambre_core::Point::new(x + icon_room, y),
        ink,
    );
    surface.pop_clip();
}

/// Draws the dots of the pages, the page shown in the accent, then `words` beside them, on a pill
/// of the surface (`MURMURE-654`).
fn dots<S: DrawSurface>(surface: &mut S, pen: &mut Pen<'_>, words: &Words, paging: &Paging) {
    let chrome = pen.chrome;
    let count = paging.pages.to_usize();
    let layout = shape(
        pen.font_cx,
        pen.cache,
        &words.text,
        words.size,
        Px::<View>::new(400.0),
        ambre_canvas::Weight::Regular,
    );
    let (wide, tall) = (text_width(layout), text_height(layout));
    let dot = surface_px(DOT).get();
    let step = dot + 5.0;
    let pad = surface_px(CHIP_PAD).get();
    let text_wide = surface_px(wide).get();
    #[expect(clippy::cast_precision_loss, reason = "a count of pages is small")]
    let dots_wide = count as f64 * step;
    let pill_wide = pad + dots_wide + 3.0 + text_wide + pad;
    let centre = words.inside.center();
    let half_tall = surface_px(INDICATOR_TALL).get() / 2.0;
    let pill = Rect::new(
        centre.x - pill_wide / 2.0,
        centre.y - half_tall,
        centre.x + pill_wide / 2.0,
        centre.y + half_tall,
    );
    fill_rounded(
        surface,
        pill,
        Px::<Surface>::new(half_tall),
        chrome.surface,
        Some(chrome.border),
    );
    let shown = paging.page.to_usize();
    for i in 0..count {
        #[expect(clippy::cast_precision_loss, reason = "a count of pages is small")]
        let x = pill.x0 + pad + i as f64 * step;
        let at = Rect::new(x, centre.y - dot / 2.0, x + dot, centre.y + dot / 2.0);
        let ink = if i == shown {
            chrome.accent
        } else {
            chrome.border_strong
        };
        fill_rounded(surface, at, Px::<Surface>::new(dot / 2.0), ink, None);
    }
    let x = painter_px(Px::<Surface>::new(pill.x0 + pad + dots_wide + 3.0));
    let y = painter_px(Px::<Surface>::new(centre.y)) - tall / 2.0;
    draw(
        surface,
        layout,
        &words.text,
        ambre_core::Point::new(x, y),
        chrome.text_dim,
    );
}

/// Draws `words` centred in their box, in `ink`.
fn centred<S: DrawSurface>(surface: &mut S, pen: &mut Pen<'_>, words: &Words, ink: Color) {
    let inside = words.inside;
    let width = painter_px(Px::<Surface>::new(inside.width())).max(Px::<View>::new(1.0));
    let layout = shape(
        pen.font_cx,
        pen.cache,
        &words.text,
        words.size,
        width,
        ambre_canvas::Weight::Bold,
    );
    let (wide, tall) = (text_width(layout), text_height(layout));
    let x =
        painter_px(Px::<Surface>::new(inside.x0)) + ((width - wide) / 2.0).max(Px::<View>::ZERO);
    let y = painter_px(Px::<Surface>::new(inside.y0))
        + (painter_px(Px::<Surface>::new(inside.height())) - tall) / 2.0;
    draw(
        surface,
        layout,
        &words.text,
        ambre_core::Point::new(x, y),
        ink,
    );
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
