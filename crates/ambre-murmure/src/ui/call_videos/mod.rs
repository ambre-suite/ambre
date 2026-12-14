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

use drawing::{FACE_BAND, FACE_GRID, FACE_SMALL, INDICATOR_TALL};
pub use drawing::{Pen, paint, paint_marks};
pub use placing::{band_height, covers_composer, place, region_height};
use words::Face;
pub use words::{
    NameOf, Picture, Said, Words, first_name, initials, initials_of, label, videos, words,
};

/// The painting of the tiles, their chips and marks, and the pager.
mod drawing;
/// The layouts of the video region, its bands and its tiles.
mod layout;
/// The place of each tile in the band, the grid, the scene or the phone layout.
mod placing;
/// The pictures, initials, names and words of the tiles.
mod words;

pub use layout::{
    Arrow, Axis2, Band, CallPress, CallStage, Fill, Grid, GridPages, Layout, Off, Own, PHONE_BAND,
    PHONE_CONTROLS, Pager, Paging, Participant, Placed, SCREEN_BAND, Subject, Tile, Tiles, Turn,
    VIDEO_BAND, Voice, Voices, Wanted, Who, Width, grid,
};

use layout::ARROW_DOWN;
use layout::ARROW_SIDE;
use layout::Area;
use layout::BAND_FOOT;
use layout::BAND_SHARE;
use layout::BAND_TILE;
use layout::BESIDE_PINNED;
use layout::CAMERA_ROW_SHARE;
use layout::GRID_FOOT;
use layout::MARGIN;
use layout::OWN_HEIGHT;
use layout::OWN_SHARE;
use layout::OWN_WIDTH;
use layout::PAGER_ROOM;
use layout::PHONE_MARGIN;
use layout::PHONE_OWN_ASPECT;
use layout::PHONE_OWN_WIDTH;
use layout::PHONE_SCREEN_ASPECT;
use layout::PHONE_STRIP_ASPECT;
use layout::PINNED_SHARE;
use layout::SCREEN_BAND_SHARE;
use layout::SIDE;
use layout::STRIP_GAP;
use layout::STRIP_WIDTH;
use layout::TILE_ASPECT;
use layout::TILE_GAP;
