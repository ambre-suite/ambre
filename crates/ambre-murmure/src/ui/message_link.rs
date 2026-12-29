//! The address of one message: the page of Murmure, and the identifiers in
//! its fragment (`features/ambre-spec-murmure-message-links.md section 3`).
//!
//! A fragment never leaves the browser in a request. So the relay that serves
//! the page reads no identifier of a link (`ZK-074`).

use crate::{MessageRef, MurmurePane, Region, Sidebar};
use ambre_bus::Request;
use ambre_core::id::{Channel, Id, Message, Segment};
use ambre_core::{Name, Seq, Validated};

/// The page a link opens. It names no space and no channel.
const PAGE: &str = "/murmure";

/// The fields of the fragment.
const CHANNEL_FIELD: &str = "channel=";
const SEGMENT_FIELD: &str = "segment=";
const MESSAGE_FIELD: &str = "message=";
const REPLY_FIELD: &str = "reply=";

/// What a link to a message names: where the message lies, and nothing of
/// what it says (`MURMURE-348`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MessageLink {
    /// The channel of the message.
    pub channel: Id<Channel>,
    /// The message, by its segment. The root of its thread, for a reply.
    pub at: MessageRef,
    /// The reply of that thread the link points at (`MURMURE-984`). `None`
    /// for a message of the channel itself.
    pub reply: Option<Id<Message>>,
}

impl MessageLink {
    /// The address of the message on the origin of the page. Inverse of
    /// [`MessageLink::read`] over its fragment.
    #[must_use]
    pub fn address(&self) -> String {
        let MessageRef { segment, message } = self.at;
        let reply = self
            .reply
            .map(|reply| format!("&{REPLY_FIELD}{reply}"))
            .unwrap_or_default();
        format!(
            "{PAGE}#{CHANNEL_FIELD}{}&{SEGMENT_FIELD}{segment}&{MESSAGE_FIELD}{message}{reply}",
            self.channel
        )
    }

    /// The link `address` spells on the page of Murmure at `origin`. `None`
    /// for any other address, which the browser opens as it opens the rest.
    #[must_use]
    pub fn read_address(address: &str, origin: &str) -> Option<Self> {
        let (page, fragment) = address.split_once('#')?;
        (page.strip_prefix(origin)? == PAGE)
            .then(|| Self::read(fragment))
            .flatten()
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
            // A cut reply names no message, as any other cut field.
            reply: field(REPLY_FIELD)
                .map(Id::<Message>::parse_str)
                .transpose()
                .ok()?,
        })
    }
}

/// What a page does with a link its user opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkAnswer {
    /// The page does not know every channel of its user yet.
    Waiting,
    /// The user is a member of the channel: it opens (`MURMURE-351`).
    Open,
    /// A public channel of a space of the user, which they have not joined
    /// (`MURMURE-942`).
    Join {
        /// Its name, as the catalogue lists it.
        name: Option<Validated<Name>>,
    },
    /// Any other channel, private, deleted or unknown (`MURMURE-352`).
    Refused,
}

impl Sidebar {
    /// What the page does with a link to `channel`. It reads what the page
    /// holds, and asks the relay nothing.
    #[must_use]
    pub fn answer_link(&self, channel: Id<Channel>) -> LinkAnswer {
        if self.is_member(channel) {
            LinkAnswer::Open
        } else if self.listed_in(channel).is_some() {
            LinkAnswer::Join {
                name: self.name_of(channel),
            }
        } else if self.knows_every_channel() {
            LinkAnswer::Refused
        } else {
            LinkAnswer::Waiting
        }
    }
}

ambre_core::define_flag! {
    /// Whether the list marks the row it rests on.
    pub enum Marking {
        /// The row is where the list rests, and nothing more.
        Plain,
        /// The row is the message of the link: it is marked until the next
        /// press (`MURMURE-985`).
        Marked,
    }
}

/// The row a region rests on for a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkedRow {
    /// The message of the row.
    pub message: Id<Message>,
    /// Whether the list marks it.
    pub marking: Marking,
    /// Which press asked for it: a second one brings the list there again.
    pub asked: Seq<Request>,
}

/// The link the page followed, until the next press of the user. While it
/// lasts, no read cursor of its lists moves (`MURMURE-354`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Linked {
    /// The link.
    pub link: MessageLink,
    /// Whether the message is shown marked. The start of the history, shown
    /// in place of an older message, is not.
    pub marking: Marking,
    /// Which press asked for it.
    pub asked: Seq<Request>,
}

impl Linked {
    /// The row `region` rests on while the page shows `pane`. `None` once the
    /// page shows another list.
    #[must_use]
    pub fn row(&self, region: Region, pane: MurmurePane) -> Option<LinkedRow> {
        let MessageLink { channel, at, reply } = self.link;
        match (region, pane) {
            (Region::Channel, pane) => (pane.shown_channel()? == channel).then_some(LinkedRow {
                message: at.message,
                // The reply is marked, in its thread.
                marking: if reply.is_some() {
                    Marking::Plain
                } else {
                    self.marking
                },
                asked: self.asked,
            }),
            (Region::Thread, MurmurePane::Thread { channel: of, root }) => {
                let reply = reply.filter(|_| of == channel && root.message == at.message)?;
                Some(LinkedRow {
                    message: reply,
                    marking: self.marking,
                    asked: self.asked,
                })
            }
            (Region::Thread, _) => None,
        }
    }
}

/// The unit tests of the address of a message.
#[cfg(test)]
#[path = "message_link_tests.rs"]
mod tests;
