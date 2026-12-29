//! How the relay takes in each event of the Logic thread, and the notice a
//! message raises.

use crate::chrome::{MurmureRelay, PageVisibility};
use crate::message::LogicCommand;
use crate::message::{DirectMessageEvent, MurmureEvent, SpaceEvent};
use crate::ui::commands::AskedAll;
use crate::ui::sidebar::quiet::NoticeReason;
use crate::{MessageRef, MurmurePane};
use ambre_bus::RestEvent;
use ambre_core::id::{Channel, Id, Space};
use ambre_core::index::Len;
use leptos::prelude::*;

/// A system notification the view asks the page to raise (the Murmure
/// notifications spec). It names the channel and why, never what was
/// written: the summary it comes from holds no text.
///
/// `Debug` prints the length of the title alone: it names a channel or a
/// member.
#[derive(Clone, PartialEq, Eq)]
pub struct Notice {
    /// The channel a click opens.
    pub channel_id: Id<Channel>,
    /// The message a click rests the list on (`MURMURE-507`). A closed
    /// channel names none, and opens at its latest message.
    pub at: Option<MessageRef>,
    /// What the notification says.
    pub title: String,
}

impl std::fmt::Debug for Notice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Notice")
            .field("channel_id", &self.channel_id)
            .field("at", &self.at)
            .field("title", &Len::<ambre_core::Byte>::of(self.title.len()))
            .finish()
    }
}

impl MurmureRelay {
    /// The notification an event calls for, if any (`MURMURE-143`). A
    /// message that names the user notifies, and so does any message of a
    /// direct message or of a channel at the all level (`MURMURE-493`). The channel the user is reading notifies nothing
    /// (`MURMURE-146`). A hidden page shows none to read.
    pub fn notice<S>(
        &self,
        ev: &ambre_bus::UiEvent<S, crate::message::Murmure>,
        page: PageVisibility,
    ) -> Option<Notice> {
        // The relayed event carries the launcher's sum, which Murmure never reads.
        use ambre_bus::UiEvent;
        let UiEvent::NewMessage {
            channel_id,
            mention,
            message,
        } = *ev
        else {
            return None;
        };
        let at = message.map(|(segment, message)| MessageRef { segment, message });
        let reading = page == PageVisibility::Visible
            && self.pane.get_untracked().shown_channel() == Some(channel_id);
        if reading {
            return None;
        }
        self.sidebar.with_untracked(|s| {
            let reason = s.notice_reason(channel_id, mention)?;
            let name = s.name_of(channel_id);
            let title = match (reason, name) {
                (NoticeReason::Direct, Some(name)) => {
                    ambre_commands::trf!("New message from {}", name.as_str())
                }
                (NoticeReason::Direct, None) => {
                    ambre_commands::tr!("New direct message").to_owned()
                }
                (NoticeReason::Mention, Some(name)) => {
                    ambre_commands::trf!("You were mentioned in {}", name.as_str())
                }
                (NoticeReason::Mention, None) => {
                    ambre_commands::tr!("You were mentioned").to_owned()
                }
                (NoticeReason::Level, Some(name)) => {
                    ambre_commands::trf!("New message in {}", name.as_str())
                }
                (NoticeReason::Level, None) => ambre_commands::tr!("New message").to_owned(),
            };
            Some(Notice {
                channel_id,
                at,
                title,
            })
        })
    }

    /// Take one event, and return the commands it calls for: a space to
    /// open for its catalogue, the channels to list again after a join.
    pub fn absorb<S>(
        &self,
        ev: &ambre_bus::UiEvent<S, crate::message::Murmure>,
    ) -> Vec<LogicCommand> {
        // The relayed event carries the launcher's sum, which Murmure never reads.
        use ambre_bus::UiEvent;
        if let UiEvent::Channel { channel_id, event } = ev {
            self.settle_fresh(*channel_id, event);
        }
        self.hear_listing(ev);
        match ev {
            UiEvent::Rest {
                evt: RestEvent::SessionReady { user_id, .. },
                ..
            } => {
                self.me.set(Some(*user_id));
                Vec::new()
            }
            // The next person on the device finds no draft (`MURMURE-216`).
            UiEvent::Rest {
                evt: RestEvent::LoggedOut,
                ..
            } => {
                self.me.set(None);
                self.drafts().sign_out();
                self.sidebar.update(|s| s.requests_mut().clear());
                Vec::new()
            }
            // The requests that wait for this user, listed with the channels
            // or on a reopened socket (`MURMURE-901`, `MURMURE-906`).
            UiEvent::Rest {
                evt: RestEvent::DirectRequests { requests },
                ..
            } => {
                self.sidebar.update(|s| s.requests_mut().listed(requests));
                Vec::new()
            }
            // An accept brings the channel through the share of its `meta`,
            // which lists the channels again (`MURMURE-902`).
            UiEvent::Rest {
                evt:
                    RestEvent::DirectRequestAnswered {
                        channel_id,
                        outcome,
                        ..
                    },
                ..
            } => {
                self.sidebar
                    .update(|s| s.requests_mut().answered(*channel_id, *outcome));
                Vec::new()
            }
            // The direct message a member was chosen for, created or found.
            // The Logic thread opened it, so it shows and opens nothing more.
            // The listing puts it in the sidebar.
            UiEvent::DirectMessage {
                event: DirectMessageEvent::Opened { channel_id },
                ..
            } => {
                self.opened.update(|o| {
                    o.insert(*channel_id);
                });
                self.pane.set(MurmurePane::channel(*channel_id));
                vec![LogicCommand::ListMemberChannels]
            }
            UiEvent::MemberChannels {
                channels,
                spaces,
                names,
                peers,
            } => {
                let opens: Vec<LogicCommand> = self
                    .sidebar
                    .try_update(|s| {
                        s.set_hints(names);
                        s.set_peers(peers);
                        s.set_member_channels(channels.clone(), spaces)
                    })
                    .unwrap_or_default()
                    .into_iter()
                    .map(|space_id| LogicCommand::OpenSpace { space_id })
                    .collect();
                let listed = self.sidebar.with_untracked(|s| s.spaces().to_vec());
                self.settle_join(|join| join.listed(&listed));
                // No push tells of a request: each listing of the channels
                // reads them again (`MURMURE-901`).
                let mut commands = opens;
                commands.push(LogicCommand::Rest {
                    id: ambre_bus::next_request(),
                    cmd: ambre_bus::RestCommand::ListDirectRequests,
                });
                commands
            }
            UiEvent::ChannelActivity { channels } => {
                self.sidebar.update(|s| s.set_activity(channels));
                Vec::new()
            }
            UiEvent::Channel {
                channel_id,
                event: MurmureEvent::Named { name },
            } => {
                self.sidebar
                    .update(|s| s.set_name(*channel_id, name.clone()));
                Vec::new()
            }
            UiEvent::Channel {
                channel_id,
                event: MurmureEvent::Placed { placing },
            } => {
                self.sidebar
                    .update(|s| s.set_placing(*channel_id, placing.clone()));
                Vec::new()
            }
            UiEvent::Channel {
                channel_id,
                event: MurmureEvent::Members { members },
            } => {
                self.note_company(*channel_id, members);
                self.members_listed(*channel_id, members.clone());
                let waiting: Vec<_> = members
                    .iter()
                    .filter(|member| member.consent == ambre_bus::Consent::Pending)
                    .map(|member| member.display_name.clone())
                    .collect();
                self.sidebar
                    .update(|s| s.set_awaiting(*channel_id, waiting));
                Vec::new()
            }
            UiEvent::Channel {
                channel_id,
                event: MurmureEvent::ConfirmChannelMention { members, held },
            } => {
                self.asking_all.set(Some(AskedAll {
                    channel: *channel_id,
                    members: *members,
                    held: held.clone(),
                }));
                Vec::new()
            }
            UiEvent::Channel {
                channel_id,
                event: MurmureEvent::SendCapped { document, held, .. },
            } => {
                self.capped.set(Some((*channel_id, *document)));
                // A second refusal before the composer took the first joins it.
                let held = match self.capped_draft.get_untracked() {
                    Some((channel, first)) if channel == *channel_id => first.then(held),
                    _ => held.clone(),
                };
                self.capped_draft.set(Some((*channel_id, held)));
                Vec::new()
            }
            UiEvent::Channel {
                channel_id,
                event: MurmureEvent::ThreadsUnproven { threads },
            } => {
                self.unproven.set(Some((*channel_id, threads.clone())));
                Vec::new()
            }
            UiEvent::Channel {
                channel_id,
                event: MurmureEvent::Watchers { watching, .. },
            } => {
                self.watching.update(|w| {
                    if watching.is_empty() {
                        w.remove(channel_id);
                    } else {
                        w.insert(*channel_id, watching.iter().copied().collect());
                    }
                });
                Vec::new()
            }
            // The root a reply on a copy sought is loaded: its thread opens,
            // unless the user went to another channel since (`MURMURE-545`).
            UiEvent::Channel {
                channel_id,
                event: MurmureEvent::RootFound { segment, root, .. },
            } => {
                if self.pane.get_untracked().shown_channel() == Some(*channel_id) {
                    self.pane.set(MurmurePane::Thread {
                        channel: *channel_id,
                        root: MessageRef {
                            segment: *segment,
                            message: *root,
                        },
                    });
                }
                Vec::new()
            }
            UiEvent::Channel {
                channel_id,
                event: MurmureEvent::Pins { pins },
            } => {
                self.pins.update(|p| p.set(*channel_id, pins.clone()));
                Vec::new()
            }
            // The message of the link this page followed (`MURMURE-351`).
            UiEvent::Channel {
                channel_id,
                event: MurmureEvent::MessageReached { segment, message },
            } => {
                let at = MessageRef {
                    segment: *segment,
                    message: *message,
                };
                self.link_reached(*channel_id, at);
                Vec::new()
            }
            UiEvent::Channel {
                channel_id,
                event:
                    MurmureEvent::MessageMissed {
                        segment,
                        message,
                        start: Some((first_segment, first)),
                    },
            } => {
                let at = MessageRef {
                    segment: *segment,
                    message: *message,
                };
                let start = MessageRef {
                    segment: *first_segment,
                    message: *first,
                };
                self.link_starts_at(*channel_id, at, start);
                Vec::new()
            }
            // A channel that could not open stays in the sidebar, and the next
            // selection opens it anew (`MURMURE-549`).
            UiEvent::Channel {
                channel_id,
                event: MurmureEvent::OpenFailed,
            } => {
                self.drop_channels(&[*channel_id]);
                Vec::new()
            }
            // A channel the user lost while it was open (`MURMURE-489`).
            UiEvent::Channel {
                channel_id,
                event: event @ (MurmureEvent::Left | MurmureEvent::Trashed),
            } => {
                match event {
                    MurmureEvent::Trashed => self.note_trashed_channel(*channel_id),
                    _ => self.note_left_direct(*channel_id),
                }
                self.sidebar.update(|s| s.forget(*channel_id));
                self.drop_channels(&[*channel_id]);
                self.forget_drafts(&[*channel_id]);
                Vec::new()
            }
            // The call message of a live call: the sidebar reads since when it runs
            // (`MURMURE-763`).
            UiEvent::Channel {
                channel_id,
                event: MurmureEvent::Messages { messages, .. },
            } => {
                let open = messages.iter().rev().find_map(|m| {
                    m.call
                        .as_ref()
                        .filter(|call| !call.has_ended())
                        .map(|_| m.ts)
                });
                if let Some(at) = open {
                    self.call_starts.update(|starts| {
                        starts.insert(*channel_id, at);
                    });
                }
                Vec::new()
            }
            // Who is in the live call of a channel: the sidebar counts it (`MURMURE-689`).
            UiEvent::Channel {
                channel_id,
                event: MurmureEvent::CallMembers { members, .. },
            } => {
                self.calls.update(|c| c.answer(*channel_id, members));
                Vec::new()
            }
            UiEvent::Space { space_id, event } => self.absorb_space(*space_id, event),
            // An answer to the query the box holds. One to an older query, or
            // to a box closed since, is dropped: typing outruns the answers.
            UiEvent::MessageSearch { query, channels } => {
                self.search.update(|s| {
                    if s.open == ambre_chrome::Openness::Open && s.query == query.as_str() {
                        s.channels.clone_from(channels);
                    }
                });
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn absorb_space(&self, space: Id<Space>, event: &SpaceEvent) -> Vec<LogicCommand> {
        match event {
            SpaceEvent::Catalogue {
                name,
                mark,
                role,
                categories,
                channels,
            } => {
                self.sidebar.update(|s| {
                    s.set_catalogue(space, name.clone(), categories.clone(), channels.clone());
                    s.set_role(space, *role);
                    s.set_mark(space, mark.clone());
                });
                self.settle_join(|join| join.opened(space));
                Vec::new()
            }
            // The channel this page created opens at once (`MURMURE-584`).
            // The Logic thread holds it already, and the listing moves it
            // among the joined ones.
            SpaceEvent::ChannelCreated { channel_id } => {
                self.channel_created(*channel_id);
                let mut commands = vec![LogicCommand::ListMemberChannels];
                commands.extend(self.show(*channel_id));
                commands
            }
            SpaceEvent::Members { members } => {
                self.members.update(|m| {
                    m.insert(space, members.clone());
                });
                Vec::new()
            }
            // The join this page asked for: the channel shows at once, and
            // the listing moves it among the joined ones.
            SpaceEvent::Joined { channel_id } => {
                let mut commands = vec![LogicCommand::ListMemberChannels];
                commands.extend(self.show(*channel_id));
                commands
            }
            SpaceEvent::ChannelLeft { channel_id }
            | SpaceEvent::ChannelDeleted { channel_id, .. } => {
                self.sidebar.update(|s| s.forget(*channel_id));
                self.drop_channels(&[*channel_id]);
                self.forget_drafts(&[*channel_id]);
                Vec::new()
            }
            // A space that could not open keeps its joined channels, and the
            // next listing opens it anew (`MURMURE-550`).
            SpaceEvent::OpenFailed | SpaceEvent::NeedsLink => {
                self.sidebar.update(|s| s.space_failed(space));
                self.settle_join(|join| join.failed(space));
                Vec::new()
            }
            // The space leaves with every channel of it (`MURMURE-488`).
            SpaceEvent::Left | SpaceEvent::Trashed => {
                if matches!(event, SpaceEvent::Trashed) {
                    self.note_trashed_space(space);
                }
                let dropped = self
                    .sidebar
                    .try_update(|s| s.forget_space(space))
                    .unwrap_or_default();
                self.members.update(|m| {
                    m.remove(&space);
                });
                self.drop_channels(&dropped);
                self.forget_drafts(&dropped);
                Vec::new()
            }
            // The dialog that asked for it says so, and keeps its name
            // (`MURMURE-970`).
            SpaceEvent::ChannelFailed { channel_id } => {
                self.tell_new_channel(crate::ui::channel_form_state::Msg::Failed(*channel_id));
                Vec::new()
            }
        }
    }

    /// Forget the channels this page opened among `channels`, and leave the
    /// pane that shows one of them.
    fn drop_channels(&self, channels: &[Id<Channel>]) {
        self.opened.update(|o| o.retain(|c| !channels.contains(c)));
        self.channel_members
            .update(|m| m.retain(|c, _| !channels.contains(c)));
        self.watching
            .update(|w| w.retain(|c, _| !channels.contains(c)));
        self.pins.update(|p| p.forget(channels));
        let shown = self.pane.get_untracked().shown_channel();
        if shown.is_some_and(|c| channels.contains(&c)) {
            self.pane.set(MurmurePane::ChannelList);
        }
    }
}
