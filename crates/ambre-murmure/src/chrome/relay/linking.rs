//! The link of a message in the relay: the copy of one, and what the page shows
//! of one it opens (`features/ambre-spec-murmure-message-links.md`).

use crate::chrome::MurmureRelay;
use crate::message::{LogicCommand, MessageAt, MurmureCommand};
use crate::ui::message_link::{LinkAnswer, Linked, LinkedRow, Marking, MessageLink};
use crate::{MessageRef, MurmurePane, Region};
use ambre_bus::ChannelPlace;
use ambre_core::id::{Channel, Id, Message};
use leptos::prelude::*;

impl MurmureRelay {
    /// The address of `message`, lying at `at` in `channel`, and what the page
    /// says once it is copied (`MURMURE-349`). `None` for a reply of a thread
    /// the page shows no more.
    pub fn link_to(
        &self,
        channel: Id<Channel>,
        at: MessageAt,
        message: Id<Message>,
    ) -> Option<(String, String)> {
        let link = match at {
            MessageAt::Segment(segment) => MessageLink {
                channel,
                at: MessageRef { segment, message },
                reply: None,
            },
            // The pane names the segment of the root, which a reply does not.
            MessageAt::Thread(thread) => match self.pane.get_untracked() {
                MurmurePane::Thread { root, .. } if root.message == thread => MessageLink {
                    channel,
                    at: root,
                    reply: Some(message),
                },
                _ => return None,
            },
        };
        let direct = self.sidebar.with_untracked(|s| s.is_direct(channel));
        let said = match self.name_of(channel).filter(|_| !direct) {
            Some(name) => ambre_commands::trf!(
                "Link copied. Only members of #{} can open it.",
                name.as_str()
            ),
            None => {
                ambre_commands::tr!("Link copied. Only the members here can open it.").to_owned()
            }
        };
        Some((link.address(), said))
    }

    /// What the page does with the link the user opened, `None` with none.
    pub fn link_answer(&self) -> Memo<Option<LinkAnswer>> {
        let (arriving, sidebar) = (self.arriving, self.sidebar);
        Memo::new(move |_| {
            let link = arriving.get()?;
            Some(sidebar.with(|s| s.answer_link(link.channel)))
        })
    }

    /// Open the channel of the link the user opened, and look for its message
    /// (`MURMURE-351`). The sidebar shows the space of that channel.
    pub fn follow_link(&self) -> Vec<LogicCommand> {
        let Some(link) = self.arriving.get_untracked() else {
            return Vec::new();
        };
        self.arriving.set(None);
        let place = self.sidebar.with_untracked(|s| s.place_of(link.channel));
        if let Some(ChannelPlace::Public(space) | ChannelPlace::Private(space)) = place {
            self.space.set(Some(space));
        }
        let mut commands: Vec<_> = self.select(link.channel).into_iter().collect();
        commands.extend(self.seek_message(link.channel, link.at, link.reply));
        commands
    }

    /// Bring the list of `channel`, shown already, to the message at `at`, or
    /// its thread to `reply`. The engine loads its segment first.
    pub(in crate::chrome) fn seek_message(
        &self,
        channel: Id<Channel>,
        at: MessageRef,
        reply: Option<Id<Message>>,
    ) -> Vec<LogicCommand> {
        self.linked.set(Some(Linked {
            link: MessageLink { channel, at, reply },
            marking: Marking::Marked,
            asked: ambre_bus::next_request(),
        }));
        vec![LogicCommand::Channel {
            channel_id: channel,
            command: MurmureCommand::SeekMessage {
                segment: at.segment,
                message: at.message,
            },
        }]
    }

    /// The row `region` rests on for the link the page followed.
    pub fn linked_row(&self, region: Region) -> Option<LinkedRow> {
        self.linked
            .get_untracked()?
            .row(region, self.pane.get_untracked())
    }

    /// The user pressed a list or a key: the mark of the link goes, and the
    /// read cursors move again (`MURMURE-985`).
    pub fn leave_link(&self) {
        if self.linked.get_untracked().is_some() {
            self.linked.set(None);
        }
    }

    /// Whether the page still waits for the message at `at` of `channel`.
    fn awaits(&self, channel: Id<Channel>, at: MessageRef) -> Option<Linked> {
        self.linked
            .get_untracked()
            .filter(|linked| linked.link.channel == channel && linked.link.at == at)
    }

    /// The message a link names is loaded. The thread of a reply opens
    /// (`MURMURE-984`).
    pub(super) fn link_reached(&self, channel: Id<Channel>, at: MessageRef) {
        let shown = self.pane.get_untracked().shown_channel() == Some(channel);
        if shown
            && self
                .awaits(channel, at)
                .is_some_and(|linked| linked.link.reply.is_some())
        {
            self.pane.set(MurmurePane::Thread { channel, root: at });
        }
    }

    /// The message a link names is older than the history, which starts at
    /// `start`: the list rests there (`MURMURE-414`).
    pub(super) fn link_starts_at(&self, channel: Id<Channel>, at: MessageRef, start: MessageRef) {
        if self.awaits(channel, at).is_some() {
            self.linked.set(Some(Linked {
                link: MessageLink {
                    channel,
                    at: start,
                    reply: None,
                },
                marking: Marking::Plain,
                asked: ambre_bus::next_request(),
            }));
        }
    }
}
