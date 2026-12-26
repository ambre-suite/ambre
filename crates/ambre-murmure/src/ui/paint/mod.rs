//! The painter of the message list (the Murmure message list spec).
//!
//! It lays out only the rows a viewport reaches from the bottom, with the
//! text pipeline every application shares (`MURMURE-187`, `MURMURE-188`).
//! It paints them on any drawing surface: the page's canvas, or the
//! recording surface of a host test.

use cards::{card_parts, card_texts, draw_card, draw_day, draw_new, draw_thread, summary_parts};
use hit::{byte_boxes, file_chips, pill_boxes, preview_boxes};
use ink::{CARD_BORDER, CARD_GROUND, Inks, MENTION_GROUND, draw_face, mix};
pub(crate) use ink::{fill_rounded, rounded};
use place::{Days, Placed, card_tall, place, text_column};
pub(crate) use row::shape;
use row::{body, previewed};

/// The thread summaries, cards and bands of the list.
mod cards;
/// What a point on the list hits, and the boxes it reads.
mod hit;
/// The inks of the list, and its rounded shapes and faces.
mod ink;
/// The painter of the message list: the row bounds, the layout and the draw.
mod painter;
/// The place and height of each row.
mod place;
/// The drawing of one row.
mod row;

pub use painter::{
    Calendar, Day, LinkHit, PREVIEW_TALL, Painted, PaintedRow, Pen, Pictured, RowBounds, Shown,
    paint_jump, paint_list,
};
pub(crate) use painter::{
    PILL_GAP, ROW_PAD, TEXT_LEFT, draw, painter_px, surface_px, text_height, text_width, view_rect,
};

use painter::AVATAR;
use painter::AVATAR_CORNER;
use painter::AVATAR_FONT;
use painter::Above;
use painter::CARD_CORNER;
use painter::CARD_FACE;
use painter::CARD_FACE_FONT;
use painter::CARD_FACE_OVERLAP;
use painter::CARD_FACES_FROM;
use painter::CARD_ICON;
use painter::CARD_MAX;
use painter::CARD_PAD_X;
use painter::CARD_PAD_Y;
use painter::DAY_MARGIN;
pub(crate) use painter::EDGE;
use painter::FACE_FONT;
use painter::JOIN_TALL;
use painter::JOINED_PAD;
use painter::LaidRow;
use painter::NEW_MARGIN;
use painter::PHONE_PATH;
use painter::PLACEHOLDER_ASPECT;
use painter::Played;
use painter::THREAD_FACE;
use painter::THREAD_FACE_CORNER;
use painter::THREAD_PAD;
use painter::UNDER;
use painter::Unread;
use painter::first_baseline;
#[cfg(test)]
pub(crate) use painter::tests;
