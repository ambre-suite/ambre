//! The commands and events of a space: its catalogue, its members, and the
//! drafts of a channel or a direct message.

use ambre_bus::{ChannelTopic, DirectMember};
use ambre_core::id::{Category, Channel, Id, Meta, User};
use ambre_core::{Authored, Instant};
use ambre_core::{Rank, RankKind, Validated};

/// The order of the categories and channels in the catalogue of a space:
/// lower first, ties by identifier. Any `u32` is a rank.
pub enum CatalogPosition {}

impl RankKind for CatalogPosition {
    type Repr = u32;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("CatalogPosition");
}

/// A category of a space, as the view draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryView {
    pub id: Id<Category>,
    pub name: ambre_core::Validated<ambre_core::Name>,
    /// The rank among the categories: lower first, ties by identifier.
    pub position: Rank<CatalogPosition>,
}

/// One public channel of the catalogue, as the view draws it.
///
/// No key: the view has no use for one, and the sealed key stays in the space
/// document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogueEntry {
    pub channel_id: Id<Channel>,
    pub name: ambre_core::Validated<ambre_core::Name>,
    pub topic: Option<Validated<ChannelTopic>>,
    /// Absent for a channel outside every category.
    pub category: Option<Id<Category>>,
    /// The rank in the catalogue: lower first, ties by identifier.
    pub position: Rank<CatalogPosition>,
    /// When an owner put the channel in the trash. It hides nothing alone:
    /// the relay must say the same.
    pub deleted_at: Option<Instant<Authored>>,
}

/// Where a channel shows in its space, and what it is about.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChannelPlacing {
    pub topic: Option<Validated<ChannelTopic>>,
    /// Absent for a channel outside every category.
    pub category: Option<Id<Category>>,
}

/// A public channel the view asks a space to create and list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicChannelDraft {
    /// Minted by the view, so it can follow the channel before it exists.
    pub channel_id: Id<Channel>,
    pub name: ambre_core::Validated<ambre_core::Name>,
    pub topic: Option<Validated<ChannelTopic>>,
    /// Absent for a channel outside every category.
    pub category: Option<Id<Category>>,
    /// The rank in the catalogue: lower first, ties by identifier.
    pub position: Rank<CatalogPosition>,
}

/// Whether a member of a space is online, as the member list marks it.
///
/// Away and busy join this set with the `Presence states` Story.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Presence {
    /// A connection of the member holds the space open.
    Online,
    /// No connection of the member refreshed their presence in time.
    Offline,
}

/// One member of a space, as the member list draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberView {
    pub user_id: Id<User>,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
    pub presence: Presence,
}

/// A private channel the view asks a space to create. It is listed nowhere,
/// so it has no topic, category nor rank in the catalogue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivateChannelDraft {
    /// Minted by the view, so it can follow the channel before it exists.
    pub channel_id: Id<Channel>,
    pub name: ambre_core::Validated<ambre_core::Name>,
}

/// A direct message the view asks for: this user and `members`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectMessageDraft {
    /// Minted by the view. It names the request, and the channel too when
    /// the relay creates one. An existing direct message keeps its own.
    pub channel_id: Id<Channel>,
    /// Every member but this user.
    pub members: Vec<DirectMember>,
}

/// The outcome of a direct message request, Logic thread -> UI thread.
///
/// Carried by [`UiEvent::DirectMessage`](crate::message::UiEvent::DirectMessage).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirectMessageEvent {
    /// The direct message of these members, created or found
    /// (`MURMURE-051`). It is opening: its events follow under `channel_id`,
    /// which differs from the request's when the direct message existed.
    Opened { channel_id: Id<Channel> },
    /// The request failed. Nothing changed on the relay. The Logic thread
    /// logs the cause; the view tells a fixed notice (`MURMURE-581`).
    Failed,
    /// The relay refused the request with a 409: a member holds as many
    /// channels or requests as an account may (`MURMURE-905`).
    Capped,
    /// The relay refused the request with a 429. This user created as many
    /// direct messages as a day allows, and the cap frees on its own
    /// (`MURMURE-905`).
    Throttled,
}

/// A command for an open space, UI thread -> Logic thread.
///
/// Carried by [`LogicCommand::Space`](crate::message::LogicCommand::Space). A space is
/// one document, and its catalogue lists its public channels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpaceCommand {
    /// Add a category to the catalogue.
    AddCategory {
        category_id: Id<Category>,
        name: ambre_core::Validated<ambre_core::Name>,
        /// The rank among the categories: lower first, ties by identifier.
        position: Rank<CatalogPosition>,
    },
    /// Give a public channel its topic and its category, in the catalogue
    /// (`MURMURE-968`). What `placing` leaves out is cleared.
    PlaceChannel {
        channel_id: Id<Channel>,
        placing: ChannelPlacing,
    },
    /// Create a public channel, then list it in the catalogue with its key
    /// sealed under the space key (`MURMURE-037`).
    CreatePublicChannel {
        draft: PublicChannelDraft,
        /// The instant of the creation, stamped by the view.
        now: Instant<Authored>,
    },
    /// Create a private channel of the space, with this user as its owner and
    /// only member (`MURMURE-048`). The catalogue does not change
    /// (`MURMURE-050`).
    CreatePrivateChannel {
        draft: PrivateChannelDraft,
        /// The instant of the creation, stamped by the view.
        now: Instant<Authored>,
    },
    /// Join a public channel of the catalogue, with no other member online
    /// (`MURMURE-039`).
    JoinChannel { channel_id: Id<Channel> },
    /// Put a channel of the space in the trash. Once the relay answers, the
    /// client drops it, and the catalogue shows a public one no more
    /// (`MURMURE-462`, `MURMURE-247`). A refusal keeps it whole
    /// (`MURMURE-463`).
    DeleteChannel {
        channel_id: Id<Channel>,
        /// The clock of the view, which dates the delete.
        now: Instant<Authored>,
    },
    /// Leave a channel of the space. Once the relay answers, the client drops
    /// it with its documents and its keys (`MURMURE-467`). A public one stays
    /// in the catalogue, and a private one's key is owed to the members who
    /// stay (`MURMURE-059`). A refusal keeps it whole.
    LeaveChannel { channel_id: Id<Channel> },
    /// Send this user's presence on the space, and turn offline the members
    /// whose presence expired. The view sends it once per refresh period
    /// (`ambre-spec-budgets.md section 8`): the Logic thread reads no clock.
    RefreshPresence {
        /// The view's clock. It never travels: it ages the members.
        now: Instant<Authored>,
    },
}

/// An event from an open space, Logic thread -> UI thread.
///
/// Carried by [`UiEvent::Space`](crate::message::UiEvent::Space).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpaceEvent {
    /// The space and its catalogue, whole, after an open or any change.
    Catalogue {
        /// Absent when the space has no name.
        name: Option<ambre_core::Validated<ambre_core::Name>>,
        /// Absent until a writer set the mark of the space (`MURMURE-770`).
        mark: Option<ambre_bus::SpaceMark>,
        /// The role the relay gives this user on the space document. It
        /// decides which controls of the space the sidebar offers.
        role: ambre_bus::Role,
        categories: Vec<CategoryView>,
        channels: Vec<CatalogueEntry>,
    },
    /// The members of the space, whole, after an open or any change: the
    /// online ones first, then the others, each group by display name.
    Members { members: Vec<MemberView> },
    /// The relay holds the new channel, and the catalogue lists it when it
    /// is public.
    ChannelCreated { channel_id: Id<Channel> },
    /// The user is now a member of the channel, which the view may open.
    Joined { channel_id: Id<Channel> },
    /// The relay put the channel in the trash, and this client holds nothing of
    /// it. A restore names `meta`, `None` for a channel never read here.
    ChannelDeleted {
        channel_id: Id<Channel>,
        meta: Option<Id<Meta>>,
    },
    /// The user left the channel, and this client holds nothing of it.
    ChannelLeft { channel_id: Id<Channel> },
    /// A creation, a join, a delete or a leave failed. Nothing changed on the
    /// relay.
    ChannelFailed { channel_id: Id<Channel> },
    /// The space could not open. Nothing of it is held.
    OpenFailed,
    /// The space could not open, as no device of the user followed its invite
    /// link. Nothing of it is held.
    NeedsLink,
    /// The user is no longer a member of the space: they left it, or an owner
    /// removed them. Nothing of it is held.
    Left,
    /// An owner put the space in the trash. Nothing of it is held until a
    /// restore.
    Trashed,
}

/// The display name of `user` in `spaces`: in `first` when it lists them,
/// else in the space of the lowest identifier that does (`MURMURE-888`).
pub fn name_in(
    spaces: &std::collections::HashMap<Id<ambre_core::id::Space>, Vec<MemberView>>,
    first: Option<Id<ambre_core::id::Space>>,
    user: Id<User>,
) -> Option<ambre_core::Validated<ambre_core::DisplayName>> {
    let in_space = |space: &Id<ambre_core::id::Space>| {
        spaces
            .get(space)?
            .iter()
            .find(|member| member.user_id == user)
            .map(|member| member.display_name.clone())
    };
    first.as_ref().and_then(in_space).or_else(|| {
        let mut ids: Vec<&Id<ambre_core::id::Space>> = spaces.keys().collect();
        ids.sort_unstable_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
        ids.into_iter().find_map(in_space)
    })
}

/// The keyword that mentions the whole channel, as `@channel`
/// (`MURMURE-900`).
pub const CHANNEL_KEYWORD: &str = "channel";

/// Whether `name` reads as the keyword that mentions the whole channel,
/// letter case aside. A member may take it, and then shows the handle beside
/// it, as on any shared name (`MURMURE-900`, audit `W477`).
pub fn is_keyword(name: &ambre_core::Validated<ambre_core::DisplayName>) -> bool {
    name.as_str()
        .chars()
        .flat_map(char::to_lowercase)
        .eq(CHANNEL_KEYWORD.chars())
}

/// Whether `a` and `b` read as one name: equal once letter case is folded.
pub fn same_name(
    a: &ambre_core::Validated<ambre_core::DisplayName>,
    b: &ambre_core::Validated<ambre_core::DisplayName>,
) -> bool {
    a.as_str()
        .chars()
        .flat_map(char::to_lowercase)
        .eq(b.as_str().chars().flat_map(char::to_lowercase))
}

/// The name `user` shows in `spaces`: the one [`name_in`] reads. Another
/// member of an open space may hold the same name, letter case aside. The
/// handle then shows beside it, so a member who takes the name of another
/// shows a handle of their own (`MURMURE-896`, audit `W473`).
pub fn shown_name_in(
    spaces: &std::collections::HashMap<Id<ambre_core::id::Space>, Vec<MemberView>>,
    first: Option<Id<ambre_core::id::Space>>,
    user: Id<User>,
) -> Option<ambre_core::Validated<ambre_core::DisplayName>> {
    let name = name_in(spaces, first, user)?;
    let shared = is_keyword(&name)
        || spaces
            .values()
            .flatten()
            .any(|member| member.user_id != user && same_name(&member.display_name, &name));
    Some(if shared {
        ambre_core::attributed_label(&user, Some(&name))
    } else {
        name
    })
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "space_tests.rs"]
mod tests;
