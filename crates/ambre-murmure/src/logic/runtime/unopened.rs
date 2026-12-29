// ambre-murmure/src/logic/runtime/unopened.rs
// ============================================================================
// The channels of the user this session never opened. Each is counted from
// the light subscriptions of its `meta` and its segments, as a closed channel
// is. Its first message then notifies (the Murmure notifications spec).
// ============================================================================

use super::*;
use std::collections::{HashMap, HashSet};

use ambre_bus::{Relay, Seq, SyncCommand};
use ambre_core::id::{Call, Category, Channel, Document, Id, Space};

use ambre_bus::{
    ChannelDocumentKind, ChannelMeta, ChannelName, ChannelPlace, DocumentActivity, MemberChannel,
};

/// The name of a channel and its category, as `meta` holds them or as the seal
/// beside `meta` holds them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Sealed {
    name: Option<ambre_core::Validated<ambre_core::Name>>,
    /// The category a private channel shows in, if any.
    category: Option<Id<Category>>,
}

/// The segments of a channel, each with the last number the activity
/// answer gave, if any.
///
/// Written out at its uses, the type fails `clippy::type_complexity`.
type Segments = Vec<(Id<Document>, Option<Seq<Relay>>)>;

/// Which channels never opened this page watches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum WatchScope {
    /// Every channel: the page counts what each holds.
    #[default]
    Every,
    /// The direct messages alone, for the calls that ring there. A page that
    /// shows no channel counts nothing, and its user may be in hundreds
    /// (`MURMURE-1008`).
    Direct,
}

/// What the Logic thread knows of the channels it may watch unopened.
#[derive(Debug, Default)]
pub(crate) struct ListedChannels {
    /// The `meta` of each channel of the latest listing whose key opened,
    /// with its last number then.
    metas: HashMap<Id<Channel>, ChannelMeta>,
    /// Whether a listing answered in this session.
    listed: bool,
    /// The spaces of the latest listing: each one this user is a member of.
    spaces: HashSet<Id<Space>>,
    /// The segments of each channel the latest activity answer named, each
    /// with its last number then, or `None` before any answer.
    segments: Option<HashMap<Id<Channel>, Segments>>,
    /// The channels watched unopened, so a listing that drops one ends it.
    watched: HashSet<Id<Channel>>,
    /// Which channels of the listing are watched.
    scope: WatchScope,
    /// What is sealed beside the `meta` of each channel of the latest listing,
    /// nothing for a channel whose seal did not open. It is a hint: a seal
    /// that failed, or two renames racing, leave an older one.
    hints: HashMap<Id<Channel>, Sealed>,
    /// Where the latest listing places each channel: the space whose
    /// catalogue may list a public one (`MURMURE-879`).
    places: HashMap<Id<Channel>, ChannelPlace>,
}

impl ListedChannels {
    /// Where the latest listing places `channel_id`, `None` before a listing
    /// named it.
    pub(crate) fn place(&self, channel_id: Id<Channel>) -> Option<ChannelPlace> {
        self.places.get(&channel_id).copied()
    }

    /// Whether the scope of the page watches `channel_id`.
    fn watches(&self, channel_id: Id<Channel>) -> bool {
        match self.scope {
            WatchScope::Every => true,
            WatchScope::Direct => self.place(channel_id) == Some(ChannelPlace::Direct),
        }
    }

    /// Forget a channel the user no longer reads, deleted or left, so no
    /// later answer watches it again.
    pub(crate) fn forget(&mut self, channel_id: Id<Channel>) {
        self.metas.remove(&channel_id);
        self.watched.remove(&channel_id);
        self.hints.remove(&channel_id);
        self.places.remove(&channel_id);
    }

    /// Whether a listing answered in this session.
    pub(crate) fn answered(&self) -> bool {
        self.listed
    }

    /// Whether a listing answered, and every space it names is in `open`:
    /// no space of the user is left to read (`SYNC-230`).
    pub(crate) fn every_space_in<T>(&self, open: &HashMap<Id<Space>, T>) -> bool {
        self.listed
            && self
                .spaces
                .iter()
                .all(|space_id| open.contains_key(space_id))
    }
}

impl<D> Runtime<D> {
    /// The page shows the channels of the user, so each one listed is watched.
    pub fn watch_every_channel(&mut self) {
        self.listed_channels.scope = WatchScope::Every;
    }

    /// The page shows no channel, so a direct message alone is watched, for
    /// its calls (`MURMURE-1008`). A page that listed every channel first
    /// keeps them.
    pub fn watch_calls_alone(&mut self) {
        if !self.listed_channels.listed {
            self.listed_channels.scope = WatchScope::Direct;
        }
    }

    /// The relay listed the user's channels, with the `meta` of each whose
    /// key opened. A channel the listing drops is no longer the user's, and
    /// its watch ends. A channel joined since the last listing has segments
    /// no activity answer named yet, so the activity is asked again. A
    /// channel waiting for a listing fails once the listing names no space
    /// still to read (`SYNC-230`).
    pub fn channels_listed(
        &mut self,
        channels: &[MemberChannel],
        metas: &[ChannelMeta],
        names: &[ChannelName],
        spaces: &[Id<Space>],
    ) {
        let fresh: HashMap<Id<Channel>, ChannelMeta> =
            metas.iter().map(|m| (m.channel_id, *m)).collect();
        let listed = &mut self.listed_channels;
        let joined = listed.listed && fresh.keys().any(|c| !listed.metas.contains_key(c));
        let gone: Vec<Id<Channel>> = listed
            .watched
            .iter()
            .filter(|c| !fresh.contains_key(c))
            .copied()
            .collect();
        listed.listed = true;
        listed.spaces = spaces.iter().copied().collect();
        listed.hints = fresh
            .keys()
            .map(|channel_id| {
                let hint = names
                    .iter()
                    .find(|n| n.channel_id == *channel_id)
                    .map(|n| Sealed {
                        name: Some(n.name.clone()),
                        category: n.category,
                    })
                    .unwrap_or_default();
                (*channel_id, hint)
            })
            .collect();
        listed.metas = fresh;
        listed.places = channels
            .iter()
            .map(|channel| (channel.channel_id, channel.place))
            .collect();
        for channel_id in gone {
            self.listed_channels.watched.remove(&channel_id);
            self.end_light_channel(channel_id);
        }
        if joined && self.listed_channels.segments.is_some() {
            self.ask(SyncCommand::FetchActivity);
        }
        self.watch_unheld();
        // A channel that waited for its place opens under the space the
        // listing names, once that space lists it (`MURMURE-879`).
        let placed: Vec<Id<Channel>> = self
            .awaiting_listing
            .iter()
            .copied()
            .filter(|channel_id| self.listing(*channel_id).is_some())
            .collect();
        for channel_id in placed {
            self.open_channel(channel_id);
        }
        if self.no_space_left() {
            self.fail_unlisted();
        }
        let open: Vec<Id<Channel>> = self.channels.keys().copied().collect();
        for channel_id in open {
            self.reseal_stale_name(channel_id);
        }
    }

    /// Seal the name and the category `meta` reads beside it again when the hint
    /// of the latest listing differs (`MURMURE-682`). A failed seal, two renames racing, or
    /// an older seal the relay served leave a stale hint. An open channel
    /// reads the true name. A channel no listing named, or one not open, seals
    /// nothing. Nor does a channel whose `meta` this client cannot write, and
    /// its hint stays as listed, so a later writer still sees it stale
    /// (`MURMURE-729`).
    pub(crate) fn reseal_stale_name(&mut self, channel_id: Id<Channel>) {
        let Some(channel) = self.channels.get(&channel_id) else {
            return;
        };
        let meta = channel.meta_id();
        let held = Sealed {
            name: channel.name(),
            category: channel.placing().category,
        };
        let writes_meta = self
            .meta_roles
            .get(&meta.document_id())
            .is_some_and(|role| role.can_write_document());
        if !writes_meta {
            return;
        }
        let Some(hint) = self.listed_channels.hints.get_mut(&channel_id) else {
            return;
        };
        if *hint == held {
            return;
        }
        // The hint takes what is sealed now, so a later open seals it once.
        hint.clone_from(&held);
        self.ask(SyncCommand::NameChannel {
            meta,
            name: held.name,
            category: held.category,
        });
    }

    /// Note what this client just sealed beside the `meta` of a listed channel,
    /// so an open does not seal it twice.
    pub(crate) fn note_sealed(
        &mut self,
        channel_id: Id<Channel>,
        name: &Option<ambre_core::Validated<ambre_core::Name>>,
        category: Option<Id<Category>>,
    ) {
        if let Some(hint) = self.listed_channels.hints.get_mut(&channel_id) {
            hint.name.clone_from(name);
            hint.category = category;
        }
    }

    /// The relay's activity answer named the segments of each channel.
    pub(crate) fn segments_listed(&mut self, documents: &[DocumentActivity]) {
        let mut segments: HashMap<Id<Channel>, Segments> = HashMap::new();
        for document in documents
            .iter()
            .filter(|d| d.kind == ChannelDocumentKind::Segment)
        {
            segments
                .entry(document.channel_id)
                .or_default()
                .push((document.document_id, document.last));
        }
        self.listed_channels.segments = Some(segments);
        self.watch_unheld();
    }

    /// Watch each listed channel this session neither holds, opens nor
    /// counts. Each segment counts after the last number the answer gave,
    /// and its `meta` after the listing's, so nothing landing since is
    /// missed (`RESID-022`). A thread is left to its own signal, which
    /// counts its mentions alone. A channel no answer names a segment of
    /// waits.
    fn watch_unheld(&mut self) {
        // A call that started before the watch sent its cue already, so the listing names the
        // live call of each channel (`MURMURE-691`).
        let calls: Vec<(Id<Channel>, Id<Call>)> = self
            .listed_channels
            .metas
            .values()
            .filter_map(|m| Some((m.channel_id, m.call?)))
            .collect();
        let Some(segments) = &self.listed_channels.segments else {
            return;
        };
        let unheld: Vec<(ChannelMeta, Segments)> = self
            .listed_channels
            .metas
            .iter()
            .filter(|(c, _)| {
                self.listed_channels.watches(**c)
                    && !self.channels.contains_key(c)
                    && !self.opening.contains_key(c)
                    && !self.closed_channels.contains_key(c)
            })
            .filter_map(|(c, m)| segments.get(c).map(|s| (*m, s.clone())))
            .collect();
        for (listed, documents) in unheld {
            let ChannelMeta {
                channel_id,
                meta,
                last,
                ..
            } = listed;
            let held = documents
                .iter()
                .map(|(document_id, _)| *document_id)
                .chain([meta.document_id()])
                .collect();
            self.closed_channels
                .insert(channel_id, channels::ClosedChannel::watched(meta, held));
            self.listed_channels.watched.insert(channel_id);
            self.ask(SyncCommand::WatchChannel {
                channel_id,
                meta,
                meta_last: last,
                documents,
            });
        }
        self.channel_calls(&calls);
    }
}
