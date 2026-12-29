//! What an open channel or space does with a snapshot of a newer version the
//! relay serves (`SCHEMA-006`, `SCHEMA-008`). Each document of Murmure takes
//! the path of the relay.

use super::*;
use ambre_bus::conduit::Receiver;
use ambre_bus::{Authored, Instant};
use ambre_core::crdt::{CrdtName as _, FoundationRoot};
use ambre_core::schema::MetaKey;
use ambre_core::{Name, Payload, Relay, Seq, SnapshotBytes, Validated};
use ambre_murmure::message::{Confirmation, MessageDraft, MurmureCommand};
use ambre_murmure::{ChannelState, ChannelType};
use loro::{ExportMode, LoroDoc};

const NOW: Instant<Authored> = Instant::<Authored>::new(1_700_000_000_000);

/// The version of a build that does not exist yet.
const NEWER: i64 = 999;

/// The thread, and what it sends the Sync worker.
struct Rig {
    state: LogicState,
    sync: Receiver<SyncCommand>,
}

impl Rig {
    fn new() -> Self {
        let (to_ui, ui) = test_link();
        let (to_sync, sync) = test_link();
        let (to_persist, persist) = test_link();
        std::mem::forget((ui, persist));
        let mut state = LogicState::new(to_ui, to_sync, to_persist);
        state.rt_mut().set_user(Id::<ambre_core::id::User>::mint());
        Self { state, sync }
    }

    /// The relay serves `document_id` as a newer build moved it, while it is
    /// open here.
    fn serve_newer(&mut self, document_id: Id<Document>, held: &Payload<SnapshotBytes>) {
        self.state.handle_logic_event(LogicEvent::RemoteSnapshot {
            document_id,
            payload: moved_to_newer(held),
            covered_seq: Seq::<Relay>::new(5),
        });
        self.sync.try_iter().for_each(drop);
    }

    /// Whether the thread hands the relay a snapshot of `document_id`, once
    /// the relay asks for one.
    fn uploads(&mut self, document_id: Id<Document>) -> usize {
        self.state
            .handle_logic_event(LogicEvent::SnapshotNeeded { document_id });
        self.sync
            .try_iter()
            .filter(|sent| matches!(sent, SyncCommand::SendSnapshot { .. }))
            .count()
    }
}

/// `held` once a build of [`NEWER`] opened it: its migration writes the
/// version under the identity no session has.
fn moved_to_newer(held: &Payload<SnapshotBytes>) -> Payload<SnapshotBytes> {
    let doc = LoroDoc::new();
    let _ = doc
        .import(held.as_bytes())
        .expect("the held document reads");
    doc.set_peer_id(ambre_crdt::version::migration_identity(&doc).get())
        .expect("a PeerID");
    doc.get_map(FoundationRoot::Meta.as_str())
        .insert(MetaKey::SchemaVersion.as_str(), NEWER)
        .expect("a register");
    doc.commit();
    Payload::<SnapshotBytes>::new(doc.export(ExportMode::Snapshot).expect("a snapshot"))
}

/// The version `doc` carries.
fn version_of(doc: &LoroDoc) -> i64 {
    ambre_crdt::version::read(doc)
        .expect("a version")
        .get()
        .into()
}

/// A channel open with one message, its `meta` and its active segment.
fn open_channel(rig: &mut Rig) -> (Id<Channel>, [Id<Document>; 2]) {
    let channel_id = Id::<Channel>::mint();
    let channel = ChannelState::create(channel_id, ChannelType::Public, None, NOW).expect("create");
    let documents = [
        channel.meta_id().document_id(),
        channel.active_id().document_id(),
    ];
    rig.state.hold_channel(channel);
    assert_eq!(send(rig, channel_id), 1, "an open channel sends");
    (channel_id, documents)
}

/// Send a message in `channel_id`, and count the deltas that leave.
fn send(rig: &mut Rig, channel_id: Id<Channel>) -> usize {
    rig.state.handle_logic_command(LogicCommand::Channel {
        channel_id,
        command: MurmureCommand::SendMessage {
            draft: MessageDraft {
                text: "one".to_owned(),
                mentions: Vec::new(),
                styles: Vec::new(),
            },
            attachments: Vec::new(),
            now: NOW,
            confirmed: Confirmation::Unconfirmed,
        },
    });
    rig.sync
        .try_iter()
        .filter(|sent| matches!(sent, SyncCommand::SendUpdate { .. }))
        .count()
}

/// The document of the open channel, read from its snapshot.
fn held(rig: &Rig, channel_id: Id<Channel>, document_id: Id<Document>) -> LoroDoc {
    let channel = rig.state.rt().channels().get(&channel_id);
    read(
        &channel
            .expect("the channel is open")
            .snapshot(document_id)
            .expect("a snapshot"),
    )
}

fn read(payload: &Payload<SnapshotBytes>) -> LoroDoc {
    let doc = LoroDoc::new();
    let _ = doc.import(payload.as_bytes()).expect("the snapshot reads");
    doc
}

fn stored(doc: &LoroDoc) -> Payload<SnapshotBytes> {
    Payload::<SnapshotBytes>::new(doc.export(ExportMode::Snapshot).expect("a snapshot"))
}

/// A newer `meta` or segment reaches a channel already open. The channel
/// keeps the state it reads, and gives the relay no snapshot of it.
#[test]
fn an_open_channel_refuses_a_newer_document_the_relay_serves() {
    for at in [0, 1] {
        let mut rig = Rig::new();
        let (channel_id, documents) = open_channel(&mut rig);
        let document_id = documents[at];
        let before = stored(&held(&rig, channel_id, document_id));
        let version = version_of(&held(&rig, channel_id, document_id));
        rig.serve_newer(document_id, &before);
        assert_eq!(
            version_of(&held(&rig, channel_id, document_id)),
            version,
            "document {at} took a state this build cannot read"
        );
        assert_eq!(
            rig.uploads(document_id),
            0,
            "document {at}: an older state left to replace the newer one"
        );
    }
}

/// A message written after the refusal would extend a document this build
/// cannot read.
#[test]
fn a_channel_of_a_newer_segment_sends_no_message() {
    let mut rig = Rig::new();
    let (channel_id, [_, active]) = open_channel(&mut rig);
    let before = stored(&held(&rig, channel_id, active));
    rig.serve_newer(active, &before);
    assert_eq!(send(&mut rig, channel_id), 0);
}

/// A space already open keeps the state it reads, and gives the relay no
/// snapshot of it.
#[test]
fn an_open_space_refuses_a_newer_document_the_relay_serves() {
    let mut rig = Rig::new();
    let space_id = Id::<ambre_core::id::Space>::mint();
    let document_id = space_id.document_id();
    rig.state.handle_logic_command(LogicCommand::CreateSpace {
        space_id,
        name: Validated::<Name>::parse("Acme").expect("a name"),
        mark: ambre_bus::SpaceMark {
            initials: Validated::<ambre_bus::SpaceInitials>::parse("AC").expect("initials"),
            colour: ambre_bus::SpaceColour::Teal,
        },
        now: NOW,
    });
    rig.state.grant_identity(document_id);
    rig.state.handle_logic_event(LogicEvent::DocumentReady {
        document_id,
        role: Role::Owner,
    });
    let doc = |rig: &Rig| {
        let space = rig.state.rt().space(space_id).expect("the space");
        read(&space.snapshot().expect("a snapshot"))
    };
    let version = version_of(&doc(&rig));
    let before = stored(&doc(&rig));
    rig.serve_newer(document_id, &before);
    assert_eq!(version_of(&doc(&rig)), version);
    assert_eq!(rig.uploads(document_id), 0);
}
