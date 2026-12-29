use super::*;
use ambre_bus::{ChannelTopic, Role};
use ambre_core::id::Category;

const NOW: Instant<Authored> = Instant::<Authored>::new(1_700_000_000_000);

/// The name `text` is, within the cap.
fn fit_name(text: &str) -> Validated<Name> {
    Validated::<Name>::parse(text).expect("a name within the cap")
}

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

fn ready(state: &mut LogicState, document_id: Id<Document>, role: Role) {
    state.handle_logic_event(LogicEvent::DocumentReady { document_id, role });
}

fn sealed(byte: u8) -> SealedChannelKey {
    SealedChannelKey::from_bytes(vec![byte; 72])
}

fn named(text: &str) -> Validated<Name> {
    Validated::<Name>::parse(text).unwrap()
}

fn draft(name: &str) -> PublicChannelDraft {
    PublicChannelDraft {
        channel_id: Id::<Channel>::mint(),
        name: named(name),
        topic: ambre_core::Validated::<ChannelTopic>::parse("the weekly figures").ok(),
        category: None,
        position: ambre_bus::Rank::new(1),
    }
}

/// The catalogue of the last catalogue event the view got.
fn last_catalogue(
    shown: &[UiEvent],
) -> Option<(
    Option<Validated<Name>>,
    Vec<ambre_murmure::message::CatalogueEntry>,
)> {
    shown.iter().rev().find_map(|e| match e {
        UiEvent::Space {
            event: SpaceEvent::Catalogue { name, channels, .. },
            ..
        } => Some((name.clone(), channels.clone())),
        _ => None,
    })
}

fn updates_of(sent: &[SyncCommand], document: Id<Document>) -> usize {
    sent.iter()
        .filter(|c| matches!(c, SyncCommand::SendUpdate { document_id, .. } if *document_id == document))
        .count()
}

/// A space created here, its document ready, and the channels drained.
fn created_space(
    state: &mut LogicState,
    ui: &Receiver<UiEvent>,
    sync: &Receiver<SyncCommand>,
) -> Id<Space> {
    let space_id = Id::<Space>::mint();
    state.handle_logic_command(LogicCommand::CreateSpace {
        space_id,
        name: Validated::<Name>::parse("Acme").unwrap(),
        mark: acme_mark(),
        now: NOW,
    });
    state.grant_identity(space_id.document_id());
    ready(state, space_id.document_id(), Role::Owner);
    let _ = (drain(ui), drain(sync));
    space_id
}

/// The space document opened from `stored`, ready under `role` and under
/// a session identity, and the channels drained.
fn opened_space(
    state: &mut LogicState,
    stored: &SpaceState,
    role: Role,
    ui: &Receiver<UiEvent>,
    sync: &Receiver<SyncCommand>,
) {
    let space_id = stored.space_id();
    state.handle_logic_command(LogicCommand::OpenSpace { space_id });
    // The Sync worker issues the identity as it opens the document.
    state.grant_identity(space_id.document_id());
    state.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id: space_id.document_id(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
        payload: (stored.snapshot().expect("snapshot")),
    });
    ready(state, space_id.document_id(), role);
    let _ = (drain(ui), drain(sync));
}

/// `space` under a session identity of its own, as another client
/// writing it would hold it.
fn identified_space(mut space: SpaceState) -> SpaceState {
    let peer = crate::test_peer();
    space
        .adopt_session(
            peer,
            ambre_core::Payload::<ambre_core::PeerEntryBytes>::new(
                peer.get().to_le_bytes().to_vec(),
            ),
        )
        .expect("adopt");
    space
}

// --- The client side of a new space ---

/// A new space shows at once. Its whole document is its first update,
/// sent once the Sync worker holds the session. That upload makes its
/// creator the owner on the relay, and marks the document a space.
/// The mark a test space takes: its initials on the teal of the palette.
fn acme_mark() -> ambre_bus::SpaceMark {
    ambre_bus::SpaceMark {
        initials: Validated::<ambre_bus::SpaceInitials>::parse("AC").unwrap(),
        colour: ambre_bus::SpaceColour::Teal,
    }
}

#[test]
fn a_new_space_shows_at_once_and_uploads_whole_once_its_session_is_ready() {
    let (mut state, ui, sync) = harness();
    let space_id = Id::<Space>::mint();
    state.handle_logic_command(LogicCommand::CreateSpace {
        space_id,
        name: Validated::<Name>::parse("Acme").unwrap(),
        mark: acme_mark(),
        now: NOW,
    });
    let sent = drain(&sync);
    assert!(matches!(
        sent.as_slice(),
        [SyncCommand::CreateSpace { space_id: s }] if *s == space_id
    ));
    assert_eq!(
        last_catalogue(&drain(&ui)),
        Some((Some(named("Acme")), Vec::new()))
    );

    let peer = state.grant_identity(space_id.document_id());
    assert_eq!(
        updates_of(&drain(&sync), space_id.document_id()),
        0,
        "nothing leaves before the Sync worker holds the document"
    );
    ready(&mut state, space_id.document_id(), Role::Owner);
    let sent: Vec<SyncCommand> = drain(&sync)
        .into_iter()
        .filter(|c| matches!(c, SyncCommand::SendUpdate { .. }))
        .collect();
    let [
        SyncCommand::SendUpdate {
            document_id,
            payload,
            summary: None,
        },
    ] = sent.as_slice()
    else {
        panic!("one whole upload, got {sent:?}");
    };
    assert_eq!(*document_id, space_id.document_id());
    assert!(
        crate::authored_by(payload, peer),
        "the upload is written under the session's PeerID alone"
    );
    let reopened = SpaceState::open(space_id, &[payload.into()]).expect("the upload is the space");
    assert_eq!(
        reopened.name().as_ref().map(ambre_core::Validated::as_str),
        Some("Acme")
    );
    assert!(
        drain(&ui).is_empty(),
        "the space document is no document of the view"
    );
}

/// A space the relay holds opens from the payloads that came before its
/// ready signal.
#[test]
fn a_space_opens_from_the_payloads_before_its_ready_signal() {
    let (mut state, ui, sync) = harness();
    let space_id = Id::<Space>::mint();
    let stored = SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create");
    state.handle_logic_command(LogicCommand::OpenSpace { space_id });
    let _ = drain(&sync);
    state.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id: space_id.document_id(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
        payload: (stored.snapshot().expect("snapshot")),
    });
    assert!(
        drain(&ui).is_empty(),
        "nothing shows before the ready signal"
    );
    ready(&mut state, space_id.document_id(), Role::Editor);
    assert_eq!(
        last_catalogue(&drain(&ui)),
        Some((Some(named("Acme")), Vec::new()))
    );
    assert_eq!(
        updates_of(&drain(&sync), space_id.document_id()),
        0,
        "an opened space uploads nothing"
    );
}

#[test]
fn a_space_with_nothing_readable_fails_to_open() {
    let (mut state, ui, sync) = harness();
    let space_id = Id::<Space>::mint();
    state.handle_logic_command(LogicCommand::OpenSpace { space_id });
    let _ = drain(&sync);
    ready(&mut state, space_id.document_id(), Role::Editor);
    assert!(matches!(
        drain(&ui).as_slice(),
        [UiEvent::Space {
            event: SpaceEvent::OpenFailed,
            ..
        }]
    ));
    assert!(matches!(
        drain(&sync).as_slice(),
        [SyncCommand::CloseDocument { .. }]
    ));
    assert!(state.rt().spaces().next().is_none());
}

/// A space with no pin tells the view that it needs its invite link. Any other
/// failure tells that it could not open.
#[test]
fn a_space_with_no_pin_asks_for_its_invite_link() {
    for (cause, needs_link) in [
        (ambre_bus::OpenFailure::NeedsLink, true),
        (ambre_bus::OpenFailure::KeyUnsigned, false),
    ] {
        let (mut state, ui, _sync) = harness();
        let space_id = Id::<Space>::mint();
        state.handle_logic_command(LogicCommand::OpenSpace { space_id });
        state.handle_logic_event(LogicEvent::DocumentOpenFailed {
            document_id: space_id.document_id(),
            cause,
        });
        let told = drain(&ui);
        assert!(
            matches!(
                told.as_slice(),
                [UiEvent::Space { event, .. }]
                    if matches!(event, SpaceEvent::NeedsLink) == needs_link
            ),
            "{cause:?}: {told:?}"
        );
    }
}

// --- Creating a public channel ---

/// The relay creates the channel and answers its sealed key. The
/// catalogue lists it with that key, and its two documents open and go up
/// whole.
#[test]
fn a_public_channel_is_listed_with_its_sealed_key_once_the_relay_holds_it() {
    let (mut state, ui, sync) = harness();
    let space_id = created_space(&mut state, &ui, &sync);
    let draft = draft("budget");
    let channel_id = draft.channel_id;
    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::CreatePublicChannel { draft, now: NOW },
    });
    let sent = drain(&sync);
    let [
        SyncCommand::CreateChannel {
            channel_id: asked,
            space_id: of,
            meta,
            segment,
            visibility: ambre_core::Visibility::Public,
            name: None,
        },
    ] = sent.as_slice()
    else {
        panic!("one public creation, got {sent:?}");
    };
    assert_eq!((*asked, *of), (channel_id, space_id));
    let (meta, segment) = (meta.document_id(), segment.document_id());

    state.handle_logic_event(LogicEvent::ChannelCreated {
        channel_id,
        key: Some(sealed(7)),
    });
    let sent = drain(&sync);
    assert_eq!(
        updates_of(&sent, space_id.document_id()),
        1,
        "one catalogue write"
    );
    let opened: Vec<Id<Document>> = sent
        .iter()
        .filter_map(|c| match c {
            SyncCommand::OpenDocument { document_id, .. } => Some(*document_id),
            _ => None,
        })
        .collect();
    assert_eq!(opened, [meta, segment]);
    let (_, catalogue) = last_catalogue(&drain(&ui)).expect("the catalogue");
    let [entry] = catalogue.as_slice() else {
        panic!("one entry, got {catalogue:?}");
    };
    assert_eq!(
        (
            entry.channel_id,
            entry.name.as_str(),
            entry.topic.as_ref().map(ambre_core::Validated::as_str)
        ),
        (channel_id, "budget", Some("the weekly figures"))
    );
    let space = &state.rt().space(space_id).expect("an open space");
    assert_eq!(space.sealed_key(channel_id), Ok(sealed(7)));

    for document_id in [meta, segment] {
        state.grant_identity(document_id);
        ready(&mut state, document_id, Role::Owner);
    }
    let sent = drain(&sync);
    assert_eq!(
        (updates_of(&sent, meta), updates_of(&sent, segment)),
        (1, 1)
    );
    assert!(state.rt().channels().contains_key(&channel_id));
}

/// A viewer changes no catalogue, so its client asks the relay for
/// nothing. The relay refuses the write in any case.
#[test]
fn a_viewer_creates_no_channel_and_adds_no_category() {
    let (mut state, ui, sync) = harness();
    let space_id = Id::<Space>::mint();
    let stored = SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create");
    state.handle_logic_command(LogicCommand::OpenSpace { space_id });
    state.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id: space_id.document_id(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
        payload: (stored.snapshot().expect("snapshot")),
    });
    ready(&mut state, space_id.document_id(), Role::Viewer);
    let _ = (drain(&ui), drain(&sync));

    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::CreatePublicChannel {
            draft: draft("x"),
            now: NOW,
        },
    });
    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::AddCategory {
            category_id: Id::<Category>::mint(),
            name: Validated::<Name>::parse("Teams").unwrap(),
            position: ambre_bus::Rank::FIRST,
        },
    });
    assert!(drain(&sync).is_empty());
    assert!(matches!(
        drain(&ui).as_slice(),
        [UiEvent::Space {
            event: SpaceEvent::ChannelFailed { .. },
            ..
        }]
    ));
    assert!(
        state
            .rt()
            .space(space_id)
            .expect("an open space")
            .catalogue()
            .is_empty()
    );
}

#[test]
fn a_refused_creation_tells_the_view_and_lists_nothing() {
    let (mut state, ui, sync) = harness();
    let space_id = created_space(&mut state, &ui, &sync);
    let draft = draft("budget");
    let channel_id = draft.channel_id;
    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::CreatePublicChannel { draft, now: NOW },
    });
    let _ = drain(&sync);
    state.handle_logic_event(LogicEvent::ChannelRequestFailed {
        channel_id,
        failure: ambre_bus::ApiFailure::NoAnswer,
    });
    assert!(matches!(
        drain(&ui).as_slice(),
        [UiEvent::Space { event: SpaceEvent::ChannelFailed { channel_id: id, .. }, .. }]
            if *id == channel_id
    ));
    assert!(drain(&sync).is_empty());
    assert!(
        state
            .rt()
            .space(space_id)
            .expect("an open space")
            .catalogue()
            .is_empty()
    );
    // A late answer for a creation given up lists nothing either.
    state.handle_logic_event(LogicEvent::ChannelCreated {
        channel_id,
        key: Some(sealed(1)),
    });
    assert!(drain(&sync).is_empty());
}

// --- Creating a private channel ---

/// A viewer of the space creates a private channel. The relay is asked
/// for a private one, and once it holds it, the two documents open and go
/// up whole. The catalogue is never written, and lists nothing.
#[test]
fn a_private_channel_writes_no_catalogue() {
    let (mut state, ui, sync) = harness();
    let space_id = Id::<Space>::mint();
    let stored = SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create");
    opened_space(&mut state, &stored, Role::Viewer, &ui, &sync);
    let channel_id = Id::<Channel>::mint();

    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::CreatePrivateChannel {
            draft: PrivateChannelDraft {
                channel_id,
                name: Validated::<Name>::parse("board").unwrap(),
            },
            now: NOW,
        },
    });
    let sent = drain(&sync);
    let [
        SyncCommand::CreateChannel {
            channel_id: asked,
            space_id: of,
            meta,
            segment,
            visibility: ambre_core::Visibility::Private,
            name,
        },
    ] = sent.as_slice()
    else {
        panic!("one private creation, got {sent:?}");
    };
    assert_eq!((*asked, *of), (channel_id, space_id));
    assert_eq!(
        name.as_ref().map(Validated::as_str),
        Some("board"),
        "sealed beside meta"
    );
    let (meta, segment) = (meta.document_id(), segment.document_id());

    state.handle_logic_event(LogicEvent::ChannelCreated {
        channel_id,
        key: None,
    });
    let shown = drain(&ui);
    let named = shown.iter().find_map(|event| match event {
        UiEvent::Channel {
            event: ambre_murmure::message::MurmureEvent::Named { name },
            ..
        } => name.as_ref(),
        _ => None,
    });
    assert_eq!(
        named.map(Validated::as_str),
        Some("board"),
        "its creator reads the name with no listing"
    );
    let sent = drain(&sync);
    assert_eq!(updates_of(&sent, space_id.document_id()), 0);
    for document_id in [meta, segment] {
        state.grant_identity(document_id);
        ready(&mut state, document_id, Role::Owner);
    }
    let sent = drain(&sync);
    assert_eq!(updates_of(&sent, space_id.document_id()), 0);
    assert_eq!(
        (updates_of(&sent, meta), updates_of(&sent, segment)),
        (1, 1)
    );
    let channel = &state.rt().channels()[&channel_id];
    assert_eq!(channel.channel_type(), Some(ChannelType::Private));
    assert_eq!(
        channel.name().as_ref().map(ambre_core::Validated::as_str),
        Some("board")
    );
    assert!(
        state
            .rt()
            .space(space_id)
            .expect("an open space")
            .catalogue()
            .is_empty()
    );
    assert!(shown.iter().any(|e| matches!(
        e,
        UiEvent::Space { event: SpaceEvent::ChannelCreated { channel_id: id }, .. }
            if *id == channel_id
    )));
}

// --- The topic and the category ---

fn placing(topic: &str, category: Option<Id<Category>>) -> ambre_murmure::message::ChannelPlacing {
    ambre_murmure::message::ChannelPlacing {
        topic: Validated::<ambre_bus::ChannelTopic>::parse(topic).ok(),
        category,
    }
}

/// An editor of the space places a listed channel, and the catalogue shows it.
/// A channel the catalogue does not list, and a viewer, write nothing, and the
/// user reads why.
#[test]
fn a_listed_channel_is_placed_by_a_writer_of_the_space() {
    for role in [Role::Editor, Role::Viewer] {
        let (mut state, ui, sync) = harness();
        let space_id = Id::<Space>::mint();
        let mut stored =
            identified_space(SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create"));
        let design = draft("design");
        let channel = ChannelState::create(
            design.channel_id,
            ChannelType::Public,
            Some(&design.name),
            NOW,
        )
        .expect("create");
        stored
            .list_channel(
                &channel,
                &Listing {
                    topic: None,
                    category: None,
                    position: ambre_bus::Rank::FIRST,
                    key: sealed(1),
                },
            )
            .expect("list");
        opened_space(&mut state, &stored, role, &ui, &sync);
        let wanted = placing("Final reviews", Some(Id::<Category>::mint()));
        let mut place = |channel_id| {
            state.handle_logic_command(LogicCommand::Space {
                space_id,
                command: SpaceCommand::PlaceChannel {
                    channel_id,
                    placing: wanted.clone(),
                },
            });
            (drain(&sync), drain(&ui))
        };
        let refused = |events: &[UiEvent]| {
            matches!(
                events,
                [UiEvent::ApiError {
                    request: ambre_bus::ApiRequest::PlaceChannel,
                    ..
                }]
            )
        };
        let (sent, shown) = place(Id::<Channel>::mint());
        assert!(sent.is_empty() && refused(&shown), "{shown:?}");
        let (sent, shown) = place(design.channel_id);
        if role == Role::Viewer {
            assert!(sent.is_empty() && refused(&shown), "{shown:?}");
            continue;
        }
        assert_eq!(updates_of(&sent, space_id.document_id()), 1);
        let [
            UiEvent::Space {
                event: SpaceEvent::Catalogue { channels, .. },
                ..
            },
        ] = shown.as_slice()
        else {
            panic!("the catalogue with its new line: {shown:?}");
        };
        assert_eq!(
            (&channels[0].topic, channels[0].category),
            (&wanted.topic, wanted.category)
        );
    }
}

/// An editor of a private channel places it in its `meta`. The category is
/// sealed beside the name, and nothing goes to the space. The other member reads
/// both from the delta, and the creator reads them again at the next open.
#[test]
fn a_private_channel_is_placed_in_its_meta_alone() {
    let (mut state, ui, sync) = harness();
    let space_id = Id::<Space>::mint();
    let stored = SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create");
    opened_space(&mut state, &stored, Role::Viewer, &ui, &sync);
    let channel_id = Id::<Channel>::mint();
    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::CreatePrivateChannel {
            draft: PrivateChannelDraft {
                channel_id,
                name: Validated::<Name>::parse("leadership").unwrap(),
            },
            now: NOW,
        },
    });
    let _ = drain(&ui);
    state.handle_logic_event(LogicEvent::ChannelCreated {
        channel_id,
        key: None,
    });
    // The view places nothing it never read, so a new channel says that it has neither.
    assert!(
        drain(&ui).iter().any(|ev| matches!(
            ev,
            UiEvent::Channel { event: ambre_murmure::message::MurmureEvent::Placed { placing }, .. }
                if *placing == ambre_murmure::message::ChannelPlacing::default()
        )),
        "its creator places it at once"
    );
    let meta = state.rt().channels()[&channel_id].meta_id();
    state.grant_identity(meta.document_id());
    ready(&mut state, meta.document_id(), Role::Owner);
    let _ = (drain(&ui), drain(&sync));

    let category = Id::<Category>::mint();
    for wanted in [placing("Hiring plan", Some(category)), placing("", None)] {
        state.handle_logic_command(LogicCommand::Channel {
            channel_id,
            command: ambre_murmure::message::MurmureCommand::Place {
                placing: wanted.clone(),
            },
        });
        let sent = drain(&sync);
        assert!(
            matches!(
                sent.as_slice(),
                [
                    SyncCommand::SendUpdate { document_id, .. },
                    SyncCommand::NameChannel { meta: beside, name: Some(name), category },
                ] if *document_id == meta.document_id()
                    && *beside == meta
                    && name.as_str() == "leadership"
                    && *category == wanted.category
            ),
            "{sent:?}"
        );
        assert!(matches!(
            drain(&ui).as_slice(),
            [UiEvent::Channel { event: ambre_murmure::message::MurmureEvent::Placed { placing }, .. }]
                if *placing == wanted
        ));
    }
    assert!(
        state
            .rt()
            .space(space_id)
            .expect("an open space")
            .catalogue()
            .is_empty(),
        "the space learns nothing"
    );
}

// --- A self-join ---

/// Bob's client holds a space where Alice listed a channel. The join hands
/// the Sync worker the sealed key as the catalogue holds it. It writes no
/// catalogue, and opens the channel once the relay accepted the member.
#[test]
fn a_self_join_hands_the_sealed_key_to_sync_and_writes_no_catalogue() {
    let space_id = Id::<Space>::mint();
    let mut alice =
        identified_space(SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create"));
    let listed = ChannelState::create(
        Id::<Channel>::mint(),
        ChannelType::Public,
        Some(&fit_name("general")),
        NOW,
    )
    .expect("channel");
    alice
        .list_channel(
            &listed,
            &Listing {
                topic: None,
                category: None,
                position: ambre_bus::Rank::FIRST,
                key: sealed(9),
            },
        )
        .expect("list");
    let channel_id = listed.channel_id();

    let (mut bob, ui, sync) = harness();
    bob.handle_logic_command(LogicCommand::OpenSpace { space_id });
    bob.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id: space_id.document_id(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
        payload: (alice.snapshot().expect("snapshot")),
    });
    ready(&mut bob, space_id.document_id(), Role::Editor);
    let _ = (drain(&ui), drain(&sync));
    let before = bob.rt().space(space_id).expect("an open space").version();

    bob.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::JoinChannel { channel_id },
    });
    let sent = drain(&sync);
    let [
        SyncCommand::JoinChannel {
            channel_id: asked,
            space_id: of,
            key,
        },
    ] = sent.as_slice()
    else {
        panic!("one join, got {sent:?}");
    };
    assert_eq!((*asked, *of), (channel_id, space_id));
    assert_eq!(*key, sealed(9), "the sealed bytes, unopened");
    assert_eq!(
        bob.rt().space(space_id).expect("an open space").version(),
        before,
        "no catalogue write"
    );

    bob.handle_logic_event(LogicEvent::ChannelJoined { channel_id });
    assert!(matches!(
        drain(&ui).as_slice(),
        [UiEvent::Space { event: SpaceEvent::Joined { channel_id: id }, .. }] if *id == channel_id
    ));
    let sent = drain(&sync);
    assert!(
        matches!(
            sent.as_slice(),
            [SyncCommand::OpenChannel {
                channel_id: id,
                listed_in: Some(of),
                catalogue_key: Some(_),
            }] if *id == channel_id && *of == space_id
        ),
        "a listed channel's log admits self-joins"
    );
    assert_eq!(updates_of(&sent, space_id.document_id()), 0);
}

// --- A rotation of the space ---

/// Bob's client opens a space where Alice listed one channel under
/// `sealed(9)`, at `role`. Returns it with its Sync queue drained.
fn listed_space_as(role: Role) -> (LogicState, Id<Space>, Id<Channel>, Receiver<SyncCommand>) {
    let space_id = Id::<Space>::mint();
    let mut alice =
        identified_space(SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create"));
    let listed = ChannelState::create(
        Id::<Channel>::mint(),
        ChannelType::Public,
        Some(&fit_name("general")),
        NOW,
    )
    .expect("channel");
    let listing = Listing {
        topic: None,
        category: None,
        position: ambre_bus::Rank::FIRST,
        key: sealed(9),
    };
    alice.list_channel(&listed, &listing).expect("list");
    let (mut bob, _ui, sync) = harness();
    bob.handle_logic_command(LogicCommand::OpenSpace { space_id });
    bob.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id: space_id.document_id(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
        payload: (alice.snapshot().expect("snapshot")),
    });
    ready(&mut bob, space_id.document_id(), role);
    (bob, space_id, listed.channel_id(), sync)
}

/// Holds `SYNC-230` on the Logic side. Bob opens a public channel before
/// the space that lists it, so its listing names no space. Once the
/// space opens, Sync learns the catalogue lists that channel. A channel
/// Bob never opened is not marked.
#[test]
fn a_space_opened_after_its_channel_marks_that_channel_listed() {
    let space_id = Id::<Space>::mint();
    let mut alice =
        identified_space(SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create"));
    let [opened, unopened] = ["general", "random"].map(|name| {
        ChannelState::create(
            Id::<Channel>::mint(),
            ChannelType::Public,
            Some(&fit_name(name)),
            NOW,
        )
        .expect("channel")
    });
    for channel in [&opened, &unopened] {
        let listing = Listing {
            topic: None,
            category: None,
            position: ambre_bus::Rank::FIRST,
            key: sealed(9),
        };
        alice.list_channel(channel, &listing).expect("list");
    }
    let (mut bob, _ui, sync) = harness();
    bob.handle_logic_event(member_spaces(
        vec![space_id],
        &[
            (opened.channel_id(), space_id),
            (unopened.channel_id(), space_id),
        ],
    ));
    bob.handle_logic_command(LogicCommand::OpenChannel {
        channel_id: opened.channel_id(),
    });
    assert!(matches!(
        drain(&sync).as_slice(),
        [SyncCommand::OpenChannel {
            listed_in: None,
            ..
        }]
    ));
    bob.handle_logic_command(LogicCommand::OpenSpace { space_id });
    bob.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id: space_id.document_id(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
        payload: (alice.snapshot().expect("snapshot")),
    });
    ready(&mut bob, space_id.document_id(), Role::Editor);
    let marked: Vec<(Id<Channel>, Id<Space>)> = drain(&sync)
        .iter()
        .filter_map(|c| match c {
            SyncCommand::MarkChannelListed {
                channel_id,
                space_id,
                ..
            } => Some((*channel_id, *space_id)),
            _ => None,
        })
        .collect();
    assert_eq!(marked, vec![(opened.channel_id(), space_id)]);
}

/// Alice's space lists `general` under `sealed(9)` when `listed`. Bob's
/// client opens it before reading the space. The relay's log does not
/// extend the footing Bob kept past his self-join, so the open of its
/// `meta` fails. Returns Alice's space, its channel, and Bob's harness.
fn unlisted_open_refused(
    listed: bool,
) -> (
    SpaceState,
    Id<Channel>,
    LogicState,
    Receiver<UiEvent>,
    Receiver<SyncCommand>,
) {
    let space_id = Id::<Space>::mint();
    let mut alice =
        identified_space(SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create"));
    let general = ChannelState::create(
        Id::<Channel>::mint(),
        ChannelType::Public,
        Some(&fit_name("general")),
        NOW,
    )
    .expect("channel");
    if listed {
        let listing = Listing {
            topic: None,
            category: None,
            position: ambre_bus::Rank::FIRST,
            key: sealed(9),
        };
        alice.list_channel(&general, &listing).expect("list");
    }
    let channel_id = general.channel_id();
    let meta = general.meta_id().document_id();
    let (mut bob, ui, sync) = harness();
    // The relay places the channel in Alice's space: only that catalogue
    // may list it.
    bob.handle_logic_event(member_spaces(vec![space_id], &[(channel_id, space_id)]));
    bob.handle_logic_command(LogicCommand::OpenChannel { channel_id });
    bob.handle_logic_event(LogicEvent::ChannelDocuments {
        channel_id,
        documents: vec![
            ambre_bus::ChannelDocument {
                document_id: meta,
                kind: ambre_bus::ChannelDocumentKind::Meta,
            },
            ambre_bus::ChannelDocument {
                document_id: general.active_id().document_id(),
                kind: ambre_bus::ChannelDocumentKind::Segment,
            },
        ],
    });
    bob.handle_logic_event(LogicEvent::DocumentOpenFailed {
        document_id: meta,
        cause: ambre_bus::OpenFailure::KeyUnsigned,
    });
    (alice, channel_id, bob, ui, sync)
}

/// Bob's client reads the space `alice` holds.
fn read_space(bob: &mut LogicState, alice: &SpaceState) {
    let space_id = alice.space_id();
    bob.handle_logic_command(LogicCommand::OpenSpace { space_id });
    bob.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id: space_id.document_id(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
        payload: (alice.snapshot().expect("snapshot")),
    });
    ready(bob, space_id.document_id(), Role::Editor);
}

/// Whether the view heard that `channel_id` failed to open.
fn open_failed(ui: &Receiver<UiEvent>, channel_id: Id<Channel>) -> bool {
    drain(ui).iter().any(|e| {
        matches!(e, UiEvent::Channel { channel_id: id, event: ambre_murmure::message::MurmureEvent::OpenFailed }
            if *id == channel_id)
    })
}

/// The space and the key each channel open in `sent` names.
fn reopened(sent: &[SyncCommand]) -> Vec<(Option<Id<Space>>, Option<SealedChannelKey>)> {
    sent.iter()
        .filter_map(|c| match c {
            SyncCommand::OpenChannel {
                listed_in,
                catalogue_key,
                ..
            } => Some((*listed_in, catalogue_key.clone())),
            _ => None,
        })
        .collect()
}

/// Holds `SYNC-230`. A channel whose open went out before its space was
/// read, and whose log the rule of a document refused, waits for the
/// space. Once the catalogue lists it, it opens again under the space,
/// with the key the catalogue holds. No failure reaches the view.
#[test]
fn a_reopen_before_its_space_opens_again_once_the_space_lists_it() {
    let (alice, channel_id, mut bob, ui, sync) = unlisted_open_refused(true);
    assert!(!open_failed(&ui, channel_id), "the open waits");
    let first = reopened(&drain(&sync));
    assert_eq!(first, vec![(None, None)], "the first open alone");
    assert!(bob.rt().opening().is_empty());

    read_space(&mut bob, &alice);
    assert_eq!(
        reopened(&drain(&sync)),
        vec![(Some(alice.space_id()), Some(sealed(9)))]
    );
    assert!(!open_failed(&ui, channel_id));
    assert!(bob.rt().opening().contains_key(&channel_id));
}

/// Holds `SYNC-230`, fail closed. A relay that withholds the space keeps
/// the channel shut. A space that fails to open fails the open, and so
/// does one whose catalogue does not list the channel. Nothing opens it
/// again, and no key reaches Sync.
#[test]
fn a_relay_withholding_the_catalogue_opens_no_channel() {
    let (alice, channel_id, mut bob, ui, sync) = unlisted_open_refused(true);
    drain(&sync);
    let space_id = alice.space_id();
    bob.handle_logic_command(LogicCommand::OpenSpace { space_id });
    bob.handle_logic_event(LogicEvent::DocumentOpenFailed {
        document_id: space_id.document_id(),
        cause: ambre_bus::OpenFailure::KeyUnsigned,
    });
    assert!(open_failed(&ui, channel_id), "the space never came");
    assert!(reopened(&drain(&sync)).is_empty());
    assert!(!bob.rt().channels().contains_key(&channel_id));

    let (alice, channel_id, mut bob, ui, sync) = unlisted_open_refused(false);
    drain(&sync);
    read_space(&mut bob, &alice);
    assert!(open_failed(&ui, channel_id), "no catalogue lists it");
    let sent = drain(&sync);
    assert!(reopened(&sent).is_empty());
    assert!(
        !sent
            .iter()
            .any(|c| matches!(c, SyncCommand::MarkChannelListed { .. })),
        "no key: {sent:?}"
    );
    assert!(!bob.rt().channels().contains_key(&channel_id));
    assert!(bob.rt().opening().is_empty());
}

/// The relay's listing of the user's channels and spaces: `spaces`, and
/// each of `public` as a public channel of its space.
fn member_spaces(spaces: Vec<Id<Space>>, public: &[(Id<Channel>, Id<Space>)]) -> LogicEvent {
    LogicEvent::MemberChannels {
        channels: public
            .iter()
            .map(|(channel_id, space_id)| ambre_bus::MemberChannel {
                channel_id: *channel_id,
                place: ambre_bus::ChannelPlace::Public(*space_id),
                members: None,
            })
            .collect(),
        spaces,
        names: Vec::new(),
        peers: Vec::new(),
        metas: Vec::new(),
    }
}

/// Holds `SYNC-230`, fail closed. A channel waiting for a listing, with
/// no space open or opening, waits while the relay's listing names a
/// space still to read. A listing that names none fails the open: no
/// space is left to list it, so it never waits for good.
#[test]
fn a_listing_with_no_space_to_read_fails_a_waiting_open() {
    let (alice, channel_id, mut bob, ui, sync) = unlisted_open_refused(true);
    drain(&sync);
    bob.handle_logic_event(member_spaces(
        vec![alice.space_id()],
        &[(channel_id, alice.space_id())],
    ));
    assert!(!open_failed(&ui, channel_id), "a space is still to read");
    read_space(&mut bob, &alice);
    assert_eq!(
        reopened(&drain(&sync)),
        vec![(Some(alice.space_id()), Some(sealed(9)))]
    );

    let (_, channel_id, mut bob, ui, sync) = unlisted_open_refused(false);
    drain(&sync);
    assert!(!open_failed(&ui, channel_id), "no listing yet: it waits");
    bob.handle_logic_event(member_spaces(Vec::new(), &[]));
    assert!(open_failed(&ui, channel_id), "no space is left to list it");
    assert!(reopened(&drain(&sync)).is_empty());
    assert!(!bob.rt().channels().contains_key(&channel_id));
    assert!(bob.rt().opening().is_empty());
}

/// Whether `sent` hands Sync the catalogue of `space_id` as `channels`.
fn hands(
    sent: &[SyncCommand],
    space_id: Id<Space>,
    channels: &[(Id<Channel>, SealedChannelKey)],
) -> bool {
    sent.iter().any(|c| {
        matches!(c, SyncCommand::RotateSpace { space_id: s, channels: held }
            if *s == space_id && held.as_slice() == channels)
    })
}

/// An admin hands Sync each sealed entry of the catalogue, so a rotation
/// of the space re-keys the stale ones. A viewer writes no catalogue,
/// and hands nothing (the Murmure spaces spec).
#[test]
fn an_admin_hands_the_sealed_catalogue_to_sync() {
    let (_, space_id, channel_id, sync) = listed_space_as(Role::Editor);
    assert!(hands(&drain(&sync), space_id, &[(channel_id, sealed(9))]));
    let (_, space_id, _, sync) = listed_space_as(Role::Viewer);
    let sent = drain(&sync);
    assert!(
        !sent
            .iter()
            .any(|c| matches!(c, SyncCommand::RotateSpace { .. })),
        "a viewer hands nothing: {sent:?}"
    );
    assert!(!hands(&sent, space_id, &[]));
}

/// A re-keyed channel's entry takes the new key, sent as one update, and
/// Sync holds the catalogue as it now stands. The same key a second time
/// writes nothing (the Murmure spaces spec).
#[test]
fn a_resealed_channel_writes_its_new_key_once() {
    let (mut bob, ui, sync) = harness();
    let space_id = created_space(&mut bob, &ui, &sync);
    let (channel_id, ..) = public_channel(&mut bob, space_id, "general", &ui, &sync);
    let _ = drain(&sync);
    let resealed = LogicEvent::ChannelKeyResealed {
        space_id,
        channel_id,
        key: sealed(11),
    };
    bob.handle_logic_event(resealed.clone());
    let state = &bob.rt().space(space_id).expect("an open space");
    assert_eq!(state.sealed_key(channel_id).expect("listed"), sealed(11));
    let sent = drain(&sync);
    assert_eq!(updates_of(&sent, space_id.document_id()), 1);
    assert!(hands(&sent, space_id, &[(channel_id, sealed(11))]));
    bob.handle_logic_event(resealed);
    assert_eq!(updates_of(&drain(&sync), space_id.document_id()), 0);
    bob.handle_logic_event(LogicEvent::ChannelKeyResealed {
        space_id: Id::<Space>::mint(),
        channel_id,
        key: sealed(8),
    });
    assert!(drain(&sync).is_empty(), "no such space");
}

// --- Deleting a channel ---

/// A public channel created in a space, held with its two documents
/// ready: its id, `meta` and first segment.
fn public_channel(
    state: &mut LogicState,
    space_id: Id<Space>,
    name: &str,
    ui: &Receiver<UiEvent>,
    sync: &Receiver<SyncCommand>,
) -> (Id<Channel>, Id<Document>, Id<Document>) {
    let draft = draft(name);
    let channel_id = draft.channel_id;
    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::CreatePublicChannel { draft, now: NOW },
    });
    state.handle_logic_event(LogicEvent::ChannelCreated {
        channel_id,
        key: Some(sealed(7)),
    });
    let channel = &state.rt().channels()[&channel_id];
    let (meta, segment) = (
        channel.meta_id().document_id(),
        channel.active_id().document_id(),
    );
    for document_id in [meta, segment] {
        state.grant_identity(document_id);
        ready(state, document_id, Role::Owner);
    }
    let _ = (drain(ui), drain(sync));
    (channel_id, meta, segment)
}

/// The owner deletes a public channel. Its entry takes the date before the
/// request, and the view sees no change before the relay answers. Then the
/// channel goes, and each of its sessions ends so the Sync worker forgets
/// their keys. The view lists it no more, and its entry stays. The other
/// channel of the space stays as it was.
#[test]
fn a_deleted_channel_leaves_the_client_and_the_catalogue_once_the_relay_answers() {
    let (mut state, ui, sync) = harness();
    let space_id = created_space(&mut state, &ui, &sync);
    let (channel_id, meta, segment) = public_channel(&mut state, space_id, "budget", &ui, &sync);
    let (kept, ..) = public_channel(&mut state, space_id, "general", &ui, &sync);

    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::DeleteChannel {
            channel_id,
            now: NOW,
        },
    });
    assert!(matches!(
        drain(&sync).as_slice(),
        [
            SyncCommand::SendUpdate { document_id: s, .. },
            SyncCommand::DeleteChannel {
                channel_id: id,
                catalogued: Some(listed),
            },
        ] if *id == channel_id
            && *s == space_id.document_id()
            && listed.space_id == space_id
            && listed.name.as_str() == "budget"
    ));
    assert!(drain(&ui).is_empty(), "nothing shows before the answer");
    assert!(state.rt().channels().contains_key(&channel_id));
    assert_eq!(
        state
            .rt()
            .space(space_id)
            .expect("an open space")
            .catalogue()
            .len(),
        2
    );

    state.handle_logic_event(LogicEvent::ChannelDeleted { channel_id });
    let sent = drain(&sync);
    let mut closed: Vec<Id<Document>> = sent
        .iter()
        .filter_map(|c| match c {
            SyncCommand::CloseDocument { document_id } => Some(*document_id),
            _ => None,
        })
        .collect();
    closed.sort_by_key(|d| *d.as_bytes());
    let mut expected = [meta, segment];
    expected.sort_by_key(|d| *d.as_bytes());
    assert_eq!(closed, expected, "both sessions end, and only theirs");
    assert_eq!(updates_of(&sent, space_id.document_id()), 0);
    assert_eq!(delete_dates(&state, space_id)[&channel_id], Some(NOW));
    assert!(!state.rt().channels().contains_key(&channel_id));
    assert!(state.rt().channels().contains_key(&kept));

    let shown = drain(&ui);
    assert!(shown.iter().any(|e| matches!(
        e,
        UiEvent::Space { event: SpaceEvent::ChannelDeleted { channel_id: id, meta: Some(m) }, .. }
            if *id == channel_id && m.document_id() == meta
    )));
    let (_, catalogue) = last_catalogue(&shown).expect("the catalogue");
    let listed: Vec<Id<Channel>> = catalogue.iter().map(|e| e.channel_id).collect();
    assert_eq!(listed, [kept]);

    // An answer nobody here asked for drops nothing.
    state.handle_logic_event(LogicEvent::ChannelDeleted { channel_id: kept });
    assert!(drain(&sync).is_empty());
    assert!(state.rt().channels().contains_key(&kept));
}

/// The date of the delete in each entry of the catalogue.
fn delete_dates(
    state: &LogicState,
    space_id: Id<Space>,
) -> std::collections::HashMap<Id<Channel>, Option<Instant<Authored>>> {
    let space = state.rt().space(space_id).expect("an open space");
    let entries = space.catalogue();
    entries
        .iter()
        .map(|e| (e.channel_id, e.deleted_at))
        .collect()
}

/// The times the relay was asked for the channels of a space.
fn listings(sent: &[SyncCommand]) -> usize {
    sent.iter()
        .filter(|c| matches!(c, SyncCommand::ListSpaceChannels { .. }))
        .count()
}

/// The channels the view last saw in the catalogue.
fn shown_channels(ui: &Receiver<UiEvent>) -> Vec<Id<Channel>> {
    let (_, catalogue) = last_catalogue(&drain(ui)).expect("the catalogue");
    catalogue.iter().map(|e| e.channel_id).collect()
}

/// A client of a member at `role`, with the space of `owner` open.
fn member_client(
    owner: &LogicState,
    space_id: Id<Space>,
    role: Role,
) -> (LogicState, Receiver<UiEvent>, Receiver<SyncCommand>) {
    let (mut member, ui, sync) = harness();
    let space = owner.rt().space(space_id).expect("an open space");
    let payload = space.snapshot().expect("snapshot");
    member.handle_logic_command(LogicCommand::OpenSpace { space_id });
    member.grant_identity(space_id.document_id());
    member.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id: space_id.document_id(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
        payload,
    });
    ready(&mut member, space_id.document_id(), role);
    (member, ui, sync)
}

/// The view tells the time, `after` the delete at [`NOW`].
fn tick(state: &mut LogicState, space_id: Id<Space>, after: ambre_core::TimeSpan<ambre_core::Ms>) {
    let now = NOW.plus(after);
    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::RefreshPresence { now },
    });
}

const DAY: ambre_core::TimeSpan<ambre_core::Ms> =
    ambre_core::TimeSpan::<ambre_core::Ms>::new(86_400_000);

/// A catalogue with no delete asks the relay nothing. One with
/// a delete hides the channel from every member, a viewer included, until the
/// relay lists it live. The view of the time asks once more, and no further.
#[test]
fn a_deleted_channel_shows_only_while_the_relay_lists_it() {
    let (mut state, ui, sync) = harness();
    let space_id = created_space(&mut state, &ui, &sync);
    let (gone, ..) = public_channel(&mut state, space_id, "budget", &ui, &sync);
    let (kept, ..) = public_channel(&mut state, space_id, "general", &ui, &sync);
    ready(&mut state, space_id.document_id(), Role::Owner);
    assert_eq!(listings(&drain(&sync)), 0, "no delete, no request");
    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::DeleteChannel {
            channel_id: gone,
            now: NOW,
        },
    });
    assert_eq!(
        listings(&drain(&sync)),
        0,
        "the answer of the delete says it"
    );

    let (mut viewer, ui, sync) = member_client(&state, space_id, Role::Viewer);
    assert_eq!(listings(&drain(&sync)), 1);
    assert_eq!(shown_channels(&ui), [kept]);
    let answer = |channels: &[Id<Channel>], trashed: &[Id<Channel>]| LogicEvent::SpaceChannels {
        space_id,
        channels: channels.to_vec(),
        trashed: trashed.to_vec(),
    };
    viewer.handle_logic_event(answer(&[kept, gone], &[]));
    assert_eq!(shown_channels(&ui).len(), 2, "the date alone hides nothing");
    tick(&mut viewer, space_id, DAY);
    assert_eq!(listings(&drain(&sync)), 1);
    viewer.handle_logic_event(answer(&[kept], &[gone]));
    assert_eq!(shown_channels(&ui), [kept]);
    tick(&mut viewer, space_id, DAY);
    assert_eq!(listings(&drain(&sync)), 0);
}

/// The entry of a deleted channel stays with its date, at any age and whatever
/// the relay says of the channel. An admin's client clears the delete of a
/// live channel after a day. A viewer writes nothing.
#[test]
fn an_admin_settles_an_old_delete_on_the_word_of_the_relay() {
    let (mut state, ui, sync) = harness();
    let space_id = created_space(&mut state, &ui, &sync);
    let (gone, ..) = public_channel(&mut state, space_id, "budget", &ui, &sync);
    let (kept, ..) = public_channel(&mut state, space_id, "general", &ui, &sync);
    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::DeleteChannel {
            channel_id: gone,
            now: NOW,
        },
    });
    let month = ambre_core::trash::TRASH_DELAY.to_floor::<ambre_core::Ms>();
    let settled = |role: Role, after, live: bool, trashed: bool| {
        let (mut admin, _ui, sync) = member_client(&state, space_id, role);
        tick(&mut admin, space_id, after);
        drain(&sync);
        let held = [vec![kept], vec![gone; usize::from(live)]].concat();
        admin.handle_logic_event(LogicEvent::SpaceChannels {
            space_id,
            channels: held,
            trashed: vec![gone; usize::from(trashed)],
        });
        let writes = updates_of(&drain(&sync), space_id.document_id());
        let entry = delete_dates(&admin, space_id).get(&gone).copied();
        assert_eq!(delete_dates(&admin, space_id)[&kept], None);
        (writes, entry)
    };
    let dated = (0, Some(Some(NOW)));
    let later = |span: ambre_core::TimeSpan<ambre_core::Ms>| {
        ambre_core::TimeSpan::<ambre_core::Ms>::new(span.get() + 1)
    };
    let past = later(month);
    let next_day = later(DAY);
    assert_eq!(settled(Role::Editor, past, false, false), dated);
    assert_eq!(settled(Role::Editor, past, false, true), dated);
    assert_eq!(settled(Role::Viewer, past, false, false), dated);
    assert_eq!(
        settled(Role::Editor, next_day, true, false),
        (1, Some(None))
    );
    assert_eq!(settled(Role::Editor, DAY, true, false), dated);
    assert_eq!(settled(Role::Viewer, next_day, true, false), dated);
}

/// The relay leaves out a channel no owner deleted. Its entry
/// stays, even for an admin whose catalogue holds another delete.
#[test]
fn an_entry_the_relay_leaves_out_with_no_delete_stays() {
    let (mut state, ui, sync) = harness();
    let space_id = created_space(&mut state, &ui, &sync);
    let (hidden, ..) = public_channel(&mut state, space_id, "budget", &ui, &sync);
    let (gone, ..) = public_channel(&mut state, space_id, "general", &ui, &sync);
    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::DeleteChannel {
            channel_id: gone,
            now: NOW,
        },
    });
    let (mut admin, ui, _sync) = member_client(&state, space_id, Role::Editor);
    tick(
        &mut admin,
        space_id,
        ambre_core::TimeSpan::<ambre_core::Ms>::new(40 * DAY.get()),
    );
    admin.handle_logic_event(LogicEvent::SpaceChannels {
        space_id,
        channels: Vec::new(),
        trashed: Vec::new(),
    });
    let dates = delete_dates(&admin, space_id);
    assert_eq!((dates[&hidden], dates[&gone]), (None, Some(NOW)));
    assert_eq!(shown_channels(&ui), [hidden]);
}

/// The relay may have deleted a channel and its answer be lost.
/// The entry keeps its date. An editor of the space asks no delete of a public
/// channel. A date another owner cleared as the relay deleted is written again.
#[test]
fn a_delete_writes_its_date_before_and_after_the_relay() {
    let (mut state, ui, sync) = harness();
    let space_id = created_space(&mut state, &ui, &sync);
    let (channel_id, ..) = public_channel(&mut state, space_id, "budget", &ui, &sync);
    let ask = LogicCommand::Space {
        space_id,
        command: SpaceCommand::DeleteChannel {
            channel_id,
            now: NOW,
        },
    };
    let (mut editor, _ui, sent) = member_client(&state, space_id, Role::Editor);
    drain(&sent);
    editor.handle_logic_command(ask.clone());
    assert!(drain(&sent).is_empty());

    state.handle_logic_command(ask.clone());
    state.handle_logic_event(LogicEvent::ChannelRequestFailed {
        channel_id,
        failure: ambre_bus::ApiFailure::NoAnswer,
    });
    assert_eq!(delete_dates(&state, space_id)[&channel_id], Some(NOW));

    state.handle_logic_command(ask);
    let space = state.rt().space(space_id).expect("an open space");
    let whole = space.snapshot().expect("snapshot");
    let payloads = [ambre_core::LoroPayloadRef::Snapshot(&whole)];
    let mut other = identified_space(SpaceState::open(space_id, &payloads).expect("open"));
    let cleared = other
        .clear_deleted(channel_id)
        .expect("clear")
        .expect("a delta");
    state.route(|m| {
        let delta = ambre_core::LoroPayloadRef::Delta(&cleared);
        m.apply_space_remote(space_id.document_id(), &[delta])
    });
    assert_eq!(delete_dates(&state, space_id)[&channel_id], None);
    drain(&sync);
    state.handle_logic_event(LogicEvent::ChannelDeleted { channel_id });
    assert_eq!(delete_dates(&state, space_id)[&channel_id], Some(NOW));
    assert_eq!(updates_of(&drain(&sync), space_id.document_id()), 1);
}

/// The relay says that a channel, then its space, went to the
/// trash. Each closes on the client of a member, who asked nothing. A restore
/// lists the channels of the user again, and asks the relay about each delete.
#[test]
fn a_member_loses_what_an_owner_put_in_the_trash_and_finds_it_again() {
    let (mut state, ui, sync) = harness();
    let space_id = created_space(&mut state, &ui, &sync);
    let (channel_id, meta, segment) = public_channel(&mut state, space_id, "budget", &ui, &sync);
    let told = |document_id, now| LogicEvent::DocumentTrash {
        document_id,
        state: now,
    };
    use ambre_bus::TrashState::{InTrash, Restored};
    state.handle_logic_event(told(meta, InTrash));
    assert!(!state.rt().channels().contains_key(&channel_id));
    let closed = drain(&sync);
    for document in [meta, segment] {
        assert!(closed.iter().any(
            |c| matches!(c, SyncCommand::CloseDocument { document_id } if *document_id == document)
        ));
    }
    assert!(drain(&ui).iter().any(|e| matches!(
        e,
        UiEvent::Channel { channel_id: id, event: ambre_murmure::message::MurmureEvent::Trashed }
            if *id == channel_id
    )));
    state.handle_logic_event(told(meta, Restored));
    let sent = drain(&sync);
    assert!(matches!(sent.as_slice(), [SyncCommand::ListMemberChannels]));

    state.handle_logic_event(told(space_id.document_id(), InTrash));
    assert!(state.rt().space(space_id).is_none());
    assert!(drain(&ui).iter().any(|e| matches!(
        e,
        UiEvent::Space { event: SpaceEvent::Trashed, space_id: s } if *s == space_id
    )));
}

/// The relay's notice ends a delete asked here as its answer would: the
/// sessions end and the view learns it.
/// The answer after it changes nothing. A channel this client did not
/// delete goes on the same notice, and the view learns it is gone.
#[test]
fn a_delete_ends_on_the_relays_notice() {
    let (mut state, ui, sync) = harness();
    let me = Id::<User>::mint();
    state.set_user(me);
    let space_id = created_space(&mut state, &ui, &sync);
    let (channel_id, meta, _) = public_channel(&mut state, space_id, "budget", &ui, &sync);
    let (other, other_meta, _) = public_channel(&mut state, space_id, "general", &ui, &sync);
    let removed = |document_id| LogicEvent::MemberRevoked {
        document_id,
        revoked_user_id: me,
    };

    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::DeleteChannel {
            channel_id,
            now: NOW,
        },
    });
    let _ = (drain(&sync), drain(&ui));
    state.handle_logic_event(LogicEvent::DocumentTrash {
        document_id: meta,
        state: ambre_bus::TrashState::InTrash,
    });
    let _ = drain(&sync);
    assert!(!state.rt().channels().contains_key(&channel_id));
    let shown = drain(&ui);
    assert!(shown.iter().any(|e| matches!(
        e,
        UiEvent::Space { event: SpaceEvent::ChannelDeleted { channel_id: id, .. }, .. }
            if *id == channel_id
    )));
    state.handle_logic_event(LogicEvent::ChannelDeleted { channel_id });
    assert!(drain(&sync).is_empty() && drain(&ui).is_empty());

    state.handle_logic_event(removed(other_meta));
    assert!(!state.rt().channels().contains_key(&other));
    assert_eq!(
        updates_of(&drain(&sync), space_id.document_id()),
        0,
        "only the owner unlists"
    );
    assert!(drain(&ui).iter().any(|e| matches!(
        e,
        UiEvent::Channel { channel_id: id, event: ambre_murmure::message::MurmureEvent::Left }
            if *id == other
    )));
}

/// The relay refuses the delete: the view is told, and the channel, its
/// sessions and its catalogue entry all stay as they were.
#[test]
fn a_refused_delete_keeps_the_channel_whole() {
    let (mut state, ui, sync) = harness();
    let space_id = created_space(&mut state, &ui, &sync);
    let (channel_id, ..) = public_channel(&mut state, space_id, "budget", &ui, &sync);
    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::DeleteChannel {
            channel_id,
            now: NOW,
        },
    });
    let _ = drain(&sync);
    state.handle_logic_event(LogicEvent::ChannelRequestFailed {
        channel_id,
        failure: ambre_bus::ApiFailure::refused(ambre_core::RefusalCode::Forbidden),
    });
    assert!(matches!(
        drain(&ui).as_slice(),
        [UiEvent::Space { event: SpaceEvent::ChannelFailed { channel_id: id, .. }, .. }]
            if *id == channel_id
    ));
    let sent = drain(&sync);
    assert_eq!(updates_of(&sent, space_id.document_id()), sent.len());
    assert_eq!(delete_dates(&state, space_id)[&channel_id], None);
    assert!(state.rt().channels().contains_key(&channel_id));
    assert_eq!(
        state
            .rt()
            .space(space_id)
            .expect("an open space")
            .sealed_key(channel_id),
        Ok(sealed(7))
    );

    // A late yes for a delete given up drops nothing either.
    state.handle_logic_event(LogicEvent::ChannelDeleted { channel_id });
    assert!(state.rt().channels().contains_key(&channel_id));
}

// --- Leaving a channel ---

/// A member leaves a public channel. Nothing changes before the relay
/// answers. Then the channel goes and each of its sessions ends, so the
/// Sync worker forgets their keys. The catalogue keeps listing it, and
/// nothing is written to the space.
#[test]
fn a_left_channel_leaves_the_client_once_the_relay_answers() {
    let (mut state, ui, sync) = harness();
    let space_id = created_space(&mut state, &ui, &sync);
    let (channel_id, meta, segment) = public_channel(&mut state, space_id, "budget", &ui, &sync);
    let (kept, ..) = public_channel(&mut state, space_id, "general", &ui, &sync);
    let before = state.rt().space(space_id).expect("an open space").version();

    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::LeaveChannel { channel_id },
    });
    // The leave names what the sealed `meta` names (`SYNC-320`).
    assert!(matches!(
        drain(&sync).as_slice(),
        [SyncCommand::LeaveChannel { channel_id: id, named, threads, .. }]
            if *id == channel_id && *named == [segment] && threads.is_empty()
    ));
    assert!(drain(&ui).is_empty(), "nothing shows before the answer");
    assert!(state.rt().channels().contains_key(&channel_id));

    state.handle_logic_event(LogicEvent::ChannelLeft { channel_id });
    let mut closed: Vec<Id<Document>> = drain(&sync)
        .iter()
        .map(|c| match c {
            SyncCommand::CloseDocument { document_id } => *document_id,
            other => panic!("only sessions end, got {other:?}"),
        })
        .collect();
    closed.sort_by_key(|d| *d.as_bytes());
    let mut expected = [meta, segment];
    expected.sort_by_key(|d| *d.as_bytes());
    assert_eq!(closed, expected, "both sessions end, and only theirs");
    assert!(!state.rt().channels().contains_key(&channel_id));
    assert!(state.rt().channels().contains_key(&kept));
    assert_eq!(
        state.rt().space(space_id).expect("an open space").version(),
        before
    );
    assert_eq!(
        state
            .rt()
            .space(space_id)
            .expect("an open space")
            .catalogue()
            .len(),
        2
    );
    assert!(matches!(
        drain(&ui).as_slice(),
        [UiEvent::Space { event: SpaceEvent::ChannelLeft { channel_id: id }, .. }]
            if *id == channel_id
    ));

    // An answer nobody here asked for drops nothing.
    state.handle_logic_event(LogicEvent::ChannelLeft { channel_id: kept });
    assert!(drain(&sync).is_empty());
    assert!(state.rt().channels().contains_key(&kept));
}

/// The view shows the channels of a space before the
/// space is open, after a reload. A user who leaves one then is heard: the
/// leave waits for the space, and leaves once. A space that closes first
/// drops it. It was dropped in each case, with no word to the user.
#[test]
fn a_leave_pressed_while_its_space_opens_leaves_once_it_is_open() {
    for closes in [false, true] {
        let (mut state, ui, sync) = harness();
        let created = created_space(&mut state, &ui, &sync);
        let (channel_id, ..) = public_channel(&mut state, created, "budget", &ui, &sync);
        let stored = state.rt().space(created).expect("an open space");
        let (space_id, payload) = (stored.space_id(), stored.snapshot().expect("snapshot"));
        state.handle_logic_command(LogicCommand::CloseSpace { space_id });
        state.handle_logic_command(LogicCommand::OpenSpace { space_id });
        let _ = (drain(&ui), drain(&sync));

        state.handle_logic_command(LogicCommand::Space {
            space_id,
            command: SpaceCommand::LeaveChannel { channel_id },
        });
        assert!(drain(&sync).is_empty(), "nothing leaves before the open");
        if closes {
            state.handle_logic_command(LogicCommand::CloseSpace { space_id });
            state.handle_logic_command(LogicCommand::OpenSpace { space_id });
        }
        state.grant_identity(space_id.document_id());
        state.handle_logic_event(LogicEvent::RemoteSnapshot {
            document_id: space_id.document_id(),
            covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
            payload,
        });
        ready(&mut state, space_id.document_id(), Role::Editor);
        let leaves = drain(&sync)
            .iter()
            .filter(
                |c| matches!(c, SyncCommand::LeaveChannel { channel_id: id, .. } if *id == channel_id),
            )
            .count();
        assert_eq!(leaves, usize::from(!closes));
    }
}

/// The relay tells this client its user left a channel,
/// from another client. The channel goes with its sessions, and the view
/// learns it. A removal of someone else, or from a document no channel
/// here holds, drops nothing. A leave asked here ends on the notice.
#[test]
fn a_leave_from_another_client_drops_the_channel_here() {
    let (mut state, ui, sync) = harness();
    let me = Id::<User>::mint();
    state.set_user(me);
    let space_id = created_space(&mut state, &ui, &sync);
    let (channel_id, meta, segment) = public_channel(&mut state, space_id, "budget", &ui, &sync);
    let (kept, kept_meta, _) = public_channel(&mut state, space_id, "general", &ui, &sync);
    let revoked = |document_id, revoked_user_id| LogicEvent::MemberRevoked {
        document_id,
        revoked_user_id,
    };

    state.handle_logic_event(revoked(kept_meta, Id::<User>::mint()));
    state.handle_logic_event(revoked(segment, me));
    assert!(
        drain(&sync).is_empty(),
        "a session ended for no leave of ours"
    );
    assert!(
        state.rt().channels().contains_key(&kept)
            && state.rt().channels().contains_key(&channel_id)
    );
    let _ = drain(&ui);

    state.handle_logic_event(revoked(meta, me));
    let mut closed: Vec<Id<Document>> = drain(&sync)
        .iter()
        .map(|c| match c {
            SyncCommand::CloseDocument { document_id } => *document_id,
            other => panic!("only sessions end, got {other:?}"),
        })
        .collect();
    closed.sort_by_key(|d| *d.as_bytes());
    let mut expected = [meta, segment];
    expected.sort_by_key(|d| *d.as_bytes());
    assert_eq!(closed, expected);
    assert!(!state.rt().channels().contains_key(&channel_id));
    assert!(state.rt().channels().contains_key(&kept));
    let told = drain(&ui);
    assert!(
        told.iter().any(|e| matches!(
            e,
            UiEvent::Channel { channel_id: id, event: ambre_murmure::message::MurmureEvent::Left }
                if *id == channel_id
        )),
        "the view was told {told:?}"
    );

    // A leave asked here ends on the notice. Its answer, lost after it,
    // changes nothing.
    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::LeaveChannel { channel_id: kept },
    });
    let _ = (drain(&sync), drain(&ui));
    state.handle_logic_event(revoked(kept_meta, me));
    assert!(!state.rt().channels().contains_key(&kept));
    assert!(
        drain(&sync)
            .iter()
            .all(|c| matches!(c, SyncCommand::CloseDocument { .. })),
        "only sessions end"
    );
    let told = drain(&ui);
    assert!(
        matches!(
            told.as_slice(),
            [UiEvent::Space { event: SpaceEvent::ChannelLeft { channel_id: id }, .. }, ..]
                if *id == kept
        ),
        "the view was told {told:?}"
    );
    state.handle_logic_event(LogicEvent::ChannelRequestFailed {
        channel_id: kept,
        failure: ambre_bus::ApiFailure::NoAnswer,
    });
    assert!(drain(&ui).is_empty(), "no failure shown for a leave done");
}

/// The relay refuses the leave: the view is told, and the channel and its
/// sessions stay as they were.
#[test]
fn a_refused_leave_keeps_the_channel_whole() {
    let (mut state, ui, sync) = harness();
    let space_id = created_space(&mut state, &ui, &sync);
    let (channel_id, ..) = public_channel(&mut state, space_id, "budget", &ui, &sync);

    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::LeaveChannel { channel_id },
    });
    let _ = drain(&sync);
    state.handle_logic_event(LogicEvent::ChannelRequestFailed {
        channel_id,
        failure: ambre_bus::ApiFailure::NoAnswer,
    });
    assert!(matches!(
        drain(&ui).as_slice(),
        [UiEvent::Space { event: SpaceEvent::ChannelFailed { channel_id: id, .. }, .. }]
            if *id == channel_id
    ));
    assert!(drain(&sync).is_empty(), "no session ends");
    assert!(state.rt().channels().contains_key(&channel_id));

    // A late yes for a leave given up drops nothing either.
    state.handle_logic_event(LogicEvent::ChannelLeft { channel_id });
    assert!(state.rt().channels().contains_key(&channel_id));
}

/// A delete and a leave still unanswered at the logout
/// belong to the user who asked them. Their late answers reach no view
/// and write nothing in the next session.
#[test]
fn a_logout_forgets_the_deletes_and_leaves_the_relay_has_not_answered() {
    let (mut state, ui, sync) = harness();
    let space_id = created_space(&mut state, &ui, &sync);
    let (deleted, ..) = public_channel(&mut state, space_id, "budget", &ui, &sync);
    let (left, ..) = public_channel(&mut state, space_id, "general", &ui, &sync);
    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::DeleteChannel {
            channel_id: deleted,
            now: NOW,
        },
    });
    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::LeaveChannel { channel_id: left },
    });
    state.handle_logic_command(LogicCommand::Rest {
        id: ambre_bus::next_request(),
        cmd: ambre_bus::RestCommand::Logout,
    });
    state.handle_logic_event(LogicEvent::Rest {
        id: None,
        evt: ambre_bus::RestEvent::SessionReady {
            user_id: Id::<ambre_core::id::User>::mint(),
            display_name: Validated::<ambre_core::DisplayName>::parse("bob").unwrap(),
            email: ambre_core::Email::from("bob@example.com"),
        },
    });
    let _ = (drain(&ui), drain(&sync));

    state.handle_logic_event(LogicEvent::ChannelDeleted {
        channel_id: deleted,
    });
    state.handle_logic_event(LogicEvent::ChannelLeft { channel_id: left });
    let shown = drain(&ui);
    assert!(shown.is_empty(), "a late answer reaches no view: {shown:?}");
    assert!(drain(&sync).is_empty(), "a late answer writes nothing");
}

#[test]
fn joining_a_channel_the_catalogue_does_not_list_asks_nothing() {
    let (mut state, ui, sync) = harness();
    let space_id = created_space(&mut state, &ui, &sync);
    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::JoinChannel {
            channel_id: Id::<Channel>::mint(),
        },
    });
    assert!(drain(&sync).is_empty());
    assert!(matches!(
        drain(&ui).as_slice(),
        [UiEvent::Space {
            event: SpaceEvent::ChannelFailed { .. },
            ..
        }]
    ));
}

#[test]
fn a_remote_catalogue_delta_reaches_the_open_space() {
    let space_id = Id::<Space>::mint();
    let mut alice =
        identified_space(SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create"));
    let first = alice.export_all().expect("export");
    let (mut bob, ui, sync) = harness();
    bob.handle_logic_command(LogicCommand::OpenSpace { space_id });
    bob.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: space_id.document_id(),
        delta: crate::remote_delta(1, first),
    });
    ready(&mut bob, space_id.document_id(), Role::Editor);
    let _ = (drain(&ui), drain(&sync));

    let listed = ChannelState::create(
        Id::<Channel>::mint(),
        ChannelType::Public,
        Some(&fit_name("general")),
        NOW,
    )
    .expect("channel");
    let delta = alice
        .list_channel(
            &listed,
            &Listing {
                topic: None,
                category: None,
                position: ambre_bus::Rank::FIRST,
                key: sealed(2),
            },
        )
        .expect("list");
    bob.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: space_id.document_id(),
        delta: crate::remote_delta(2, delta),
    });
    let (_, catalogue) = last_catalogue(&drain(&ui)).expect("the catalogue");
    assert_eq!(catalogue.len(), 1);
    assert_eq!(catalogue[0].name.as_str(), "general");
}

/// `AUTHOR-033`: a delta of an open space under a PeerID whose entry another session
/// registered is refused whole, and the catalogue stays as it was. The same delta under
/// the session that registered it lands.
#[test]
fn a_space_delta_under_a_peer_id_another_session_registered_is_refused() {
    let space_id = Id::<Space>::mint();
    let peer = crate::test_peer();
    let mut alice = SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create");
    alice
        .adopt_session(peer, ambre_core::Payload::from(&crate::test_entry(peer)))
        .expect("adopt");
    let first = alice.export_all().expect("export");
    let (mut bob, ui, sync) = harness();
    bob.handle_logic_command(LogicCommand::OpenSpace { space_id });
    bob.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: space_id.document_id(),
        delta: crate::remote_delta(1, first),
    });
    ready(&mut bob, space_id.document_id(), Role::Editor);
    let _ = (drain(&ui), drain(&sync));

    let listed = ChannelState::create(
        Id::<Channel>::mint(),
        ChannelType::Public,
        Some(&fit_name("general")),
        NOW,
    )
    .expect("channel");
    let delta = alice
        .list_channel(
            &listed,
            &Listing {
                topic: None,
                category: None,
                position: ambre_bus::Rank::FIRST,
                key: sealed(2),
            },
        )
        .expect("list");
    let mut claimed = crate::remote_delta(2, delta.clone());
    claimed.nonce = ambre_core::FixedBytes::from_array([9; 16]);
    bob.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: space_id.document_id(),
        delta: claimed,
    });
    assert!(
        last_catalogue(&drain(&ui)).is_none(),
        "a delta under a claimed PeerID changes nothing"
    );
    bob.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: space_id.document_id(),
        delta: crate::remote_delta(3, delta),
    });
    let (_, catalogue) = last_catalogue(&drain(&ui)).expect("the catalogue");
    assert_eq!(catalogue.len(), 1);
}

/// `AUTHOR-047`: a space delta whose signer the directory does not name reads
/// as missing, so the space snapshot stops below it.
#[test]
fn a_space_delta_of_an_unnamed_signer_stops_the_snapshot() {
    let space_id = Id::<Space>::mint();
    let document_id = space_id.document_id();
    let peer = crate::test_peer();
    let mut alice = SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create");
    alice
        .adopt_session(peer, ambre_core::Payload::from(&crate::test_entry(peer)))
        .expect("adopt");
    let first = alice.export_all().expect("export");
    let (mut bob, _ui, _sync) = harness();
    bob.handle_logic_command(LogicCommand::OpenSpace { space_id });
    bob.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id,
        delta: crate::remote_delta(1, first),
    });
    ready(&mut bob, document_id, Role::Editor);
    let category = alice
        .put_category(
            Id::<ambre_core::id::Category>::mint(),
            &fit_name("Teams"),
            ambre_bus::Rank::FIRST,
        )
        .expect("category");
    let unnamed = ambre_bus::SignedDelta {
        user: None,
        ..crate::remote_delta(2, category)
    };
    bob.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id,
        delta: unnamed.clone(),
    });
    bob.handle_logic_event(LogicEvent::RemoteUpdateBatch {
        document_id,
        deltas: vec![ambre_bus::SignedDelta {
            seq: ambre_core::Seq::<ambre_core::Relay>::new(3),
            ..unnamed
        }],
    });
    let (_, covered) = bob
        .route(|m| m.space_snapshot(document_id))
        .expect("an open space");
    assert_eq!(covered, ambre_core::Seq::<ambre_core::Relay>::new(1));
}

/// `AUTHOR-052`: a delta of a space waits on an operation nobody sent. Whether
/// it arrives before the space opens or after, no snapshot covers it, so a
/// reopen asks for it again. The user is told once, not per delta.
#[test]
fn a_space_delta_that_waits_stops_the_snapshot() {
    let space_id = Id::<Space>::mint();
    let document_id = space_id.document_id();
    let peer = crate::test_peer();
    let mut alice = SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create");
    alice
        .adopt_session(peer, ambre_core::Payload::from(&crate::test_entry(peer)))
        .expect("adopt");
    let first = alice.export_all().expect("export");
    let deliver = |bob: &mut LogicState, delta: ambre_bus::SignedDelta| {
        bob.handle_logic_event(LogicEvent::RemoteUpdate { document_id, delta });
    };
    for opened_first in [true, false] {
        let (mut bob, ui, _sync) = harness();
        bob.handle_logic_command(LogicCommand::OpenSpace { space_id });
        deliver(&mut bob, crate::remote_delta(1, first.clone()));
        if opened_first {
            ready(&mut bob, document_id, Role::Editor);
        }
        for seq in [2, 3] {
            deliver(&mut bob, crate::waiting_delta(seq, first.as_bytes()));
        }
        if !opened_first {
            ready(&mut bob, document_id, Role::Editor);
        }
        let (_, covered) = bob
            .route(|m| m.space_snapshot(document_id))
            .expect("an open space");
        assert_eq!(covered, ambre_core::Seq::<ambre_core::Relay>::new(1));
        assert_eq!(crate::unreadable(drain(&ui)), [document_id]);
    }
}

/// `AUTHOR-047`: the relay sends a client its own deltas back, and the first
/// ones of a new space return before the directory is read. The document
/// holds them, so they are no gap, and the snapshot covers them.
#[test]
fn an_own_delta_that_returns_unnamed_is_no_gap() {
    let (mut state, _ui, sync) = harness();
    let space_id = Id::<Space>::mint();
    let document_id = space_id.document_id();
    state.handle_logic_command(LogicCommand::CreateSpace {
        space_id,
        name: Validated::<Name>::parse("Acme").unwrap(),
        mark: acme_mark(),
        now: NOW,
    });
    state.grant_identity(document_id);
    ready(&mut state, document_id, Role::Owner);
    let sent: Vec<_> = drain(&sync)
        .into_iter()
        .filter_map(|command| match command {
            SyncCommand::SendUpdate { payload, .. } => Some(payload),
            _ => None,
        })
        .collect();
    assert!(!sent.is_empty(), "the creation sends the space");
    let last = sent.len() as u64;
    for (seq, payload) in (1..).zip(sent) {
        state.handle_logic_event(LogicEvent::RemoteUpdate {
            document_id,
            delta: ambre_bus::SignedDelta {
                user: None,
                ..crate::remote_delta(seq, payload)
            },
        });
    }
    let (_, covered) = state
        .route(|m| m.space_snapshot(document_id))
        .expect("an open space");
    assert_eq!(covered, ambre_core::Seq::<ambre_core::Relay>::new(last));
}

/// `AUTHOR-037`: a delta reaches a space before the space opens. Its PeerID carries an
/// entry another session registered, so the open leaves it out. The catalogue stays
/// as the registering session wrote it. The same delta under that session lands.
#[test]
fn a_space_delta_before_the_open_under_a_peer_id_another_session_registered_is_refused() {
    let space_id = Id::<Space>::mint();
    let peer = crate::test_peer();
    let mut alice = SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create");
    alice
        .adopt_session(peer, ambre_core::Payload::from(&crate::test_entry(peer)))
        .expect("adopt");
    let first = alice.export_all().expect("export");
    let listed = ChannelState::create(
        Id::<Channel>::mint(),
        ChannelType::Public,
        Some(&fit_name("general")),
        NOW,
    )
    .expect("channel");
    let delta = alice
        .list_channel(
            &listed,
            &Listing {
                topic: None,
                category: None,
                position: ambre_bus::Rank::FIRST,
                key: sealed(2),
            },
        )
        .expect("list");
    // Bob opens the space, and both deltas arrive before its document is ready.
    let listed_after_open = |nonce: [u8; 16]| {
        let (mut bob, ui, _sync) = harness();
        bob.handle_logic_command(LogicCommand::OpenSpace { space_id });
        bob.handle_logic_event(LogicEvent::RemoteUpdate {
            document_id: space_id.document_id(),
            delta: crate::remote_delta(1, first.clone()),
        });
        let mut second = crate::remote_delta(2, delta.clone());
        second.nonce = ambre_core::FixedBytes::from_array(nonce);
        bob.handle_logic_event(LogicEvent::RemoteUpdate {
            document_id: space_id.document_id(),
            delta: second,
        });
        ready(&mut bob, space_id.document_id(), Role::Editor);
        let (_, catalogue) = last_catalogue(&drain(&ui)).expect("the catalogue");
        catalogue.len()
    };
    assert_eq!(
        listed_after_open([9; 16]),
        0,
        "the claimed PeerID lists nothing"
    );
    assert_eq!(
        listed_after_open([0; 16]),
        1,
        "her own session lists the channel"
    );
}

/// `AUTHOR-037`: a replay that reaches a space before it opens is checked the same way.
#[test]
fn a_replayed_space_delta_before_the_open_under_a_claimed_peer_id_is_refused() {
    let space_id = Id::<Space>::mint();
    let peer = crate::test_peer();
    let mut alice = SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create");
    alice
        .adopt_session(peer, ambre_core::Payload::from(&crate::test_entry(peer)))
        .expect("adopt");
    let first = alice.export_all().expect("export");
    let listed = ChannelState::create(
        Id::<Channel>::mint(),
        ChannelType::Public,
        Some(&fit_name("general")),
        NOW,
    )
    .expect("channel");
    let delta = alice
        .list_channel(
            &listed,
            &Listing {
                topic: None,
                category: None,
                position: ambre_bus::Rank::FIRST,
                key: sealed(2),
            },
        )
        .expect("list");
    let (mut bob, ui, _sync) = harness();
    bob.handle_logic_command(LogicCommand::OpenSpace { space_id });
    bob.handle_logic_event(LogicEvent::RemoteUpdate {
        document_id: space_id.document_id(),
        delta: crate::remote_delta(1, first),
    });
    let mut claimed = crate::remote_delta(2, delta);
    claimed.nonce = ambre_core::FixedBytes::from_array([9; 16]);
    bob.apply_signed_batch(space_id.document_id(), vec![claimed]);
    ready(&mut bob, space_id.document_id(), Role::Editor);
    let (_, catalogue) = last_catalogue(&drain(&ui)).expect("the catalogue");
    assert!(catalogue.is_empty(), "the claimed PeerID lists nothing");
}

#[test]
fn closing_a_space_ends_its_session_and_forgets_it() {
    let (mut state, ui, sync) = harness();
    let space_id = created_space(&mut state, &ui, &sync);
    state.handle_logic_command(LogicCommand::CloseSpace { space_id });
    assert!(matches!(
        drain(&sync).as_slice(),
        [SyncCommand::CloseDocument { .. }]
    ));
    assert!(state.rt().spaces().next().is_none());
    let empty = ambre_core::Payload::<ambre_core::DeltaBytes>::default();
    assert!(!state.route(|m| m.apply_space_remote(
        space_id.document_id(),
        &[ambre_core::LoroPayloadRef::Delta(&empty)]
    )));
}

// --- The members of a space, and their presence ---

use ambre_bus::{MemberInfo, Request, RestCommand};
use ambre_core::Seq;
use ambre_murmure::PRESENCE_EXPIRY;
use ambre_murmure::message::{MemberView, Presence};

/// The member list of the last members event the view got.
fn last_members(shown: &[UiEvent]) -> Option<Vec<MemberView>> {
    shown.iter().rev().find_map(|e| match e {
        UiEvent::Space {
            event: SpaceEvent::Members { members },
            ..
        } => Some(members.clone()),
        _ => None,
    })
}

/// Every presence sample sent, with the document it went on.
fn samples(
    sent: &[SyncCommand],
) -> Vec<(
    Id<Document>,
    ambre_core::Payload<ambre_core::EphemeralBytes>,
)> {
    sent.iter()
        .filter_map(|c| match c {
            SyncCommand::SendEphemeral {
                document_id,
                payload,
            } => Some((*document_id, payload.clone())),
            _ => None,
        })
        .collect()
}

/// The member listing this thread asked for, with the document it names.
fn member_request(sent: &[SyncCommand]) -> Option<(Seq<Request>, Id<Document>)> {
    sent.iter().find_map(|c| match c {
        SyncCommand::Rest {
            id,
            cmd: RestCommand::ListDocumentMembers { document_id },
        } => Some((*id, *document_id)),
        _ => None,
    })
}

fn member(user_id: Id<User>, name: &str) -> MemberInfo {
    MemberInfo {
        user_id,
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse(name).unwrap(),
        email: ambre_core::Email::new(format!("{name}@example.org")),
        role: Role::Editor,
        standing: ambre_bus::MemberStanding::Verified,
        consent: ambre_bus::Consent::Accepted,
        avatar: None,
    }
}

/// A space the relay holds, opened with these members, and the channels
/// drained.
fn space_with(
    state: &mut LogicState,
    ui: &Receiver<UiEvent>,
    sync: &Receiver<SyncCommand>,
    members: Vec<MemberInfo>,
) -> Id<Space> {
    let space_id = Id::<Space>::mint();
    let stored = SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create");
    state.handle_logic_command(LogicCommand::OpenSpace { space_id });
    state.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id: space_id.document_id(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
        payload: (stored.snapshot().expect("snapshot")),
    });
    ready(state, space_id.document_id(), Role::Editor);
    state.handle_logic_event(LogicEvent::MembersChanged {
        document_id: space_id.document_id(),
        members,
    });
    state.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::RefreshPresence { now: NOW },
    });
    let _ = (drain(ui), drain(sync));
    space_id
}

fn sample_from(
    state: &mut LogicState,
    space_id: Id<Space>,
    from: Id<User>,
    payload: ambre_core::Payload<ambre_core::EphemeralBytes>,
) {
    state.handle_logic_event(LogicEvent::RemoteEphemeral {
        document_id: space_id.document_id(),
        from_user_id: from,
        payload,
    });
}

/// Opening a space sends this user's presence at once, on the space
/// document and on no other. Only the members of the space hold that
/// key, so no one outside it learns of the open.
#[test]
fn opening_a_space_sends_this_users_presence_on_its_document_alone() {
    let (mut state, _ui, sync) = harness();
    let space_id = Id::<Space>::mint();
    let stored = SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create");
    state.handle_logic_command(LogicCommand::OpenSpace { space_id });
    state.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id: space_id.document_id(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
        payload: (stored.snapshot().expect("snapshot")),
    });
    assert!(
        samples(&drain(&sync)).is_empty(),
        "no sample before the open"
    );
    ready(&mut state, space_id.document_id(), Role::Editor);
    assert_eq!(
        samples(&drain(&sync)),
        [(space_id.document_id(), ambre_murmure::presence_sample())]
    );
}

/// The member list is the relay's rows for the space document: Sync's
/// reading becomes a members event, never a service event of the view.
/// Listing them opens no other document.
#[test]
fn the_member_list_holds_the_rows_of_the_space_document_and_opens_nothing_else() {
    let (mut state, ui, sync) = harness();
    let space_id = Id::<Space>::mint();
    let stored = SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create");
    state.handle_logic_command(LogicCommand::OpenSpace { space_id });
    state.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id: space_id.document_id(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
        payload: (stored.snapshot().expect("snapshot")),
    });
    let _ = drain(&sync);
    ready(&mut state, space_id.document_id(), Role::Editor);
    let sent = drain(&sync);
    let (alice, bob) = (Id::<User>::mint(), Id::<User>::mint());
    state.handle_logic_event(LogicEvent::MembersChanged {
        document_id: space_id.document_id(),
        members: vec![member(bob, "Bob"), member(alice, "Alice")],
    });
    let shown = drain(&ui);
    assert!(!shown.iter().any(|e| matches!(e, UiEvent::Rest { .. })));
    let members = last_members(&shown).expect("a member list");
    let ids: Vec<Id<User>> = members.iter().map(|m| m.user_id).collect();
    assert_eq!(ids, [alice, bob]);
    assert!(members.iter().all(|m| m.presence == Presence::Offline));
    let opened = sent
        .iter()
        .chain(drain(&sync).iter())
        .filter(|c| matches!(c, SyncCommand::OpenDocument { .. }))
        .count();
    assert_eq!(opened, 0, "the list opens no document");
}

/// Each change of members Sync hands on replaces the rows of an open
/// space. A newcomer joins the list, and a member who left drops out.
#[test]
fn a_change_of_members_while_the_space_is_open_reads_the_rows_again() {
    let (mut state, ui, sync) = harness();
    let (alice, bob, carol) = (Id::<User>::mint(), Id::<User>::mint(), Id::<User>::mint());
    let space_id = space_with(
        &mut state,
        &ui,
        &sync,
        vec![member(alice, "Alice"), member(bob, "Bob")],
    );
    let changed = |members| LogicEvent::MembersChanged {
        document_id: space_id.document_id(),
        members,
    };
    state.handle_logic_event(changed(vec![member(alice, "Alice")]));
    state.handle_logic_event(changed(vec![
        member(alice, "Alice"),
        member(carol, "Carol"),
    ]));
    let members = last_members(&drain(&ui)).expect("a member list");
    let ids: Vec<Id<User>> = members.iter().map(|m| m.user_id).collect();
    assert_eq!(ids, [alice, carol]);

    // A document no space holds asks for nothing.
    state.handle_logic_event(LogicEvent::MembersChanged {
        document_id: Id::<Document>::mint(),
        members: Vec::new(),
    });
    assert!(member_request(&drain(&sync)).is_none());
    assert!(last_members(&drain(&ui)).is_none());
}

/// Holds `SYNC-151`: the rows a change of members hands on become the
/// list of an open space. It asks the relay for nothing more.
#[test]
fn a_change_of_members_hands_the_rows_and_costs_the_space_no_request() {
    let (mut state, ui, sync) = harness();
    let (alice, carol) = (Id::<User>::mint(), Id::<User>::mint());
    let space_id = space_with(&mut state, &ui, &sync, vec![member(alice, "Alice")]);

    state.handle_logic_event(LogicEvent::MembersChanged {
        document_id: space_id.document_id(),
        members: vec![member(alice, "Alice"), member(carol, "Carol")],
    });
    assert!(member_request(&drain(&sync)).is_none(), "no request");
    let members = last_members(&drain(&ui)).expect("a member list");
    let ids: Vec<Id<User>> = members.iter().map(|m| m.user_id).collect();
    assert_eq!(ids, [alice, carol]);
}

/// Opening a space asks the relay for no member rows. Rows Sync hands on while the space opens wait for it, and only
/// the last of them shows once it is open.
#[test]
fn an_opening_space_asks_for_no_rows_and_shows_the_last_ones_sync_read() {
    let (mut state, ui, sync) = harness();
    let (alice, bob) = (Id::<User>::mint(), Id::<User>::mint());
    let space_id = Id::<Space>::mint();
    let stored = SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create");
    state.handle_logic_command(LogicCommand::OpenSpace { space_id });
    let changed = |members| LogicEvent::MembersChanged {
        document_id: space_id.document_id(),
        members,
    };
    state.handle_logic_event(changed(vec![member(alice, "Alice")]));
    state.handle_logic_event(changed(vec![member(alice, "Alice"), member(bob, "Bob")]));
    assert!(
        last_members(&drain(&ui)).is_none(),
        "nothing before the open"
    );

    state.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id: space_id.document_id(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
        payload: (stored.snapshot().expect("snapshot")),
    });
    ready(&mut state, space_id.document_id(), Role::Editor);
    assert!(member_request(&drain(&sync)).is_none(), "no listing asked");
    let members = last_members(&drain(&ui)).expect("the rows at open");
    let ids: Vec<Id<User>> = members.iter().map(|m| m.user_id).collect();
    assert_eq!(ids, [alice, bob]);
}

/// A sample turns its member online, and gets this user's sample back
/// once, so the newcomer sees who is online without waiting a refresh
/// period. A second sample of the same member asks nothing more.
#[test]
fn a_sample_shows_its_member_online_and_a_newcomer_is_answered_once() {
    let (mut state, ui, sync) = harness();
    let bob = Id::<User>::mint();
    let space_id = space_with(&mut state, &ui, &sync, vec![member(bob, "Bob")]);
    sample_from(&mut state, space_id, bob, ambre_murmure::presence_sample());
    let members = last_members(&drain(&ui)).expect("a member list");
    assert_eq!(members[0].presence, Presence::Online);
    assert_eq!(samples(&drain(&sync)).len(), 1, "one answer");

    sample_from(&mut state, space_id, bob, ambre_murmure::presence_sample());
    assert!(drain(&ui).is_empty());
    assert!(samples(&drain(&sync)).is_empty());
}

/// A member whose last sample is older than the expiry shows offline at
/// the next tick, and each tick sends this user's sample.
#[test]
fn a_member_with_no_sample_within_the_expiry_shows_offline() {
    let (mut state, ui, sync) = harness();
    let bob = Id::<User>::mint();
    let space_id = space_with(&mut state, &ui, &sync, vec![member(bob, "Bob")]);
    sample_from(&mut state, space_id, bob, ambre_murmure::presence_sample());
    let _ = (drain(&ui), drain(&sync));

    let tick = |state: &mut LogicState, offset: u64| {
        state.handle_logic_command(LogicCommand::Space {
            space_id,
            command: SpaceCommand::RefreshPresence {
                now: Instant::<Authored>::new(NOW.get() + offset),
            },
        });
    };
    tick(&mut state, PRESENCE_EXPIRY.get());
    assert!(last_members(&drain(&ui)).is_none(), "Bob is still online");
    assert_eq!(samples(&drain(&sync)).len(), 1);

    tick(&mut state, PRESENCE_EXPIRY.get() + 1);
    let members = last_members(&drain(&ui)).expect("a member list");
    assert_eq!(members[0].presence, Presence::Offline);
    assert_eq!(samples(&drain(&sync)).len(), 1);
}

/// The relay's word that a member left turns them offline at once. The
/// departure of another tab of this user turns no
/// one offline: this tab answers with its sample.
#[test]
fn a_departure_turns_its_member_offline_and_another_tab_of_this_user_answers() {
    let (mut state, ui, sync) = harness();
    let (me, bob) = (Id::<User>::mint(), Id::<User>::mint());
    state.set_user(me);
    let space_id = space_with(
        &mut state,
        &ui,
        &sync,
        vec![member(me, "Me"), member(bob, "Bob")],
    );
    sample_from(&mut state, space_id, bob, ambre_murmure::presence_sample());
    let _ = (drain(&ui), drain(&sync));

    state.handle_logic_event(LogicEvent::PeerLeft {
        document_id: space_id.document_id(),
        user_id: bob,
    });
    let members = last_members(&drain(&ui)).expect("a member list");
    let presence = |id: Id<User>| members.iter().find(|m| m.user_id == id).map(|m| m.presence);
    assert_eq!(presence(bob), Some(Presence::Offline));
    assert_eq!(presence(me), Some(Presence::Online));

    state.handle_logic_event(LogicEvent::PeerLeft {
        document_id: space_id.document_id(),
        user_id: me,
    });
    assert!(drain(&ui).is_empty());
    assert_eq!(samples(&drain(&sync)).len(), 1, "this tab answers");
}

/// An ephemeral that is no presence sample is dropped without an error,
/// and changes nothing.
#[test]
fn a_sample_that_does_not_decode_is_dropped() {
    let (mut state, ui, sync) = harness();
    let bob = Id::<User>::mint();
    let space_id = space_with(&mut state, &ui, &sync, vec![member(bob, "Bob")]);
    sample_from(
        &mut state,
        space_id,
        bob,
        ambre_core::Payload::<ambre_core::EphemeralBytes>::new(vec![9, 9, 9]),
    );
    assert!(drain(&ui).is_empty());
    assert!(drain(&sync).is_empty());
}

// --- The last owner leaving ---

/// `member` at `role`.
fn at(user_id: Id<User>, role: Role) -> MemberInfo {
    MemberInfo {
        role,
        ..member(user_id, "m")
    }
}

/// The Logic thread names no successor by itself: the leave of an only owner
/// goes as the view asked it, and the relay refuses it. The dialog of the
/// departure asks who comes next (the Murmure spaces spec).
#[test]
fn the_leave_of_an_only_owner_names_nobody_in_their_place() {
    let me = Id::<User>::from_bytes([5; 16]);
    let other = Id::<User>::from_bytes([6; 16]);
    let (mut state, ui, sync) = harness();
    state.set_user(me);
    let rows = vec![at(me, Role::Owner), at(other, Role::Editor)];
    let document_id = space_with(&mut state, &ui, &sync, rows).document_id();
    let leave = ambre_bus::next_request();
    state.handle_logic_command(LogicCommand::Rest {
        id: leave,
        cmd: RestCommand::LeaveDocument { document_id },
    });
    assert!(matches!(
        drain(&sync).as_slice(),
        [SyncCommand::Rest { id, cmd: RestCommand::LeaveDocument { document_id: d } }]
            if *id == leave && *d == document_id
    ));
}

/// The relay's notice that this user left a space, or lost it, closes the
/// space and tells the view once. Another user's removal, or a document
/// no space holds, changes nothing (the Murmure spaces spec).
#[test]
fn a_space_the_user_lost_closes_and_the_view_learns_it() {
    let (mut state, ui, sync) = harness();
    let me = Id::<User>::mint();
    state.set_user(me);
    let space_id = created_space(&mut state, &ui, &sync);
    let revoked = |document_id, revoked_user_id| LogicEvent::MemberRevoked {
        document_id,
        revoked_user_id,
    };
    state.handle_logic_event(revoked(space_id.document_id(), Id::<User>::mint()));
    state.handle_logic_event(revoked(Id::<Document>::mint(), me));
    assert!(state.rt().space(space_id).is_some(), "kept");
    assert!(drain(&sync).is_empty());
    let _ = drain(&ui);

    state.handle_logic_event(revoked(space_id.document_id(), me));
    assert!(state.rt().space(space_id).is_none());
    assert!(matches!(
        drain(&sync).as_slice(),
        [SyncCommand::CloseDocument { document_id }] if *document_id == space_id.document_id()
    ));
    let left = |shown: &[UiEvent]| {
        shown
            .iter()
            .filter(|e| {
                matches!(e, UiEvent::Space { space_id: s, event: SpaceEvent::Left } if *s == space_id)
            })
            .count()
    };
    assert_eq!(left(&drain(&ui)), 1);
    state.handle_logic_event(revoked(space_id.document_id(), me));
    assert_eq!(left(&drain(&ui)), 0, "once");
}

/// Mallory lists Bob's direct message, and a public channel of another
/// space, in a space she edits. Bob reads her space, and neither open
/// follows her entry. Sync is handed no key of hers, and no channel is
/// marked listed in her space.
#[test]
fn a_catalogue_entry_of_another_space_opens_nothing() {
    let theirs = Id::<Space>::mint();
    let mut mallory =
        identified_space(SpaceState::create(theirs, &fit_name("Mallory"), NOW).expect("create"));
    let home = Id::<Space>::mint();
    let [direct, public] = ["us", "general"].map(|name| {
        ChannelState::create(
            Id::<Channel>::mint(),
            ChannelType::Public,
            Some(&fit_name(name)),
            NOW,
        )
        .expect("channel")
    });
    for channel in [&direct, &public] {
        let listing = Listing {
            topic: None,
            category: None,
            position: ambre_bus::Rank::FIRST,
            key: sealed(7),
        };
        mallory.list_channel(channel, &listing).expect("list");
    }
    let (mut bob, _ui, sync) = harness();
    bob.handle_logic_event(LogicEvent::MemberChannels {
        channels: vec![
            ambre_bus::MemberChannel {
                channel_id: direct.channel_id(),
                place: ambre_bus::ChannelPlace::Direct,
                members: None,
            },
            ambre_bus::MemberChannel {
                channel_id: public.channel_id(),
                place: ambre_bus::ChannelPlace::Public(home),
                members: None,
            },
        ],
        spaces: vec![theirs, home],
        names: Vec::new(),
        peers: Vec::new(),
        metas: Vec::new(),
    });
    read_space(&mut bob, &mallory);
    let _ = drain(&sync);
    for channel in [&direct, &public] {
        bob.handle_logic_command(LogicCommand::OpenChannel {
            channel_id: channel.channel_id(),
        });
    }
    let sent = drain(&sync);
    assert_eq!(reopened(&sent), vec![(None, None), (None, None)]);
    assert!(
        !sent
            .iter()
            .any(|c| matches!(c, SyncCommand::MarkChannelListed { .. })),
        "a channel was marked listed in a space it does not belong to"
    );
}

/// `AUTHOR-047`, end to end over the trim of the relay. Bob, an admin, added
/// a category, then left. Alice had added one after his. She reloaded under a
/// directory that no longer names him, so she lacks both. Her snapshot,
/// which she confirms alone, must cover neither: she reads both again once
/// her directory names Bob, and so does another member.
#[test]
fn the_catalogue_entries_an_admin_lacks_outlive_the_trim_of_the_relay() {
    let space_id = Id::<Space>::mint();
    let document_id = space_id.document_id();
    let owner =
        identified_space(SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create"));
    let created = owner.export_all().expect("export");
    let mut relay = crate::KeptDeltas::default();
    relay.push(crate::remote_delta(1, created.clone()).peer, created);
    let mut writers = Vec::new();
    for name in ["Of Bob", "Of Alice"] {
        let held: Vec<_> = relay.past(ambre_core::Seq::<ambre_core::Relay>::ZERO, None);
        let payloads: Vec<_> = held
            .iter()
            .map(|delta| ambre_core::LoroPayloadRef::Delta(&delta.payload))
            .collect();
        let mut writer = identified_space(SpaceState::open(space_id, &payloads).expect("open"));
        let entry = writer
            .put_category(
                Id::<Category>::mint(),
                &fit_name(name),
                ambre_bus::Rank::FIRST,
            )
            .expect("category");
        let peer = crate::remote_delta(1, entry.clone()).peer;
        relay.push(peer, entry);
        writers.push(peer);
    }
    let [bob, alice] = writers[..] else {
        panic!("two writers");
    };
    let names =
        |start: Option<&ambre_core::Payload<ambre_core::SnapshotBytes>>, covered, deltas| {
            let (mut state, ui, _sync) = harness();
            state.handle_logic_command(LogicCommand::OpenSpace { space_id });
            if let Some(payload) = start {
                state.handle_logic_event(LogicEvent::RemoteSnapshot {
                    document_id,
                    covered_seq: covered,
                    payload: payload.clone(),
                });
            }
            state.handle_logic_event(LogicEvent::RemoteUpdateBatch {
                document_id,
                deltas,
            });
            ready(&mut state, document_id, Role::Editor);
            let shown = drain(&ui).into_iter().rev().find_map(|event| match event {
                UiEvent::Space {
                    event: SpaceEvent::Catalogue { categories, .. },
                    ..
                } => Some(categories),
                _ => None,
            });
            let mut names: Vec<String> = shown
                .unwrap_or_default()
                .iter()
                .map(|category| category.name.as_str().to_owned())
                .collect();
            names.sort_unstable();
            (state, names)
        };
    let zero = ambre_core::Seq::<ambre_core::Relay>::ZERO;
    let (mut reloaded, lacking) = names(None, zero, relay.past(zero, Some(bob)));
    assert!(lacking.is_empty(), "both entries are lacking: {lacking:?}");
    let (snapshot, covered) = reloaded
        .route(|m| m.space_snapshot(document_id))
        .expect("an open space");
    relay.trim_self(covered, alice);

    let (_, own) = names(Some(&snapshot), covered, relay.past(covered, None));
    let (_, other) = names(None, zero, relay.past(zero, None));
    assert_eq!(
        (own, other),
        (
            vec!["Of Alice".to_owned(), "Of Bob".to_owned()],
            vec!["Of Alice".to_owned(), "Of Bob".to_owned()]
        ),
        "Alice's next open, then another member's"
    );
}

/// A member that opens `space_id` from `snapshot`, then reads `deltas`. Answers
/// also the names of the categories shown.
fn reader_of(
    space_id: Id<Space>,
    snapshot: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    covered: u64,
    deltas: Vec<ambre_bus::SignedDelta>,
) -> (LogicState, Receiver<SyncCommand>, Vec<String>) {
    let (mut state, ui, sync) = harness();
    let document_id = space_id.document_id();
    state.handle_logic_command(LogicCommand::OpenSpace { space_id });
    state.handle_logic_event(LogicEvent::RemoteSnapshot {
        document_id,
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(covered),
        payload: snapshot.clone(),
    });
    ready(&mut state, document_id, Role::Editor);
    if !deltas.is_empty() {
        state.handle_logic_event(LogicEvent::RemoteUpdateBatch {
            document_id,
            deltas,
        });
    }
    let categories = drain(&ui)
        .into_iter()
        .rev()
        .find_map(|event| match event {
            UiEvent::Space {
                event: SpaceEvent::Catalogue { categories, .. },
                ..
            } => Some(categories),
            _ => None,
        })
        .expect("the catalogue");
    drain(&sync);
    let mut names: Vec<String> = categories
        .iter()
        .map(|category| category.name.as_str().to_owned())
        .collect();
    names.sort_unstable();
    (state, sync, names)
}

/// The verdict of a member on a snapshot of a space another member uploaded.
fn space_verdict(
    (state, sync, _): &mut (LogicState, Receiver<SyncCommand>, Vec<String>),
    document_id: Id<Document>,
    covered: u64,
    payload: ambre_core::Payload<ambre_core::SnapshotBytes>,
) -> ambre_bus::SnapshotVerdict {
    state.handle_logic_event(LogicEvent::PendingSnapshot {
        document_id,
        snapshot_id: Id::<ambre_core::id::Snapshot>::mint(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(covered),
        payload,
        purpose: ambre_bus::SnapshotPurpose::Confirm,
    });
    drain(sync)
        .into_iter()
        .find_map(|command| match command {
            SyncCommand::SnapshotVerdict { verdict, .. } => Some(verdict),
            _ => None,
        })
        .expect("a verdict")
}

/// A member who left sealed the snapshot a space
/// opens from. Ada seals a new one, while an edit of hers has no number yet.
/// Dave confirms it, so Carol, who holds nothing, opens from it. One that
/// drops a numbered entry is a mismatch, and one that holds an entry Dave
/// never read is left unchecked.
#[test]
fn a_member_confirms_the_space_snapshot_another_sealed() {
    let space_id = Id::<Space>::mint();
    let document_id = space_id.document_id();
    let peer = crate::test_peer();
    let founded = |name: &str| {
        let mut space = SpaceState::create(space_id, &fit_name(name), NOW).expect("create");
        space
            .adopt_session(peer, ambre_core::Payload::from(&crate::test_entry(peer)))
            .expect("adopt");
        space
    };
    let mut writer = founded("Acme");
    let start = writer.snapshot().expect("a snapshot");
    let put = |writer: &mut SpaceState, name: &str| {
        writer
            .put_category(
                Id::<Category>::mint(),
                &fit_name(name),
                ambre_bus::Rank::FIRST,
            )
            .expect("category")
    };
    put(&mut writer, "Folded");
    let past = writer.snapshot().expect("the snapshot of the past member");
    let second = crate::remote_delta(4, put(&mut writer, "Numbered"));
    let mut dave = reader_of(space_id, &past, 3, vec![second.clone()]);
    let mut ada = reader_of(space_id, &past, 3, vec![second.clone()]);
    let numbered = ["Folded".to_owned(), "Numbered".to_owned()];
    assert_eq!(ada.2, numbered);

    ada.0.grant_identity(document_id);
    ada.0.handle_logic_command(LogicCommand::Space {
        space_id,
        command: SpaceCommand::AddCategory {
            category_id: Id::<Category>::mint(),
            name: Validated::<Name>::parse("Unnumbered").expect("a name"),
            position: ambre_bus::Rank::FIRST,
        },
    });
    let third = drain(&ada.1)
        .into_iter()
        .find_map(|command| match command {
            SyncCommand::SendUpdate { payload, .. } => Some(crate::remote_delta(5, payload)),
            _ => None,
        })
        .expect("the edit leaves");
    let (sealed, covered) = ada
        .0
        .route(|m| m.space_snapshot(document_id))
        .expect("an open space");
    assert_eq!(covered.get(), 4);
    let forged = {
        let mut forger =
            identified_space(SpaceState::open(space_id, &[(&sealed).into()]).expect("open"));
        put(&mut forger, "Forged");
        forger.snapshot().expect("a snapshot")
    };
    assert_eq!(
        space_verdict(&mut dave, document_id, 3, past.clone()),
        ambre_bus::SnapshotVerdict::Match { extras: Vec::new() },
        "the snapshot Dave opened from"
    );
    // The same operations by number, with other words in them.
    let rewritten = {
        let mut forger = founded("Evil");
        put(&mut forger, "Folded");
        put(&mut forger, "Numbered");
        forger.snapshot().expect("a snapshot")
    };
    for (wrong, verdict) in [
        (past.clone(), ambre_bus::SnapshotVerdict::Mismatch),
        (rewritten, ambre_bus::SnapshotVerdict::Mismatch),
        (forged, ambre_bus::SnapshotVerdict::Unchecked),
        (start, ambre_bus::SnapshotVerdict::Unchecked),
    ] {
        assert_eq!(space_verdict(&mut dave, document_id, 4, wrong), verdict);
    }
    assert_eq!(
        space_verdict(&mut dave, document_id, 5, sealed.clone()),
        ambre_bus::SnapshotVerdict::Unchecked,
        "a number Dave lacks"
    );
    assert_eq!(
        space_verdict(&mut dave, document_id, 4, sealed.clone()),
        ambre_bus::SnapshotVerdict::Match { extras: Vec::new() }
    );
    assert_eq!(
        space_verdict(&mut dave, document_id, 3, past.clone()),
        ambre_bus::SnapshotVerdict::Unchecked,
        "below the snapshot Dave confirmed"
    );
    let (_, _, read) = reader_of(space_id, &sealed, 4, Vec::new());
    assert_eq!(read, numbered, "Carol, who holds nothing");

    // Ada goes away here. Her edit gets its number, and nobody loses it,
    // whether her snapshot was confirmed or not.
    let whole = ["Folded", "Numbered", "Unnumbered"].map(str::to_owned);
    let (_, _, confirmed) = reader_of(space_id, &sealed, 4, vec![third.clone()]);
    let (_, _, pending) = reader_of(space_id, &past, 3, vec![second, third]);
    assert_eq!(
        (confirmed.as_slice(), pending.as_slice()),
        (&whole[..], &whole[..])
    );
}

/// A member writes over the header of a space, which every client refuses. The
/// snapshot of the space covers that delta without it, and another member
/// confirms it. With no delta numbered, a space seals nothing.
#[test]
fn a_refused_space_delta_stops_no_snapshot() {
    let space_id = Id::<Space>::mint();
    let document_id = space_id.document_id();
    let writer =
        identified_space(SpaceState::create(space_id, &fit_name("Acme"), NOW).expect("create"));
    let start = writer.snapshot().expect("a snapshot");
    let hostile = {
        let doc = loro::LoroDoc::new();
        let peer = crate::test_peer();
        doc.set_peer_id(peer.get()).expect("a peer");
        doc.import(start.as_bytes()).expect("import");
        let before = doc.oplog_vv();
        doc.get_map("header").insert("kind", "meta").expect("write");
        doc.commit();
        let update = doc
            .export(loro::ExportMode::updates(&before))
            .expect("export");
        ambre_core::Payload::<ambre_core::DeltaBytes>::new(update)
    };
    let read = || {
        let delta = crate::remote_delta(2, hostile.clone());
        reader_of(space_id, &start, 1, vec![delta])
    };
    let (mut ada, mut dave) = (read(), read());
    let (sealed, covered) = ada
        .0
        .route(|m| m.space_snapshot(document_id))
        .expect("an open space");
    assert_eq!(covered.get(), 2);
    assert_eq!(
        space_verdict(&mut dave, document_id, 2, sealed),
        ambre_bus::SnapshotVerdict::Match { extras: Vec::new() }
    );

    let (mut state, ui, sync) = harness();
    let fresh = created_space(&mut state, &ui, &sync);
    assert!(
        state
            .route(|m| m.space_snapshot(fresh.document_id()))
            .is_none()
    );
}

/// `AUTHOR-050`: the open of a space holds back the snapshot its author
/// confirmed alone. It is ready once this thread answers. A space with no verdict never opens.
#[test]
fn a_held_snapshot_of_an_opening_space_is_answered() {
    let (mut bob, _ui, sync) = harness();
    let alice = identified_space(
        SpaceState::create(Id::<Space>::mint(), &fit_name("Acme"), NOW).expect("create"),
    );
    let document_id = alice.space_id().document_id();
    bob.handle_logic_command(LogicCommand::OpenSpace {
        space_id: alice.space_id(),
    });
    drain(&sync);
    bob.handle_logic_event(LogicEvent::PendingSnapshot {
        document_id,
        snapshot_id: Id::<ambre_core::id::Snapshot>::mint(),
        covered_seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
        payload: alice.snapshot().expect("snapshot"),
        purpose: ambre_bus::SnapshotPurpose::Open,
    });
    let sent = drain(&sync);
    assert!(
        matches!(sent.as_slice(), [SyncCommand::SnapshotVerdict { document_id: d, .. }]
            if *d == document_id),
        "{sent:?}"
    );
}
