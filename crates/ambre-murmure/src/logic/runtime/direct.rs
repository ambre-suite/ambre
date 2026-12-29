// ambre-murmure/src/logic/runtime/direct.rs
// ============================================================================
// Murmure direct messages (the Murmure channels spec). A request names its
// members, and the relay answers with the direct message that holds exactly
// them, created or found. A direct message belongs to no space, so nothing
// here touches a catalogue. No key reaches this thread: the Sync worker wraps
// the channel key for each member.
// ============================================================================

use super::*;

use ambre_bus::{Request, RestCommand, Seq, SyncCommand};
use ambre_core::id::{Channel, Id, User};

use crate::message::{
    DirectMessageDraft, DirectMessageEvent, MurmureCommand, MurmureEvent, Notice,
};
use crate::{ChannelState, ChannelType};
use ambre_bus::{Authored, DirectMember, Instant, Role};

use super::channels::HeldCommand;
use super::removals::{LeaveLine, Leaving, Removal};

/// How long a leave of a direct message waits for the relay to hold its line,
/// a row of `ambre-spec-budgets.md section 8`.
const LEAVE_LINE_WAIT: ambre_core::TimeSpan<ambre_core::Ms> =
    ambre_core::TimeSpan::<ambre_core::Ms>::new(5_000);

/// A leave of a direct message that waits for its line to reach the relay.
#[derive(Debug)]
pub(crate) struct HeldLeave {
    /// The delta that carries the line, which the relay sends back.
    line: ambre_core::Payload<ambre_core::DeltaBytes>,
    /// When the user asked to leave.
    now: Instant<Authored>,
}

impl<D> Runtime<D> {
    /// Ask the relay for the direct message of this user and the draft's
    /// members. The channel it would create is built now, unnamed, and held
    /// until the relay answers.
    pub fn open_direct_message(&mut self, draft: DirectMessageDraft, now: Instant<Authored>) {
        let DirectMessageDraft {
            channel_id,
            members,
        } = draft;
        if self.direct.contains_key(&channel_id) {
            return;
        }
        if members.is_empty() {
            return self.direct_failed(channel_id, &"a direct message needs a member");
        }
        match ChannelState::create(channel_id, ChannelType::Direct, None, now) {
            Ok(channel) => {
                self.ask(SyncCommand::CreateDirectMessage {
                    channel_id,
                    meta: channel.meta_id(),
                    segment: channel.active_id(),
                    members,
                });
                self.direct.insert(channel_id, channel);
            }
            Err(error) => self.direct_failed(channel_id, &error),
        }
    }

    /// The relay answered a request with the direct message of its members.
    ///
    /// A new one is the channel built at the request: its content leaves as
    /// its first update. An existing one opens as any channel does, and the
    /// channel built at the request is dropped unsent. The request adds no
    /// member to it.
    pub fn direct_message_opened(&mut self, requested: Id<Channel>, channel_id: Id<Channel>) {
        let Some(channel) = self.direct.remove(&requested) else {
            return;
        };
        if channel_id == requested {
            self.hold_created(channel);
            self.emit(UiEvent::Channel {
                channel_id,
                event: MurmureEvent::Named { name: None },
            });
        } else {
            self.open_channel(channel_id);
        }
        self.emit(UiEvent::DirectMessage {
            requested,
            event: DirectMessageEvent::Opened { channel_id },
        });
    }

    /// The relay or this device refused a request, and the relay changed
    /// nothing. A cap of the relay is told apart from any other failure
    /// (`MURMURE-905`).
    pub(crate) fn direct_refused(&self, requested: Id<Channel>, failure: &ambre_bus::ApiFailure) {
        self.direct_ended(requested, failure, refusal_event(failure));
    }

    /// A request failed, and the relay changed nothing.
    pub(crate) fn direct_failed(&self, requested: Id<Channel>, cause: &dyn std::fmt::Debug) {
        self.direct_ended(requested, cause, DirectMessageEvent::Failed);
    }

    /// Logs why the request `requested` ended with no channel, and tells the view `event`. The
    /// two ends share it, so Main carries one log of them.
    fn direct_ended(
        &self,
        requested: Id<Channel>,
        cause: &dyn std::fmt::Debug,
        event: DirectMessageEvent,
    ) {
        tracing::warn!("Logic: direct message {requested}: {cause:?}");
        self.emit(UiEvent::DirectMessage { requested, event });
    }

    /// Leave the direct message `channel_id`, which is open. Nothing is dropped
    /// before the relay answers.
    ///
    /// The relay takes no write of a member who left, and the line and the
    /// leave travel on two connections. So the leave waits until the relay
    /// sends the line back, or until [`LEAVE_LINE_WAIT`] ends. A session that
    /// cannot write yet leaves without a line.
    pub(super) fn leave_direct(&mut self, channel_id: Id<Channel>, now: Instant<Authored>) {
        if self.leaving.contains_key(&channel_id) {
            return;
        }
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        if channel.channel_type() != Some(ChannelType::Direct) {
            tracing::warn!("Logic: leave of {channel_id} refused: no direct message");
            return;
        }
        let active = channel.active_id().document_id();
        let identified = channel.identified(active);
        let line = match self.my_user_id {
            Some(author) if self.murmure_writable(active, identified) => {
                self.write_leave(channel_id, author, now)
            }
            _ => None,
        };
        let (line, delta) = line.unzip();
        self.leaving.insert(channel_id, Leaving::Direct(line));
        match delta {
            Some(line) => {
                self.leaves_held.insert(channel_id, HeldLeave { line, now });
            }
            None => self.remove_from_channel(channel_id, Removal::Leave),
        }
    }

    /// The relay numbered `delta`. A leave that waited on it goes now.
    pub(super) fn line_held(&mut self, delta: &ambre_core::Payload<ambre_core::DeltaBytes>) {
        self.release_leaves(|held| held.line == *delta);
    }

    /// Let go of each leave whose line the relay never sent back in time.
    pub(super) fn release_late_leaves(&mut self, now: Instant<Authored>) {
        self.release_leaves(|held| now.since(held.now) >= LEAVE_LINE_WAIT);
    }

    /// Ask the relay for each held leave that is `due`. One whose channel left
    /// in the meantime asks for nothing.
    fn release_leaves(&mut self, due: impl Fn(&HeldLeave) -> bool) {
        let channels: Vec<Id<Channel>> = self
            .leaves_held
            .extract_if(|_, held| due(held))
            .map(|(channel_id, _)| channel_id)
            .collect();
        for channel_id in channels {
            if self.leaving.contains_key(&channel_id) && self.channels.contains_key(&channel_id) {
                self.remove_from_channel(channel_id, Removal::Leave);
            }
        }
    }

    /// Write that `author` leaves `channel_id`. Answers where, and the delta
    /// that carries it.
    fn write_leave(
        &mut self,
        channel_id: Id<Channel>,
        author: Id<User>,
        now: Instant<Authored>,
    ) -> Option<(LeaveLine, ambre_core::Payload<ambre_core::DeltaBytes>)> {
        let channel = self.channels.get_mut(&channel_id)?;
        let sent = match channel.announce(Notice::MemberLeft, author, now) {
            Ok(sent) => sent,
            Err(error) => {
                tracing::warn!("Logic: the line of a leave was not written: {error}");
                return None;
            }
        };
        let MurmureEvent::Messages { segment, messages } = &sent.event else {
            return None;
        };
        let line = messages.first().map(|message| LeaveLine {
            segment: *segment,
            message: message.id,
            now,
        });
        let line = line.map(|line| (line, sent.delta.clone()));
        self.ask(SyncCommand::SendUpdate {
            document_id: sent.segment.document_id(),
            payload: sent.delta,
            summary: Some(sent.summary),
        });
        self.emit(UiEvent::Channel {
            channel_id,
            event: sent.event,
        });
        line
    }

    /// The relay did not take this user out of `channel_id`. The line that
    /// said they left goes, and the view learns it.
    pub(super) fn leave_failed(
        &mut self,
        channel_id: Id<Channel>,
        line: Option<LeaveLine>,
        failure: &ambre_bus::ApiFailure,
    ) {
        tracing::warn!("Logic: leave of {channel_id} failed: {failure:?}");
        if let Some(LeaveLine {
            segment,
            message,
            now,
        }) = line
        {
            self.handle_channel_command(
                channel_id,
                MurmureCommand::DeleteMessage {
                    at: segment.into(),
                    message,
                    now,
                },
            );
        }
        self.emit(UiEvent::Channel {
            channel_id,
            event: MurmureEvent::LeaveFailed,
        });
    }

    /// An invite into a direct message of two announces the member who joins
    /// first (the Murmure channels spec). The notice leaves before the invite,
    /// on the same queue to Sync, so it is written before the invite applies.
    ///
    /// A direct message whose members are not listed yet announces too: a
    /// notice too many is harmless, a missing one is not. Returns `true` when
    /// the invite does not leave now. It waits for the active segment to be
    /// writable, or it is refused because the notice could not be written.
    pub fn announce_before_invite(&mut self, id: Seq<Request>, cmd: &RestCommand) -> bool {
        let RestCommand::InviteToDocument {
            document_id,
            invitee,
            now,
            ..
        } = cmd
        else {
            return false;
        };
        let Some(channel_id) = self.channel_of_meta(*document_id) else {
            return false;
        };
        let Some(channel) = self.channels.get(&channel_id) else {
            return false;
        };
        let of_two = self
            .channel_members
            .get(&channel_id)
            .is_none_or(|members| members.len() == 2);
        if channel.channel_type() != Some(ChannelType::Direct) || !of_two {
            return false;
        }
        let active = channel.active_id().document_id();
        if !self.murmure_writable(active, channel.identified(active)) {
            self.wait_for_session(active, HeldCommand::Invite(id, cmd.clone()));
            return true;
        }
        let announced = match (self.my_user_id, self.channels.get_mut(&channel_id)) {
            (Some(author), Some(channel)) => channel
                .announce(Notice::MemberAdded { member: *invitee }, author, *now)
                .map_err(|error| error.to_string()),
            _ => Err("no session".to_owned()),
        };
        match announced {
            Ok(sent) => {
                self.ask(SyncCommand::SendUpdate {
                    document_id: sent.segment.document_id(),
                    payload: sent.delta,
                    summary: Some(sent.summary),
                });
                self.emit(UiEvent::Channel {
                    channel_id,
                    event: sent.event,
                });
                false
            }
            Err(message) => {
                tracing::warn!("Logic: the notice of the new member failed: {message}");
                self.refuse_invite(id, ambre_core::LocalFailure::NoticeFailed);
                true
            }
        }
    }

    /// An invite asked from an open channel goes on its `meta`, as an editor,
    /// and takes the path of every invite, notice included. A member the
    /// channel already lists is refused: a second invite would wrap the key
    /// again, and announce a member who never left.
    pub fn invite_to_channel(
        &mut self,
        id: Seq<Request>,
        channel_id: Id<Channel>,
        invitee: DirectMember,
        now: Instant<Authored>,
    ) {
        let Some(meta) = self.channels.get(&channel_id).map(|c| c.meta_id()) else {
            return self.refuse_invite(id, ambre_core::LocalFailure::ChannelNotOpen);
        };
        let listed = self
            .channel_members
            .get(&channel_id)
            .is_some_and(|members| members.iter().any(|m| m.user_id == invitee.user_id));
        if listed {
            return self.refuse_invite(id, ambre_core::LocalFailure::AlreadyMember);
        }
        let cmd = RestCommand::InviteToDocument {
            document_id: meta.document_id(),
            invitee_email: None,
            invitee: invitee.user_id,
            role: Role::Editor,
            expect_exchange_pub_key: invitee.exchange_pub_key,
            now,
        };
        self.forward_invite(id, cmd);
    }

    /// Refuse an invite this thread did not let leave.
    pub(crate) fn refuse_invite(&self, id: Seq<Request>, cause: ambre_core::LocalFailure) {
        tracing::warn!("Logic: invite refused: {cause:?}");
        self.emit(UiEvent::ApiError {
            id: Some(id),
            request: ambre_bus::ApiRequest::InviteToDocument,
            failure: ambre_bus::ApiFailure::Local(cause),
        });
    }
}

/// The event a refused direct message request tells the view. A 409 is a
/// cap that frees once a row goes, and a 429 the cap of a day, which frees
/// on its own (`MURMURE-905`).
#[must_use]
pub fn refusal_event(failure: &ambre_bus::ApiFailure) -> DirectMessageEvent {
    match failure {
        ambre_bus::ApiFailure::Relay { status, .. } if status.get() == 409 => {
            DirectMessageEvent::Capped
        }
        ambre_bus::ApiFailure::Relay { status, .. } if status.get() == 429 => {
            DirectMessageEvent::Throttled
        }
        _ => DirectMessageEvent::Failed,
    }
}
