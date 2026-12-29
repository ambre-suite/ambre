//! The container names, the keys, the values and the version gate.

use crate::logic::error::MurmureError;
use ambre_core::Version;
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Channel, Id, Space};
use ambre_core::schema::Schema;
use ambre_core::{Authored, Instant};
use ambre_crdt::Fields;
use loro::{LoroDoc, LoroList, LoroMap, LoroValue, ValueOrContainer};

/// The layout version this build writes and reads (`MURMURE-020`).
///
/// Raise it in the commit that changes a key or a value type, and append the
/// new section to `schema/shapes.txt`.
pub const SCHEMA_VERSION: Version<Schema> = Version::new(5);

ambre_core::crdt_names! {
    /// The root containers of the Murmure documents. A document of each kind
    /// opens the roots its kind holds.
    pub(crate) enum Root: ContainerName {
        /// The root map every Murmure document carries (`MURMURE-001`), read
        /// through [`HeaderKey`].
        Header = "header",
        /// The `space` root of a space document, read through [`SpaceKey`].
        Space = "space",
        /// The `categories` root of a space document, one [`CategoryKey`] map
        /// per `Id<Category>`.
        Categories = "categories",
        /// The `channels` root of a space document, the catalogue: one
        /// [`EntryKey`] map per public `Id<Channel>`.
        Catalogue = "channels",
        /// The `channel` root of a `meta` document, read through
        /// [`ChannelKey`].
        Channel = "channel",
        /// The `segments` list of a `meta` document, one [`SegmentKey`] map per
        /// segment.
        Segments = "segments",
        /// The `pinned` root of a `meta` document: one plain value per pinned
        /// message, keyed by `Id<Message>` and read through [`PinKey`]
        /// (`MURMURE-338`).
        Pinned = "pinned",
        /// The `amendments` root of an amendments document, one
        /// [`AmendmentKey`] map per `Id<Message>` of its segment.
        Amendments = "amendments",
        /// The `threads` root of an amendments document: the thread document
        /// of each root of its locked segment, keyed by `Id<Message>`
        /// (`MURMURE-484`).
        Threads = "threads",
        /// The `receipts` root of an amendments document: the relay's link
        /// receipt of each thread its `threads` root records, keyed by
        /// `Id<Message>` (`MURMURE-732`).
        Receipts = "receipts",
        /// The `thread_receipts` root of a segment or of an amendments
        /// document: the fresh link receipts members add after a rotation of
        /// the link key. It holds one per thread and member, keyed by
        /// [`FreshKey`] (`MURMURE-739`).
        ThreadReceipts = "thread_receipts",
        /// The `messages` list of a segment, one [`MessageKey`] map per
        /// message.
        Messages = "messages",
    }
}

ambre_core::crdt_names! {
    /// The keys of the `header` root. Public, since a refused header names
    /// the key it lacks.
    pub enum HeaderKey: FieldKey {
        Kind = "kind",
        Channel = "channel_id",
        CreatedAt = "created_at",
        /// The key a space document names its space under, in place of a
        /// channel.
        Space = "space_id",
        /// The key an amendments document names its segment under, beside
        /// its channel (`MURMURE-013`). A thread document names its root's
        /// segment so.
        Segment = "segment_id",
        /// The key a thread document names its root message under
        /// (`MURMURE-009`).
        Root = "root_id",
        /// The amendments document a fold snapshot of a segment folded in,
        /// absent from every other snapshot.
        Folded = "folded",
        /// The last delta number of those amendments the fold holds.
        FoldedSeq = "folded_seq",
    }
}

ambre_core::crdt_names! {
    /// The keys of the `space` root.
    pub(crate) enum SpaceKey: FieldKey {
        Name = "name",
        /// The initials of the mark of the space (`MURMURE-770`).
        Initials = "initials",
        /// The colour of the mark of the space, a word of `SpaceColour`.
        Colour = "colour",
    }
}

ambre_core::crdt_names! {
    /// The keys of one entry of the `categories` root.
    pub(crate) enum CategoryKey: FieldKey {
        Name = "name",
        Position = "position",
    }
}

ambre_core::crdt_names! {
    /// The keys of one entry of the catalogue.
    pub(crate) enum EntryKey: FieldKey {
        Name = "name",
        Topic = "topic",
        Category = "category_id",
        Position = "position",
        Key = "key",
        /// When an owner put the channel in the trash. Absent for a channel no
        /// owner deleted, and once a restore cleared it.
        DeletedAt = "deleted_at",
    }
}

ambre_core::crdt_names! {
    /// The keys of the `channel` root.
    pub(crate) enum ChannelKey: FieldKey {
        Type = "type",
        Name = "name",
        /// The topic of a private channel. The catalogue holds the one of a
        /// public channel (`MURMURE-967`).
        Topic = "topic",
        /// The category of the space a private channel shows in, by its
        /// identifier. Its members alone read it.
        Category = "category_id",
    }
}

ambre_core::crdt_names! {
    /// The keys of one entry of the `segments` list.
    pub(crate) enum SegmentKey: FieldKey {
        Document = "document_id",
        From = "from_ts",
        State = "state",
        /// The amendments document of a locked segment, absent while it has
        /// none.
        Amendments = "amendments",
        /// The amendments document the final snapshot folded in, which the
        /// relay erased. An `amendments` that names it names no document.
        Folded = "folded",
    }
}

ambre_core::crdt_names! {
    /// The fields of one entry of the `pinned` root. An entry is one plain
    /// value, written whole, so it holds both or it is no pin.
    pub(crate) enum PinKey: FieldKey {
        /// The segment that holds the message.
        Segment = "segment",
        PinnedAt = "pinned_at",
    }
}

ambre_core::crdt_names! {
    /// The keys of one entry of the `amendments` root.
    pub(crate) enum AmendmentKey: FieldKey {
        /// The edited body, a char CRDT like the body of a message.
        Content = "content",
        /// `true` once the message is deleted, its edited body emptied.
        Deleted = "deleted",
        /// Who deleted the message, a [`DeletedBy`] word.
        By = "by",
    }
}

ambre_core::crdt_names! {
    /// The keys of one message of the `messages` list.
    pub(crate) enum MessageKey: FieldKey {
        Id = "id",
        Author = "author",
        Ts = "ts",
        Content = "content",
        /// The flat map of a message's reactions, one entry per member and
        /// emoji (`MURMURE-006`). Each entry holds the instant of its
        /// reaction.
        Reactions = "reactions",
        /// `true` once the author edited the body (`MURMURE-084`).
        Edited = "edited",
        /// `true` once the author deleted the message, its body emptied
        /// (`MURMURE-087`).
        Deleted = "deleted",
        /// The kind of a notice, absent from a message a member wrote
        /// (`MURMURE-057`). A notice keeps an empty body.
        Notice = "notice",
        /// The member a `member_added` notice names.
        Member = "member",
        /// The files a message carries, absent from a message that carries
        /// none (`MURMURE-017`). One [`AttachmentKey`] map per file, in the
        /// order its author attached them.
        Attachments = "attachments",
        /// The thread document of a root message, absent while it has no
        /// reply (`MURMURE-107`).
        Thread = "thread",
        /// The relay's link receipt of the `thread` field, in hex, written
        /// in the delta that sets that field (`MURMURE-732`).
        Receipt = "thread_receipt",
        /// The thread document a reply also sent to the channel came from
        /// (`MURMURE-109`).
        AlsoInThread = "also_in_thread",
        /// The reply a copy in the channel copies, by its identifier
        /// (`MURMURE-538`). A copy derives an identifier of its own, as
        /// every message does (`MURMURE-002`).
        CopyOf = "copy_of",
        /// The call a call message names (`MURMURE-408`).
        Call = "call",
        /// The ends of the call of a call message, one entry per member
        /// who wrote it, keyed by that member (`MURMURE-591`).
        CallEnd = "call_end",
    }
}

ambre_core::crdt_names! {
    /// The keys of one file of a message's `attachments`.
    pub(crate) enum AttachmentKey: FieldKey {
        Media = "media_ref",
        Name = "name",
        Type = "media_type",
        Size = "size",
    }
}

ambre_core::crdt_names! {
    /// The marks over a body. A mark is a key of a text, not of a map.
    pub(crate) enum Mark {
        /// A mention. Its value is a user identifier, or the channel
        /// identifier for an `@channel` (`MURMURE-008`).
        Mention = "mention",
        /// The style marks (`MURMURE-562`). Bold, italic, strikethrough and
        /// code hold `true`, a link its address.
        Bold = "bold",
        Italic = "italic",
        Strike = "strike",
        Code = "code",
        Link = "link",
        /// The block marks, which hold `true` over whole lines
        /// (`MURMURE-194`).
        CodeBlock = "code_block",
        Quote = "quote",
        List = "list",
    }
}

/// The map root `root` of `doc`, for a root keyed by identifiers: the
/// categories, the catalogue, the amendments and the threads.
pub(crate) fn root_map(doc: &LoroDoc, root: Root) -> LoroMap {
    doc.get_map(root.as_str())
}

/// The list root `root` of `doc`: the segments or the messages.
pub(crate) fn root_list(doc: &LoroDoc, root: Root) -> LoroList {
    doc.get_list(root.as_str())
}

/// Whether `doc` holds no operation yet, applied or pending. A blank document
/// holds no root, so a read finds none and attaches none.
fn blank(doc: &LoroDoc) -> bool {
    doc.get_pending_txn_len() == 0 && doc.state_frontiers().is_empty()
}

/// The list root `root` of `doc`, or `None` while the document is blank. A
/// check that reads a blank document leaves it as it found it.
///
/// The root is taken by its typed identifier. A lookup by name makes Loro
/// build the value of every root of that name first. The value of a tree nests
/// one call per level, so a deep tree a peer wrote overflowed the stack of the
/// Logic thread (`MURMURE-683`). Past the first operation, a root the document
/// never wrote attaches as an empty local state, with no operation. The
/// readers of the engine take the roots so already.
pub(crate) fn held_root_list(doc: &LoroDoc, root: Root) -> Option<LoroList> {
    (!blank(doc)).then(|| root_list(doc, root))
}

/// The map root named `name` of `doc`, or `None` while the document is blank.
/// Taken by its typed identifier, as [`held_root_list`] is (`MURMURE-683`).
pub(crate) fn held_root_map(doc: &LoroDoc, name: &str) -> Option<LoroMap> {
    (!blank(doc)).then(|| doc.get_map(name))
}

/// The `header` of `doc`.
pub(crate) fn header(doc: &LoroDoc) -> Fields<HeaderKey> {
    Fields::new(root_map(doc, Root::Header))
}

/// The `channel` root of a `meta` document.
pub(crate) fn channel(doc: &LoroDoc) -> Fields<ChannelKey> {
    Fields::new(root_map(doc, Root::Channel))
}

/// The `space` root of a space document.
pub(crate) fn space(doc: &LoroDoc) -> Fields<SpaceKey> {
    Fields::new(root_map(doc, Root::Space))
}

/// The map `item` holds, read through the keys of the schema `K`, or `None`
/// for an item of another kind.
pub(crate) fn fields_of<K: ambre_core::crdt::FieldKey>(
    item: ValueOrContainer,
) -> Option<Fields<K>> {
    match item {
        ValueOrContainer::Container(loro::Container::Map(map)) => Some(Fields::new(map)),
        _ => None,
    }
}

/// The document kinds this build writes and reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentKind {
    /// The one document of a space: its name, categories and catalogue.
    Space,
    /// The one `meta` document of a channel.
    Meta,
    /// One time slice of a channel's messages.
    Segment,
    /// The late edits and deletes of one locked segment (`MURMURE-013`).
    Amendments,
    /// The replies to one root message (`MURMURE-105`).
    Thread,
}

impl DocumentKind {
    /// The word the `header` stores.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Space => "space",
            Self::Meta => "meta",
            Self::Segment => "segment",
            Self::Amendments => "amendments",
            Self::Thread => "thread",
        }
    }
}

/// Who deleted a message of a locked segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeletedBy {
    /// Its author (`MURMURE-088`).
    Author,
}

impl DeletedBy {
    /// The word an amendment stores under `by`.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Author => "author",
        }
    }
}

/// Who may read a channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelType {
    /// Two or more members, found by their member set.
    Direct,
    /// Members on invitation.
    Private,
    /// Listed in the space catalogue.
    Public,
}

impl ChannelType {
    /// The word `meta.channel.type` stores.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Private => "private",
            Self::Public => "public",
        }
    }

    /// The type a stored word names, or `None` for a word no build wrote.
    pub(crate) fn parse(word: &str) -> Option<Self> {
        match word {
            "direct" => Some(Self::Direct),
            "private" => Some(Self::Private),
            "public" => Some(Self::Public),
            _ => None,
        }
    }
}

/// What a notice announces (`MURMURE-057`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoticeKind {
    /// A member joins; the message names them under `member`.
    MemberAdded,
    /// The author of the message leaves (`MURMURE-989`).
    MemberLeft,
}

impl NoticeKind {
    /// The word a message stores under `notice`.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::MemberAdded => "member_added",
            Self::MemberLeft => "member_left",
        }
    }

    /// The kind a stored word names, or `None` for a word no build wrote.
    pub(crate) fn parse(word: &str) -> Option<Self> {
        match word {
            "member_added" => Some(Self::MemberAdded),
            "member_left" => Some(Self::MemberLeft),
            _ => None,
        }
    }
}

/// A timestamp as Loro stores it. Loro has no unsigned integer, and a
/// millisecond count past `i64::MAX` is 292 million years away, so saturating
/// loses nothing real.
pub(crate) fn ts_value(ts: Instant<Authored>) -> i64 {
    ambre_core::StoredAsI64::to_i64_saturating(ts)
}

/// Write the `header` of a new document (`MURMURE-001`), and the version
/// in the foundation's `meta` map (`MURMURE-020`).
///
/// # Errors
/// [`MurmureError::Crdt`] when Loro refuses a write.
pub(crate) fn write_header(
    doc: &LoroDoc,
    kind: DocumentKind,
    channel_id: Id<Channel>,
    created_at: Instant<Authored>,
) -> Result<(), MurmureError> {
    let header = header(doc);
    header.insert(HeaderKey::Kind, kind.as_str())?;
    header.insert(HeaderKey::Channel, channel_id.to_string())?;
    header.insert(HeaderKey::CreatedAt, ts_value(created_at))?;
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(
            ambre_core::schema::MetaKey::SchemaVersion.as_str(),
            i64::from(SCHEMA_VERSION.get()),
        )?;
    Ok(())
}

/// Write the `header` of a new space document (`MURMURE-001`), and the
/// version in the foundation's `meta` map (`MURMURE-020`).
///
/// # Errors
/// [`MurmureError::Crdt`] when Loro refuses a write.
pub(crate) fn write_space_header(
    doc: &LoroDoc,
    space_id: Id<Space>,
    created_at: Instant<Authored>,
) -> Result<(), MurmureError> {
    let header = header(doc);
    header.insert(HeaderKey::Kind, DocumentKind::Space.as_str())?;
    header.insert(HeaderKey::Space, space_id.to_string())?;
    header.insert(HeaderKey::CreatedAt, ts_value(created_at))?;
    doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(
            ambre_core::schema::MetaKey::SchemaVersion.as_str(),
            i64::from(SCHEMA_VERSION.get()),
        )?;
    Ok(())
}

/// The plain value under `key`, or `None` when the key is absent or holds a
/// container.
pub(crate) fn value<K: ambre_core::crdt::FieldKey>(map: &Fields<K>, key: K) -> Option<LoroValue> {
    map.value(key)
}

/// The string under `key`, or `None` when it is absent or not a string.
pub(crate) fn string<K: ambre_core::crdt::FieldKey>(map: &Fields<K>, key: K) -> Option<String> {
    string_value(map.get(key))
}

/// The name under `key`, or `None` when it is absent, not a string, or past
/// the cap. A peer may write a name past the cap, and no view shows one.
pub(crate) fn name<K: ambre_core::crdt::FieldKey>(
    map: &Fields<K>,
    key: K,
) -> Option<ambre_core::Validated<ambre_core::Name>> {
    string(map, key).and_then(|text| ambre_core::Validated::<ambre_core::Name>::parse(text).ok())
}

/// The string a read found, or `None` when it found nothing or no string.
/// A root keyed by identifiers is read so: its key is an identifier, not a
/// name of the schema.
pub(crate) fn string_value(found: Option<ValueOrContainer>) -> Option<String> {
    match found? {
        ValueOrContainer::Value(LoroValue::String(s)) => Some(s.to_string()),
        _ => None,
    }
}

/// The non-negative integer under `key`, or `None` otherwise.
pub(crate) fn unsigned<K: ambre_core::crdt::FieldKey>(map: &Fields<K>, key: K) -> Option<u64> {
    match value(map, key)? {
        LoroValue::I64(n) => u64::try_from(n).ok(),
        _ => None,
    }
}

/// Whether the boolean under `key` is `true`. Absent, or of another type,
/// reads as `false`.
pub(crate) fn flag<K: ambre_core::crdt::FieldKey>(map: &Fields<K>, key: K) -> bool {
    matches!(value(map, key), Some(LoroValue::Bool(true)))
}

/// The unit tests of the schema.
#[cfg(test)]
#[path = "containers_tests.rs"]
mod tests;
