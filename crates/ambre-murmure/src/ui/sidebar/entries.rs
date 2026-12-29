//! The groups, the entries and the sections of the channel list.

use super::{Company, SpaceActivity, SpaceHead};
use crate::message::{CatalogPosition, CatalogueEntry, CategoryView, ChannelPlacing};
use ambre_bus::{ChannelActivity, ChannelPlace, MemberChannel, Mentions, Role, Unread};
use ambre_client_core::ChannelVisibility;
use ambre_core::StepDirection;
use ambre_core::id::{Category, Channel, Id, Space, User};
use std::collections::HashMap;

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
    /// The channels the user hid, of the space shown and the direct messages
    /// (`MURMURE-982`).
    Hidden,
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
    /// The activity past the read cursor, a muted channel's quieted to its
    /// mentions (`MURMURE-275`).
    pub activity: Activity,
    /// Whether the user muted the channel: the entry then shows dimmed
    /// (`MURMURE-917`).
    pub muting: ambre_client_core::Muting,
    /// The level the user reads for it: at Nothing its mentions show without
    /// their colour (`MURMURE-1021`).
    pub level: Option<ambre_client_core::NotifyLevel>,
    /// Whether someone else is still in it (`MURMURE-990`).
    pub company: Company,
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

/// The catalogue of one open space.
#[derive(Debug, Clone, Default)]
pub(super) struct Catalogue {
    name: Option<ambre_core::Validated<ambre_core::Name>>,
    pub(super) categories: Vec<CategoryView>,
    pub(super) channels: Vec<CatalogueEntry>,
    /// The role of the user on the space document.
    role: Option<Role>,
    /// The mark of the space document, absent until a writer set it.
    mark: Option<ambre_bus::SpaceMark>,
}

ambre_core::define_flag! {
    /// Whether the relay listed the channels of the user.
    enum Listing {
        /// No listing came yet.
        Awaited,
        /// A listing came.
        Heard,
    }
}

/// The state the sidebar is drawn from.
///
/// `Debug` counts the peers of each direct message alone: each one is the
/// name a member chose, which `DisplayName` prints whole.
#[derive(Clone, Default)]
pub struct Sidebar {
    pub(super) members: Vec<MemberChannel>,
    /// The spaces in the order the user's channels first named them.
    spaces: Vec<Id<Space>>,
    pub(super) catalogues: HashMap<Id<Space>, Catalogue>,
    pub(super) activity: HashMap<Id<Channel>, Activity>,
    /// What each open channel read in its meta, none when it holds no name.
    pub(super) names: HashMap<Id<Channel>, Option<ambre_core::Validated<ambre_core::Name>>>,
    /// The names the relay's listing carried sealed, for channels not open
    /// (`MURMURE-490`). What meta reads always wins over them.
    pub(super) hints: HashMap<Id<Channel>, ambre_core::Validated<ambre_core::Name>>,
    /// What each open private channel read in its meta (`MURMURE-967`).
    pub(super) placings: HashMap<Id<Channel>, ChannelPlacing>,
    /// The category sealed beside the name of a private channel not open.
    pub(super) placed: HashMap<Id<Channel>, Id<Category>>,
    /// The other members of each direct message, by display name, which a
    /// direct message nobody named shows (`MURMURE-492`).
    pub(super) peers: HashMap<Id<Channel>, Vec<ambre_core::Validated<ambre_core::DisplayName>>>,
    /// The direct messages everybody else left, with the one who left when
    /// they were two (`MURMURE-990`).
    pub(super) left: HashMap<Id<Channel>, Option<Id<User>>>,
    /// Whether the relay listed the channels of the user yet.
    listing: Listing,
    /// The spaces whose open failed. The next listing naming one opens it
    /// anew (`MURMURE-550`).
    unopened: Vec<Id<Space>>,
    /// The direct messages that wait for this user's answer (`MURMURE-901`).
    pub(super) requests: super::DirectRequests,
    /// The members each open direct message waits for (`MURMURE-907`).
    pub(super) awaiting: HashMap<Id<Channel>, Vec<ambre_core::Validated<ambre_core::DisplayName>>>,
    /// The level and the visibility the user set on each channel, as the
    /// account holds them (`SETTINGS-068`).
    pub(super) prefs: ambre_client_core::ChannelPrefs,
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
            .field("placings", &self.placings.len())
            .field("placed", &self.placed.len())
            .field("peers", &peers)
            .field("unopened", &self.unopened)
            .field("requests", &self.requests.rows().len())
            .field("awaiting", &self.awaiting.len())
            .field("prefs", &self.prefs)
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
        self.listing = Listing::Heard;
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
                && self.lit(m.channel_id) == SpaceActivity::Active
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

    /// Drop a channel the user left, or the relay deleted.
    pub fn forget(&mut self, channel: Id<Channel>) {
        self.members.retain(|m| m.channel_id != channel);
        self.activity.remove(&channel);
        self.names.remove(&channel);
        self.hints.remove(&channel);
        self.placings.remove(&channel);
        self.placed.remove(&channel);
        self.peers.remove(&channel);
        self.left.remove(&channel);
        self.awaiting.remove(&channel);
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

    /// Whether the page holds every channel the user can see: the listing
    /// came, and each space answered with its catalogue or a failure.
    pub(crate) fn knows_every_channel(&self) -> bool {
        self.listing == Listing::Heard
            && self
                .spaces
                .iter()
                .all(|space| self.catalogues.contains_key(space) || self.unopened.contains(space))
    }

    /// Whether the user belongs to the channel.
    pub fn is_member(&self, channel: Id<Channel>) -> bool {
        self.members.iter().any(|m| m.channel_id == channel)
    }

    /// Every channel of the user.
    pub(super) fn member_channels(&self) -> impl Iterator<Item = Id<Channel>> {
        self.members.iter().map(|m| m.channel_id)
    }

    /// Whether a channel of the user is a direct message.
    pub fn is_direct(&self, channel: Id<Channel>) -> bool {
        self.members
            .iter()
            .any(|m| m.channel_id == channel && m.place == ChannelPlace::Direct)
    }

    /// The level `channel` notifies at: the one the user set, else the
    /// default its members give it (`PUSH-001`, `MURMURE-925`). The relay
    /// counts the members in the listing, so the client asks nothing more.
    /// None while neither is known.
    #[must_use]
    pub fn level_in_force(&self, channel: Id<Channel>) -> Option<ambre_client_core::NotifyLevel> {
        self.prefs.level(channel).or_else(|| {
            self.members
                .iter()
                .find(|m| m.channel_id == channel)
                .and_then(|m| m.members)
                .map(ambre_client_core::NotifyLevel::default_for)
        })
    }

    /// The name the sidebar shows for a channel, if it knows one. That is
    /// what its meta read once open, else the relay's hint, else its
    /// catalogue entry. A channel whose meta reads no name drops its hint.
    /// A direct message with no name shows its other members, composed here
    /// and never stored (`MURMURE-492`).
    pub fn name_of(&self, channel: Id<Channel>) -> Option<ambre_core::Validated<ambre_core::Name>> {
        self.given_name(channel)
            .or_else(|| {
                self.catalogues
                    .values()
                    .flat_map(|c| &c.channels)
                    .find(|e| e.channel_id == channel)
                    .map(|e| e.name.clone())
            })
            .or_else(|| self.people_of(channel))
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

    /// How a sentence names `channel`: a public one carries its hash, and
    /// neither a private channel nor a direct message does.
    pub fn called(&self, channel: Id<Channel>) -> Option<String> {
        let name = self.name_of(channel)?.into_string();
        Some(match self.place_of(channel) {
            Some(ChannelPlace::Private(_) | ChannelPlace::Direct) => name,
            Some(ChannelPlace::Public(_)) | None => format!("#{name}"),
        })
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

    pub(super) fn entry(&self, channel: Id<Channel>) -> SidebarEntry {
        SidebarEntry {
            channel,
            name: self.name_of(channel),
            activity: self.activity_of(channel),
            muting: self.muting(channel),
            level: self.level_read(channel),
            company: self.company(channel),
        }
    }

    /// The entries of `channels` the sidebar draws, in the order given.
    fn shown(&self, channels: Vec<Id<Channel>>) -> Vec<SidebarEntry> {
        let entries = channels.into_iter().map(|id| self.entry(id));
        entries
            .filter(|entry| self.drawn(entry) == ChannelVisibility::Shown)
            .collect()
    }

    /// The sections, in the order they are drawn. The joined public channels
    /// of each space come by category, then the private channels and the
    /// direct messages (`MURMURE-163`). A private channel with a category of its
    /// space shows there (`MURMURE-994`). The channels to join come apart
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
            let categories = self.categories_of(space);
            // A category the space holds no more is none, so its channels show.
            let place = |id: Id<Channel>| {
                let named = listed(id)?.category?;
                categories.iter().any(|c| c.id == named).then_some(named)
            };
            let groups = std::iter::once((None, catalogue.and_then(|c| c.name.clone()))).chain(
                categories
                    .iter()
                    .map(|c| (Some(c.id), Some(c.name.clone()))),
            );
            for (category, title) in groups {
                let mut channels: Vec<Id<Channel>> = joined
                    .iter()
                    .copied()
                    .filter(|&id| place(id) == category)
                    .collect();
                channels.sort_by_key(|&id| rank(listed(id), id));
                let mut entries = self.shown(channels);
                // The catalogue ranks no private channel, so they come last.
                let mut private =
                    category.map_or_else(Vec::new, |id| self.shown(self.private_in(space, id)));
                sort_by_name(&mut private);
                entries.append(&mut private);
                push(
                    &mut sections,
                    SidebarGroup::Category { space, category },
                    title,
                    entries,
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
                    None => matches!(m.place, ChannelPlace::Private(space)
                        if self.private_category(space, m.channel_id).is_none()),
                    Some(place) => m.place == place,
                })
                .map(|m| self.entry(m.channel_id))
                .filter(|entry| self.drawn(entry) == ChannelVisibility::Shown)
                .collect();
            sort_by_name(&mut entries);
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

    /// Whether `channel` shows under `space`: a direct message shows under each.
    pub(super) fn shows_in(&self, channel: Id<Channel>, space: Option<Id<Space>>) -> bool {
        match self.place_of(channel) {
            Some(ChannelPlace::Public(s) | ChannelPlace::Private(s)) => Some(s) == space,
            Some(ChannelPlace::Direct) => true,
            None => self.listed_in(channel) == space,
        }
    }

    /// The sections of the space `space` alone: its categories, its private channels and its
    /// channels to join, with the direct messages of every space (`MURMURE-163`).
    #[must_use]
    pub fn sections_in(&self, space: Option<Id<Space>>) -> Vec<SidebarSection> {
        let mine = |channel: Id<Channel>| self.shows_in(channel, space);
        self.sections()
            .into_iter()
            .filter_map(|mut section| {
                match section.group {
                    SidebarGroup::Category { space: s, .. } if Some(s) != space => return None,
                    SidebarGroup::Category { .. } | SidebarGroup::Direct => {}
                    SidebarGroup::Private | SidebarGroup::ToJoin | SidebarGroup::Hidden => {
                        section.entries.retain(|e| mine(e.channel));
                    }
                }
                (!section.entries.is_empty()).then_some(section)
            })
            .collect()
    }

    /// [`Self::sections_in`], with a head for the private channels of an open
    /// space that has none: its `+` creates the first (`MURMURE-972`). The
    /// channels the user hid come last (`MURMURE-982`).
    #[must_use]
    pub fn sections_to_draw(&self, space: Option<Id<Space>>) -> Vec<SidebarSection> {
        let mut sections = self.sections_in(space);
        let open = space
            .and_then(|space| self.catalogues.get(&space))
            .is_some_and(|catalogue| catalogue.role.is_some());
        if open && sections.iter().all(|s| s.group != SidebarGroup::Private) {
            let at = sections
                .iter()
                .position(|s| matches!(s.group, SidebarGroup::Direct | SidebarGroup::ToJoin))
                .unwrap_or(sections.len());
            sections.insert(
                at,
                SidebarSection {
                    group: SidebarGroup::Private,
                    title: None,
                    entries: Vec::new(),
                },
            );
        }
        push(
            &mut sections,
            SidebarGroup::Hidden,
            None,
            self.hidden_in(space),
        );
        sections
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

/// Puts the entries in the order of their names, the unnamed ones last.
pub(super) fn sort_by_name(entries: &mut [SidebarEntry]) {
    entries.sort_by(|a, b| {
        (a.name.is_none(), &a.name, a.channel.as_bytes()).cmp(&(
            b.name.is_none(),
            &b.name,
            b.channel.as_bytes(),
        ))
    });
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
            Self::Channels => ambre_commands::tr!("Channels"),
            Self::Direct => ambre_commands::tr!("Direct messages"),
            Self::Search => ambre_commands::tr!("Search"),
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

/// The unit tests of this module.
#[cfg(test)]
#[path = "entries_tests.rs"]
mod tests;
