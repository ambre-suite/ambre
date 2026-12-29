use super::*;
use crate::settings::SettingsDoc;

struct Rig {
    state: LogicState,
    sync: Receiver<SyncCommand>,
    persist: Receiver<(Id<Document>, PersistWrite)>,
    settings: Id<Document>,
    now: f64,
}

fn pin(byte: u8) -> FixedBytes<InviterPin> {
    FixedBytes::from_array([byte; 32])
}

/// A session of a device that kept no settings, whose relay named them.
fn rig() -> Rig {
    let (to_sync, sync) = test_link();
    let (to_persist, persist) = test_link();
    let mut state = LogicState::new(test_link().0, to_sync, to_persist);
    state.clock = SendClock::At(Instant::<PageLoad>::new(0.0));
    let settings = Id::<Document>::mint();
    state.handle_logic_command(LogicCommand::KeptSettings { document_id: None });
    state.handle_logic_event(LogicEvent::Rest {
        id: None,
        evt: RestEvent::SettingsDocumentFound {
            document_id: settings,
        },
    });
    Rig {
        state,
        sync,
        persist,
        settings,
        now: 0.0,
    }
}

impl Rig {
    /// The session identity, then the end of the replay.
    fn open(&mut self) {
        let peer = crate::test_peer();
        self.state.handle_logic_event(LogicEvent::SessionIdentity {
            document_id: self.settings,
            peer,
            entry: test_entry(peer),
            nonce: FixedBytes::from_array([3; 16]),
        });
        self.state.handle_logic_event(LogicEvent::DocumentReady {
            document_id: self.settings,
            role: ambre_core::Role::Owner,
        });
    }

    fn proved(&mut self, document_id: Id<Document>, inviter: u8) {
        self.proved_as(document_id, ambre_bus::ProofReach::Alone, inviter);
    }

    fn proved_as(&mut self, document_id: Id<Document>, rooted: ambre_bus::ProofReach, inviter: u8) {
        self.state.handle_logic_event(LogicEvent::InviterProven {
            document_id,
            rooted,
            inviter: pin(inviter),
        });
    }

    /// The pins the settings document sent to the relay hold.
    fn sent(&mut self) -> HashMap<Id<Document>, FixedBytes<InviterPin>> {
        self.now += 60_000.0;
        self.state.clock = SendClock::At(Instant::<PageLoad>::new(self.now));
        self.state.release_settings(self.state.clock.now());
        let mut doc = SettingsDoc::opened();
        for cmd in self.sync.try_iter() {
            if let SyncCommand::SendUpdate { payload, .. } = cmd {
                doc.import(&payload).expect("a delta of the settings");
            }
        }
        doc.inviters()
    }

    /// Each word of the pins of the account the Main thread received.
    fn told(&self) -> Vec<Vec<(Id<Document>, FixedBytes<InviterPin>)>> {
        self.persist
            .try_iter()
            .filter_map(|(_, write)| match write {
                PersistWrite::AccountInviters(pins) => Some(pins),
                _ => None,
            })
            .collect()
    }
}

/// Holds `SYNC-424`: a pin an open proved goes into the settings document,
/// one proved before that document opened included. A document that
/// opens on the proof of another adds none.
#[test]
fn a_proved_pin_goes_into_the_settings_document() {
    let mut rig = rig();
    let (early, late, segment) = (
        Id::<Document>::mint(),
        Id::<Document>::mint(),
        Id::<Document>::mint(),
    );
    rig.proved(early, 1);
    rig.proved_as(segment, ambre_bus::ProofReach::Followed, 1);
    assert!(rig.sent().is_empty(), "nothing leaves before the replay");
    rig.open();
    rig.proved(late, 2);
    // A second proof of the same document writes nothing over the first.
    rig.proved(late, 9);
    assert_eq!(rig.sent(), HashMap::from([(early, pin(1)), (late, pin(2))]));
}

/// Holds `SYNC-425` on the Logic thread: the pins of the settings document
/// reach the Main thread once the replay is in, each one once. The first word
/// goes with no pin too, since an open may wait on it.
#[test]
fn the_pins_of_the_account_reach_the_device_once_the_replay_is_in() {
    let mut empty = rig();
    assert!(empty.told().is_empty());
    empty.open();
    assert_eq!(empty.told(), [Vec::new()]);

    let mut first = rig();
    let (one, two) = (Id::<Document>::mint(), Id::<Document>::mint());
    first.open();
    first.proved(one, 1);
    first.state.release_settings(Some(Instant::new(60_000.0)));
    assert_eq!(first.told(), [Vec::new()], "its own pin is no news");
    let snapshot = first
        .state
        .settings
        .as_ref()
        .and_then(|s| s.doc().snapshot())
        .expect("a snapshot");

    let mut second = rig();
    second.proved(two, 2);
    second.state.settings_snapshot(&snapshot);
    assert!(second.told().is_empty(), "the replay is not in");
    second.open();
    assert_eq!(second.told(), [vec![(one, pin(1))]]);
    second.proved(one, 1);
    assert!(second.told().is_empty());
}
