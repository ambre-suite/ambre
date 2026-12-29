use super::*;
use ambre_bus::DirectMember;
use ambre_murmure::message::{MurmureCommand, Notice};

const NOW: Instant<Authored> = Instant::<Authored>::new(1_700_000_000_000);

fn harness() -> (LogicState, Receiver<UiEvent>, Receiver<SyncCommand>) {
    let (to_ui, ui_rx) = test_link();
    let (to_sync, sync_rx) = test_link();
    let (to_persist, persist_rx) = test_link();
    std::mem::forget(persist_rx);
    (LogicState::new(to_ui, to_sync, to_persist), ui_rx, sync_rx)
}

fn drain<T>(rx: &Receiver<T>) -> Vec<T> {
    std::iter::from_fn(|| rx.try_recv().ok()).collect()
}

fn bob() -> DirectMember {
    DirectMember {
        user_id: Id::<User>::mint(),
        exchange_pub_key: FixedBytes::from_array([9; 32]),
    }
}

/// Ask for a direct message with `members`, and answer the ids the Sync
/// worker was asked to create under.
fn request(
    state: &mut LogicState,
    sync_rx: &Receiver<SyncCommand>,
    members: Vec<DirectMember>,
) -> (Id<Channel>, Id<Meta>, Id<Segment>) {
    let channel_id = Id::<Channel>::mint();
    state.handle_logic_command(LogicCommand::OpenDirectMessage {
        draft: DirectMessageDraft {
            channel_id,
            members: members.clone(),
        },
        now: NOW,
    });
    let sent = drain(sync_rx);
    let [
        SyncCommand::CreateDirectMessage {
            channel_id: asked,
            meta,
            segment,
            members: carried,
        },
    ] = sent.as_slice()
    else {
        panic!("one creation request: {sent:?}");
    };
    assert_eq!((*asked, carried), (channel_id, &members));
    (channel_id, *meta, *segment)
}

/// The relay created the direct message: the channel built at the
/// request is held, unnamed, and its two documents leave whole.
#[test]
fn a_created_direct_message_is_held_and_sent_whole() {
    let (mut state, ui_rx, sync_rx) = harness();
    let (channel_id, meta, segment) = request(&mut state, &sync_rx, vec![bob()]);

    state.handle_logic_event(LogicEvent::DirectMessageOpened {
        requested: channel_id,
        channel_id,
    });
    let opened: Vec<Id<Document>> = drain(&sync_rx)
        .into_iter()
        .filter_map(|c| match c {
            SyncCommand::OpenDocument { document_id, .. } => Some(document_id),
            _ => None,
        })
        .collect();
    assert_eq!(opened, [meta.document_id(), segment.document_id()]);
    let channel = &state.rt().channels()[&channel_id];
    assert_eq!(channel.channel_type(), Some(ChannelType::Direct));
    assert_eq!(channel.name(), None, "nothing composed is stored");
    assert!(drain(&ui_rx).iter().any(|e| matches!(
        e,
        UiEvent::DirectMessage {
            requested,
            event: DirectMessageEvent::Opened { channel_id: id },
        } if *requested == channel_id && *id == channel_id
    )));

    // Each document leaves once its identity landed and the Sync worker
    // holds it: whole, and written under its own PeerID alone.
    for document_id in [meta.document_id(), segment.document_id()] {
        let peer = state.grant_identity(document_id);
        assert!(drain(&sync_rx).is_empty(), "nothing leaves before ready");
        state.handle_logic_event(LogicEvent::DocumentReady {
            document_id,
            role: ambre_bus::Role::Owner,
        });
        let sent = drain(&sync_rx);
        let [
            SyncCommand::SendUpdate {
                document_id: up,
                payload,
                summary: None,
            },
        ] = sent.as_slice()
        else {
            panic!("one whole upload, got {sent:?}");
        };
        assert_eq!(*up, document_id);
        assert!(
            crate::sent_by(payload.as_bytes(), peer),
            "only {peer:#x} wrote it"
        );
    }
}

/// The relay held a direct message of these members already: it opens,
/// and the channel built at the request is dropped with nothing sent.
#[test]
fn an_existing_direct_message_opens_in_place_of_the_new_one() {
    let (mut state, ui_rx, sync_rx) = harness();
    let (requested, meta, _) = request(&mut state, &sync_rx, vec![bob()]);
    let existing = Id::<Channel>::mint();

    state.handle_logic_event(LogicEvent::DirectMessageOpened {
        requested,
        channel_id: existing,
    });
    let sent = drain(&sync_rx);
    assert!(matches!(
        sent.as_slice(),
        [SyncCommand::OpenChannel { channel_id, listed_in: None, .. }] if *channel_id == existing
    ));
    assert!(!state.rt().channels().contains_key(&requested));
    assert!(!state.rt().unsent().contains_key(&meta.document_id()));
    assert!(drain(&ui_rx).iter().any(|e| matches!(
        e,
        UiEvent::DirectMessage {
            event: DirectMessageEvent::Opened { channel_id },
            ..
        } if *channel_id == existing
    )));
}

/// A refused request tells the view, and holds nothing.
#[test]
fn a_refused_request_holds_nothing() {
    let (mut state, ui_rx, sync_rx) = harness();
    let (requested, _, _) = request(&mut state, &sync_rx, vec![bob()]);

    state.handle_logic_event(LogicEvent::ChannelRequestFailed {
        channel_id: requested,
        failure: ambre_bus::ApiFailure::NoAnswer,
    });
    assert!(state.rt().direct_requests().is_empty());
    assert!(!state.rt().channels().contains_key(&requested));
    assert!(drain(&ui_rx).iter().any(|e| matches!(
        e,
        UiEvent::DirectMessage {
            event: DirectMessageEvent::Failed,
            ..
        }
    )));
}

/// A request the relay refused past a cap tells the view
/// which cap. A 409 names the channels or requests of an account. A 429
/// names the creations of a day. Neither holds anything.
#[test]
fn a_request_past_a_cap_tells_which_cap() {
    for (status, told) in [
        (409, DirectMessageEvent::Capped),
        (429, DirectMessageEvent::Throttled),
    ] {
        let (mut state, ui_rx, sync_rx) = harness();
        let (requested, _, _) = request(&mut state, &sync_rx, vec![bob()]);
        state.handle_logic_event(LogicEvent::ChannelRequestFailed {
            channel_id: requested,
            failure: ambre_bus::ApiFailure::Relay {
                status: ambre_bus::HttpStatus::new(status),
                code: None,
            },
        });
        assert!(state.rt().direct_requests().is_empty());
        assert!(
            drain(&ui_rx).iter().any(|e| matches!(
                e,
                UiEvent::DirectMessage { event, .. } if *event == told
            )),
            "{status}"
        );
    }
}

/// A direct message the relay created, with `listed` members, and this
/// user signed in. Its documents have no identity yet.
fn created_with(
    state: &mut LogicState,
    sync_rx: &Receiver<SyncCommand>,
    listed: usize,
) -> (Id<Channel>, Id<Meta>, Id<Segment>) {
    let (channel_id, meta, segment) = request(state, sync_rx, vec![bob()]);
    state.handle_logic_event(LogicEvent::DirectMessageOpened {
        requested: channel_id,
        channel_id,
    });
    state.set_user(Id::<User>::mint());
    let member = |_| ambre_bus::MemberInfo {
        user_id: Id::<User>::mint(),
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("M").unwrap(),
        email: ambre_core::Email::from("m@test.local"),
        role: ambre_bus::Role::Editor,
        standing: ambre_bus::MemberStanding::Verified,
        consent: ambre_bus::Consent::Accepted,
        avatar: None,
    };
    state
        .rt_mut()
        .plant_members(channel_id, (0..listed).map(member).collect());
    drain(sync_rx);
    (channel_id, meta, segment)
}

fn invite(document_id: Id<Document>, invitee: Id<User>) -> RestCommand {
    RestCommand::InviteToDocument {
        document_id,
        invitee_email: Some(ambre_core::Email::from("carol@test.local")),
        invitee,
        role: ambre_bus::Role::Editor,
        expect_exchange_pub_key: FixedBytes::from_array([3; 32]),
        now: NOW,
    }
}

/// Ready `document_id` under a fresh identity, as Sync would.
fn ready(state: &mut LogicState, document_id: Id<Document>) {
    state.grant_identity(document_id);
    state.handle_logic_event(LogicEvent::DocumentReady {
        document_id,
        role: ambre_bus::Role::Editor,
    });
}

/// An invite into a direct message of two waits for its active segment,
/// then leaves behind the notice that names the member who joins.
#[test]
fn an_invite_into_a_direct_message_of_two_leaves_behind_its_notice() {
    let (mut state, ui_rx, sync_rx) = harness();
    let (channel_id, meta, segment) = created_with(&mut state, &sync_rx, 2);
    let (id, carol) = (ambre_bus::next_request(), Id::<User>::mint());

    state.handle_logic_command(LogicCommand::Rest {
        id,
        cmd: invite(meta.document_id(), carol),
    });
    assert!(
        drain(&sync_rx).is_empty(),
        "the invite waits for its notice"
    );

    ready(&mut state, segment.document_id());
    let sent = drain(&sync_rx);
    let notice = sent.iter().position(|c| {
        matches!(c, SyncCommand::SendUpdate { document_id, summary: Some(_), .. }
            if *document_id == segment.document_id())
    });
    let invited = sent.iter().position(|c| {
        matches!(c, SyncCommand::Rest { id: sent, cmd: RestCommand::InviteToDocument { .. } }
            if *sent == id)
    });
    assert!(
        matches!((notice, invited), (Some(n), Some(i)) if n < i),
        "the notice, then the invite: {sent:?}"
    );
    let shown = drain(&ui_rx).into_iter().any(|e| match e {
        UiEvent::Channel {
            channel_id: on,
            event: MurmureEvent::Messages { messages, .. },
        } => on == channel_id && messages[0].notice == Some(Notice::MemberAdded { member: carol }),
        _ => false,
    });
    assert!(shown, "the view draws the notice");
}

/// A direct message of three, or a channel of no direct message, takes
/// the invite with no notice.
#[test]
fn an_invite_into_a_larger_direct_message_writes_no_notice() {
    let (mut state, _ui_rx, sync_rx) = harness();
    let (_, meta, segment) = created_with(&mut state, &sync_rx, 3);
    ready(&mut state, segment.document_id());
    drain(&sync_rx);

    let id = ambre_bus::next_request();
    state.handle_logic_command(LogicCommand::Rest {
        id,
        cmd: invite(meta.document_id(), Id::<User>::mint()),
    });
    assert!(matches!(
        drain(&sync_rx).as_slice(),
        [SyncCommand::Rest { id: sent, cmd: RestCommand::InviteToDocument { .. } }] if *sent == id
    ));
}

/// An invite held for its notice is refused when the session of the
/// segment ends, and never leaves.
#[test]
fn an_invite_whose_notice_cannot_be_written_is_refused() {
    let (mut state, ui_rx, sync_rx) = harness();
    let (_, meta, segment) = created_with(&mut state, &sync_rx, 2);
    let id = ambre_bus::next_request();
    state.handle_logic_command(LogicCommand::Rest {
        id,
        cmd: invite(meta.document_id(), Id::<User>::mint()),
    });
    state.route(|m| m.forget_murmure_session(segment.document_id()));

    assert!(drain(&sync_rx).is_empty(), "no invite leaves");
    assert!(drain(&ui_rx).iter().any(|e| matches!(
        e,
        UiEvent::ApiError { id: Some(refused), failure: ambre_bus::ApiFailure::Local(ambre_core::LocalFailure::ChannelNotOpen), .. } if *refused == id
    )));
}

/// An invite asked from the open channel leaves on its `meta`, by id, as
/// an editor, with the key the user confirmed. A direct message of two
/// writes its notice first.
#[test]
fn an_invite_from_the_channel_leaves_on_its_meta_after_its_notice() {
    let (mut state, _ui_rx, sync_rx) = harness();
    let (channel_id, meta, segment) = created_with(&mut state, &sync_rx, 2);
    ready(&mut state, segment.document_id());
    drain(&sync_rx);
    let (id, carol) = (ambre_bus::next_request(), bob());

    state.handle_logic_command(LogicCommand::InviteToChannel {
        id,
        channel_id,
        invitee: carol.clone(),
        now: NOW,
    });
    let sent = drain(&sync_rx);
    let notice = sent.iter().position(|c| {
        matches!(
            c,
            SyncCommand::SendUpdate {
                summary: Some(_),
                ..
            }
        )
    });
    let invited = sent.iter().position(|c| {
        matches!(c, SyncCommand::Rest {
            id: sent,
            cmd: RestCommand::InviteToDocument {
                document_id,
                invitee_email: None,
                invitee,
                role: ambre_bus::Role::Editor,
                expect_exchange_pub_key,
                now,
            },
        } if *sent == id
            && *now == NOW
            && *document_id == meta.document_id()
            && *invitee == carol.user_id
            && *expect_exchange_pub_key == carol.exchange_pub_key)
    });
    assert!(
        matches!((notice, invited), (Some(n), Some(i)) if n < i),
        "the notice, then the invite on meta: {sent:?}"
    );
}

/// A member the channel lists, or a channel not open, is refused, and
/// nothing leaves.
#[test]
fn an_invite_of_a_listed_member_is_refused_and_nothing_leaves() {
    let (mut state, ui_rx, sync_rx) = harness();
    let (channel_id, _, segment) = created_with(&mut state, &sync_rx, 2);
    ready(&mut state, segment.document_id());
    drain(&sync_rx);
    drain(&ui_rx);
    let listed = state
        .rt()
        .channel_members(channel_id)
        .expect("listed members")[0]
        .user_id;
    let (first, second) = (ambre_bus::next_request(), ambre_bus::next_request());

    let member = DirectMember {
        user_id: listed,
        exchange_pub_key: FixedBytes::from_array([9; 32]),
    };
    state.handle_logic_command(LogicCommand::InviteToChannel {
        id: first,
        channel_id,
        invitee: member,
        now: NOW,
    });
    state.handle_logic_command(LogicCommand::InviteToChannel {
        id: second,
        channel_id: Id::<Channel>::mint(),
        invitee: bob(),
        now: NOW,
    });

    assert!(drain(&sync_rx).is_empty(), "no notice and no invite leave");
    let refused: Vec<_> = drain(&ui_rx)
        .into_iter()
        .filter_map(|e| match e {
            UiEvent::ApiError {
                id: Some(id),
                failure: ambre_bus::ApiFailure::Local(_),
                ..
            } => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(refused, [first, second]);
}

/// A name leaves as a delta on `meta`, and the view gets it. Clearing it
/// leaves the view with no name. Each name is also sealed beside meta, so
/// it shows before the channel opens (the Murmure layout spec).
#[test]
fn a_name_leaves_on_meta_and_reaches_the_view() {
    let (mut state, ui_rx, sync_rx) = harness();
    let (channel_id, meta, _) = request(&mut state, &sync_rx, vec![bob()]);
    state.handle_logic_event(LogicEvent::DirectMessageOpened {
        requested: channel_id,
        channel_id,
    });
    state.grant_identity(meta.document_id());
    state.handle_logic_event(LogicEvent::DocumentReady {
        document_id: meta.document_id(),
        role: ambre_bus::Role::Owner,
    });
    drain(&sync_rx);
    drain(&ui_rx);

    // The name is trimmed once: the sealed one is the one `meta` holds.
    for (name, shown) in [
        (Some("trip"), Some("trip")),
        (Some("  trip "), Some("trip")),
        (None, None),
    ] {
        state.handle_logic_command(LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::Name {
                name: name.map(|n| ambre_core::Validated::<ambre_core::Name>::parse(n).unwrap()),
            },
        });
        assert!(matches!(
            drain(&sync_rx).as_slice(),
            [
                SyncCommand::SendUpdate { document_id, summary: None, .. },
                SyncCommand::NameChannel { meta: sealed, name: sealed_name, category: None },
            ] if *document_id == meta.document_id() && *sealed == meta
                && sealed_name.as_ref().map(ambre_core::Validated::as_str) == shown
        ));
        assert!(matches!(
            drain(&ui_rx).as_slice(),
            [UiEvent::Channel {
                channel_id: id,
                event: MurmureEvent::Named { name },
            }] if *id == channel_id && name.as_ref().map(ambre_core::Validated::as_str) == shown
        ));
    }
}

/// The line that says someone left, among the events of the view.
fn left_line(events: &[UiEvent], on: Id<Channel>) -> Option<Id<ambre_core::id::Message>> {
    events.iter().find_map(|e| match e {
        UiEvent::Channel {
            channel_id,
            event: MurmureEvent::Messages { messages, .. },
        } if *channel_id == on => messages
            .iter()
            .find(|m| m.notice == Some(Notice::MemberLeft))
            .map(|m| m.id),
        _ => None,
    })
}

fn leave(state: &mut LogicState, channel_id: Id<Channel>) {
    state.handle_logic_command(LogicCommand::Channel {
        channel_id,
        command: MurmureCommand::Leave { now: NOW },
    });
}

/// Who leaves a direct message says so in it before the leave goes, since the
/// relay takes no write of a member who left. The leave waits until the relay
/// sends the line back. The channel goes once the relay answers. A second
/// press asks nothing more.
#[test]
fn a_leave_of_a_direct_message_writes_its_line_first() {
    let (mut state, ui_rx, sync_rx) = harness();
    let (channel_id, _, segment) = created_with(&mut state, &sync_rx, 2);
    ready(&mut state, segment.document_id());
    drain(&sync_rx);
    drain(&ui_rx);

    leave(&mut state, channel_id);
    leave(&mut state, channel_id);
    let sent = drain(&sync_rx);
    let [SyncCommand::SendUpdate { payload, .. }] = sent.as_slice() else {
        panic!("the line alone: {sent:?}");
    };
    line_comes_back(&mut state, channel_id, segment, payload.clone());
    let sent = drain(&sync_rx);
    assert!(
        matches!(
            sent.as_slice(),
            [SyncCommand::LeaveChannel { channel_id: id, .. }] if *id == channel_id
        ),
        "one leave, once the relay holds the line: {sent:?}"
    );
    assert!(left_line(&drain(&ui_rx), channel_id).is_some());
    assert!(state.rt().channels().contains_key(&channel_id));

    state.handle_logic_event(LogicEvent::ChannelLeft { channel_id });
    assert!(!state.rt().channels().contains_key(&channel_id));
    assert!(matches!(
        drain(&ui_rx).as_slice(),
        [UiEvent::Channel { channel_id: id, event: MurmureEvent::Left }] if *id == channel_id
    ));
}

/// The relay sends the line of a leave back to the session that wrote it.
fn line_comes_back(
    state: &mut LogicState,
    channel_id: Id<Channel>,
    segment: Id<Segment>,
    payload: ambre_core::Payload<ambre_core::DeltaBytes>,
) {
    let document_id = segment.document_id();
    let peer = state.rt().channels()[&channel_id]
        .peer(document_id)
        .expect("a session");
    state.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id,
        delta: ambre_bus::SignedDelta {
            seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
            payload,
            nonce: ambre_core::FixedBytes::from_array([0; 16]),
            peer,
            user: Some(crate::test_support::test_entry(peer).user),
            summary: None,
        },
    });
}

/// A line the relay never sends back holds a leave for five seconds, and no
/// longer. The leave then goes alone, once.
#[test]
fn a_leave_whose_line_is_lost_still_goes() {
    let (mut state, _ui_rx, sync_rx) = harness();
    let (channel_id, _, segment) = created_with(&mut state, &sync_rx, 2);
    ready(&mut state, segment.document_id());
    drain(&sync_rx);
    leave(&mut state, channel_id);
    let leaves = |sync_rx: &_| {
        drain(sync_rx)
            .iter()
            .filter(|c| matches!(c, SyncCommand::LeaveChannel { .. }))
            .count()
    };
    for (after, asked) in [(4_999, 0), (5_000, 1), (6_000, 0)] {
        state.handle_logic_command(LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::Tick {
                now: Instant::<Authored>::new(NOW.get() + after),
            },
        });
        assert_eq!(leaves(&sync_rx), asked, "{after} ms after the press");
    }
}

/// A leave the relay did not make takes its line back: the user is still in
/// the direct message, and can leave again.
#[test]
fn a_leave_that_fails_takes_its_line_back() {
    let (mut state, ui_rx, sync_rx) = harness();
    let (channel_id, _, segment) = created_with(&mut state, &sync_rx, 2);
    ready(&mut state, segment.document_id());
    drain(&ui_rx);
    leave(&mut state, channel_id);
    let line = left_line(&drain(&ui_rx), channel_id).expect("the line");
    drain(&sync_rx);

    state.handle_logic_event(LogicEvent::ChannelRequestFailed {
        channel_id,
        failure: ambre_bus::ApiFailure::Local(ambre_core::LocalFailure::ChannelNotOpen),
    });
    assert!(state.rt().channels().contains_key(&channel_id));
    let shown = drain(&ui_rx);
    assert!(shown.iter().any(|e| matches!(
        e,
        UiEvent::Channel {
            event: MurmureEvent::LeaveFailed,
            ..
        }
    )));
    assert!(
        format!("{shown:?}").contains(&format!("{line:?}")),
        "the view hears of the line again: {shown:?}"
    );
    assert!(matches!(
        drain(&sync_rx).as_slice(),
        [SyncCommand::SendUpdate { document_id, .. }] if *document_id == segment.document_id()
    ));

    leave(&mut state, channel_id);
    let sent = drain(&sync_rx);
    let [SyncCommand::SendUpdate { payload, .. }] = sent.as_slice() else {
        panic!("a new line: {sent:?}");
    };
    line_comes_back(&mut state, channel_id, segment, payload.clone());
    assert!(matches!(
        drain(&sync_rx).as_slice(),
        [SyncCommand::LeaveChannel { .. }]
    ));
}
