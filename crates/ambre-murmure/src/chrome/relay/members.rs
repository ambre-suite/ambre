//! The members the relay knows: the member list, presence, names and
//! colours, invites, and the creation of a channel.

use crate::chrome::MurmureRelay;
use crate::chrome::prompts::name_typed;
use crate::message::LogicCommand;
use crate::message::{MemberView, MurmureCommand, SpaceCommand};
use ambre_bus::{Authored, ChannelPlace, Instant, RestCommand};
use ambre_core::id::{Channel, Id, Space, User};
use ambre_core::{Name, Validated};
use leptos::prelude::*;
use std::collections::HashSet;

impl MurmureRelay {
    /// Whether the channel the pane shows is a public channel of a space,
    /// whose members the member list shows.
    pub fn has_members(&self) -> Signal<bool> {
        let (sidebar, pane) = (self.sidebar, self.pane);
        Signal::derive(move || {
            pane.get()
                .shown_channel()
                .is_some_and(|channel| sidebar.with(|s| s.public_space_of(channel).is_some()))
        })
    }

    /// The member list of the space of the shown public channel, empty until
    /// its first event.
    pub fn shown_members(&self) -> Signal<Vec<MemberView>> {
        let (sidebar, pane, members) = (self.sidebar, self.pane, self.members);
        Signal::derive(move || {
            let space = pane
                .get()
                .shown_channel()
                .and_then(|channel| sidebar.with(|s| s.public_space_of(channel)));
            space
                .and_then(|space| members.with(|m| m.get(&space).cloned()))
                .unwrap_or_default()
        })
    }

    /// The members who watch the shown channel: the others the Logic thread
    /// heard, and this user, who has it on screen. Empty with no channel
    /// shown, so no list shows who reads another channel (`MURMURE-127`).
    pub fn shown_watchers(&self) -> Signal<HashSet<Id<User>>> {
        let (pane, watching, me) = (self.pane, self.watching, self.me);
        Signal::derive(move || {
            let Some(channel) = pane.get().shown_channel() else {
                return HashSet::new();
            };
            let mut users = watching.with(|w| w.get(&channel).cloned().unwrap_or_default());
            users.extend(me.get());
            users
        })
    }

    /// What the view sends once per refresh period: this user's presence on
    /// every space of the sidebar. Each one also turns offline the members
    /// whose presence expired (`MURMURE-445`). `now` is the view's clock.
    ///
    /// The shown channel is ticked too, since a hidden tab draws no frame
    /// (`MURMURE-521`). A visible tab ticks it from its frames as well: the
    /// Logic thread sends one sample per period whoever ticks.
    pub fn refresh_presence(&self, now: Instant<Authored>) -> Vec<LogicCommand> {
        let mut commands: Vec<LogicCommand> = self.sidebar.with_untracked(|s| {
            s.spaces()
                .iter()
                .map(|&space_id| LogicCommand::Space {
                    space_id,
                    command: SpaceCommand::RefreshPresence { now },
                })
                .collect()
        });
        if let Some(channel_id) = self.pane.get_untracked().shown_channel() {
            commands.push(LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::Tick { now },
            });
        }
        commands
    }

    /// The identity colour of the member whose display name is `name`, read in the members of
    /// the open spaces. A direct message names its members by display name alone, so a name
    /// the page cannot match takes none (`MURMURE-759`).
    pub fn colour_of_name(&self, name: &Validated<Name>) -> Option<ambre_core::Rgb> {
        self.user_of_name(name)
            .map(|user| ambre_draw::peer_rgb(&user))
    }

    /// The member whose display name is `name`, read in the members of the
    /// open spaces, as [`Self::colour_of_name`] reads them. A direct message
    /// draws their picture with it (`PROFILE-003`).
    pub fn user_of_name(&self, name: &Validated<Name>) -> Option<Id<User>> {
        self.members.with(|spaces| {
            spaces
                .values()
                .flatten()
                .find(|member| member.display_name.as_str() == name.as_str())
                .map(|member| member.user_id)
        })
    }

    /// The display name of `user` in an open space, if they are a member.
    ///
    /// The space of the shown channel names them first. Past it, the open
    /// spaces are read in the order of their identifiers, so one name holds
    /// whatever order the map keeps (`MURMURE-888`, audit `W478`). A name
    /// another member holds shows the handle beside it (`MURMURE-896`).
    pub fn member_name(
        &self,
        user: Id<User>,
    ) -> Option<ambre_core::Validated<ambre_core::DisplayName>> {
        let shown = self
            .pane
            .get_untracked()
            .shown_channel()
            .and_then(
                |channel| match self.sidebar.with_untracked(|s| s.place_of(channel))? {
                    ChannelPlace::Public(space) | ChannelPlace::Private(space) => Some(space),
                    ChannelPlace::Direct => None,
                },
            );
        self.members
            .with_untracked(|spaces| crate::message::shown_name_in(spaces, shown, user))
    }

    /// The shown channel, when the user may invite into it: a private
    /// channel or a direct message of theirs. A space member joins a public
    /// channel by themselves.
    pub fn invite_target(&self) -> Signal<Option<Id<Channel>>> {
        let (sidebar, pane) = (self.sidebar, self.pane);
        Signal::derive(move || {
            let channel = pane.get().shown_channel()?;
            let place = sidebar.with(|s| s.place_of(channel))?;
            (!matches!(place, ChannelPlace::Public(_))).then_some(channel)
        })
    }

    /// Who the invite control offers: the members of the space of a private
    /// channel, or of every open space for a direct message. Each comes
    /// once, and neither this user nor a member of the channel does
    /// (`MURMURE-501`).
    pub fn invitees(&self) -> Signal<Vec<MemberView>> {
        let (sidebar, members, me) = (self.sidebar, self.members, self.me);
        let in_channel = self.channel_members;
        let target = self.invite_target();
        Signal::derive(move || {
            let Some(channel) = target.get() else {
                return Vec::new();
            };
            let spaces = sidebar.with(|s| match s.place_of(channel) {
                Some(ChannelPlace::Private(space)) => vec![space],
                _ => s.spaces().to_vec(),
            });
            let me = me.get();
            let mut seen: HashSet<Id<User>> = in_channel.with(|m| {
                m.get(&channel)
                    .map(|listed| listed.keys().copied().collect())
                    .unwrap_or_default()
            });
            seen.extend(me);
            members.with(|m| {
                spaces
                    .iter()
                    .filter_map(|space| m.get(space))
                    .flatten()
                    .filter(|v| seen.insert(v.user_id))
                    .cloned()
                    .collect()
            })
        })
    }

    /// The line a shown direct message reads under its name while it waits
    /// for members to answer its request, `None` otherwise (`MURMURE-907`).
    pub fn shown_awaiting(&self) -> Signal<Option<String>> {
        let (pane, sidebar) = (self.pane, self.sidebar);
        Signal::derive(move || {
            let channel = pane.get().shown_channel()?;
            sidebar.with(|s| crate::awaiting_title(s.awaiting_of(channel)))
        })
    }

    /// The command that sends `answer` to the request of `channel`, once
    /// (`MURMURE-902`, `MURMURE-903`).
    pub fn answer_request(
        &self,
        channel: Id<Channel>,
        answer: ambre_bus::DirectAnswer,
    ) -> Option<LogicCommand> {
        let cmd = self
            .sidebar
            .try_update(|s| s.requests_mut().answer(channel, answer))
            .flatten()?;
        Some(LogicCommand::Rest {
            id: ambre_bus::next_request(),
            cmd,
        })
    }

    /// Whether the Logic thread lists `user` among the members of `channel`.
    fn in_channel(&self, channel: Id<Channel>, user: Id<User>) -> bool {
        self.channel_members.with_untracked(|m| {
            m.get(&channel)
                .is_some_and(|listed| listed.contains_key(&user))
        })
    }

    /// The members of `channel` by name, as the Logic thread last listed
    /// them. The `@` list offers them (`MURMURE-551`).
    pub fn members_of(
        &self,
        channel: Id<Channel>,
    ) -> Vec<(Id<User>, ambre_core::Validated<ambre_core::DisplayName>)> {
        self.channel_members.with_untracked(|m| {
            m.get(&channel)
                .map(|listed| listed.iter().map(|(u, n)| (*u, n.clone())).collect())
                .unwrap_or_default()
        })
    }

    /// Invite `user` into the shown channel. Their key is fetched first, for
    /// the check of the pin, and the invite leaves only once it passes. A
    /// member of the channel is fetched nothing (`MURMURE-501`).
    pub fn invite(&self, user: Id<User>) -> Option<LogicCommand> {
        let channel = self.invite_target().get_untracked()?;
        if self.me.get_untracked() == Some(user)
            || self.member_name(user).is_none()
            || self.in_channel(channel, user)
        {
            return None;
        }
        self.inviting.set(Some((user, channel)));
        Some(LogicCommand::Rest {
            id: ambre_bus::next_request(),
            cmd: RestCommand::FetchMemberKey { user_id: user },
        })
    }

    /// The channel a key fetched for `user` invites them into, taken once.
    /// `None` means the key was fetched for a direct message.
    pub fn take_invite(&self, user: Id<User>) -> Option<Id<Channel>> {
        self.inviting
            .try_update(|pending| match *pending {
                Some((invitee, channel)) if invitee == user => {
                    *pending = None;
                    Some(channel)
                }
                _ => None,
            })
            .flatten()
    }

    /// Invite the user at `email` into `space`. Only its owner may. Their
    /// key is fetched first, for the check of the pin, and the invite to the
    /// space document leaves once it passes (`MURMURE-585`). A blank address
    /// fetches nothing.
    pub fn invite_to_space(&self, space: Id<Space>, email: String) -> Option<LogicCommand> {
        let email = email.trim();
        let owner = self.sidebar.with_untracked(|s| {
            s.space_heads()
                .iter()
                .any(|head| head.space == space && head.is_owner())
        });
        (owner && !email.is_empty()).then(|| LogicCommand::Rest {
            id: ambre_bus::next_request(),
            cmd: RestCommand::FetchInviteeKey {
                document_id: space.document_id(),
                invitee_email: ambre_core::Email::from(email),
            },
        })
    }

    /// Create a public channel named `name` in `space`, last in its
    /// catalogue. Only an owner or an editor of the space may, and the
    /// channel opens once the relay holds it (`MURMURE-584`).
    pub fn create_channel(
        &self,
        space: Id<Space>,
        name: String,
        now: Instant<Authored>,
    ) -> Option<LogicCommand> {
        let name = name_typed(&name)?;
        let position = self.sidebar.with_untracked(|s| {
            let admin = s
                .space_heads()
                .iter()
                .any(|head| head.space == space && head.is_admin());
            admin.then(|| s.next_position(space))
        })?;
        Some(LogicCommand::Space {
            space_id: space,
            command: SpaceCommand::CreatePublicChannel {
                draft: crate::message::PublicChannelDraft {
                    channel_id: Id::<Channel>::mint(),
                    name,
                    topic: None,
                    category: None,
                    position,
                },
                now,
            },
        })
    }
}
