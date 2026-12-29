//! The message list as the view draws it (the Murmure message list spec).
//!
//! What the Logic thread sends, folded into the rows a canvas paints. It
//! holds the messages of each channel and each thread, in order, and the
//! header and the words of each row. Pure, so the host tests hold it. The painter in
//! `paint` lays the rows out and draws them.

pub use row::{BodyInk, CallState, Header};
pub use row::{
    BodyMark, CALL_JOIN, CallCard, Face, HeaderWords, Row, RowKey, RowWords, ThreadWords,
    chip_label, file_label, reply_count, root_words,
};
pub use window::{OnScreen, Window, from_bottom, window};

/// The rows of the message list and the list that folds them.
mod messages;
/// The line of a saved copy thrown away.
mod refused;
/// The rows of the list and the words each shows.
mod row;
/// The window of rows the view lays out.
mod window;

pub use refused::{DETAILS, RefusedCopy};

pub use messages::{
    BAND_DAMAGED, BAND_KEYS, BAND_RETRY, Band, CALL_ENDED, CALL_LIVE, Conversations, DELETED,
    EDITED, FROM_THREAD, GROUP_SPAN, JUMP_HINT, JUMP_TO_LATEST, ListOf, ListRow, MessageList,
    ReadMarks, UNKNOWN_MEMBER, UNREAD_LINE, UnreadLine, row_of,
};

#[cfg(test)]
pub(crate) use messages::tests;
