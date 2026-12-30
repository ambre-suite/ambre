use super::*;

/// The segments of a channel, each with the last number the activity
/// answer gave, if any.
type Segments = Vec<(Id<Document>, Option<Seq<Relay>>)>;
use ambre_bus::{ChannelActivity, Relay, Seq};
use ambre_core::activity::ActivityCounters;
use ambre_core::{Authored, Instant};
use ambre_murmure::message::MurmureCommand;
use ambre_murmure::{ChannelState, ChannelType};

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

/// The last number the activity answer gives every document.
const LAST: Seq<Relay> = Seq::<Relay>::new(3);

/// The last number the listing gives every `meta`.
const META_LAST: Seq<Relay> = Seq::<Relay>::new(8);

fn list(state: &mut LogicState, metas: &[(Id<Channel>, Id<Meta>)]) {
    let metas: Vec<_> = metas.iter().map(|&(c, m)| (c, m, None)).collect();
    list_calls(state, &metas);
}

/// A listed channel with its `meta` and its live call, if any.
///
/// Written out at its uses, the type fails `clippy::type_complexity`.
type Listed = (Id<Channel>, Id<Meta>, Option<Id<ambre_core::id::Call>>);

/// A listing whose channels each name their live call, if any.
fn list_calls(state: &mut LogicState, metas: &[Listed]) {
    state.handle_logic_event(LogicEvent::MemberChannels {
        channels: Vec::new(),
        spaces: Vec::new(),
        names: Vec::new(),
        peers: Vec::new(),
        metas: metas
            .iter()
            .map(|&(channel_id, meta, call)| ChannelMeta {
                channel_id,
                meta,
                last: Some(META_LAST),
                call,
            })
            .collect(),
    });
}

fn answer(state: &mut LogicState, documents: &[(Id<Channel>, Id<Document>, ChannelDocumentKind)]) {
    state.handle_logic_event(LogicEvent::ChannelActivity {
        documents: documents
            .iter()
            .map(|&(channel_id, document_id, kind)| DocumentActivity {
                channel_id,
                document_id,
                kind,
                active: ambre_bus::Activity::Quiet,
                read: Seq::<Relay>::ZERO,
                last: Some(LAST),
            })
            .collect(),
    });
}

/// Every channel the Sync worker was asked to watch, with its documents.
/// Each `meta` must resume after the listing's last number.
fn watches(sync: &Receiver<SyncCommand>) -> Vec<(Id<Channel>, Id<Meta>, Segments)> {
    drain(sync)
        .into_iter()
        .filter_map(|command| match command {
            SyncCommand::WatchChannel {
                channel_id,
                meta,
                meta_last,
                documents,
            } => {
                assert_eq!(meta_last, Some(META_LAST), "the meta's last number");
                Some((channel_id, meta, documents))
            }
            _ => None,
        })
        .collect()
}

/// A channel listed with its key, and named by the activity answer, is
/// watched once, whichever lands first. Each segment counts after its
/// last number, and its `meta` after the listing's (`RESID-022`). Its
/// threads are left to their own signal, and a channel listed with no
/// key watches nothing.
#[test]
fn a_channel_never_opened_is_watched_once_listed_and_answered() {
    use ChannelDocumentKind::{Segment, Thread};
    let (mut state, _ui, sync) = harness();
    let (channel, keyless, meta) = (
        Id::<Channel>::mint(),
        Id::<Channel>::mint(),
        Id::<Meta>::mint(),
    );
    let (segment, thread, other) = (
        Id::<Document>::mint(),
        Id::<Document>::mint(),
        Id::<Document>::mint(),
    );
    list(&mut state, &[(channel, meta)]);
    assert!(
        watches(&sync).is_empty(),
        "watched before its segments are known"
    );
    let documents = [
        (channel, segment, Segment),
        (channel, thread, Thread),
        (keyless, other, Segment),
    ];
    answer(&mut state, &documents);
    assert_eq!(
        watches(&sync),
        vec![(channel, meta, vec![(segment, Some(LAST))])]
    );
    answer(&mut state, &documents);
    list(&mut state, &[(channel, meta)]);
    assert!(
        watches(&sync).is_empty(),
        "a watched channel is watched again"
    );

    // The answer may land first.
    let (mut state, _ui, sync) = harness();
    answer(&mut state, &documents);
    assert!(watches(&sync).is_empty());
    list(&mut state, &[(channel, meta)]);
    assert_eq!(
        watches(&sync),
        vec![(channel, meta, vec![(segment, Some(LAST))])]
    );
}

/// The last number of an active document is far past its cursor. The
/// view still gets a mark, never a count (the Murmure unread spec).
/// It would count deltas, edits and reactions among them.
#[test]
fn the_last_number_counts_nothing() {
    let (mut state, ui, _sync) = harness();
    let (channel, segment) = (Id::<Channel>::mint(), Id::<Document>::mint());
    state.handle_logic_event(LogicEvent::ChannelActivity {
        documents: vec![DocumentActivity {
            channel_id: channel,
            document_id: segment,
            kind: ChannelDocumentKind::Segment,
            active: ambre_bus::Activity::Active,
            read: Seq::<Relay>::new(2),
            last: Some(Seq::<Relay>::new(50)),
        }],
    });
    let mark = ChannelActivity {
        channel_id: channel,
        active: ambre_bus::Activity::Active,
        unread: None,
        mentions: None,
    };
    let shown = drain(&ui);
    assert!(
        matches!(shown.as_slice(),
            [UiEvent::ChannelActivity { channels }] if *channels == [mark]),
        "got {shown:?}"
    );
}

/// The first message of a channel never opened marks it and notifies,
/// as a closed channel's does (the Murmure notifications spec). A move
/// of its `meta` lists it again, for a segment opened since.
#[test]
fn the_first_message_of_a_channel_never_opened_notifies() {
    let (mut state, ui, sync) = harness();
    let (channel, meta, segment) = (
        Id::<Channel>::mint(),
        Id::<Meta>::mint(),
        Id::<Document>::mint(),
    );
    list(&mut state, &[(channel, meta)]);
    answer(
        &mut state,
        &[(channel, segment, ChannelDocumentKind::Segment)],
    );
    drain(&ui);
    drain(&sync);
    let message = ActivityCounters {
        active: ambre_bus::Activity::Active,
        content: ambre_core::Count::<ambre_core::activity::ContentUpdates>::new(1),
        ..ActivityCounters::default()
    };
    state.handle_logic_event(LogicEvent::Activity {
        document_id: segment,
        counters: message,
    });
    let shown = drain(&ui);
    let mark = ChannelActivity {
        channel_id: channel,
        active: ambre_bus::Activity::Active,
        unread: None,
        mentions: None,
    };
    assert!(
        matches!(shown.as_slice(), [
            UiEvent::ChannelActivity { channels },
            UiEvent::NewMessage { channel_id, mention: ambre_bus::MentionState::Unmentioned, message: None },
        ] if *channels == [mark] && *channel_id == channel),
        "got {shown:?}"
    );
    state.handle_logic_event(LogicEvent::Activity {
        document_id: meta.document_id(),
        counters: ActivityCounters {
            active: ambre_bus::Activity::Active,
            ..ActivityCounters::default()
        },
    });
    assert!(
        drain(&ui)
            .iter()
            .all(|e| !matches!(e, UiEvent::NewMessage { .. })),
        "a move of meta notified"
    );
    let sent = drain(&sync);
    assert!(
        matches!(sent.as_slice(), [SyncCommand::OpenChannel { channel_id, .. }] if *channel_id == channel),
        "got {sent:?}"
    );
}

/// A channel the user joins in the session reaches a later listing. Its
/// segments are asked of the relay, then watched. A channel a listing
/// drops is no longer the user's, and its light subscriptions end.
#[test]
fn a_joined_channel_is_asked_for_and_a_dropped_one_ends() {
    use ChannelDocumentKind::Segment;
    let (mut state, _ui, sync) = harness();
    let (first, joined) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let (first_meta, joined_meta) = (Id::<Meta>::mint(), Id::<Meta>::mint());
    let (segment, later) = (Id::<Document>::mint(), Id::<Document>::mint());
    list(&mut state, &[(first, first_meta)]);
    answer(&mut state, &[(first, segment, Segment)]);
    drain(&sync);

    list(&mut state, &[(first, first_meta), (joined, joined_meta)]);
    let sent = drain(&sync);
    assert!(
        matches!(sent.as_slice(), [SyncCommand::FetchActivity]),
        "got {sent:?}"
    );
    answer(
        &mut state,
        &[(first, segment, Segment), (joined, later, Segment)],
    );
    assert_eq!(
        watches(&sync),
        vec![(joined, joined_meta, vec![(later, Some(LAST))])]
    );

    list(&mut state, &[(joined, joined_meta)]);
    let mut closed: Vec<Id<Document>> = drain(&sync)
        .into_iter()
        .map(|command| match command {
            SyncCommand::CloseDocument { document_id } => document_id,
            other => panic!("expected only closes, got {other:?}"),
        })
        .collect();
    closed.sort_by_key(|id| id.to_string());
    let mut expected = vec![segment, first_meta.document_id()];
    expected.sort_by_key(|id| id.to_string());
    assert_eq!(closed, expected);
}

/// A channel the user deleted is forgotten: a later answer that still
/// names it watches nothing.
#[test]
fn a_deleted_channel_is_not_watched_again() {
    let (mut state, _ui, sync) = harness();
    let (channel, meta, segment) = (
        Id::<Channel>::mint(),
        Id::<Meta>::mint(),
        Id::<Document>::mint(),
    );
    let documents = [(channel, segment, ChannelDocumentKind::Segment)];
    list(&mut state, &[(channel, meta)]);
    answer(&mut state, &documents);
    state.rt_mut().plant_delete(channel, Id::<Space>::mint());
    state.handle_logic_event(LogicEvent::ChannelDeleted {
        channel_id: channel,
    });
    drain(&sync);
    answer(&mut state, &documents);
    assert!(watches(&sync).is_empty());
}

/// Opening a channel watched unopened reads no local copy: it has none,
/// so each document is fetched whole.
#[test]
fn opening_a_channel_watched_unopened_fetches_it() {
    let (mut state, _ui, sync) = harness();
    let (channel, meta, segment) = (
        Id::<Channel>::mint(),
        Id::<Meta>::mint(),
        Id::<Document>::mint(),
    );
    list(&mut state, &[(channel, meta)]);
    answer(
        &mut state,
        &[(channel, segment, ChannelDocumentKind::Segment)],
    );
    drain(&sync);
    state.handle_logic_command(LogicCommand::OpenChannel {
        channel_id: channel,
    });
    state.handle_logic_event(LogicEvent::ChannelDocuments {
        channel_id: channel,
        documents: vec![ambre_bus::ChannelDocument {
            document_id: meta.document_id(),
            kind: ChannelDocumentKind::Meta,
        }],
    });
    let sent = drain(&sync);
    assert!(
        matches!(sent.as_slice(), [
            SyncCommand::OpenChannel { .. },
            SyncCommand::OpenDocument { document_id, .. },
        ] if *document_id == meta.document_id()),
        "got {sent:?}"
    );
    assert!(!state.route(|m| m.reads_channel_copy(meta.document_id())));
}

/// The calls each roster ask names, with its channel and its `meta`.
fn roster_asks(
    sync: &Receiver<SyncCommand>,
) -> Vec<(Id<ambre_core::id::Call>, Id<Channel>, Id<Document>)> {
    drain(sync)
        .into_iter()
        .filter_map(|command| match command {
            SyncCommand::AskCallRoster {
                call,
                channel,
                meta,
            } => Some((call, channel, meta)),
            _ => None,
        })
        .collect()
}

/// A channel never opened shows its live call (the Murmure calls spec). A ring cue of its
/// segment names the call, and so does the listing. The tick of the shown channel asks who
/// is in it under its `meta`. Any member seals a cue. So a later ring adds its call beside
/// the first, and an end cue only asks again. The answer of no state takes the call away.
#[test]
fn a_channel_never_opened_shows_the_live_call_its_cue_or_the_listing_names() {
    let (mut state, ui, sync) = harness();
    let (channel, meta, segment) = (
        Id::<Channel>::mint(),
        Id::<Meta>::mint(),
        Id::<Document>::mint(),
    );
    list(&mut state, &[(channel, meta)]);
    answer(
        &mut state,
        &[(channel, segment, ChannelDocumentKind::Segment)],
    );
    drain(&sync);

    let shown = Id::<Channel>::mint();
    let held = ChannelState::create(
        shown,
        ChannelType::Public,
        None,
        Instant::<Authored>::new(1),
    )
    .expect("create");
    state.hold_channel(held);
    let tick = |state: &mut LogicState, now: u64| {
        state.handle_logic_command(LogicCommand::Channel {
            channel_id: shown,
            command: MurmureCommand::Tick {
                now: Instant::<Authored>::new(now),
            },
        });
    };
    let call = Id::<ambre_core::id::Call>::mint();
    let cue = |kind| LogicEvent::CallCue {
        document_id: segment,
        cue: ambre_bus::CallCue {
            call,
            kind,
            at: Instant::<Authored>::new(1),
        },
    };
    state.handle_logic_event(cue(ambre_bus::CueKind::Ring));
    tick(&mut state, 10_000);
    assert_eq!(roster_asks(&sync), [(call, channel, meta.document_id())]);

    // A ring of another call, forged or not, keeps the first call beside it.
    let forged = Id::<ambre_core::id::Call>::mint();
    state.handle_logic_event(LogicEvent::CallCue {
        document_id: segment,
        cue: ambre_bus::CallCue {
            call: forged,
            kind: ambre_bus::CueKind::Ring,
            at: Instant::<Authored>::new(1),
        },
    });
    tick(&mut state, 15_000);
    assert_eq!(
        roster_asks(&sync),
        [
            (call, channel, meta.document_id()),
            (forged, channel, meta.document_id())
        ],
        "a ring replaces no tracked call"
    );
    state.handle_logic_event(LogicEvent::CallRoster {
        call: forged,
        channel,
        members: ambre_bus::CallMembers::Gone,
    });

    drain(&ui);
    state.handle_logic_event(cue(ambre_bus::CueKind::End));
    let taken = drain(&ui).into_iter().any(|event| {
        matches!(
            event,
            UiEvent::Channel {
                event: ambre_murmure::message::MurmureEvent::CallMembers { .. },
                ..
            }
        )
    });
    assert!(!taken, "an end cue takes no call away by itself");
    tick(&mut state, 15_001);
    assert_eq!(
        roster_asks(&sync),
        [(call, channel, meta.document_id())],
        "an end cue asks again at the next tick"
    );
    state.handle_logic_event(LogicEvent::CallRoster {
        call,
        channel,
        members: ambre_bus::CallMembers::Gone,
    });
    let gone = drain(&ui).into_iter().any(|event| {
        matches!(
            event,
            UiEvent::Channel {
                channel_id,
                event: ambre_murmure::message::MurmureEvent::CallMembers {
                    members: ambre_bus::CallMembers::Gone,
                    ..
                },
            } if channel_id == channel
        )
    });
    assert!(gone, "the answer of no state takes the mark away");
    tick(&mut state, 20_000);
    assert!(
        roster_asks(&sync).is_empty(),
        "an ended call is asked no more"
    );

    // A call that started before the watch: the listing names it.
    let later = Id::<ambre_core::id::Call>::mint();
    let stranger = (Id::<Channel>::mint(), Id::<Meta>::mint(), Some(later));
    list_calls(&mut state, &[(channel, meta, Some(later)), stranger]);
    tick(&mut state, 30_000);
    assert_eq!(
        roster_asks(&sync),
        [(later, channel, meta.document_id())],
        "the listing names the call of a channel it watches alone"
    );
    state.handle_logic_event(LogicEvent::CallRoster {
        call: later,
        channel,
        members: ambre_bus::CallMembers::Gone,
    });
    tick(&mut state, 40_000);
    assert!(
        roster_asks(&sync).is_empty(),
        "a gone call is asked no more"
    );
}

/// A page that shows a document watches the direct messages alone, for a call that rings there.
/// It asks for the listing and the segments, and opens nothing. Once the page shows channels,
/// each one listed is watched. A page that listed them all keeps them.
#[test]
fn a_page_that_shows_no_channel_watches_the_direct_messages_alone() {
    let (mut state, _ui, sync) = harness();
    let (direct, public) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let listing = || LogicEvent::MemberChannels {
        channels: [
            (direct, ambre_bus::ChannelPlace::Direct),
            (public, ambre_bus::ChannelPlace::Public(Id::mint())),
        ]
        .map(|(channel_id, place)| ambre_bus::MemberChannel {
            channel_id,
            place,
            members: None,
        })
        .to_vec(),
        spaces: Vec::new(),
        names: Vec::new(),
        peers: Vec::new(),
        metas: [direct, public]
            .map(|channel_id| ChannelMeta {
                channel_id,
                meta: Id::<Meta>::mint(),
                last: Some(META_LAST),
                call: None,
            })
            .to_vec(),
    };
    let watched = |sync: &Receiver<SyncCommand>| -> Vec<Id<Channel>> {
        watches(sync)
            .into_iter()
            .map(|(channel, _, _)| channel)
            .collect()
    };

    state.handle_logic_command(LogicCommand::WatchCalls);
    assert!(matches!(
        drain(&sync)[..],
        [SyncCommand::ListMemberChannels, SyncCommand::FetchActivity]
    ));
    state.handle_logic_event(listing());
    let segment = ChannelDocumentKind::Segment;
    answer(
        &mut state,
        &[
            (direct, Id::<Document>::mint(), segment),
            (public, Id::<Document>::mint(), segment),
        ],
    );
    assert_eq!(watched(&sync), [direct], "no channel of a space");

    state.handle_logic_command(LogicCommand::ListMemberChannels);
    state.handle_logic_event(listing());
    assert_eq!(watched(&sync), [public], "the page shows channels now");
    state.handle_logic_command(LogicCommand::WatchCalls);
    let later = Id::<Channel>::mint();
    list(&mut state, &[(later, Id::<Meta>::mint())]);
    answer(&mut state, &[(later, Id::<Document>::mint(), segment)]);
    assert_eq!(watched(&sync), [later], "a page that lists all keeps all");
}
