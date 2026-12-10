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
/// The side of the pin button a hovered tile shows at its top right (`MURMURE-668`).
const PIN_SIDE: Px<View> = Px::<View>::new(28.0);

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
    /// A pin.
    Pin,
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
            Self::Pin => "M12 17v5M9 4h6M10 4v6l-3 4v3h10v-3l-3-4V4",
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
    let mut faces: Vec<(Rect, Color)> = Vec::new();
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
        faces.push((face, ground));
        fill_rounded(
            surface,
            face,
            Px::<Surface>::new(face.width() / 2.0),
            ground,
            None,
        );
    }
    // Each face writes its initials in the ink that reads on its colour
    // (`PROFILE-010`).
    let ink_on = |ground: Color| {
        let [r, g, b, _] = ground.to_rgba8().to_u8_array();
        let [r, g, b] = ambre_core::Rgb::from_channels(r, g, b)
            .initials_ink()
            .channels();
        Color::from_rgba8(r, g, b, 255)
    };
    for words in words(stage, &placed, name_of)
        .iter()
        .filter(|w| w.said == Said::Initials)
    {
        let ground = faces
            .iter()
            .find(|(face, _)| face.contains(words.inside.center()))
            .map_or(chrome.accent, |(_, ground)| *ground);
        centred(surface, pen, words, ink_on(ground));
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
    hover: Option<Point>,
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
    // The tile under the pointer shows its pin button (`MURMURE-668`).
    let hovered = placed.hovered(hover);
    for tile in &placed.tiles {
        let Who::Member(member) = tile.who else {
            continue;
        };
        if Some(member) != hovered {
            continue;
        }
        if let Some(button) = tile.pin_button() {
            fill_rounded(surface, button, surface_px(CHIP_CORNER), chip_ground, None);
            glyph(
                surface,
                Icon::Pin,
                button.center(),
                Px::<View>::new(16.0),
                white,
            );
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

#[cfg(test)]
mod tests {
    use super::*;
    use ambre_core::SCREEN_SLOT;
    use ambre_draw::testing::{DrawOp, RecordingSurface};

    fn px(v: f32) -> Px<View> {
        Px::<View>::new(v)
    }

    /// A band at `top`, `height` tall, in a region `width` wide.
    fn band(top: f32, height: f32, width: f32) -> Band {
        Band {
            top: px(top),
            height: px(height),
            width: px(width),
        }
    }

    /// `count` other participants, the first `videos` of them with a video, in slot order.
    fn stage(count: u32, videos: u32) -> CallStage {
        CallStage {
            others: (0..count)
                .map(|i| Participant {
                    member: Id::<User>::mint(),
                    video: (i < videos).then(|| Pos::<VideoSlots>::new(i)),
                    voice: Voice::Quiet,
                })
                .collect(),
            page: Pos::<GridPages>::new(0),
            pinned: None,
            screen: None,
            sharer: None,
            own: Own {
                member: None,
                video: None,
                microphone: Microphone::Live,
            },
            fill: Fill::Band,
            width: Width::Wider,
        }
    }

    /// `MURMURE-657`: a filled call takes the whole height above the composer, its grid grows
    /// with it, and a band takes its own height again. Out of a call, neither takes any.
    #[test]
    fn a_filled_call_takes_the_whole_height_above_the_composer() {
        let size = Size::new(px(1200.0), px(900.0));
        let composer = px(60.0);
        let mut shown = stage(4, 0);
        let band = region_height(size, composer, Some(&shown));
        assert_eq!(band, VIDEO_BAND);
        shown.fill = shown.fill.toggled();
        assert_eq!(shown.fill, Fill::Region);
        let filled = region_height(size, composer, Some(&shown));
        assert_eq!(filled, px(840.0));
        let small = members(&place(
            Band {
                top: px(0.0),
                height: band,
                width: size.width,
            },
            &shown,
        ));
        let large = members(&place(
            Band {
                top: px(0.0),
                height: filled,
                width: size.width,
            },
            &shown,
        ));
        assert!(large[0].frame.height() > small[0].frame.height() * 1.4);
        assert_eq!(shown.fill.toggled(), Fill::Band);
        assert_eq!(region_height(size, composer, None), Px::<View>::ZERO);
        assert_ne!(Fill::Band.verb(), Fill::Region.verb());
    }

    fn members(placed: &Placed) -> Vec<Tile> {
        placed
            .tiles
            .iter()
            .copied()
            .filter(|t| t.who != Who::Own)
            .collect()
    }

    /// The member of each tile of another participant, in the order of the tiles.
    fn member_ids(placed: &Placed) -> Vec<Id<User>> {
        members(placed)
            .iter()
            .filter_map(|t| match t.who {
                Who::Member(member) => Some(member),
                Who::Own => None,
            })
            .collect()
    }

    fn own(placed: &Placed) -> Option<Tile> {
        placed.tiles.iter().copied().find(|t| t.who == Who::Own)
    }

    /// `MURMURE-621`: out of a call the band takes no height, and in one it never takes more
    /// than its share of a short region. A call with no camera on still takes the band.
    #[test]
    fn no_call_takes_no_band_and_a_short_region_keeps_its_list() {
        let tall = Size::new(px(800.0), px(900.0));
        assert_eq!(band_height(tall, None), Px::<View>::ZERO);
        assert_eq!(band_height(tall, Some(&stage(1, 0))), VIDEO_BAND);
        assert_eq!(band_height(tall, Some(&stage(0, 0))), VIDEO_BAND);
        let short = Size::new(px(800.0), px(300.0));
        assert_eq!(band_height(short, Some(&stage(2, 2))), px(120.0));
        assert_eq!(
            place(band(0.0, 0.0, 800.0), &stage(2, 0)),
            Placed::default()
        );
    }

    /// Asserts the tiles of `placed` overlap none and stay inside the region `at`.
    fn holds_its_tiles(at: Band, placed: &Placed) {
        let all = &placed.tiles;
        for (i, a) in all.iter().enumerate() {
            let f = a.frame;
            assert!(
                f.x0 >= 0.0 && f.x1 <= f64::from(at.width.get()) + 1e-3,
                "{f:?}"
            );
            let (top, bottom) = (at.top.get(), at.top.get() + at.height.get());
            assert!(
                f.y0 >= f64::from(top) - 1e-3 && f.y1 <= f64::from(bottom) + 1e-3,
                "{f:?}"
            );
            for b in all.iter().skip(i + 1) {
                assert!(
                    f.intersect(b.frame).area() < 1e-6,
                    "overlap {f:?} {:?}",
                    b.frame
                );
            }
        }
    }

    /// The distinct tops of `tiles`: one per row.
    fn rows_of(tiles: &[Tile]) -> Vec<i64> {
        let mut tops: Vec<i64> = tiles.iter().map(|t| t.frame.y0.round() as i64).collect();
        tops.sort_unstable();
        tops.dedup();
        tops
    }

    /// `MURMURE-651`: each participant of the page takes a tile, in the band and in the fill
    /// grid, at either width. The tiles keep the order of the admission, with a video or not.
    /// They keep the aspect of a camera, overlap none, and stay inside the region. The band holds
    /// one row.
    #[test]
    fn each_participant_of_the_page_takes_a_tile() {
        for (fill, at) in [
            (Fill::Band, band(500.0, 180.0, 800.0)),
            (Fill::Region, band(0.0, 820.0, 1200.0)),
        ] {
            for width in [Width::Wider, Width::Phone] {
                let layout = Layout::of(fill, Subject::None, Subject::None);
                let size = layout.page_size(width).get();
                for count in 0..=size {
                    let mut shown = stage(count, count / 2);
                    (shown.fill, shown.width) = (fill, width);
                    let placed = place(at, &shown);
                    let tiles = members(&placed);
                    assert_eq!(tiles.len(), shown.others.len(), "{fill:?} {width:?}");
                    assert_eq!(placed.pager.previous, None, "one page shows no arrow");
                    assert_eq!(placed.pager.next, None, "one page shows no arrow");
                    if fill == Fill::Band {
                        assert!(rows_of(&tiles).len() <= 1, "the band holds one row");
                    } else {
                        assert!(rows_of(&placed.tiles).len() <= 3, "three rows at most");
                    }
                    holds_its_tiles(at, &placed);
                    // A video moves no tile: the order is that of the admission.
                    let admitted: Vec<Id<User>> = shown.others.iter().map(|p| p.member).collect();
                    assert_eq!(member_ids(&placed), admitted);
                    // A phone draws no own tile in its band or its filled call (`MURMURE-830`,
                    // `MURMURE-831`).
                    assert_eq!(
                        own(&placed).is_some(),
                        width == Width::Wider,
                        "{fill:?} {width:?}"
                    );
                }
            }
        }
    }

    /// `MURMURE-652`, `MURMURE-686`: on a wide desktop, the fill grid lays out nine others and
    /// the own tile in four columns of three rows. The own tile takes the last cell, at the size
    /// of each other tile. A phone fills its call otherwise.
    #[test]
    fn the_fill_grid_ends_on_the_own_tile_at_the_size_of_every_cell() {
        for (width, count, columns) in [(Width::Wider, 9, 4)] {
            let mut shown = stage(count, 4);
            (shown.fill, shown.width) = (Fill::Region, width);
            let at = match width {
                Width::Wider => band(0.0, 820.0, 1500.0),
                Width::Phone => band(0.0, 700.0, 390.0),
            };
            let placed = place(at, &shown);
            assert_eq!(shown.layout(), Layout::Grid);
            let last = placed
                .tiles
                .last()
                .copied()
                .unwrap_or_else(|| panic!("tiles"));
            assert_eq!(last.who, Who::Own, "the own tile is the last cell");
            for t in &placed.tiles {
                assert!((t.frame.width() - last.frame.width()).abs() < 1e-3, "{t:?}");
            }
            let first_row = rows_of(&placed.tiles)[0];
            let across = placed
                .tiles
                .iter()
                .filter(|t| t.frame.y0.round() as i64 == first_row)
                .count();
            assert_eq!(across, columns, "{width:?}");
            assert_eq!(rows_of(&placed.tiles).len(), 3, "{width:?}");
        }
    }

    /// `MURMURE-686`: the count of the tiles sets the columns of the fill grid, as the mockup
    /// lays them, whatever the shape of the region. Two columns hold up to four tiles, three up to
    /// six, four past six. A tall region keeps three columns for five tiles.
    #[test]
    fn the_fill_grid_takes_its_columns_from_the_count_of_its_tiles() {
        for (others, columns, rows) in [
            (1, 2, 1),
            (3, 2, 2),
            (4, 3, 2),
            (5, 3, 2),
            (7, 4, 2),
            (9, 4, 3),
        ] {
            for at in [band(0.0, 506.0, 1066.0), band(0.0, 820.0, 1180.0)] {
                let mut shown = stage(others, 0);
                shown.fill = Fill::Region;
                let placed = place(at, &shown);
                let first_row = rows_of(&placed.tiles)[0];
                let across = placed
                    .tiles
                    .iter()
                    .filter(|t| t.frame.y0.round() as i64 == first_row)
                    .count();
                assert_eq!(across, columns, "{others} others in {at:?}");
                assert_eq!(
                    rows_of(&placed.tiles).len(),
                    rows,
                    "{others} others in {at:?}"
                );
            }
        }
    }

    /// `MURMURE-816`, `MURMURE-797`: the screen and the follow banner name a member by the first
    /// word of their name, as the mockup does. A name of one word stays whole.
    #[test]
    fn a_shared_screen_and_the_banner_name_the_member_by_the_first_word() {
        let parse = |s: &str| Validated::<DisplayName>::parse(s).unwrap_or_else(|_| panic!("{s}"));
        assert_eq!(first_name(&parse("In\u{e8}s Roux")).as_str(), "In\u{e8}s");
        assert_eq!(first_name(&parse("Karim")).as_str(), "Karim");
        assert_eq!(first_name(&parse("Jean Paul Sartre")).as_str(), "Jean");
    }

    /// `MURMURE-687`: widened, a received screen or a pin lays out the scene. The screen, else
    /// the pinned tile, takes the region. The other tiles take a strip beside it, down its right
    /// on a desktop and across its foot on a phone. On a desktop the own tile comes last, at the
    /// size of each. A phone lays its own tile apart (`MURMURE-833`).
    #[test]
    fn a_screen_or_a_pin_widened_lays_out_the_scene() {
        for width in [Width::Wider, Width::Phone] {
            let at = match width {
                Width::Wider => band(0.0, 820.0, 1400.0),
                Width::Phone => band(0.0, 700.0, 390.0),
            };
            let mut shown = stage(3, 3);
            (shown.fill, shown.width) = (Fill::Region, width);
            shown.screen = Some(SCREEN_SLOT);
            assert_eq!(shown.layout(), Layout::Scene);
            let placed = place(at, &shown);
            if width == Width::Phone {
                let (_, screen) = placed.screen.unwrap_or_else(|| panic!("a screen"));
                for t in &placed.tiles {
                    assert!(t.frame.y0 >= screen.y1 - 1e-3, "{t:?} {screen:?}");
                }
            } else {
                let (_, screen) = placed.screen.unwrap_or_else(|| panic!("a screen"));
                holds_its_tiles(at, &placed);
                let last = placed
                    .tiles
                    .last()
                    .copied()
                    .unwrap_or_else(|| panic!("tiles"));
                assert_eq!(last.who, Who::Own);
                for t in &placed.tiles {
                    assert!(t.frame.height() < screen.height(), "{t:?}");
                    assert!((t.frame.width() - last.frame.width()).abs() < 1e-3);
                    match width {
                        Width::Wider => assert!(t.frame.x0 >= screen.x1 - 1e-3, "{t:?} {screen:?}"),
                        Width::Phone => assert!(t.frame.y0 >= screen.y1 - 1e-3, "{t:?} {screen:?}"),
                    }
                }
            }
            // A pin with no screen takes the place of the screen.
            shown.screen = None;
            let bob = shown.others[1].member;
            shown.pinned = Some(bob);
            assert_eq!(shown.layout(), Layout::Scene);
            let placed = place(at, &shown);
            assert_eq!(placed.screen, None);
            let subject = placed.tiles[0];
            assert_eq!(subject.who, Who::Member(bob));
            for t in &placed.tiles[1..] {
                assert!(t.frame.height() < subject.frame.height(), "{t:?}");
            }
        }
    }

    /// A copy of `stage` under the phone width, with `fill`.
    fn phone(mut shown: CallStage, fill: Fill) -> CallStage {
        (shown.fill, shown.width) = (fill, Width::Phone);
        shown
    }

    /// `MURMURE-830`, `MURMURE-834`: under the phone width, the band is 150 pixels tall. It lays
    /// three tiles of one size across its width past margins of 8 pixels, and no own tile. Past
    /// one page, its arrows lie over the ends of the row, inside the region.
    #[test]
    fn a_phone_band_lays_three_faces_across_its_width_and_no_own_tile() {
        let shown = phone(stage(5, 2), Fill::Band);
        let size = Size::new(px(390.0), px(748.0));
        assert_eq!(band_height(size, Some(&shown)), PHONE_BAND);
        let at = band(0.0, 150.0, 390.0);
        let placed = place(at, &shown);
        assert!(own(&placed).is_none(), "no own tile on a phone");
        let tiles = members(&placed);
        assert_eq!(tiles.len(), 3);
        let wide = (390.0 - 16.0 - 2.0 * f64::from(TILE_GAP.get())) / 3.0;
        for t in &tiles {
            assert!((t.frame.width() - wide).abs() < 0.5, "{t:?}");
            assert!((t.frame.height() - 134.0).abs() < 0.5, "{t:?}");
        }
        assert!((tiles[0].frame.x0 - 8.0).abs() < 0.5, "{:?}", tiles[0]);
        let next = placed.pager.next.unwrap_or_else(|| panic!("two pages"));
        assert!(
            next.frame.x1 <= 390.0 && next.frame.x0 >= tiles[2].frame.x0,
            "{next:?}"
        );
        holds_its_tiles(at, &placed);
    }

    /// `MURMURE-829`, `MURMURE-831`, `MURMURE-832`: under the phone width, a filled call shows
    /// one participant large. A strip of three tiles of four by five lies under it, and no own
    /// tile shows. The large one is the pinned one, else the one who speaks, else the first of the
    /// page. The foot of the region stays free for the round call controls.
    #[test]
    fn a_filled_phone_shows_the_speaker_large_over_a_strip_of_three() {
        let at = band(0.0, 700.0, 390.0);
        let mut shown = phone(stage(6, 2), Fill::Region);
        assert!(covers_composer(&shown));
        assert!(!covers_composer(&phone(stage(6, 2), Fill::Band)));
        assert_eq!(shown.grid().shown.len(), 4, "a page of four");
        let placed = place(at, &shown);
        assert!(own(&placed).is_none(), "no own tile");
        assert_eq!(placed.tiles[0].who, Who::Member(shown.others[0].member));
        let big = placed.tiles[0].frame;
        let strip = &placed.tiles[1..];
        assert_eq!(strip.len(), 3);
        for t in strip {
            let aspect = t.frame.width() / t.frame.height();
            assert!((aspect - 0.8).abs() < 0.01, "{t:?}");
            assert!(t.frame.y0 >= big.y1, "{t:?} under {big:?}");
        }
        for t in &placed.tiles {
            assert!(
                t.frame.y1 <= f64::from(700.0 - PHONE_CONTROLS.get()) + 1e-3,
                "{t:?}"
            );
        }
        // The one who speaks takes the large tile; the others keep their order in the strip.
        shown.others[2].voice = Voice::Speaks;
        let placed = place(at, &shown);
        assert_eq!(placed.tiles[0].who, Who::Member(shown.others[2].member));
        let rest: Vec<Who> = placed.tiles[1..].iter().map(|t| t.who).collect();
        let want: Vec<Who> = [0, 1, 3]
            .iter()
            .map(|i| Who::Member(shown.others[*i].member))
            .collect();
        assert_eq!(rest, want);
        // A pin takes it from the speaker.
        shown.pinned = Some(shown.others[4].member);
        let placed = place(at, &shown);
        assert_eq!(placed.tiles[0].who, Who::Member(shown.others[4].member));
    }

    /// `MURMURE-833`: under the phone width, the scene lays the screen across its top at sixteen
    /// by ten. A strip of three faces lies under it. The own tile of 96 by 128 lies under the
    /// strip, at the right.
    #[test]
    fn a_phone_scene_frames_the_screen_over_a_strip_and_the_own_tile() {
        let at = band(0.0, 668.0, 390.0);
        let mut shown = phone(stage(5, 3), Fill::Region);
        shown.screen = Some(SCREEN_SLOT);
        let placed = place(at, &shown);
        let (_, screen) = placed.screen.unwrap_or_else(|| panic!("a screen"));
        assert!(
            (screen.width() / screen.height() - 1.6).abs() < 0.01,
            "{screen:?}"
        );
        let tiles = members(&placed);
        assert_eq!(tiles.len(), 3, "a strip of three");
        for t in &tiles {
            assert!(t.frame.y0 >= screen.y1, "{t:?}");
        }
        let mine = own(&placed).unwrap_or_else(|| panic!("the own tile"));
        assert!((mine.frame.width() - 96.0).abs() < 0.5, "{mine:?}");
        assert!((mine.frame.height() - 128.0).abs() < 0.5, "{mine:?}");
        assert!(
            (mine.frame.x1 - 382.0).abs() < 0.5,
            "at the right: {mine:?}"
        );
        assert!(
            mine.frame.y0 >= tiles[0].frame.y1,
            "under the strip: {mine:?}"
        );
        holds_its_tiles(at, &placed);
    }

    /// `MURMURE-688`: while a participant on another page speaks, the arrow toward that page is
    /// marked. The paint fills it with the colour of the outline. The arrow away from it is
    /// not marked.
    #[test]
    fn a_speaker_on_another_page_marks_the_arrow_toward_it() {
        let mut shown = stage(12, 0);
        shown.others[11].voice = Voice::Speaks;
        let at = band(0.0, 180.0, 1200.0);
        shown.page = Pos::<GridPages>::new(1);
        let placed = place(at, &shown);
        let previous = placed.pager.previous.unwrap_or_else(|| panic!("an arrow"));
        let next = placed.pager.next.unwrap_or_else(|| panic!("an arrow"));
        assert_eq!(previous.voice, Voice::Quiet, "page one is quiet");
        assert_eq!(next.voice, Voice::Speaks, "the speaker is on page three");
        shown.page = Pos::<GridPages>::new(2);
        let placed = place(at, &shown);
        let previous = placed.pager.previous.unwrap_or_else(|| panic!("an arrow"));
        assert_eq!(previous.voice, Voice::Quiet, "the speaker is on this page");
        shown.page = Pos::<GridPages>::new(0);
        let recorded = paint_of(&shown, at);
        let success = ambre_canvas::Theme::Light.chrome_palette().success;
        let next = place(at, &shown)
            .pager
            .next
            .unwrap_or_else(|| panic!("an arrow"));
        let marked = recorded.ops().iter().any(|op| {
            matches!(op, DrawOp::StrokePath { color: Some(c), bounds, .. }
                if *c == success && *bounds == next.frame)
        });
        assert!(
            marked,
            "the arrow toward the speaker takes the ring of a speaker"
        );
    }

    /// `MURMURE-692`, `MURMURE-694`: the first picture of a screen widens the call. A screen that
    /// goes on leaves the band a member brought back, until another share starts.
    #[test]
    fn the_first_picture_of_a_screen_widens_the_call_once() {
        let (none, held) = (Subject::None, Subject::Held);
        assert_eq!(Fill::Band.after_screen(none, held), Fill::Region);
        assert_eq!(Fill::Region.after_screen(none, held), Fill::Region);
        assert_eq!(
            Fill::Band.after_screen(held, held),
            Fill::Band,
            "the band stays"
        );
        assert_eq!(Fill::Band.after_screen(held, none), Fill::Band);
        assert_eq!(Fill::Region.after_screen(held, none), Fill::Region);
        assert_eq!(Fill::Band.after_screen(none, none), Fill::Band);
    }

    /// `MURMURE-651`: a participant with no video shows its initials in its tile, and every tile
    /// names its member in a strip under the picture.
    #[test]
    fn a_tile_without_video_shows_the_initials_and_each_tile_its_name() {
        let named = |text: &str| Validated::<DisplayName>::parse(text).ok();
        assert_eq!(initials(named("Ada Lovelace").as_ref()), "AL");
        assert_eq!(initials(named("ada").as_ref()), "A");
        assert_eq!(
            initials(named("jean-luc   picard de la barre").as_ref()),
            "JP"
        );
        assert_eq!(initials(named("(Bob) [Smith]").as_ref()), "BS");
        assert_eq!(initials(None), "");
        assert_eq!(label(Who::Member(Id::mint()), named("Ada").as_ref()), "Ada");
        assert_eq!(label(Who::Member(Id::mint()), None), "A participant");
        assert_eq!(label(Who::Own, named("Ada").as_ref()), "You");
        let shown = stage(2, 1);
        let placed = place(band(0.0, 180.0, 800.0), &shown);
        for tile in &placed.tiles {
            assert_eq!(tile.picture, tile.frame, "the picture takes the tile");
        }
        let names: HashMapNames = shown
            .others
            .iter()
            .enumerate()
            .map(|(i, p)| (p.member, ["Ada Lovelace", "Bob Kahn"][i]))
            .collect();
        let texts = painted_texts(&shown, &names);
        // Ada sends a video: her tile shows her name alone. Bob shows his initials and his name.
        assert!(texts.contains(&"Ada Lovelace".to_owned()), "{texts:?}");
        assert!(texts.contains(&"BK".to_owned()), "{texts:?}");
        assert!(texts.contains(&"Bob Kahn".to_owned()), "{texts:?}");
        assert!(!texts.contains(&"AL".to_owned()), "{texts:?}");
    }

    type HashMapNames = std::collections::HashMap<Id<User>, &'static str>;

    /// The text of each word the region of `stage` draws, in order.
    fn painted_texts(stage: &CallStage, names: &HashMapNames) -> Vec<String> {
        let name_of = |member: Id<User>| {
            names
                .get(&member)
                .and_then(|n| Validated::<DisplayName>::parse(*n).ok())
        };
        let placed = place(band(0.0, 180.0, 800.0), stage);
        words(stage, &placed, &name_of)
            .into_iter()
            .map(|w| w.text)
            .collect()
    }

    /// A pen over the fonts the app ships, so each text shapes into glyphs.
    fn paint_of(stage: &CallStage, at: Band) -> RecordingSurface {
        let mut surface = RecordingSurface::new();
        let mut font_cx = crate::ui::paint::tests::fonts();
        let mut cache = TextCache::new();
        let mut pen = Pen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            palette: ambre_canvas::Theme::Light.palette(),
            chrome: ambre_canvas::Theme::Light.chrome_palette(),
        };
        paint(&mut surface, &mut pen, Some(stage), at, &|_| None);
        paint_marks(&mut surface, &mut pen, Some(stage), at, &|_| None, None);
        surface
    }

    /// `MURMURE-865`: the tile under the pointer shows its pin button, and no other tile does.
    #[test]
    fn a_hovered_tile_shows_its_pin_button_alone() {
        let shown = stage(3, 3);
        let at = band(0.0, 180.0, 800.0);
        let placed = place(at, &shown);
        let tile = members(&placed)[0];
        let marks = |hover: Option<Point>| {
            let mut surface = RecordingSurface::new();
            let mut font_cx = crate::ui::paint::tests::fonts();
            let mut cache = TextCache::new();
            let mut pen = Pen {
                font_cx: &mut font_cx,
                cache: &mut cache,
                palette: ambre_canvas::Theme::Light.palette(),
                chrome: ambre_canvas::Theme::Light.chrome_palette(),
            };
            paint_marks(&mut surface, &mut pen, Some(&shown), at, &|_| None, hover);
            surface.ops().len()
        };
        let Who::Member(member) = tile.who else {
            panic!("a participant's tile");
        };
        assert_eq!(placed.hovered(Some(tile.frame.center())), Some(member));
        let own_tile = own(&placed).unwrap_or_else(|| panic!("an own tile"));
        assert_eq!(placed.hovered(Some(own_tile.frame.center())), None);
        // The button is one fill and one stroked glyph.
        assert_eq!(marks(Some(tile.frame.center())), marks(None) + 2);
        assert_eq!(marks(Some(own_tile.frame.center())), marks(None));
    }

    /// `MURMURE-684`, `MURMURE-685`: the member's own tile is small and apart from the grid, says "You", and
    /// marks a mute.
    #[test]
    fn the_own_tile_is_small_and_marks_a_mute() {
        let mut shown = stage(3, 3);
        let at = band(0.0, 180.0, 800.0);
        let placed = place(at, &shown);
        let mine = own(&placed).unwrap_or_else(|| panic!("an own tile"));
        for t in members(&placed) {
            assert!(mine.frame.height() < t.frame.height(), "{mine:?} {t:?}");
        }
        assert!(mine.frame.width() <= f64::from(OWN_WIDTH.get()) + 1e-6);
        let names = HashMapNames::new();
        assert!(painted_texts(&shown, &names).contains(&"You".to_owned()));
        let error = ambre_canvas::Theme::Light.chrome_palette().error;
        let white = ambre_draw::Color::from_rgba8(255, 255, 255, 255);
        // The mark of a mute is a square in the ink of an error. It sits at the top left of the
        // own tile, with a white microphone struck out.
        let marks = |shown: &CallStage| {
            let ops = paint_of(shown, at).ops().to_vec();
            let badge = ops
                .iter()
                .any(|op| matches!(op, DrawOp::FillPath { color: Some(c) } if *c == error));
            let corner = Rect::new(
                mine.frame.x0,
                mine.frame.y0,
                mine.frame.center().x,
                mine.frame.center().y,
            );
            let glyph = ops.iter().any(|op| {
                matches!(op, DrawOp::StrokePath { color: Some(c), bounds, .. }
                    if *c == white && corner.contains(bounds.center()))
            });
            (badge, glyph)
        };
        assert_eq!(
            marks(&shown),
            (false, false),
            "a live microphone shows no mark"
        );
        shown.own.microphone = Microphone::Muted;
        assert_eq!(marks(&shown), (true, true), "a mute shows its mark");
        let texts = painted_texts(&shown, &names);
        assert!(texts.contains(&"You".to_owned()), "{texts:?}");
    }

    /// `MURMURE-656`: while the member's camera goes into the call, its own tile draws it
    /// mirrored, and no initials. Every received video faces as sent. With the camera off, the
    /// tile draws no picture and shows the initials.
    #[test]
    fn the_own_tile_draws_the_camera_mirrored_while_it_is_on() {
        let mut shown = stage(2, 2);
        shown.own.member = Some(Id::<User>::mint());
        let at = band(0.0, 180.0, 800.0);
        let off = videos(&place(at, &shown));
        assert!(off.iter().all(|p| p.facing == Facing::AsSent), "{off:?}");
        assert!(!off.iter().any(|p| p.slot == ambre_core::OWN_SLOT));
        shown.own.video = Some(ambre_core::OWN_SLOT);
        let placed = place(at, &shown);
        let mine = own(&placed).unwrap_or_else(|| panic!("an own tile"));
        let on = videos(&placed);
        let mirrored: Vec<&Picture> = on.iter().filter(|p| p.facing == Facing::Mirrored).collect();
        assert_eq!(
            mirrored,
            vec![&Picture {
                slot: ambre_core::OWN_SLOT,
                dest: mine.picture,
                facing: Facing::Mirrored,
                fit: Fit::Cover,
            }]
        );
        let name = Validated::<DisplayName>::parse("Ada Lovelace").ok();
        let name_of = |_: Id<User>| name.clone();
        let texts: Vec<String> = words(&shown, &placed, &name_of)
            .into_iter()
            .filter(|w| w.said == Said::Initials)
            .map(|w| w.text)
            .collect();
        assert!(texts.is_empty(), "no initials over the camera: {texts:?}");
        shown.own.video = None;
        let placed = place(at, &shown);
        let initials: Vec<String> = words(&shown, &placed, &name_of)
            .into_iter()
            .map(|w| w.text)
            .collect();
        assert!(initials.contains(&"AL".to_owned()), "{initials:?}");
    }

    /// `MURMURE-654`: past the page size of its layout and its width, the region shows pages of
    /// that size, in the order of the admission. The band holds five, or three on a phone. The
    /// fill grid holds nine, a filled phone four, and the strip of the scene four, or three on a
    /// phone (`MURMURE-829`). An arrow
    /// turns to each other page, the turns stop at the ends, and a page past the last shows the
    /// last.
    #[test]
    fn the_pages_take_the_size_of_their_layout_and_width() {
        let sizes = [
            (Fill::Band, None, Width::Wider, 5),
            (Fill::Band, None, Width::Phone, 3),
            (Fill::Region, None, Width::Wider, 9),
            (Fill::Region, None, Width::Phone, 4),
            (Fill::Region, Some(SCREEN_SLOT), Width::Wider, 4),
            (Fill::Region, Some(SCREEN_SLOT), Width::Phone, 3),
        ];
        for (fill, screen, width, size) in sizes {
            let mut twenty = stage(20, 3);
            (twenty.fill, twenty.screen, twenty.width) = (fill, screen, width);
            let order: Vec<Id<User>> = twenty.others.iter().map(|p| p.member).collect();
            assert_eq!(twenty.grid().shown, order[..size], "{fill:?} {width:?}");
            assert_eq!(
                twenty.grid().paging.pages,
                Len::<GridPages>::of(20_usize.div_ceil(size))
            );
            twenty.page = Pos::<GridPages>::new(1);
            assert_eq!(twenty.grid().shown, order[size..(2 * size).min(20)]);
        }
        let at = band(0.0, 180.0, 1200.0);
        let mut twenty = stage(20, 3);
        let order: Vec<Id<User>> = twenty.others.iter().map(|p| p.member).collect();
        let first = place(at, &twenty);
        assert_eq!(member_ids(&first), order[..5]);
        assert!(first.pager.previous.is_none(), "no page before the first");
        let next = first
            .pager
            .next
            .unwrap_or_else(|| panic!("an arrow to the next page"));
        assert_eq!(
            first.press_at(next.frame.center()),
            Some(CallPress::Turn(Turn::Next))
        );
        let paging = twenty.grid().paging;
        assert_eq!(paging.pages, Len::<GridPages>::new(4));
        assert_eq!(paging.turned(Turn::Previous), Pos::<GridPages>::new(0));
        twenty.page = paging.turned(Turn::Next);
        let second = place(at, &twenty);
        assert_eq!(member_ids(&second), order[5..10]);
        let previous = second
            .pager
            .previous
            .unwrap_or_else(|| panic!("an arrow to the page before"));
        assert_eq!(
            second.press_at(previous.frame.center()),
            Some(CallPress::Turn(Turn::Previous))
        );
        for t in &second.tiles {
            for (_, arrow) in second.pager.arrows() {
                assert!(
                    t.frame.intersect(arrow.frame).area() < 1e-6,
                    "{t:?} {arrow:?}"
                );
            }
        }
        twenty.page = Pos::<GridPages>::new(3);
        let last = place(at, &twenty);
        assert_eq!(member_ids(&last), order[15..]);
        assert!(last.pager.next.is_none(), "no page after the last");
        twenty.page = Pos::<GridPages>::new(7);
        assert_eq!(
            twenty.grid().paging.page,
            Pos::<GridPages>::new(3),
            "a page past the last shows the last"
        );
        let texts = painted_texts(&twenty, &HashMapNames::new());
        assert!(
            texts.contains(&"16\u{2013}20 of 20".to_owned()),
            "{texts:?}"
        );
        assert!(last.indicator.is_some(), "the dots of the pages");
        assert!(last.pager.previous.is_some(), "an arrow to the page before");
        assert_ne!(Turn::Previous.verb(), Turn::Next.verb());
    }

    /// `MURMURE-667`: the page asks for exactly the members whose tile the grid shows. It names
    /// them in the order of its tiles, the pinned one first and large, nine at most. A pin of a member out of
    /// the call pins nobody.
    #[test]
    fn the_choice_names_exactly_the_tiles_the_grid_shows() {
        let at = band(0.0, 180.0, 800.0);
        for count in [0, 1, 5, 9, 10, 17, 30] {
            let mut shown = stage(count, count / 3);
            let inside = shown.others.get(3).map(|p| p.member);
            for page in 0..4 {
                for pin in [None, inside, Some(Id::<User>::mint())] {
                    shown.page = Pos::<GridPages>::new(page);
                    shown.pinned = pin;
                    let wanted = shown.wanted();
                    assert_eq!(wanted.members, member_ids(&place(at, &shown)));
                    assert!(wanted.members.len() <= 9, "{count}: {wanted:?}");
                    assert_eq!(wanted.width, shown.width);
                    let pinned = pin.filter(|m| shown.others.iter().any(|p| p.member == *m));
                    assert_eq!(wanted.large, pinned);
                    if pinned.is_some() {
                        assert_eq!(wanted.members.first().copied(), pinned);
                    }
                }
            }
            // The pages together name each participant once.
            shown.pinned = None;
            let pages = shown.grid().paging.pages.get();
            let mut all = Vec::new();
            for page in 0..pages {
                shown.page = Pos::<GridPages>::new(page);
                all.extend(shown.wanted().members);
            }
            let admitted: Vec<Id<User>> = shown.others.iter().map(|p| p.member).collect();
            assert_eq!(all, admitted);
        }
    }

    /// `MURMURE-668`: in the band, a pinned participant takes a tile at the start of the row, on
    /// every page. That tile is larger than each other tile, and the row beside it holds four. A press on
    /// its pin button asks for the pin again, which unpins it. A press elsewhere on a tile, or on the
    /// member's own tile, asks nothing.
    #[test]
    fn a_pinned_participant_stays_large_on_every_page() {
        for at in [band(0.0, 180.0, 800.0), band(0.0, 820.0, 1200.0)] {
            let mut shown = stage(20, 20);
            let ada = shown.others[12].member;
            shown.pinned = Some(ada);
            assert_eq!(shown.grid().paging.pages, Len::<GridPages>::new(5));
            for page in 0..5 {
                shown.page = Pos::<GridPages>::new(page);
                let placed = place(at, &shown);
                let tiles = members(&placed);
                let pinned = tiles[0];
                assert_eq!(pinned.who, Who::Member(ada));
                assert!(tiles.len() <= 5, "{} tiles", tiles.len());
                for t in &tiles[1..] {
                    assert!(t.frame.height() < pinned.frame.height(), "{t:?} {pinned:?}");
                    assert!(t.frame.x0 >= pinned.frame.x1, "{t:?} left of {pinned:?}");
                    assert_ne!(t.who, Who::Member(ada));
                }
                let button = pinned
                    .pin_button()
                    .unwrap_or_else(|| panic!("a pin button"));
                assert_eq!(placed.press_at(button.center()), Some(CallPress::Pin(ada)));
                assert_eq!(placed.press_at(pinned.frame.center()), None);
                let mine = own(&placed).unwrap_or_else(|| panic!("an own tile"));
                assert!(mine.pin_button().is_none());
                assert_eq!(placed.press_at(mine.frame.center()), None);
            }
        }
        // A sole other participant, pinned, shows large, and the grid beside it holds nothing.
        let mut one = stage(1, 1);
        one.pinned = one.others.first().map(|p| p.member);
        let placed = place(band(0.0, 180.0, 800.0), &one);
        assert_eq!(members(&placed).len(), 1);
        assert_eq!(one.grid().paging.pages, Len::<GridPages>::ONE);
    }

    /// `MURMURE-653`: a member stays outlined while its level passed the level of speech within
    /// the hold, and the paint outlines its tile alone.
    #[test]
    fn a_member_who_speaks_is_outlined_for_the_hold() {
        let (ada, bob) = (Id::<User>::mint(), Id::<User>::mint());
        let level = |v: f32| Bounded::<MeterLevel>::new(v).unwrap_or_else(|| panic!("{v}"));
        let at = |ms: f64| Instant::<PageLoad>::new(ms);
        let mut voices = Voices::default();
        voices.hear(ada, level(0.2), at(1_000.0));
        voices.hear(bob, level(0.001), at(1_000.0));
        assert_eq!(voices.of(ada, at(1_100.0)), Voice::Speaks);
        assert_eq!(voices.of(bob, at(1_100.0)), Voice::Quiet);
        assert_eq!(voices.of(ada, at(1_700.0)), Voice::Quiet);
        voices.hear(ada, level(0.05), at(1_650.0));
        assert_eq!(voices.of(ada, at(1_700.0)), Voice::Speaks);
        voices.clear();
        assert_eq!(voices.of(ada, at(1_700.0)), Voice::Quiet);

        let mut shown = stage(2, 0);
        if let Some(first) = shown.others.first_mut() {
            first.voice = Voice::Speaks;
        }
        let at = band(0.0, 180.0, 800.0);
        let placed = place(at, &shown);
        let surface = paint_of(&shown, at);
        let success = ambre_canvas::Theme::Light.chrome_palette().success;
        let outlined: Vec<Rect> = surface
            .ops()
            .iter()
            .filter_map(|op| match op {
                DrawOp::StrokePath {
                    color: Some(c),
                    bounds,
                    ..
                } if *c == success => Some(*bounds),
                _ => None,
            })
            .collect();
        let speaker = placed
            .tiles
            .iter()
            .find(|t| t.voice == Voice::Speaks)
            .map(|t| t.frame);
        assert_eq!(outlined, speaker.into_iter().collect::<Vec<_>>());
        // `MURMURE-811`: a faint halo of the success ink rings the ring.
        let halo = success.with_alpha(HALO_OPACITY.get());
        let haloed = surface.ops().iter().any(|op| {
            matches!(op, DrawOp::StrokePath { color: Some(c), bounds, .. }
                if *c == halo && speaker.is_some_and(|s| bounds.contains(s.center())
                    && bounds.width() > s.width()))
        });
        assert!(haloed, "the halo of the speaker");
    }

    /// `MURMURE-629`: a received screen takes a taller band, and a tile above the grid, taller
    /// than each tile of a participant. That holds for every count, in a tall and a short region.
    #[test]
    fn a_screen_takes_a_tile_taller_than_each_camera_above_their_row() {
        for region in [
            Size::new(px(800.0), px(900.0)),
            Size::new(px(800.0), px(300.0)),
        ] {
            for count in 0..=9 {
                let mut shown = stage(count, count);
                let plain = band_height(region, Some(&shown));
                shown.screen = Some(SCREEN_SLOT);
                let height = band_height(region, Some(&shown));
                assert!(height > plain, "{height:?}");
                let at = band(100.0, height.get(), region.width.get());
                let placed = place(at, &shown);
                let (slot, screen) = placed
                    .screen
                    .unwrap_or_else(|| panic!("a tile for the screen"));
                assert_eq!(slot, SCREEN_SLOT);
                assert!(screen.x0 >= 0.0 && screen.x1 <= 800.0, "{screen:?}");
                assert!(screen.y0 >= 100.0, "{screen:?}");
                for t in &placed.tiles {
                    assert!(screen.height() > t.frame.height(), "{screen:?} {t:?}");
                    assert!(screen.y1 <= t.frame.y0, "the screen sits above {t:?}");
                    assert!(t.frame.y1 <= 100.0 + f64::from(height.get()) + 1e-6);
                }
                assert_eq!(videos(&placed).first().map(|v| v.slot), Some(SCREEN_SLOT));
            }
        }
    }

    /// `MURMURE-620`: the paint draws the backdrop of the band, then one of each tile. The render
    /// runtime gets the slot of each picture in the box above its name. Out of a call, it
    /// paints nothing.
    #[test]
    fn the_band_places_each_slot_in_its_tile() {
        let shown = stage(2, 2);
        let at = band(400.0, 180.0, 800.0);
        let placed = place(at, &shown);
        let tiles = members(&placed);
        let picture = |slot: u32, dest: Rect| Picture {
            slot: Pos::new(slot),
            dest,
            facing: Facing::AsSent,
            fit: Fit::Cover,
        };
        assert_eq!(
            videos(&placed),
            vec![picture(0, tiles[0].picture), picture(1, tiles[1].picture)]
        );
        let surface = paint_of(&shown, at);
        let fills: Vec<Rect> = surface
            .ops()
            .iter()
            .filter_map(|op| match op {
                DrawOp::FillRect { rect, .. } => Some(*rect),
                _ => None,
            })
            .collect();
        // The stage, then the line at its foot. Each tile is a rounded path.
        assert_eq!(
            fills,
            vec![
                Rect::new(0.0, 400.0, 800.0, 580.0),
                Rect::new(0.0, 579.0, 800.0, 580.0)
            ]
        );
        let paths = surface
            .ops()
            .iter()
            .filter(|op| matches!(op, DrawOp::FillPath { .. }))
            .count();
        assert!(paths >= placed.tiles.len(), "{paths} paths");
        // Each word shapes into glyphs: two names, each tile with a video.
        let runs = surface
            .ops()
            .iter()
            .filter(|op| matches!(op, DrawOp::Glyphs { .. }))
            .count();
        assert!(
            runs >= words(&shown, &placed, &|_| None).len(),
            "{runs} runs"
        );
        let mut none = RecordingSurface::new();
        let mut font_cx = crate::ui::paint::tests::fonts();
        let mut cache = TextCache::new();
        let mut pen = Pen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            palette: ambre_canvas::Theme::Light.palette(),
            chrome: ambre_canvas::Theme::Light.chrome_palette(),
        };
        paint(&mut none, &mut pen, None, at, &|_| None);
        paint_marks(&mut none, &mut pen, None, at, &|_| None, None);
        assert!(none.ops().is_empty(), "no call paints no band");
    }

    /// The paint of `stage` in `at`: the grounds under the pictures, or the marks over them.
    fn layer_of(stage: &CallStage, at: Band, layer: Layer) -> RecordingSurface {
        let mut surface = RecordingSurface::new();
        let mut font_cx = crate::ui::paint::tests::fonts();
        let mut cache = TextCache::new();
        let mut pen = Pen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            palette: ambre_canvas::Theme::Light.palette(),
            chrome: ambre_canvas::Theme::Light.chrome_palette(),
        };
        let ada = Validated::<DisplayName>::parse("Ada Lovelace").ok();
        let name_of = |_: Id<User>| ada.clone();
        match layer {
            Layer::Under => paint(&mut surface, &mut pen, Some(stage), at, &name_of),
            Layer::Over => paint_marks(&mut surface, &mut pen, Some(stage), at, &name_of, None),
        }
        surface
    }

    /// Which pass of the paint a test reads.
    #[derive(Clone, Copy)]
    enum Layer {
        Under,
        Over,
    }

    /// Whether `ops` fill a path in `color`.
    fn fills_path(ops: &[DrawOp], color: ambre_draw::Color) -> bool {
        ops.iter()
            .any(|op| matches!(op, DrawOp::FillPath { color: Some(c) } if *c == color))
    }

    /// `MURMURE-808`: the band lays its tiles on the stage, centred across it. Each is as tall
    /// as the band past its margins, and 200 pixels wide at most. Each tile is rounded on the
    /// sunken ground. The own tile sits at the right end, on the foot of the row.
    #[test]
    fn the_band_lays_rounded_tiles_on_the_stage() {
        let at = band(0.0, 204.0, 1066.0);
        let shown = stage(4, 0);
        let placed = place(at, &shown);
        let tiles = members(&placed);
        assert_eq!(tiles.len(), 4);
        let mine = own(&placed).unwrap_or_else(|| panic!("an own tile"));
        for t in &tiles {
            assert!(t.frame.width() <= 200.0 + 1e-3, "{t:?}");
            assert!((t.frame.y0 - 10.0).abs() < 1e-3, "{t:?}");
            assert!((t.frame.y1 - 188.0).abs() < 1e-3, "{t:?}");
            assert!(t.frame.x1 <= mine.frame.x0, "{t:?} {mine:?}");
        }
        let (left, right) = (tiles[0].frame.x0, tiles[3].frame.x1);
        let row_right = mine.frame.x0 - f64::from(TILE_GAP.get());
        assert!(
            ((left - 12.0) - (row_right - right)).abs() < 1e-3,
            "centred: {left} {right} {row_right}"
        );
        assert!(
            (mine.frame.y1 - tiles[0].frame.y1).abs() < 1e-3,
            "on the foot"
        );
        assert!(
            (mine.frame.x1 - (1066.0 - 12.0)).abs() < 1e-3,
            "at the right end"
        );
        let chrome = ambre_canvas::Theme::Light.chrome_palette();
        let under = layer_of(&shown, at, Layer::Under);
        assert_eq!(
            under.fill_colors().first(),
            Some(&chrome.stage),
            "the stage"
        );
        let grounds = under
            .ops()
            .iter()
            .filter(
                |op| matches!(op, DrawOp::FillPath { color: Some(c) } if *c == chrome.surface_2),
            )
            .count();
        assert_eq!(grounds, placed.tiles.len(), "one rounded ground per tile");
    }

    /// `MURMURE-809`: each tile names its member on a chip at the left of its foot. The own
    /// tile says "You" on a chip at the right of its foot. The chips paint over the pictures,
    /// never under them.
    #[test]
    fn each_tile_names_its_member_on_a_chip_over_its_picture() {
        let at = band(0.0, 204.0, 1066.0);
        let shown = stage(2, 2);
        let placed = place(at, &shown);
        let names: Vec<(Said, Rect)> = words(&shown, &placed, &|_| None)
            .into_iter()
            .filter(|w| matches!(w.said, Said::Name | Said::Own))
            .map(|w| (w.said, w.inside))
            .collect();
        let frames: Vec<(Said, Rect)> = placed
            .tiles
            .iter()
            .map(|t| {
                let said = if t.who == Who::Own {
                    Said::Own
                } else {
                    Said::Name
                };
                (said, t.frame)
            })
            .collect();
        assert_eq!(names, frames);
        let under = layer_of(&shown, at, Layer::Under);
        assert!(
            !under
                .ops()
                .iter()
                .any(|op| matches!(op, DrawOp::Glyphs { .. })),
            "no name under the pictures"
        );
        let over = layer_of(&shown, at, Layer::Over);
        let ground = ambre_canvas::Theme::Light
            .palette()
            .shadow
            .with_alpha(CHIP_OPACITY.get());
        assert!(fills_path(over.ops(), ground), "a chip under each name");
        let white = ambre_draw::Color::from_rgba8(255, 255, 255, 255);
        let runs: Vec<f64> = over
            .ops()
            .iter()
            .filter_map(|op| match op {
                DrawOp::Glyphs {
                    color: Some(c),
                    transform,
                    ..
                } if *c == white => Some(transform.translation().x),
                _ => None,
            })
            .collect();
        assert_eq!(runs.len(), placed.tiles.len(), "{runs:?}");
        let mine = own(&placed).unwrap_or_else(|| panic!("an own tile"));
        let last = runs.last().copied().unwrap_or_default();
        assert!(last > mine.frame.center().x, "You at the right: {last}");
        for (x, t) in runs.iter().zip(members(&placed)) {
            assert!(*x < t.frame.center().x, "a name at the left: {x}");
        }
    }

    /// `MURMURE-837`: a name keeps one line on its chip, in a tile too narrow for it. The chip
    /// clips it to the tile.
    #[test]
    fn a_name_keeps_one_line_in_a_narrow_tile() {
        let at = band(0.0, 150.0, 240.0);
        let shown = phone(stage(3, 3), Fill::Band);
        let over = layer_of(&shown, at, Layer::Over);
        let white = ambre_draw::Color::from_rgba8(255, 255, 255, 255);
        let tops: Vec<f64> = over
            .ops()
            .iter()
            .filter_map(|op| match op {
                DrawOp::Glyphs {
                    color: Some(c),
                    transform,
                    ..
                } if *c == white => Some(transform.translation().y),
                _ => None,
            })
            .collect();
        assert_eq!(tops.len(), 3, "one run per name: {tops:?}");
        assert!(tops.iter().all(|y| (y - tops[0]).abs() < 1e-3), "{tops:?}");
    }

    /// `MURMURE-810`: a tile without video shows the initials of its member in the ink that reads
    /// on its colour (`PROFILE-010`). They sit on a round face of the peer colour of the member,
    /// in the middle of the tile.
    #[test]
    fn a_tile_without_video_shows_its_initials_on_a_round_face() {
        let at = band(0.0, 204.0, 1066.0);
        let mut shown = stage(2, 0);
        shown.own.member = Some(Id::<User>::mint());
        let placed = place(at, &shown);
        let under = layer_of(&shown, at, Layer::Under);
        for t in members(&placed) {
            let Who::Member(member) = t.who else {
                panic!("another participant");
            };
            assert!(fills_path(under.ops(), peer_color(&member)), "{t:?}");
        }
        let faces: Vec<Rect> = words(&shown, &placed, &|_| {
            Validated::<DisplayName>::parse("Ada Lovelace").ok()
        })
        .into_iter()
        .filter(|w| w.said == Said::Initials)
        .map(|w| w.inside)
        .collect();
        assert_eq!(faces.len(), placed.tiles.len());
        for (face, t) in faces.iter().zip(&placed.tiles) {
            assert!(
                (face.width() - face.height()).abs() < 1e-3,
                "round: {face:?}"
            );
            assert!(
                (face.center() - t.frame.center()).hypot() < 1e-3,
                "{face:?}"
            );
        }
        let ink = |who: Option<Id<User>>| {
            let [r, g, b] = who
                .map(|m| ambre_draw::peer_rgb(&m).initials_ink())
                .unwrap_or(ambre_core::Rgb::WHITE)
                .channels();
            ambre_draw::Color::from_rgba8(r, g, b, 255)
        };
        let bits = |c: ambre_draw::Color| u32::from_be_bytes(c.to_rgba8().to_u8_array());
        let mut drawn: Vec<u32> = under
            .ops()
            .iter()
            .filter_map(|op| match op {
                DrawOp::Glyphs { color: Some(c), .. } => Some(bits(*c)),
                _ => None,
            })
            .collect();
        let mut wanted: Vec<u32> = placed
            .tiles
            .iter()
            .map(|t| match t.who {
                Who::Member(member) => bits(ink(Some(member))),
                Who::Own => bits(ink(shown.own.member)),
            })
            .collect();
        drawn.sort_unstable();
        wanted.sort_unstable();
        assert_eq!(drawn, wanted, "each face in the ink of its colour");
    }

    /// `MURMURE-814`: the fill grid fills the region past its margins, the cells of one size,
    /// the last row from its left. The own tile takes the strong line.
    #[test]
    fn the_fill_grid_fills_the_region_from_the_left_of_its_last_row() {
        let at = band(0.0, 506.0, 1066.0);
        let mut shown = stage(4, 0);
        shown.fill = Fill::Region;
        let placed = place(at, &shown);
        assert_eq!(rows_of(&placed.tiles).len(), 2, "three by two");
        let first = placed.tiles[0].frame;
        let last = placed.tiles[4].frame;
        assert!(
            (placed.tiles[3].frame.x0 - first.x0).abs() < 1e-3,
            "the last row from the left"
        );
        let right = placed.tiles[2].frame.x1;
        assert!((first.x0 - 42.0).abs() < 1e-3, "{first:?}");
        assert!((right - (1066.0 - 42.0)).abs() < 1e-3, "{right}");
        assert!((first.y0 - 10.0).abs() < 1e-3 && (last.y1 - 488.0).abs() < 1e-3);
        let chrome = ambre_canvas::Theme::Light.chrome_palette();
        let under = layer_of(&shown, at, Layer::Under);
        let strong = under.ops().iter().any(|op| {
            matches!(op, DrawOp::StrokePath { color: Some(c), bounds, .. }
                if *c == chrome.border_strong && *bounds == last)
        });
        assert!(strong, "the own tile takes the strong line");
    }

    /// `MURMURE-815`: past one page, the grid shows a round arrow at each side it turns to. Its
    /// foot holds a dot per page, the page shown in the accent. The rank of the participants of
    /// the page sits beside the dots.
    #[test]
    fn the_pages_show_round_arrows_and_dots_with_the_rank_of_the_page() {
        let at = band(0.0, 506.0, 1066.0);
        let mut shown = stage(20, 0);
        shown.fill = Fill::Region;
        shown.page = Pos::<GridPages>::new(1);
        let placed = place(at, &shown);
        let indicator = placed.indicator.unwrap_or_else(|| panic!("the dots"));
        assert!((indicator.center().x - 533.0).abs() < 1e-3, "{indicator:?}");
        let pages: Vec<String> = words(&shown, &placed, &|_| None)
            .into_iter()
            .filter(|w| w.said == Said::Pages)
            .map(|w| w.text)
            .collect();
        assert_eq!(pages, ["10\u{2013}18 of 20"]);
        for (_, arrow) in placed.pager.arrows() {
            assert!(
                (arrow.frame.width() - arrow.frame.height()).abs() < 1e-3,
                "round"
            );
        }
        let chrome = ambre_canvas::Theme::Light.chrome_palette();
        let over = layer_of(&shown, at, Layer::Over);
        let count = |color| {
            over.ops()
                .iter()
                .filter(|op| matches!(op, DrawOp::FillPath { color: Some(c) } if *c == color))
                .count()
        };
        assert_eq!(count(chrome.accent), 1, "the page shown");
        assert_eq!(count(chrome.border_strong), 2, "the two other pages");
        shown.others.truncate(4);
        assert_eq!(place(at, &shown).indicator, None, "one page shows no dots");
    }

    /// `MURMURE-843`: each face covers its tile, and a shared screen shows whole inside its
    /// frame.
    #[test]
    fn a_face_covers_its_tile_and_a_screen_shows_whole() {
        let at = band(0.0, 506.0, 1066.0);
        let mut shown = stage(4, 4);
        (shown.fill, shown.screen) = (Fill::Region, Some(SCREEN_SLOT));
        let placed = place(at, &shown);
        let on = videos(&placed);
        let (screens, faces): (Vec<&Picture>, Vec<&Picture>) =
            on.iter().partition(|p| p.slot == SCREEN_SLOT);
        assert_eq!(screens.len(), 1, "{on:?}");
        assert!(screens.iter().all(|p| p.fit == Fit::Contain), "{screens:?}");
        assert!(!faces.is_empty(), "{on:?}");
        assert!(faces.iter().all(|p| p.fit == Fit::Cover), "{faces:?}");
    }

    /// `MURMURE-816`: the scene sets the screen in a rounded frame, and a chip at the left of
    /// its foot names whose screen it is.
    #[test]
    fn the_scene_frames_the_screen_and_names_whose_it_is() {
        let at = band(0.0, 506.0, 1066.0);
        let mut shown = stage(4, 0);
        (shown.fill, shown.screen) = (Fill::Region, Some(SCREEN_SLOT));
        let ines = shown.others[2].member;
        shown.sharer = Some(ines);
        let placed = place(at, &shown);
        let (_, frame) = placed.screen.unwrap_or_else(|| panic!("a screen"));
        let name_of = |m: Id<User>| {
            (m == ines)
                .then(|| Validated::<DisplayName>::parse("In\u{e8}s Roux").ok())
                .flatten()
        };
        let said: Vec<(String, Rect)> = words(&shown, &placed, &name_of)
            .into_iter()
            .filter(|w| w.said == Said::Screen)
            .map(|w| (w.text, w.inside))
            .collect();
        assert_eq!(said, [("In\u{e8}s's screen".to_owned(), frame)]);
        shown.sharer = None;
        let said: Vec<String> = words(&shown, &placed, &name_of)
            .into_iter()
            .filter(|w| w.said == Said::Screen)
            .map(|w| w.text)
            .collect();
        assert_eq!(said, ["A shared screen"]);
        let chrome = ambre_canvas::Theme::Light.chrome_palette();
        let under = layer_of(&shown, at, Layer::Under);
        let framed = under.ops().iter().any(|op| {
            matches!(op, DrawOp::StrokePath { color: Some(c), bounds, .. }
                if *c == chrome.border && *bounds == frame)
        });
        assert!(framed, "the frame of the screen");
        assert!(fills_path(under.ops(), chrome.surface), "on the surface");
    }

    /// `MURMURE-817`: on a desktop, the strip of the scene is 176 pixels wide at the right of
    /// the screen. Its tiles take one size down its height, the own tile last.
    #[test]
    fn the_strip_of_the_scene_takes_its_tiles_down_its_height() {
        let at = band(0.0, 506.0, 1066.0);
        let mut shown = stage(4, 0);
        (shown.fill, shown.screen) = (Fill::Region, Some(SCREEN_SLOT));
        let placed = place(at, &shown);
        let (_, screen) = placed.screen.unwrap_or_else(|| panic!("a screen"));
        let tiles = &placed.tiles;
        assert_eq!(tiles.len(), 5);
        assert_eq!(tiles.last().map(|t| t.who), Some(Who::Own));
        for t in tiles {
            assert!((t.frame.width() - 176.0).abs() < 1e-3, "{t:?}");
            assert!((t.frame.x1 - (1066.0 - 10.0)).abs() < 1e-3, "{t:?}");
            assert!(t.frame.x0 > screen.x1, "{t:?}");
            assert!((t.frame.height() - tiles[0].frame.height()).abs() < 1e-3);
        }
        assert!((tiles[0].frame.y0 - 10.0).abs() < 1e-3);
        assert!((tiles[4].frame.y1 - 496.0).abs() < 1e-3);
    }
}
