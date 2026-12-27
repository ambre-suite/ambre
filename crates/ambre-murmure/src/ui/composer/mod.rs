//! The composer of a channel (the Murmure composer spec).
//!
//! A band at the foot of the channel's region, where the member writes. It
//! drives the inline editor every application shares, fed by the page's input
//! pipe (`MURMURE-430`). Each channel keeps its own draft while the member
//! moves between channels (`MURMURE-195`). A channel draws its field in a
//! rounded frame (`MURMURE-787`). The frame leaves a row at its foot for the
//! controls the page lays over the canvas: attach, emoji, mention and send
//! (`MURMURE-788`). None of them formats, so no toolbar shows (`MURMURE-196`).
//!
//! The editor applies its edits at paint, where the font context lives. So
//! Enter only asks to send, and the next paint reads the draft once every key
//! typed before it has landed. What the member types between the two waits
//! for the next draft (`MURMURE-960`).
//!
//! The row of the controls of a channel names the members typing in it, and a
//! strip above the field names them in a thread. Neither line moves the list
//! when someone starts or stops.
//!
//! Each draft keeps its own history, read at paint like its edits: `Ctrl+Z`
//! and `Ctrl+Shift+Z` walk it (`MURMURE-433`). A send drops it, so no undo
//! reaches a message sent (`MURMURE-434`).
//!
//! An edit loads a message of the member into the composer, and puts the
//! draft and its history aside until the edit ends (`MURMURE-203`).
//!
//! The thread's region has a composer of its own, whose drafts are kept per
//! thread (`MURMURE-525`). Enter there sends a reply to the root
//! (`MURMURE-523`). A box under its field sends the reply to the channel as
//! well, and unchecks once sent (`MURMURE-531`).

use history::History;
use painting::{body_style, span_of};
pub use sending::Sent;

/// The edit of a sent message, the shelf of drafts, and the text written in.
mod editing;
/// The undo history of a draft.
mod history;
/// The keys and pointer events the composer takes.
mod keys;
/// The mention list, the mark bar and the styles of a draft.
mod marks;
/// The painting of the band, its field, its controls and its files.
mod painting;
/// The flush of a draft into a send, and the mentions it keeps.
mod sending;
/// The state of the composer, its frame and its bar.
mod state;

pub use state::{
    ALSO_CHORD, ALSO_IN_CHANNEL, BAR_HEIGHT, BarPress, COMPOSER_HINT, CaretBox, Composer,
    Composition, DraftOf, EDITING_LINE, FrameMargins, Hint, REPLY_HINT, UPLOADING, also_said,
    also_words, channel_hint, typing_line,
};
pub(crate) use state::{FILES_HEIGHT, TYPING_HEIGHT};
pub(super) use state::{
    KEYCAP_CORNER, KEYCAP_EDGE, KEYCAP_FOOT, KEYCAP_GAP, KEYCAP_PAD, chord_look,
};

use state::Asking;
use state::BAR_ABOVE;
use state::BAR_CONTROLS;
use state::BAR_UNDER;
use state::BOX_CORNER;
use state::BOX_LEFT;
use state::BOX_SIZE;
use state::Composing;
use state::Drag;
use state::Editing;
use state::FAMILY;
use state::FRAME_ABOVE;
use state::FRAME_RADIUS;
use state::Focus;
use state::MIN_LINE_HEIGHT;
use state::Marks;
use state::REMOVE_MARK;
use state::SEND_WIDTH;
use state::TEXT_RIGHT;
use state::TEXT_TOP;
use state::Typing;
