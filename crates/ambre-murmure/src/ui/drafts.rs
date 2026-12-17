//! The drafts kept on the device (the Murmure composer spec, section 3).
//!
//! A draft is work the user has not sent, so a reload finds it
//! (`MURMURE-210`). The shelf holds the draft of every channel and thread
//! the user wrote in, and hands each change to the local store the launcher
//! owns. The store keeps the rows apart from the documents, so no eviction
//! reaches them (`MURMURE-214`). Nothing here sends a draft anywhere else
//! (`MURMURE-211`).
//!
//! The key of a row starts with the user's identifier. So a second person
//! signed in on the device reads none of the first's.

use ambre_core::Count;
use ambre_core::index::{Pos, Span};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::message::{Mention, MentionTarget, MessageDraft, StyleMark, TextStyle};
use ambre_bus::DraftKey;
use ambre_core::id::{Channel, Id, Message, User};
use ambre_core::{Char, Opaque, OpaqueKind, OpaqueLength, SealedAtRest, Seq, SeqKind};
use serde::{Deserialize, Serialize};

use crate::logic::document::schema::Mark;
use crate::ui::composer::DraftOf;

/// What the shelf asks the local store to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DraftWrite {
    /// Keep `row` under `key`, in place of the row there.
    Put {
        key: DraftKey,
        row: Opaque<DraftRows>,
    },
    /// Delete the row under `key`.
    Delete { key: DraftKey },
    /// Delete every row whose key falls in `lower..=upper`: a channel's
    /// draft and its threads' (`MURMURE-215`).
    DeleteRange { lower: DraftKey, upper: DraftKey },
}

/// The kind of a draft as a row of the store keeps it: the JSON text the
/// shelf encodes, `Opaque<DraftRows>`. The store seals its bytes, and hands
/// them back to be read. It holds what the user typed, so `Debug` prints the
/// length alone, and it has no serde form: it leaves the page sealed.
pub enum DraftRows {}

impl OpaqueKind for DraftRows {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("DraftRow");
    const LENGTH: OpaqueLength = OpaqueLength::Bytes;
}

impl SealedAtRest for DraftRows {}

/// Where the shelf's writes go: the local store on the page, nowhere in a
/// test.
pub type DraftSink = Rc<dyn Fn(DraftWrite)>;

/// The loads and losses a draft shelf went through: what a view repaints for
/// when it moves.
pub enum ShelfVersion {}

impl SeqKind for ShelfVersion {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ShelfVersion");
}

/// How many losses of a draft shelf a reader applied, so its next read
/// starts past them.
pub enum ShelfLosses {}

impl ambre_core::NarrowCount for ShelfLosses {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("LossCount");
}

/// The drafts the device keeps, shared by every region of the page and the
/// page's relay. A clone is the same shelf.
#[derive(Clone, Default)]
pub struct DraftShelf(Rc<RefCell<Shelf>>);

#[derive(Default)]
struct Shelf {
    /// Whose drafts these are, once the session names them.
    user: Option<Id<User>>,
    drafts: HashMap<DraftOf, MessageDraft>,
    /// Drafts written before the user was known, kept once they are.
    unsaved: Vec<DraftOf>,
    /// Every loss so far, in order. A composer drops what it holds of each
    /// one it has not read yet, so it never writes a forgotten draft back.
    losses: Vec<Loss>,
    /// Counts the loads and the losses, which a view repaints for. A draft
    /// put moves it not: the region that typed it already shows it.
    version: Seq<ShelfVersion>,
    sink: Option<DraftSink>,
}

/// Drafts the shelf deleted, which no composer may keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loss {
    /// The drafts of a channel and of its threads (`MURMURE-215`).
    Channel(Id<Channel>),
    /// Every draft this page shows: the user signed out. The store keeps
    /// them for that user's next sign-in (`MURMURE-216`).
    All,
}

impl Shelf {
    fn write(&self, write: DraftWrite) {
        if let Some(sink) = &self.sink {
            sink(write);
        }
    }

    /// Hand the store the draft `of` as the shelf holds it now.
    fn save(&self, user: Id<User>, of: DraftOf) {
        let key = row_key(user, of);
        match self.drafts.get(&of) {
            Some(draft) => self.write(DraftWrite::Put {
                key,
                row: encode(draft),
            }),
            None => self.write(DraftWrite::Delete { key }),
        }
    }
}

impl DraftShelf {
    /// Send every write from now on to `sink`.
    pub fn set_sink(&self, sink: DraftSink) {
        self.0.borrow_mut().sink = Some(sink);
    }

    /// Take the rows the store keeps for `user`, read back after a reload.
    /// A draft typed before they landed keeps its text, and is saved now.
    pub fn load(&self, user: Id<User>, rows: Vec<(DraftKey, Opaque<DraftRows>)>) {
        let mut shelf = self.0.borrow_mut();
        shelf.user = Some(user);
        shelf.version = shelf.version.next();
        for (key, row) in rows {
            if let (Some(of), Some(draft)) = (parse_key(user, &key), decode(&row)) {
                shelf.drafts.entry(of).or_insert(draft);
            }
        }
        for of in std::mem::take(&mut shelf.unsaved) {
            shelf.save(user, of);
        }
    }

    /// The draft the device keeps `of` a channel or a thread.
    pub fn get(&self, of: DraftOf) -> Option<MessageDraft> {
        self.0.borrow().drafts.get(&of).cloned()
    }

    /// Keep `draft` as the draft `of` a channel or a thread, or delete it
    /// with `None`. A draft the shelf already holds writes nothing.
    pub fn put(&self, of: DraftOf, draft: Option<MessageDraft>) {
        let mut shelf = self.0.borrow_mut();
        if shelf.drafts.get(&of) == draft.as_ref() {
            return;
        }
        match draft {
            Some(draft) => shelf.drafts.insert(of, draft),
            None => shelf.drafts.remove(&of),
        };
        match shelf.user {
            Some(user) => shelf.save(user, of),
            None => shelf.unsaved.push(of),
        }
    }

    /// Delete the drafts of `channel` and of its threads: the user lost it
    /// (`MURMURE-215`). Another channel's stay (`MURMURE-217`).
    pub fn forget_channel(&self, channel: Id<Channel>) {
        let mut shelf = self.0.borrow_mut();
        shelf.drafts.retain(|of, _| of.channel() != channel);
        shelf.unsaved.retain(|of| of.channel() != channel);
        shelf.losses.push(Loss::Channel(channel));
        shelf.version = shelf.version.next();
        if let Some(user) = shelf.user {
            let lower = row_key(user, DraftOf::Channel(channel));
            let upper = DraftKey::new(format!("{lower}{SEPARATOR}\u{10FFFF}"));
            shelf.write(DraftWrite::DeleteRange { lower, upper });
        }
    }

    /// Forget every draft this page holds: the user signed out. The store
    /// keeps each one, sealed under its tag in the database of that user. The
    /// next sign-in finds it, and the next person reads none (`MURMURE-216`,
    /// `RESID-037`).
    pub fn sign_out(&self) {
        let mut shelf = self.0.borrow_mut();
        shelf.user = None;
        shelf.drafts.clear();
        shelf.unsaved.clear();
        shelf.losses.push(Loss::All);
        shelf.version = shelf.version.next();
    }

    /// Moves at each load and each loss.
    pub fn version(&self) -> Seq<ShelfVersion> {
        self.0.borrow().version
    }

    /// The losses after the first `seen`, and how many there are in all.
    pub fn losses_since(&self, seen: Count<ShelfLosses>) -> (Vec<Loss>, Count<ShelfLosses>) {
        let shelf = self.0.borrow();
        let losses = usize::try_from(seen.get())
            .ok()
            .and_then(|seen| shelf.losses.get(seen..))
            .unwrap_or_default()
            .to_vec();
        (losses, Count::<ShelfLosses>::of(shelf.losses.len()))
    }
}

/// What parts a row key: the user, the channel, the root of a thread.
const SEPARATOR: char = '/';

/// The first key of `user`'s rows, and the last: every row of theirs falls
/// between the two.
pub fn user_range(user: Id<User>) -> (DraftKey, DraftKey) {
    (
        DraftKey::new(format!("{user}{SEPARATOR}")),
        DraftKey::new(format!("{user}{SEPARATOR}\u{10FFFF}")),
    )
}

/// The key of the row that keeps the draft `of`, among `user`'s.
fn row_key(user: Id<User>, of: DraftOf) -> DraftKey {
    DraftKey::new(match of {
        DraftOf::Channel(channel) => format!("{user}{SEPARATOR}{channel}"),
        DraftOf::Thread(channel, root) => {
            format!("{user}{SEPARATOR}{channel}{SEPARATOR}{root}")
        }
    })
}

/// The draft a row key of `user` names, `None` for another user's key or one
/// that does not parse.
fn parse_key(user: Id<User>, key: &DraftKey) -> Option<DraftOf> {
    let mut parts = key.as_str().split(SEPARATOR);
    if Id::<User>::parse_str(parts.next()?).ok()? != user {
        return None;
    }
    let channel = Id::<Channel>::parse_str(parts.next()?).ok()?;
    let of = match parts.next() {
        None => DraftOf::Channel(channel),
        Some(root) => DraftOf::Thread(channel, Id::<Message>::parse_str(root).ok()?),
    };
    parts.next().is_none().then_some(of)
}

/// A draft as a row keeps it.
#[derive(Serialize, Deserialize)]
struct Row {
    text: String,
    mentions: Vec<RowMention>,
    styles: Vec<RowStyle>,
}

/// A mention of a row: a member, or the channel with no member.
#[derive(Serialize, Deserialize)]
struct RowMention {
    user: Option<Id<User>>,
    start: Pos<Char>,
    end: Pos<Char>,
}

/// A style of a row, by its mark name, with the address of a link. A name
/// this build does not know reads as `None`.
#[derive(Serialize, Deserialize)]
struct RowStyle {
    #[serde(with = "mark_name")]
    style: Option<Mark>,
    link: Option<ambre_core::LinkUrl>,
    start: Pos<Char>,
    end: Pos<Char>,
}

/// A style name kept as the word of its mark. An older or a newer build may
/// write a word this one does not know. That word must not refuse the row.
mod mark_name {
    use ambre_core::crdt::CrdtName;
    use serde::{Deserialize, Deserializer, Serializer};

    use crate::logic::document::schema::Mark;

    pub(super) fn serialize<S: Serializer>(mark: &Option<Mark>, out: S) -> Result<S::Ok, S::Error> {
        out.serialize_str(mark.map_or("", Mark::as_str))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        input: D,
    ) -> Result<Option<Mark>, D::Error> {
        let word = std::borrow::Cow::<str>::deserialize(input)?;
        Ok(Mark::parse(&word))
    }
}

/// The row that keeps `draft`.
fn encode(draft: &MessageDraft) -> Opaque<DraftRows> {
    let mentions = draft
        .mentions
        .iter()
        .map(|mention| RowMention {
            user: match mention.target {
                MentionTarget::User(user) => Some(user),
                MentionTarget::Channel => None,
            },
            start: mention.range.start,
            end: mention.range.end,
        })
        .collect();
    let styles = draft
        .styles
        .iter()
        .map(|mark| {
            let (style, link) = match &mark.style {
                TextStyle::Bold => (Mark::Bold, None),
                TextStyle::Italic => (Mark::Italic, None),
                TextStyle::Strike => (Mark::Strike, None),
                TextStyle::Code => (Mark::Code, None),
                TextStyle::Link(address) => (Mark::Link, Some(address.clone())),
                TextStyle::CodeBlock => (Mark::CodeBlock, None),
                TextStyle::Quote => (Mark::Quote, None),
                TextStyle::List => (Mark::List, None),
            };
            RowStyle {
                style: Some(style),
                link,
                start: mark.range.start,
                end: mark.range.end,
            }
        })
        .collect();
    let row = Row {
        text: draft.text.clone(),
        mentions,
        styles,
    };
    Opaque::<DraftRows>::new(serde_json::to_string(&row).unwrap_or_default())
}

/// The draft `row` keeps, `None` for a row that does not parse. A style of a
/// name this build does not know is dropped, and the text stays.
fn decode(row: &Opaque<DraftRows>) -> Option<MessageDraft> {
    // The slice reader, not the `str` one. Main already links it for the
    // JSON update of a delta, so a second reader adds code and no check.
    let row: Row = serde_json::from_slice(row.as_str().as_bytes()).ok()?;
    let mentions = row
        .mentions
        .into_iter()
        .map(|mention| Mention {
            target: mention
                .user
                .map_or(MentionTarget::Channel, MentionTarget::User),
            range: Span::<Char>::new(mention.start, mention.end),
        })
        .collect();
    let styles = row
        .styles
        .into_iter()
        .filter_map(|mark| {
            let style = match (mark.style?, mark.link) {
                (Mark::Bold, _) => TextStyle::Bold,
                (Mark::Italic, _) => TextStyle::Italic,
                (Mark::Strike, _) => TextStyle::Strike,
                (Mark::Code, _) => TextStyle::Code,
                (Mark::Link, Some(address)) if crate::logic::style::linkable(&address) => {
                    TextStyle::Link(address)
                }
                (Mark::CodeBlock, _) => TextStyle::CodeBlock,
                (Mark::Quote, _) => TextStyle::Quote,
                (Mark::List, _) => TextStyle::List,
                (Mark::Link | Mark::Mention, _) => return None,
            };
            Some(StyleMark {
                style,
                range: Span::<Char>::new(mark.start, mark.end),
            })
        })
        .collect();
    Some(MessageDraft {
        text: row.text,
        mentions,
        styles,
    })
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "drafts_tests.rs"]
mod tests;
