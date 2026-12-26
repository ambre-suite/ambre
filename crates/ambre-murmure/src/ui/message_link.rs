//! The address of one message: the page of Murmure, and three identifiers in
//! its fragment (`features/ambre-spec-murmure-message-links.md section 3`).
//!
//! A fragment never leaves the browser in a request. So the relay that serves
//! the page reads no identifier of a link (`ZK-074`).

use crate::MessageRef;
use ambre_core::id::{Channel, Id, Message, Segment};

/// The page a link opens. It names no space and no channel.
const PAGE: &str = "/murmure";

/// The fields of the fragment.
const CHANNEL_FIELD: &str = "channel=";
const SEGMENT_FIELD: &str = "segment=";
const MESSAGE_FIELD: &str = "message=";

/// What a link to a message names: where the message lies, and nothing of
/// what it says (`MURMURE-348`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MessageLink {
    /// The channel of the message.
    pub channel: Id<Channel>,
    /// The message, by its segment.
    pub at: MessageRef,
}

impl MessageLink {
    /// The address of the message on the origin of the page. Inverse of
    /// [`MessageLink::read`] over its fragment.
    #[must_use]
    pub fn address(&self) -> String {
        let MessageRef { segment, message } = self.at;
        format!(
            "{PAGE}#{CHANNEL_FIELD}{}&{SEGMENT_FIELD}{segment}&{MESSAGE_FIELD}{message}",
            self.channel
        )
    }

    /// The link `fragment` spells, `None` when a field is absent or holds no
    /// identifier. The fragment may open on `#` or not.
    #[must_use]
    pub fn read(fragment: &str) -> Option<Self> {
        let field = |name: &str| {
            fragment
                .trim_start_matches('#')
                .split('&')
                .find_map(|field| field.strip_prefix(name))
        };
        Some(Self {
            channel: Id::<Channel>::parse_str(field(CHANNEL_FIELD)?).ok()?,
            at: MessageRef {
                segment: Id::<Segment>::parse_str(field(SEGMENT_FIELD)?).ok()?,
                message: Id::<Message>::parse_str(field(MESSAGE_FIELD)?).ok()?,
            },
        })
    }
}

/// The unit tests of the address of a message.
#[cfg(test)]
#[path = "message_link_tests.rs"]
mod tests;
