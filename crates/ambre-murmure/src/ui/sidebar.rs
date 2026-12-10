//! The channel list of the sidebar (the Murmure layout spec, section 3).
//!
//! A value the view rebuilds from what the Logic thread hands it. That is the
//! channels of the user, the catalogue of each open space, the activity marks
//! and the names of open channels. It sends nothing, so drawing the
//! sidebar opens no channel and moves no read cursor.

use std::collections::{HashMap, HashSet};

use crate::message::{CatalogPosition, CatalogueEntry, CategoryView};
use ambre_bus::{
    ChannelActivity, ChannelName, ChannelPlace, DirectPeers, MemberChannel, Mentions, Role, Unread,
};
use ambre_core::StepDirection;
use ambre_core::id::{Category, Channel, Id, Space, User};

/// The section of the sidebar an entry sits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SidebarGroup {
    /// The joined public channels of one category of a space. `None` holds
    /// the channels outside every category.
    Category {
        space: Id<Space>,
        category: Option<Id<Category>>,
    },
    /// The private channels the user belongs to, in every space.
    Private,
    /// The direct messages.
    Direct,
    /// The public channels of an open space the user has not joined.
    ToJoin,
}

/// What a channel holds past the read cursor of the user.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Activity {
    /// Nothing new.
    #[default]
    None,
    /// Something new, before any count is known (`MURMURE-119`).
    Some,
    /// The count a loaded document gives.
    Count {
        messages: ambre_core::Count<Unread>,
        mentions: ambre_core::Count<Mentions>,
    },
}

impl Activity {
    /// The activity a channel answer states.
    pub fn of(answer: &ChannelActivity) -> Self {
        match (answer.unread, answer.mentions) {
            (None, None) if answer.active == ambre_bus::Activity::Active => Self::Some,
            (None, None) => Self::None,
            (messages, mentions) => {
                let messages = messages.unwrap_or(ambre_core::Count::<Unread>::ZERO);
                let mentions = mentions.unwrap_or(ambre_core::Count::<Mentions>::ZERO);
                if messages.is_zero() && mentions == ambre_core::Count::<Mentions>::ZERO {
                    Self::None
                } else {
                    Self::Count { messages, mentions }
                }
            }
        }
    }
}

/// One channel of the sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarEntry {
    pub channel: Id<Channel>,
    /// Absent until a catalogue or the open channel names it.
    pub name: Option<ambre_core::Validated<ambre_core::Name>>,
    pub activity: Activity,
}

/// One section of the sidebar, in the order it is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarSection {
    pub group: SidebarGroup,
    /// The category name, or the space name for the channels outside every
    /// category. Absent for the other groups, which the view titles itself.
    pub title: Option<ambre_core::Validated<ambre_core::Name>>,
    pub entries: Vec<SidebarEntry>,
}

/// One space of the user, as the head of its controls in the sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceHead {
    pub space: Id<Space>,
    /// Absent until its catalogue names it, or when the space has no name.
    pub name: Option<ambre_core::Validated<ambre_core::Name>>,
    /// The role of the user on the space document. Absent until the space
    /// opens, so no control shows before the role is known.
    pub role: Option<Role>,
    /// The mark the space document holds, absent until a writer set it
    /// (`MURMURE-770`).
    pub mark: Option<ambre_bus::SpaceMark>,
    /// Whether a channel of the space the user joined has activity
    /// (`MURMURE-755`).
    pub activity: SpaceActivity,
}

/// Whether a space holds activity past the read cursors of the user: the dot
/// of its row in the switcher (`MURMURE-755`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceActivity {
    /// No joined channel of the space has activity.
    Quiet,
    /// At least one joined channel of the space has activity.
    Active,
}

/// The mark a row of the switcher draws: the initials, and the colour of the
/// tile under them (`MURMURE-754`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownMark {
    /// One or two capitals, none for a space whose name gives none: the tile shows a
    /// question mark.
    pub initials: Option<ambre_core::Validated<ambre_bus::SpaceInitials>>,
    pub colour: ambre_bus::SpaceColour,
}

impl SpaceHead {
    /// Whether the user may change the catalogue: an owner or an editor of
    /// the space document (the Murmure spaces spec, `MURMURE-032`).
    pub fn is_admin(&self) -> bool {
        matches!(self.role, Some(Role::Owner | Role::Editor))
    }

    /// Whether the user owns the space document, and so may invite.
    pub fn is_owner(&self) -> bool {
        self.role == Some(Role::Owner)
    }

    /// The mark to draw: the one the space document holds. Else the initials of
    /// the name, on the colour the identifier gives on every device.
    #[must_use]
    pub fn shown_mark(&self) -> ShownMark {
        match &self.mark {
            Some(mark) => ShownMark {
                initials: Some(mark.initials.clone()),
                colour: mark.colour,
            },
            None => ShownMark {
                initials: self
                    .name
                    .as_ref()
                    .and_then(ambre_bus::SpaceInitials::of_name),
                colour: ambre_bus::SpaceColour::of_space(self.space),
            },
        }
    }
}

/// The catalogue of one open space.
#[derive(Debug, Clone, Default)]
struct Catalogue {
    name: Option<ambre_core::Validated<ambre_core::Name>>,
    categories: Vec<CategoryView>,
    channels: Vec<CatalogueEntry>,
    /// The role of the user on the space document.
    role: Option<Role>,
    /// The mark of the space document, absent until a writer set it.
    mark: Option<ambre_bus::SpaceMark>,
}

/// The state the sidebar is drawn from.
///
/// `Debug` counts the peers of each direct message alone: each one is the
/// name a member chose, which `DisplayName` prints whole.
#[derive(Clone, Default)]
pub struct Sidebar {
    members: Vec<MemberChannel>,
    /// The spaces in the order the user's channels first named them.
    spaces: Vec<Id<Space>>,
    catalogues: HashMap<Id<Space>, Catalogue>,
    activity: HashMap<Id<Channel>, Activity>,
    /// What each open channel read in its meta, none when it holds no name.
    names: HashMap<Id<Channel>, Option<ambre_core::Validated<ambre_core::Name>>>,
    /// The names the relay's listing carried sealed, for channels not open
    /// (`MURMURE-490`). What meta reads always wins over them.
    hints: HashMap<Id<Channel>, ambre_core::Validated<ambre_core::Name>>,
    /// The other members of each direct message, by display name, which a
    /// direct message nobody named shows (`MURMURE-492`).
    peers: HashMap<Id<Channel>, Vec<ambre_core::Validated<ambre_core::DisplayName>>>,
    /// The spaces whose open failed. The next listing naming one opens it
    /// anew (`MURMURE-550`).
    unopened: Vec<Id<Space>>,
}

impl std::fmt::Debug for Sidebar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let peers: HashMap<&Id<Channel>, usize> = self
            .peers
            .iter()
            .map(|(channel, names)| (channel, names.len()))
            .collect();
        f.debug_struct("Sidebar")
            .field("members", &self.members)
            .field("spaces", &self.spaces)
            .field("catalogues", &self.catalogues)
            .field("activity", &self.activity)
            .field("names", &self.names)
            .field("hints", &self.hints)
            .field("peers", &peers)
            .field("unopened", &self.unopened)
            .finish()
    }
}

impl Sidebar {
    /// Take the channels and the spaces of the user, whole. Returns the
    /// spaces named for the first time, and those whose open failed, which
    /// the view opens to read their catalogue. A space with no channel of
    /// the user is one of them.
    pub fn set_member_channels(
        &mut self,
        channels: Vec<MemberChannel>,
        spaces: &[Id<Space>],
    ) -> Vec<Id<Space>> {
        let named = channels.iter().filter_map(|channel| match channel.place {
            ChannelPlace::Public(space) | ChannelPlace::Private(space) => Some(space),
            ChannelPlace::Direct => None,
        });
        let mut fresh = Vec::new();
        for space in named.chain(spaces.iter().copied()) {
            if !self.spaces.contains(&space) {
                self.spaces.push(space);
                fresh.push(space);
            } else if self.unopened.contains(&space) && !fresh.contains(&space) {
                fresh.push(space);
            }
        }
        self.unopened.retain(|space| !fresh.contains(space));
        self.members = channels;
        fresh
    }

    /// A space that could not open. Its joined channels stay drawn, and the
    /// next listing naming it opens it anew (`MURMURE-550`).
    pub fn space_failed(&mut self, space: Id<Space>) {
        if self.spaces.contains(&space) && !self.unopened.contains(&space) {
            self.unopened.push(space);
        }
    }

    /// Take the catalogue of an open space, whole.
    pub fn set_catalogue(
        &mut self,
        space: Id<Space>,
        name: Option<ambre_core::Validated<ambre_core::Name>>,
        categories: Vec<CategoryView>,
        channels: Vec<CatalogueEntry>,
    ) {
        if !self.spaces.contains(&space) {
            self.spaces.push(space);
        }
        // A catalogue changes without its role and its mark: both stay.
        let kept = self.catalogues.get(&space);
        let role = kept.and_then(|c| c.role);
        let mark = kept.and_then(|c| c.mark.clone());
        self.catalogues.insert(
            space,
            Catalogue {
                name,
                categories,
                channels,
                role,
                mark,
            },
        );
    }

    /// Take the mark the space document holds. A space with no catalogue yet
    /// takes it with its catalogue.
    pub fn set_mark(&mut self, space: Id<Space>, mark: Option<ambre_bus::SpaceMark>) {
        if let Some(catalogue) = self.catalogues.get_mut(&space) {
            catalogue.mark = mark;
        }
    }

    /// Whether a channel of `space` the user joined has activity: a direct
    /// message belongs to no space, so it lights none.
    fn space_activity(&self, space: Id<Space>) -> SpaceActivity {
        let active = self.members.iter().any(|m| {
            matches!(m.place, ChannelPlace::Public(s) | ChannelPlace::Private(s) if s == space)
                && self
                    .activity
                    .get(&m.channel_id)
                    .is_some_and(|a| *a != Activity::None)
        });
        if active {
            SpaceActivity::Active
        } else {
            SpaceActivity::Quiet
        }
    }

    /// Take the role of the user on an open space. A space with no catalogue
    /// yet takes it with its catalogue.
    pub fn set_role(&mut self, space: Id<Space>, role: Role) {
        if let Some(catalogue) = self.catalogues.get_mut(&space) {
            catalogue.role = Some(role);
        }
    }

    /// The spaces of the user, in sidebar order, each with its name and the
    /// role of the user once its catalogue is known (`MURMURE-583`).
    pub fn space_heads(&self) -> Vec<SpaceHead> {
        self.spaces
            .iter()
            .map(|&space| {
                let catalogue = self.catalogues.get(&space);
                SpaceHead {
                    space,
                    name: catalogue.and_then(|c| c.name.clone()),
                    role: catalogue.and_then(|c| c.role),
                    mark: catalogue.and_then(|c| c.mark.clone()),
                    activity: self.space_activity(space),
                }
            })
            .collect()
    }

    /// The rank after every channel the catalogue of `space` lists, for a new
    /// public channel to come last.
    pub fn next_position(&self, space: Id<Space>) -> ambre_bus::Rank<CatalogPosition> {
        self.catalogues
            .get(&space)
            .and_then(|c| c.channels.iter().map(|e| e.position).max())
            .map_or(ambre_bus::Rank::FIRST, ambre_bus::Rank::next)
    }

    /// Take an activity answer. A channel absent from it keeps its mark.
    pub fn set_activity(&mut self, answers: &[ChannelActivity]) {
        for answer in answers {
            self.activity
                .insert(answer.channel_id, Activity::of(answer));
        }
    }

    /// Take the name an open channel read.
    pub fn set_name(
        &mut self,
        channel: Id<Channel>,
        name: Option<ambre_core::Validated<ambre_core::Name>>,
    ) {
        self.names.insert(channel, name);
    }

    /// Take the names the relay's listing carried, whole.
    pub fn set_hints(&mut self, hints: &[ChannelName]) {
        self.hints = hints
            .iter()
            .map(|hint| (hint.channel_id, hint.name.clone()))
            .collect();
    }

    /// Take the other members of each direct message, whole.
    pub fn set_peers(&mut self, peers: &[DirectPeers]) {
        self.peers = peers
            .iter()
            .map(|direct| (direct.channel_id, direct.names.clone()))
            .collect();
    }

    /// Drop a channel the user left, or the relay deleted.
    pub fn forget(&mut self, channel: Id<Channel>) {
        self.members.retain(|m| m.channel_id != channel);
        self.activity.remove(&channel);
        self.names.remove(&channel);
        self.hints.remove(&channel);
        self.peers.remove(&channel);
    }

    /// Drop a space the user lost, with its catalogue and every channel of
    /// it, joined or to join. Returns the channels dropped (`MURMURE-488`).
    pub fn forget_space(&mut self, space: Id<Space>) -> Vec<Id<Channel>> {
        self.spaces.retain(|s| *s != space);
        let mut dropped: Vec<Id<Channel>> = self
            .catalogues
            .remove(&space)
            .map(|c| c.channels.iter().map(|e| e.channel_id).collect())
            .unwrap_or_default();
        dropped.extend(
            self.members
                .iter()
                .filter(|m| {
                    matches!(m.place, ChannelPlace::Public(s) | ChannelPlace::Private(s) if s == space)
                })
                .map(|m| m.channel_id),
        );
        dropped.sort_unstable_by_key(|c| *c.as_bytes());
        dropped.dedup();
        for &channel in &dropped {
            self.forget(channel);
        }
        dropped
    }

    /// Whether the user belongs to the channel.
    pub fn is_member(&self, channel: Id<Channel>) -> bool {
        self.members.iter().any(|m| m.channel_id == channel)
    }

    /// Whether a channel of the user is a direct message.
    pub fn is_direct(&self, channel: Id<Channel>) -> bool {
        self.members
            .iter()
            .any(|m| m.channel_id == channel && m.place == ChannelPlace::Direct)
    }

    /// The name the sidebar shows for a channel, if it knows one. That is
    /// what its meta read once open, else the relay's hint, else its
    /// catalogue entry. A channel whose meta reads no name drops its hint.
    /// A direct message with no name shows its other members, composed here
    /// and never stored (`MURMURE-492`).
    pub fn name_of(&self, channel: Id<Channel>) -> Option<ambre_core::Validated<ambre_core::Name>> {
        let read = match self.names.get(&channel) {
            Some(read) => read.clone(),
            None => self.hints.get(&channel).cloned(),
        };
        read.or_else(|| {
            self.catalogues
                .values()
                .flat_map(|c| &c.channels)
                .find(|e| e.channel_id == channel)
                .map(|e| e.name.clone())
        })
        .or_else(|| {
            let peers = self.peers.get(&channel)?;
            (!peers.is_empty()).then(|| {
                let joined = peers
                    .iter()
                    .map(ambre_core::Validated::as_str)
                    .collect::<Vec<_>>()
                    .join(", ");
                ambre_core::cut_name_to_fit(&joined)
            })
        })
    }

    /// The topic the catalogue of a space lists for a public channel, if any
    /// (`MURMURE-778`).
    pub fn topic_of(
        &self,
        channel: Id<Channel>,
    ) -> Option<ambre_core::Validated<ambre_bus::ChannelTopic>> {
        self.catalogues
            .values()
            .flat_map(|c| &c.channels)
            .find(|e| e.channel_id == channel)
            .and_then(|e| e.topic.clone())
    }

    /// The space whose members a public channel shows: the place the listing
    /// gave a joined one, else the catalogue that lists it. A private channel
    /// or a direct message has members of its own, so it shows none.
    pub fn public_space_of(&self, channel: Id<Channel>) -> Option<Id<Space>> {
        let joined = self.members.iter().find(|m| m.channel_id == channel);
        match joined.map(|m| m.place) {
            Some(ChannelPlace::Public(space)) => Some(space),
            Some(ChannelPlace::Private(_) | ChannelPlace::Direct) => None,
            None => self.listed_in(channel),
        }
    }

    /// Where a channel of the user lies, as the listing gave it.
    pub fn place_of(&self, channel: Id<Channel>) -> Option<ChannelPlace> {
        self.members
            .iter()
            .find(|m| m.channel_id == channel)
            .map(|m| m.place)
    }

    /// The spaces whose catalogue the page holds: those that opened. A join
    /// notes them before its reload (`MURMURE-772`).
    pub fn opened_spaces(&self) -> Vec<Id<Space>> {
        self.spaces
            .iter()
            .copied()
            .filter(|space| self.catalogues.contains_key(space))
            .collect()
    }

    /// The spaces of the user, in the order the sidebar draws them.
    pub fn spaces(&self) -> &[Id<Space>] {
        &self.spaces
    }

    /// The open space whose catalogue lists the channel, to join it there.
    pub fn listed_in(&self, channel: Id<Channel>) -> Option<Id<Space>> {
        self.catalogues
            .iter()
            .find(|(_, c)| c.channels.iter().any(|e| e.channel_id == channel))
            .map(|(space, _)| *space)
    }

    fn entry(&self, channel: Id<Channel>) -> SidebarEntry {
        SidebarEntry {
            channel,
            name: self.name_of(channel),
            activity: self.activity.get(&channel).copied().unwrap_or_default(),
        }
    }

    /// The sections, in the order they are drawn. The joined public channels
    /// of each space come by category, then the private channels and the
    /// direct messages (`MURMURE-163`). The channels to join come apart
    /// (`MURMURE-164`). An empty section is left out.
    pub fn sections(&self) -> Vec<SidebarSection> {
        let mut sections = Vec::new();
        for &space in &self.spaces {
            let catalogue = self.catalogues.get(&space);
            let joined: Vec<Id<Channel>> = self
                .members
                .iter()
                .filter(|m| m.place == ChannelPlace::Public(space))
                .map(|m| m.channel_id)
                .collect();
            let listed = |id: Id<Channel>| {
                catalogue.and_then(|c| c.channels.iter().find(|e| e.channel_id == id))
            };
            let mut categories: Vec<&CategoryView> = catalogue
                .map(|c| c.categories.iter().collect())
                .unwrap_or_default();
            ambre_core::order::sort_by_key_then_id(&mut categories, |c| (c.position, c.id));
            let groups = std::iter::once((None, catalogue.and_then(|c| c.name.clone()))).chain(
                categories
                    .iter()
                    .map(|c| (Some(c.id), Some(c.name.clone()))),
            );
            for (category, title) in groups {
                let mut channels: Vec<Id<Channel>> = joined
                    .iter()
                    .copied()
                    .filter(|&id| listed(id).and_then(|e| e.category) == category)
                    .collect();
                channels.sort_by_key(|&id| rank(listed(id), id));
                push(
                    &mut sections,
                    SidebarGroup::Category { space, category },
                    title,
                    channels.into_iter().map(|id| self.entry(id)).collect(),
                );
            }
        }
        for (group, place) in [
            (SidebarGroup::Private, None),
            (SidebarGroup::Direct, Some(ChannelPlace::Direct)),
        ] {
            let mut entries: Vec<SidebarEntry> = self
                .members
                .iter()
                .filter(|m| match place {
                    None => matches!(m.place, ChannelPlace::Private(_)),
                    Some(place) => m.place == place,
                })
                .map(|m| self.entry(m.channel_id))
                .collect();
            entries.sort_by(|a, b| {
                (a.name.is_none(), &a.name, a.channel.as_bytes()).cmp(&(
                    b.name.is_none(),
                    &b.name,
                    b.channel.as_bytes(),
                ))
            });
            push(&mut sections, group, None, entries);
        }
        let mut to_join = Vec::new();
        for space in &self.spaces {
            if let Some(catalogue) = self.catalogues.get(space) {
                let mut open: Vec<&CatalogueEntry> = catalogue
                    .channels
                    .iter()
                    .filter(|e| !self.is_member(e.channel_id))
                    .collect();
                open.sort_by_key(|e| rank(Some(e), e.channel_id));
                to_join.extend(open.into_iter().map(|e| self.entry(e.channel_id)));
            }
        }
        push(&mut sections, SidebarGroup::ToJoin, None, to_join);
        sections
    }

    /// The space the sidebar shows: the one the user chose while it is still theirs, else the
    /// first (`MURMURE-711`).
    #[must_use]
    pub fn shown_space(&self, chosen: Option<Id<Space>>) -> Option<Id<Space>> {
        chosen
            .filter(|space| self.spaces.contains(space))
            .or_else(|| self.spaces.first().copied())
    }

    /// The sections of the space `space` alone: its categories, its private channels and its
    /// channels to join, with the direct messages of every space (`MURMURE-163`).
    #[must_use]
    pub fn sections_in(&self, space: Option<Id<Space>>) -> Vec<SidebarSection> {
        let mine = |channel: Id<Channel>| match self.place_of(channel) {
            Some(ChannelPlace::Public(s) | ChannelPlace::Private(s)) => Some(s) == space,
            Some(ChannelPlace::Direct) => true,
            None => self.listed_in(channel) == space,
        };
        self.sections()
            .into_iter()
            .filter_map(|mut section| {
                match section.group {
                    SidebarGroup::Category { space: s, .. } if Some(s) != space => return None,
                    SidebarGroup::Category { .. } | SidebarGroup::Direct => {}
                    SidebarGroup::Private | SidebarGroup::ToJoin => {
                        section.entries.retain(|e| mine(e.channel));
                    }
                }
                (!section.entries.is_empty()).then_some(section)
            })
            .collect()
    }

    /// The channel a jump opens: the next one with activity after `from` in
    /// sidebar order, or the previous one, wrapping round (`MURMURE-176`).
    /// A channel to join is never one, so a jump joins nothing. `None` when
    /// no other channel has activity.
    pub fn next_with_activity(
        &self,
        from: Option<Id<Channel>>,
        direction: StepDirection,
    ) -> Option<Id<Channel>> {
        let mut order: Vec<SidebarEntry> = self
            .sections()
            .into_iter()
            .filter(|s| s.group != SidebarGroup::ToJoin)
            .flat_map(|s| s.entries)
            .collect();
        if direction == StepDirection::Backward {
            order.reverse();
        }
        let start = from
            .and_then(|from| order.iter().position(|e| e.channel == from))
            .map_or(0, |at| at + 1);
        let (before, after) = order.split_at(start.min(order.len()));
        after
            .iter()
            .chain(before)
            .find(|e| e.activity != Activity::None && Some(e.channel) != from)
            .map(|e| e.channel)
    }
}

/// Where a public channel stands in the catalogue: at its rank, or after
/// every listed channel while the catalogue does not list it yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Placed {
    At(ambre_bus::Rank<CatalogPosition>),
    Unlisted,
}

/// The order of a public channel: where it stands in the catalogue, ties
/// by the bytes of its identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ChannelOrder {
    placed: Placed,
    channel: Id<Channel>,
}

impl Ord for ChannelOrder {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.placed
            .cmp(&other.placed)
            .then_with(|| self.channel.as_bytes().cmp(other.channel.as_bytes()))
    }
}

impl PartialOrd for ChannelOrder {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// The rank of the public channel `channel`, listed by `entry` or not yet.
fn rank(entry: Option<&CatalogueEntry>, channel: Id<Channel>) -> ChannelOrder {
    let placed = entry.map_or(Placed::Unlisted, |e| Placed::At(e.position));
    ChannelOrder { placed, channel }
}

fn push(
    sections: &mut Vec<SidebarSection>,
    group: SidebarGroup,
    title: Option<ambre_core::Validated<ambre_core::Name>>,
    entries: Vec<SidebarEntry>,
) {
    if !entries.is_empty() {
        sections.push(SidebarSection {
            group,
            title,
            entries,
        });
    }
}

/// The rank of a space in the switcher, counted from zero: `Pos<SpaceRanks>` (`MURMURE-712`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SpaceRanks {}

impl ambre_core::index::Axis for SpaceRanks {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SpaceRank");
}

/// A rank as the switcher names it: counted from one, as its chord.
impl ambre_core::OrdinalKind for SpaceRanks {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SpaceRankNumber");
}

/// The number the chord of a rank carries: its index plus one.
impl ambre_core::index::Numbered for SpaceRanks {
    type Number = ambre_core::Ordinal<SpaceRanks>;

    fn number_of(pos: ambre_core::index::Pos<SpaceRanks>) -> ambre_core::Ordinal<SpaceRanks> {
        ambre_core::Ordinal::<SpaceRanks>::of_index(pos)
    }
}

/// The switcher shows the number of a rank in its chord.
impl ambre_core::index::Shown for SpaceRanks {}

/// The tab of the bar on the bottom edge of the channel list of a phone (`MURMURE-715`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PhoneTab {
    /// Every group of the space shown.
    #[default]
    Channels,
    /// The direct messages alone.
    Direct,
    /// The search over the loaded segments.
    Search,
}

impl PhoneTab {
    /// The three tabs, in the order the bar shows them.
    pub const ALL: [Self; 3] = [Self::Channels, Self::Direct, Self::Search];

    /// The name of the tab, which its button shows and announces (`MURMURE-719`).
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Channels => ambre_commands::tr!("Channels", "Canaux"),
            Self::Direct => ambre_commands::tr!("Direct messages", "Messages directs"),
            Self::Search => ambre_commands::tr!("Search", "Rechercher"),
        }
    }

    /// The sections the channel list shows under this tab: every one, or the direct messages
    /// alone (`MURMURE-717`). The search tab keeps the list under the search box.
    #[must_use]
    pub fn keeps(self, group: SidebarGroup) -> bool {
        match self {
            Self::Channels | Self::Search => true,
            Self::Direct => group == SidebarGroup::Direct,
        }
    }
}

/// Whether the channel list shows every channel, or the channels with unread messages alone:
/// the view of the `Unread` shortcut (`MURMURE-820`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Narrowing {
    /// Every channel of the space shown.
    #[default]
    Whole,
    /// The channels with unread messages, and the channel the view shows.
    Unread,
}

impl Narrowing {
    /// The other view: a press on the shortcut.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Whole => Self::Unread,
            Self::Unread => Self::Whole,
        }
    }

    /// The value of `aria-pressed` on the shortcut.
    #[must_use]
    pub const fn pressed(self) -> &'static str {
        match self {
            Self::Whole => "false",
            Self::Unread => "true",
        }
    }

    /// The sections this view draws. The unread view keeps each channel with activity and the
    /// channel `shown`, and leaves out a section it empties (`MURMURE-820`).
    #[must_use]
    pub fn narrow(
        self,
        sections: Vec<SidebarSection>,
        shown: Option<Id<Channel>>,
    ) -> Vec<SidebarSection> {
        if self == Self::Whole {
            return sections;
        }
        sections
            .into_iter()
            .filter_map(|mut section| {
                section
                    .entries
                    .retain(|e| e.activity != Activity::None || Some(e.channel) == shown);
                (!section.entries.is_empty()).then_some(section)
            })
            .collect()
    }
}

/// A count of the channels with unread messages, which the `Unread` shortcut shows:
/// `Count<UnreadChannels>` (`MURMURE-819`).
pub enum UnreadChannels {}

impl ambre_core::NarrowCount for UnreadChannels {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("UnreadChannels");
}

/// The channels of `sections` with activity past the read cursor of the user (`MURMURE-819`).
#[must_use]
pub fn unread_channels(sections: &[SidebarSection]) -> ambre_core::Count<UnreadChannels> {
    ambre_core::Count::<UnreadChannels>::of(
        sections
            .iter()
            .flat_map(|s| &s.entries)
            .filter(|e| e.activity != Activity::None)
            .count(),
    )
}

/// A count of the channels a folded group hides: `Count<Hidden>`.
pub enum Hidden {}

impl ambre_core::NarrowCount for Hidden {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("HiddenChannels");
}

/// Whether a group of the sidebar shows every channel, or is folded (`MURMURE-720`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folding {
    /// Every channel of the group shows.
    Open,
    /// The group shows only the channels it must keep in view (`MURMURE-721`).
    Folded,
}

impl Folding {
    /// The value of `aria-expanded` on the head of the group (`MURMURE-725`).
    #[must_use]
    pub const fn expanded(self) -> &'static str {
        match self {
            Self::Open => "true",
            Self::Folded => "false",
        }
    }
}

/// Whether a channel a folded group hides has activity: its head then carries a mark
/// (`MURMURE-722`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HiddenMark {
    /// No hidden channel has activity.
    #[default]
    Quiet,
    /// A hidden channel has activity.
    Active,
}

/// The groups the user folded. The page keeps them until the settings document of the user
/// holds them (`MURMURE-723`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folds(HashSet<SidebarGroup>);

impl Folds {
    /// The fold of `group`.
    #[must_use]
    pub fn of(&self, group: SidebarGroup) -> Folding {
        if self.0.contains(&group) {
            Folding::Folded
        } else {
            Folding::Open
        }
    }

    /// Folds `group`, or unfolds it when it is folded: a press on its head (`MURMURE-720`).
    pub fn toggle(&mut self, group: SidebarGroup) {
        if !self.0.remove(&group) {
            self.0.insert(group);
        }
    }
}

/// What a folded group keeps in view: the channel the view shows and the channels with a live
/// call (`MURMURE-721`). A channel that mentions the user stays too, read from its activity.
#[derive(Debug, Clone, Copy)]
pub struct Kept<'k> {
    /// The channel the view shows.
    pub shown: Option<Id<Channel>>,
    /// The live calls the page knows, by channel.
    pub calls: &'k LiveCalls,
}

impl Kept<'_> {
    /// Whether a folded group keeps `entry` in view.
    fn keeps(&self, entry: &SidebarEntry) -> bool {
        let mentions = matches!(
            entry.activity,
            Activity::Count { mentions, .. } if mentions != ambre_core::Count::<Mentions>::ZERO
        );
        Some(entry.channel) == self.shown || self.calls.of(entry.channel).is_some() || mentions
    }
}

/// One group of the sidebar as it is drawn: its entries once folded, and what its head says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawnSection {
    /// The group, its title and the entries it shows.
    pub section: SidebarSection,
    /// Whether the group is folded.
    pub folding: Folding,
    /// How many channels the fold hides.
    pub hidden: ambre_core::Count<Hidden>,
    /// Whether one of them has activity.
    pub mark: HiddenMark,
}

/// The sections as they are drawn under `folds`. A folded group keeps what `kept` names, counts
/// the channels it hides and marks a hidden one with activity (`MURMURE-721`, `MURMURE-722`).
#[must_use]
pub fn fold(sections: Vec<SidebarSection>, folds: &Folds, kept: Kept<'_>) -> Vec<DrawnSection> {
    sections
        .into_iter()
        .map(|mut section| {
            let folding = folds.of(section.group);
            if folding == Folding::Open {
                return DrawnSection {
                    section,
                    folding,
                    hidden: ambre_core::Count::<Hidden>::ZERO,
                    mark: HiddenMark::Quiet,
                };
            }
            let (shown, gone): (Vec<SidebarEntry>, Vec<SidebarEntry>) =
                section.entries.into_iter().partition(|e| kept.keeps(e));
            section.entries = shown;
            let mark = if gone.iter().any(|e| e.activity != Activity::None) {
                HiddenMark::Active
            } else {
                HiddenMark::Quiet
            };
            DrawnSection {
                section,
                folding,
                hidden: ambre_core::Count::<Hidden>::of(gone.len()),
                mark,
            }
        })
        .collect()
}

/// The live call of a channel the sidebar marks, as the relay last answered who is in it
/// (`MURMURE-689`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveCall {
    /// The members seated in the call, each once.
    pub members: Vec<Id<User>>,
}

/// A count of the participants of a live call, which the sidebar shows: `Count<Seated>`.
pub enum Seated {}

impl ambre_core::NarrowCount for Seated {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SeatedParticipants");
}

impl LiveCall {
    /// The count the sidebar shows beside the call mark (`MURMURE-689`).
    #[must_use]
    pub fn count(&self) -> ambre_core::Count<Seated> {
        ambre_core::Count::<Seated>::of(self.members.len())
    }
}

/// The live calls the page knows, by channel: the answers of the relay to the asks of who is in
/// each call (`MURMURE-595`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LiveCalls(HashMap<Id<Channel>, LiveCall>);

impl LiveCalls {
    /// Takes the answer `members` for the call of `channel`. A call with nobody seated, or one
    /// the relay holds no state of, leaves the sidebar.
    pub fn answer(&mut self, channel: Id<Channel>, members: &ambre_bus::CallMembers) {
        match members {
            ambre_bus::CallMembers::Live(seated) if !seated.is_empty() => {
                self.0.insert(
                    channel,
                    LiveCall {
                        members: seated.clone(),
                    },
                );
            }
            ambre_bus::CallMembers::Live(_) | ambre_bus::CallMembers::Gone => {
                self.0.remove(&channel);
            }
        }
    }

    /// The live call of `channel`, if the page knows one.
    #[must_use]
    pub fn of(&self, channel: Id<Channel>) -> Option<&LiveCall> {
        self.0.get(&channel)
    }

    /// Forgets the call of `channel`: the channel left the sidebar.
    pub fn forget(&mut self, channel: Id<Channel>) {
        self.0.remove(&channel);
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "sidebar_tests.rs"]
mod tests;
