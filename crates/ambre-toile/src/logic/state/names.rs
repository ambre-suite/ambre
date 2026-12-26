//! The names a board is addressed by: its root containers and the keys of each
//! map it holds (`ambre-spec-toile-schema.md` section 3).
//!
//! Each map schema is one closed enum, so a key of one map does not compile
//! where a key of another is expected. The spelling is the one the board
//! stores, and a board therefore reads the same as before.

use loro::{LoroDoc, LoroMap};

use ambre_core::crdt::FieldKey;

use crate::message::ReactionKind;
use ambre_core::id::{Connector, Element, Id, Thread, User};

use ambre_core::crdt::CrdtName as _;
pub(crate) use ambre_crdt::{FieldValues, Fields};

ambre_core::crdt_names! {
    /// The root containers of a board. A root container's identity is its
    /// name, so every peer opens the same one (`TOILE-029`).
    pub(crate) enum Root: ContainerName {
        /// The schema version register.
        Meta = ambre_core::crdt::FoundationRoot::Meta.as_str(),
        /// The board settings, keyed by [`BoardKey`].
        Board = "board",
        /// One element map per element id, keyed by [`ElementKey`].
        Elements = "elements",
        /// One connector map per connector id, keyed by [`ConnectorKey`].
        Connectors = "connectors",
        /// The paint order, one tagged node id per entry.
        Layers = "layers",
        /// One media map per content hash, keyed by [`MediaKey`]. An `image`
        /// element's `hash` field is a key here, and many elements can share
        /// one entry.
        Media = "media",
        /// The slide sequence, one frame id per entry.
        PresentationOrder = "presentation_order",
        /// The presentation settings, keyed by [`ConfigKey`].
        PresentationConfig = "presentation_config",
        /// One reaction per [`ReactionKey`].
        Reactions = "reactions",
        /// One thread map per thread id, keyed by [`ThreadKey`].
        Comments = "comments",
    }
}

ambre_core::crdt_names! {
    /// The keys of the `board` register.
    pub(crate) enum BoardKey: FieldKey {
        BgColor = "bg_color",
        GridSize = "grid_size",
        GridSnap = "grid_snap",
    }
}

/// The fields of an element map and of a connector map. They live in the
/// message vocabulary, because a copied element carries its fields under them.
pub(crate) use crate::message::{ConnectorKey, ElementKey};

ambre_core::crdt_names! {
    /// The fields of one media map.
    pub(crate) enum MediaKey: FieldKey {
        W = "w",
        H = "h",
        Mime = "mime",
        Thumb = "thumb",
    }
}

ambre_core::crdt_names! {
    /// The keys of the `presentation_config` register.
    pub(crate) enum ConfigKey: FieldKey {
        TransitionMs = "transition_ms",
        Autoplay = "autoplay",
        Loop = "loop",
    }
}

ambre_core::crdt_names! {
    /// The fields of one comment thread map.
    pub(crate) enum ThreadKey: FieldKey {
        /// The anchor of the thread.
        Anchor = "anchor",
        /// The resolved flag.
        Resolved = "resolved",
        /// The ordered messages, each keyed by [`MessageKey`].
        Messages = "messages",
    }
}

ambre_core::crdt_names! {
    /// The fields of one comment message map.
    pub(crate) enum MessageKey: FieldKey {
        /// The author's canonical `Id<User>`, rendered.
        Author = "author",
        /// The wall clock. The reader sees it, and nothing orders by it
        /// (`TOILE-FEAT-012`).
        Ts = "ts",
        /// The body, a text container (`TOILE-FEAT-013`).
        Body = "body",
        /// The wall clock of the author's last correction. Absent before the
        /// first one (`TOILE-FEAT-126`).
        Edited = "edited",
    }
}

/// A root map of the board.
#[must_use]
pub(crate) fn root_map(doc: &LoroDoc, root: Root) -> LoroMap {
    doc.get_map(root.as_str())
}

/// The `board` register.
#[must_use]
pub(crate) fn board(doc: &LoroDoc) -> Fields<BoardKey> {
    Fields::new(root_map(doc, Root::Board))
}

/// The `presentation_config` register.
#[must_use]
pub(crate) fn config(doc: &LoroDoc) -> Fields<ConfigKey> {
    Fields::new(root_map(doc, Root::PresentationConfig))
}

/// A map schema that a root dictionary holds one entry of per id. The id type
/// then names the schema, so an element id never reads a connector map.
pub(crate) trait EntrySchema: FieldKey {
    /// The id that keys one entry.
    type Id;
    /// The root dictionary that holds the entries.
    const ROOT: Root;
    /// The spelling the dictionary stores the entry of `id` under.
    fn key(id: &Self::Id) -> &str;
}

impl EntrySchema for ElementKey {
    type Id = Id<Element>;
    const ROOT: Root = Root::Elements;
    fn key(id: &Id<Element>) -> &str {
        id.as_str()
    }
}

impl EntrySchema for ConnectorKey {
    type Id = Id<Connector>;
    const ROOT: Root = Root::Connectors;
    fn key(id: &Id<Connector>) -> &str {
        id.as_str()
    }
}

impl EntrySchema for ThreadKey {
    type Id = Id<Thread>;
    const ROOT: Root = Root::Comments;
    fn key(id: &Id<Thread>) -> &str {
        id.as_str()
    }
}

/// The entry `id` of the root dictionary of `K`, read as a map of the schema
/// `K`. An absent entry, or one that holds no map, reads as `None`.
#[must_use]
pub(crate) fn entry<K: EntrySchema>(doc: &LoroDoc, id: &K::Id) -> Option<Fields<K>> {
    entry_in(&root_map(doc, K::ROOT), id)
}

/// The entry `id` of `root`, the root dictionary of `K`, read as for
/// [`entry`]. A caller that reads many entries looks the root up once.
#[must_use]
pub(crate) fn entry_in<K: EntrySchema>(root: &LoroMap, id: &K::Id) -> Option<Fields<K>> {
    root.get(K::key(id))?
        .into_container()
        .ok()?
        .into_map()
        .ok()
        .map(Fields::new)
}

/// The key of one reaction: the target's id and the user's id, joined by `/`.
/// Neither half can carry the separator (`TOILE-229`). The vote of the same
/// user on the same target has its own key, which ends with [`VOTE_END`]
/// (`TOILE-FEAT-100`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ReactionKey(String);

impl ReactionKey {
    /// The key `user` writes `kind` under on `target`.
    #[must_use]
    pub(crate) fn of(target: &Id<Element>, user: &Id<User>, kind: &ReactionKind) -> Self {
        let end = match kind {
            ReactionKind::Emoji(_) => "",
            ReactionKind::Vote(_) => VOTE_END,
        };
        Self(format!(
            "{}{REACTION_SEPARATOR}{user}{end}",
            target.as_str()
        ))
    }

    /// Whether a stored key is one of `kind`. An emoji under the key of a
    /// vote, or a vote under the key of an emoji, is an entry no build writes.
    #[must_use]
    pub(crate) fn holds(key: &str, kind: &ReactionKind) -> bool {
        key.ends_with(VOTE_END) == matches!(kind, ReactionKind::Vote(_))
    }

    /// The key as the board stores it.
    #[must_use]
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// The target a stored key names, or `None` for a key with no separator.
    #[must_use]
    pub(crate) fn target_of(key: &str) -> Option<Id<Element>> {
        Self::target_half(key).map(|target| Id::<Element>::from_text(target.to_owned()))
    }

    /// Whether a stored key names `target`. A scan of every key asks this,
    /// so it compares in place and builds no id.
    #[must_use]
    pub(crate) fn names_target(key: &str, target: &Id<Element>) -> bool {
        Self::target_half(key) == Some(target.as_str())
    }

    /// The user a stored key names, or `None` for a key whose user half does
    /// not parse.
    #[must_use]
    pub(crate) fn user_of(key: &str) -> Option<Id<User>> {
        key.split_once(REACTION_SEPARATOR)
            .map(|(_, user)| user.strip_suffix(VOTE_END).unwrap_or(user))
            .and_then(|user| Id::<User>::parse_str(user).ok())
    }

    /// The target half of a stored key, as Loro hands the key back.
    fn target_half(key: &str) -> Option<&str> {
        key.split_once(REACTION_SEPARATOR).map(|(target, _)| target)
    }
}

/// The separator of a reaction key.
const REACTION_SEPARATOR: char = '/';
/// What the key of a vote ends with. An `Id<User>` never ends so.
const VOTE_END: &str = "/vote";
