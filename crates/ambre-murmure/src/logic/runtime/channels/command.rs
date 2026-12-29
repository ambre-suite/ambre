//! The route of a channel command to the engine of its channel, and the
//! send a channel holds until its session lands.

use super::*;
use crate::message::{HeldReply, HeldSend, MessageAt, MurmureCommand, MurmureEvent};
use crate::message::{Mention, MentionTarget};
use crate::{ChannelState, MurmureError, Sample, Screened, ThreadTarget, members_only, screen};
use ambre_bus::ChannelActivity;
use ambre_bus::{Relay, Seq};
use ambre_bus::{RestCommand, SyncCommand};
use ambre_core::id::{Channel, Document, Id, Space, User};

impl<D> Runtime<D> {
    /// Whether an open or opening channel or space holds `document_id`.
    pub(super) fn holds_murmure(&self, document_id: Id<Document>) -> bool {
        let space = Id::<Space>::from_document(document_id);
        self.channels.values().any(|c| c.holds(document_id))
            || self
                .opening
                .values()
                .flatten()
                .any(|o| o.expects(document_id))
            || self.spaces.contains_key(&space)
            || self.space_opening.contains_key(&space)
    }

    /// The question an unconfirmed `@channel` past the threshold asks, with
    /// the send it holds. `None` lets the command run.
    fn held_send(&self, channel_id: Id<Channel>, command: &MurmureCommand) -> Option<MurmureEvent> {
        let (draft, attachments, reply) = match command {
            MurmureCommand::SendMessage {
                draft,
                attachments,
                confirmed: crate::message::Confirmation::Unconfirmed,
                ..
            } => (draft, attachments.clone(), None),
            MurmureCommand::Reply {
                root,
                draft,
                attachments,
                also_in_channel,
                confirmed: crate::message::Confirmation::Unconfirmed,
                ..
            } => {
                let reply = HeldReply {
                    root: *root,
                    also_in_channel: *also_in_channel,
                };
                (draft, attachments.clone(), Some(reply))
            }
            _ => return None,
        };
        let all = |mention: &Mention| mention.target == MentionTarget::Channel;
        if !draft.mentions.iter().any(all) {
            return None;
        }
        let members: Vec<Id<User>> = self
            .channel_members
            .get(&channel_id)?
            .iter()
            .map(|row| row.user_id)
            .collect();
        match screen(
            draft.clone(),
            Some(&members),
            crate::message::Confirmation::Unconfirmed,
        ) {
            Screened::Send(_) => None,
            Screened::Confirm { members, draft } => Some(MurmureEvent::ConfirmChannelMention {
                members,
                held: HeldSend {
                    draft,
                    attachments,
                    reply,
                },
            }),
        }
    }

    /// Run one command on an open channel, and emit what it produced
    /// (`BUS-027`).
    ///
    /// The delta leaves for the Sync worker under the document it names, with
    /// its activity summary (the Murmure messages spec). The event goes to the view.
    pub fn handle_channel_command(&mut self, channel_id: Id<Channel>, command: MurmureCommand) {
        // An `@channel` past the threshold is asked about before anything
        // moves, so a cancel leaves no thread created for it.
        if let Some(event) = self.held_send(channel_id, &command) {
            return self.emit(UiEvent::Channel { channel_id, event });
        }
        // What the cap refused besides new messages leaves ahead of the next
        // one (`MURMURE-868`).
        if let MurmureCommand::SendMessage { now, .. } = &command {
            self.replay_capped(channel_id, *now);
        }
        // A confirmed erasure may reach a channel the removal opened and
        // closed again: it runs the removal, which opens it (`MURMURE-738`).
        if let MurmureCommand::EraseUnproven { threads } = &command {
            return self.erase_unproven(channel_id, threads);
        }
        // A ring sounds on a page that may not hold its channel. The decline opens the
        // channel, and writes its end once it is open (the Murmure calls spec, the ring).
        // A leave writes a line first, so it needs its channel open too.
        if matches!(
            command,
            MurmureCommand::DeclineCall { .. } | MurmureCommand::Leave { .. }
        ) && !self.channels.contains_key(&channel_id)
        {
            self.held_for_open
                .entry(channel_id)
                .or_default()
                .push(command);
            return self.open_channel(channel_id);
        }
        // A join shows its channel before the open ends, and the composer takes a message
        // at once. The command waits for the open (`MURMURE-838`).
        if self.opening.contains_key(&channel_id) {
            self.held_for_open
                .entry(channel_id)
                .or_default()
                .push(command);
            return;
        }
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            tracing::warn!("Logic: command for channel {channel_id}, which is not open; dropped");
            return;
        };
        // A write before its document may be written waits: under any other
        // PeerID it would never travel (`AUTHOR-026`, `AUTHOR-029`).
        let target = match &command {
            MurmureCommand::SendMessage { .. } | MurmureCommand::PostCall { .. } => {
                Some(channel.active_id().document_id())
            }
            // The end writes in the segment that holds the call message, whose session the
            // write finds or refuses (the Murmure calls spec).
            MurmureCommand::EndCall { .. } => None,
            // A decline may reach a channel that opened for it. It waits on the identity of
            // the segment of the call message (the Murmure calls spec, the ring).
            MurmureCommand::DeclineCall { call, .. } => {
                channel.call_segment(*call).map(|segment| segment.document_id())
            }
            MurmureCommand::Name { .. }
            | MurmureCommand::Place { .. }
            | MurmureCommand::Pin { .. }
            | MurmureCommand::Unpin { .. } => Some(channel.meta_id().document_id()),
            // A reply changes in its thread, which the channel holds once
            // its root is on screen (the Murmure threads spec).
            MurmureCommand::React {
                at: MessageAt::Thread(root),
                ..
            }
            | MurmureCommand::Unreact {
                at: MessageAt::Thread(root),
                ..
            }
            | MurmureCommand::EditMessage {
                at: MessageAt::Thread(root),
                ..
            }
            | MurmureCommand::DeleteMessage {
                at: MessageAt::Thread(root),
                ..
            } => {
                let Some(thread) = channel.thread_id(*root) else {
                    tracing::warn!("Logic: change in the thread of {root}, not held; refused");
                    return;
                };
                Some(thread)
            }
            MurmureCommand::React {
                at: MessageAt::Segment(segment),
                ..
            }
            | MurmureCommand::Unreact {
                at: MessageAt::Segment(segment),
                ..
            } => Some(segment.document_id()),
            // A locked segment takes the change in its amendments document,
            // which may first have to arrive or to be created
            // (the Murmure messages spec).
            MurmureCommand::EditMessage {
                at: MessageAt::Segment(segment),
                now,
                ..
            }
            | MurmureCommand::DeleteMessage {
                at: MessageAt::Segment(segment),
                now,
                ..
            } => {
                let (segment, now) = (*segment, *now);
                let (id, ask) = match change_ask(channel, channel_id, segment, now) {
                    Ok(target) => target,
                    Err(error) => {
                        tracing::warn!("Logic: change on {segment} refused: {error}");
                        return;
                    }
                };
                if let Some(ask) = ask {
                    self.ask(ask);
                }
                Some(id)
            }
            // A reply writes in the thread of its root, which may first have
            // to arrive or to be created (the Murmure threads spec).
            MurmureCommand::Reply { root, now, .. } => {
                let (root, now) = (*root, *now);
                let meta = channel.meta_id();
                // A target is found only for a root a held segment holds.
                let segment = channel
                    .root_segment(root)
                    .unwrap_or_else(|| channel.active_id());
                let (id, ask) = match channel.reply_target(root, now) {
                    Ok(ThreadTarget::Write(id)) => (id, None),
                    Ok(ThreadTarget::Open(id)) => (
                        id,
                        Some(open_in_channel(meta, id)),
                    ),
                    Ok(ThreadTarget::Create(id)) => (
                        id,
                        Some(SyncCommand::CreateThread {
                            channel_id,
                            meta,
                            segment,
                            root,
                            thread: id,
                        }),
                    ),
                    // A locked root's amendments record its thread, so the
                    // reply waits for them first (the Murmure threads spec).
                    Err(MurmureError::NoAmendments(segment)) => {
                        match change_ask(channel, channel_id, segment, now) {
                            Ok(target) => target,
                            Err(error) => {
                                tracing::warn!("Logic: reply to {root} refused: {error}");
                                return;
                            }
                        }
                    }
                    Err(error) => {
                        tracing::warn!("Logic: reply to {root} refused: {error}");
                        return;
                    }
                };
                if let Some(ask) = ask {
                    self.ask(ask);
                }
                Some(id)
            }
            MurmureCommand::LoadOlder { .. }
            | MurmureCommand::SeekRoot { .. }
            | MurmureCommand::SeekMessage { .. }
            | MurmureCommand::ListPins
            | MurmureCommand::MarkRead
            | MurmureCommand::MarkUnread { .. }
            | MurmureCommand::MarkThreadRead { .. }
            | MurmureCommand::Tick { .. }
            | MurmureCommand::Typing { .. }
            | MurmureCommand::Retry { .. }
            | MurmureCommand::ListMembers { .. }
            | MurmureCommand::FetchFile { .. }
            | MurmureCommand::ShowPicture { .. }
            | MurmureCommand::EraseUnproven { .. }
            // A leave that cannot write its line leaves without it.
            | MurmureCommand::Leave { .. }
            // A file writes no document: its message does, once it sends.
            | MurmureCommand::UploadFile { .. } => None,
            // Murmure reads and writes no format yet, so neither half exists.
            MurmureCommand::Interop(interop) => match interop {
                ambre_bus::interop::InteropRequest::Import(never) => match *never {},
                ambre_bus::interop::InteropRequest::Export(never) => match *never {},
            },
        };
        if let Some(document_id) = target {
            let identified = self
                .channels
                .get(&channel_id)
                .is_some_and(|channel| channel.identified(document_id));
            if !self.murmure_writable(document_id, identified) {
                return self
                    .wait_for_session(document_id, HeldCommand::Channel(channel_id, command));
            }
        }
        let Some(channel) = self.channels.get_mut(&channel_id) else {
            return;
        };
        let meta_id = channel.meta_id();
        match command {
            MurmureCommand::PostCall { call, now } => {
                let Some(author) = self.my_user_id else {
                    tracing::warn!("Logic: a call message before the session; dropped");
                    return;
                };
                let posted = channel.post_call(call, author, now).map(Some);
                self.send_change(channel_id, posted);
                self.close_if_full(channel_id);
            }
            MurmureCommand::EndCall { call, now } => {
                let Some(user) = self.my_user_id else {
                    tracing::warn!("Logic: the end of a call before the session; dropped");
                    return;
                };
                let ended = channel.end_call(call, user, now);
                self.send_change(channel_id, ended);
            }
            MurmureCommand::DeclineCall { call, now } => {
                let Some(user) = self.my_user_id else {
                    tracing::warn!("Logic: a decline before the session; dropped");
                    return;
                };
                let declined = channel.decline_call(call, user, now);
                self.send_change(channel_id, declined);
            }
            MurmureCommand::SendMessage {
                draft,
                attachments,
                now,
                ..
            } => {
                // A mention of anyone outside the channel is no mark (the
                // Murmure mentions spec). The `@channel` question was asked
                // on the way in.
                let members: Option<Vec<Id<User>>> = self
                    .channel_members
                    .get(&channel_id)
                    .map(|rows| rows.iter().map(|row| row.user_id).collect());
                let draft = members_only(draft, members.as_deref());
                // The author is this session's user. Before `SessionReady`
                // there is none, and a message with no author is refused
                // rather than written under a placeholder (the Murmure schema).
                let Some(author) = self.my_user_id else {
                    tracing::warn!(
                        "Logic: message for channel {channel_id} before the session; dropped"
                    );
                    return;
                };
                match channel.send_attached(&draft, &attachments, author, now) {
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
                        self.close_if_full(channel_id);
                    }
                    Err(error) => {
                        tracing::warn!("Logic: send on channel {channel_id} refused: {error}");
                    }
                }
            }
            MurmureCommand::LoadOlder { segment } => {
                // Nothing to ask for when the segment is the oldest, or the
                // one before it is loaded or on its way.
                if let Some(older) = channel.request_older(segment) {
                    self.open_shown(channel_id, older.document_id());
                }
            }
            MurmureCommand::SeekRoot { thread } => {
                // The thread's header names the segment of its root. A
                // probe reads it, then the older segments load down to it.
                if let Some(probe) = channel.seek_root(thread) {
                    self.ask(open_in_channel(meta_id, probe));
                }
                self.advance_seek(channel_id);
            }
            MurmureCommand::SeekMessage { segment, message } => {
                channel.seek_message(segment, message);
                self.advance_seek(channel_id);
            }
            MurmureCommand::Pin {
                segment,
                message,
                now,
            } => self.pin_message(channel_id, segment, message, now),
            MurmureCommand::Unpin { message } => self.unpin_message(channel_id, message),
            MurmureCommand::ListPins => self.list_pins(channel_id),
            // A channel's files live under its meta, which outlives every
            // segment (the Murmure attachments spec). The answer reaches the
            // view under the request it named.
            MurmureCommand::UploadFile { id, data } => {
                let document_id = channel.meta_id().document_id();
                self.ask(SyncCommand::Rest {
                    id,
                    cmd: RestCommand::UploadMedia { document_id, data },
                });
            }
            MurmureCommand::ListMembers { id } => {
                let document_id = channel.meta_id().document_id();
                self.ask(SyncCommand::Rest {
                    id,
                    cmd: RestCommand::ListDocumentMembers { document_id },
                });
            }
            MurmureCommand::FetchFile { id, media_ref } => {
                let document_id = channel.meta_id().document_id();
                self.ask(SyncCommand::Rest {
                    id,
                    cmd: RestCommand::DownloadMedia {
                        document_id,
                        content_hash: media_ref,
                    },
                });
            }
            // The image of a preview decodes on the Logic thread, off the
            // render thread (`ambre-spec-murmure-attachments.md`).
            MurmureCommand::ShowPicture { media_ref } => {
                let document_id = channel.meta_id().document_id();
                self.owe(Effect::Preview {
                    channel_id,
                    document_id,
                    media_ref,
                });
            }
            // Run before the channel is looked up, above.
            MurmureCommand::EraseUnproven { .. } => {}
            MurmureCommand::Retry { segment } => {
                // Sync walks the key chain again at each open, so a new open
                // serves a missing key and damaged bytes alike (the Murmure
                // engine spec).
                if let Some(segment) = channel.retry(segment) {
                    self.open_shown(channel_id, segment.document_id());
                } else if channel.lacks_closing(segment) {
                    // The closing segment has no place to load into: the
                    // channel opens anew, from its local copies.
                    self.close_channel(channel_id);
                    self.open_channel(channel_id);
                }
            }
            MurmureCommand::MarkRead => {
                // The latest message is on screen: every segment before it is
                // read too, loaded or not (the Murmure unread spec). A relay record, so
                // a viewer moves its cursor as a writer does.
                let live = [Some(channel.active_id()), channel.closing_id()]
                    .into_iter()
                    .flatten()
                    .collect();
                let finals = channel.final_segments();
                // The relay moves each cursor to its document's last number.
                // This client knows the last it was delivered, so its count
                // runs over until the next answer, never under.
                for segment in channel.held_segments() {
                    let document_id = segment.document_id();
                    self.read_cursors.insert(
                        document_id,
                        ReadCursor {
                            read: channel.delivered(document_id),
                            active: ambre_bus::Activity::Quiet,
                        },
                    );
                }
                for segment in &finals {
                    let cursor =
                        self.read_cursors
                            .entry(segment.document_id())
                            .or_insert(ReadCursor {
                                read: Seq::<Relay>::ZERO,
                                active: ambre_bus::Activity::Quiet,
                            });
                    cursor.active = ambre_bus::Activity::Quiet;
                }
                self.ask(SyncCommand::MarkRead { live, finals });
                let counted = self.counted(channel_id);
                let known = counted.map(|mark| mark.unread);
                let mark = counted.unwrap_or(ChannelActivity {
                    channel_id,
                    active: ambre_bus::Activity::Quiet,
                    unread: None,
                    mentions: None,
                });
                self.emit(UiEvent::ChannelActivity {
                    channels: vec![mark],
                });
                if let Some(unread) = known {
                    self.emit_counted_first_unread(channel_id, unread);
                }
            }
            MurmureCommand::Leave { now } => self.leave_direct(channel_id, now),
            MurmureCommand::Place { placing } => self.place_private(channel_id, &placing),
            MurmureCommand::Name { name } => {
                // Trimmed once, so the sealed name is the name `meta` holds.
                let name = name
                    .as_ref()
                    .map(ambre_core::trimmed_name)
                    .filter(|n| !ambre_core::name_is_empty(n));
                match channel.name_direct(name.as_ref()) {
                    Ok(named) => {
                        self.ask(SyncCommand::SendUpdate {
                            document_id: named.meta.document_id(),
                            payload: named.delta,
                            summary: None,
                        });
                        // Sealed beside meta too, so the name shows before the
                        // channel opens (the Murmure layout spec).
                        self.note_sealed(channel_id, &name, None);
                        self.ask(SyncCommand::NameChannel {
                            meta: named.meta,
                            name,
                            category: None,
                        });
                        self.emit(UiEvent::Channel {
                            channel_id,
                            event: named.event,
                        });
                    }
                    Err(error) => {
                        tracing::warn!("Logic: name of channel {channel_id} refused: {error}");
                        self.emit(UiEvent::ApiError {
                            id: None,
                            request: ambre_bus::ApiRequest::NameChannel,
                            failure: ambre_bus::ApiFailure::Local(
                                ambre_core::LocalFailure::NameRefused,
                            ),
                        });
                    }
                }
            }
            MurmureCommand::MarkUnread { segment, message } => {
                self.mark_unread(channel_id, segment, message);
            }
            MurmureCommand::MarkThreadRead { thread } => {
                // The view shows the thread, so the channel holds it. The
                // cursor takes what this client was delivered, as a live
                // segment's does: the count runs over, never under.
                if !channel.held_threads().contains(&thread) {
                    tracing::warn!("Logic: thread {thread} not held; its cursor stays");
                    return;
                }
                let read = channel.delivered(thread);
                self.read_cursors.insert(
                    thread,
                    ReadCursor {
                        read,
                        active: ambre_bus::Activity::Quiet,
                    },
                );
                self.ask(SyncCommand::MarkThreadRead { thread });
                self.emit_count(channel_id);
            }
            MurmureCommand::React {
                at,
                message,
                emoji,
                now,
            } => {
                let Some(user) = self.my_user_id else {
                    tracing::warn!("Logic: reaction on {channel_id} before the session; dropped");
                    return;
                };
                let reacted = channel.react(at, message, &emoji, user, now);
                self.send_change(channel_id, reacted);
            }
            MurmureCommand::Unreact { at, message, emoji } => {
                let Some(user) = self.my_user_id else {
                    tracing::warn!("Logic: reaction on {channel_id} before the session; dropped");
                    return;
                };
                let removed = channel.unreact(at, message, &emoji, user);
                self.send_change(channel_id, removed);
            }
            MurmureCommand::EditMessage {
                at,
                message,
                draft,
                now,
            } => {
                let Some(user) = self.my_user_id else {
                    tracing::warn!("Logic: edit on {channel_id} before the session; dropped");
                    return;
                };
                // A mention of anyone outside the channel is no mark. An edit
                // notifies no one, so an `@channel` asks for nothing.
                let members: Option<Vec<Id<User>>> = self
                    .channel_members
                    .get(&channel_id)
                    .map(|rows| rows.iter().map(|row| row.user_id).collect());
                let draft = members_only(draft, members.as_deref());
                let edited = channel.edit(at, message, &draft, user);
                let copy = match (&edited, at) {
                    (Ok(Some(_)), MessageAt::Thread(root)) => channel.copy_of(root, message),
                    _ => None,
                };
                self.send_change(channel_id, edited);
                // The copy of a reply takes its edit, through the path of a
                // message of its segment (the Murmure threads spec).
                if let Some((segment, copy)) = copy {
                    self.handle_channel_command(
                        channel_id,
                        MurmureCommand::EditMessage {
                            at: segment.into(),
                            message: copy,
                            draft,
                            now,
                        },
                    );
                }
            }
            MurmureCommand::DeleteMessage { at, message, now } => {
                let Some(user) = self.my_user_id else {
                    tracing::warn!("Logic: delete on {channel_id} before the session; dropped");
                    return;
                };
                // The files the message or the reply alone carried, read
                // before the delete takes them off it (`MURMURE-240`,
                // `MURMURE-859`).
                let files = channel.erasable(at, message, user);
                let meta = channel.meta_id().document_id();
                let deleted = channel.delete(at, message, user);
                if deleted.is_ok() {
                    self.erase_files(meta, files);
                }
                let Some(channel) = self.channels.get_mut(&channel_id) else {
                    return;
                };
                // A deleted reply leaves the count of its root (the Murmure
                // threads spec), and its copy goes with it.
                let (head, copy) = match (&deleted, at) {
                    (Ok(_), MessageAt::Thread(root)) => {
                        (channel.root_view(root), channel.copy_of(root, message))
                    }
                    _ => (None, None),
                };
                self.send_change(channel_id, deleted.map(Some));
                if let Some(event) = head {
                    self.emit(UiEvent::Channel { channel_id, event });
                }
                if let Some((segment, copy)) = copy {
                    self.handle_channel_command(
                        channel_id,
                        MurmureCommand::DeleteMessage {
                            at: segment.into(),
                            message: copy,
                            now,
                        },
                    );
                }
            }
            MurmureCommand::Reply {
                root,
                draft,
                attachments,
                also_in_channel,
                now,
                ..
            } => {
                // A reply is screened as a message is: a copy to the channel
                // notifies it as one (the Murmure threads spec).
                let members: Option<Vec<Id<User>>> = self
                    .channel_members
                    .get(&channel_id)
                    .map(|rows| rows.iter().map(|row| row.user_id).collect());
                let draft = members_only(draft, members.as_deref());
                let Some(author) = self.my_user_id else {
                    tracing::warn!("Logic: reply on {channel_id} before the session; dropped");
                    return;
                };
                match channel.reply_attached(
                    root,
                    &draft,
                    &attachments,
                    author,
                    now,
                    also_in_channel,
                ) {
                    Ok(replied) => self.send_reply(channel_id, replied),
                    Err(error) => {
                        tracing::warn!("Logic: reply on channel {channel_id} refused: {error}");
                    }
                }
            }
            MurmureCommand::Tick { now } => {
                let meta = channel.meta_id().document_id();
                // A successor that failed to open is fetched again past its
                // delay (the Murmure segments spec).
                if let Some(successor) = channel.successor_to_retry(now) {
                    self.ask(open_in_channel(meta_id, successor.document_id()));
                }
                self.move_locked(channel_id);
                self.release_late_leaves(now);
                self.drive_finalization(channel_id, now);
                self.drive_fold(channel_id, now);
                // A close a rotation owes waits for no send (the Murmure
                // channels spec).
                if self
                    .channels
                    .get(&channel_id)
                    .is_some_and(ChannelState::owes_rotation_close)
                {
                    self.close_if_full(channel_id);
                }
                let watchers = self.channel_watchers.entry(channel_id).or_default();
                let changed = watchers.tick(now);
                if watchers.owes_watching(now) {
                    self.send_sample(meta, Sample::Watching);
                }
                if changed {
                    self.show_watchers(channel_id);
                }
                self.replay_owed(channel_id, now);
                // The sidebar counts the live call of each held channel. So the tick of the
                // shown one asks for them all, each at its own interval (the Murmure calls
                // spec).
                self.ask_call_rosters(channel_id, now);
                let held: Vec<Id<Channel>> = self
                    .channels
                    .keys()
                    .copied()
                    .filter(|held| *held != channel_id)
                    .collect();
                for held in held {
                    self.ask_call_rosters(held, now);
                }
                for unheld in self.unheld_call_channels() {
                    self.ask_call_rosters(unheld, now);
                }
            }
            MurmureCommand::Typing { now, thread } => {
                let meta = channel.meta_id().document_id();
                if self
                    .channel_watchers
                    .entry(channel_id)
                    .or_default()
                    .owes_typing(now, thread)
                {
                    self.send_sample(meta, Sample::typing(thread));
                }
            }
        }
    }
}
