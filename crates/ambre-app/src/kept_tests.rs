use super::*;

fn pin(byte: u8) -> FixedBytes<InviterPin> {
    FixedBytes::from_array([byte; 32])
}

fn user(byte: u8) -> Id<User> {
    Id::<User>::from_bytes([byte; 16])
}

/// The pins the store kept for `me`, once a session names that user.
fn signed_in(me: u8, pins: Vec<(Id<Document>, FixedBytes<InviterPin>)>) -> KeptInviters {
    let kept = KeptInviters::default();
    assert_eq!(kept.signed_in(user(me)), Load::Needed);
    kept.read(user(me), pins);
    kept
}

/// Holds `SYNC-240` on the Main thread: no open goes before the store
/// answers, and then the kept pin goes ahead of it.
#[test]
fn an_open_waits_for_the_kept_pins() {
    let kept = KeptInviters::default();
    let doc = Id::<Document>::mint();
    assert_eq!(kept.pin(doc, Some(pin(1))), OpenPin::Waiting);
    kept.signed_in(user(1));
    assert_eq!(kept.pin(doc, Some(pin(1))), OpenPin::Waiting);
    kept.read(user(1), vec![(doc, pin(2))]);
    assert_eq!(kept.pin(doc, None), OpenPin::Ready(Some(pin(2))));
    // A store that never opened answers with none: the link alone goes.
    let empty = signed_in(1, Vec::new());
    assert_eq!(empty.pin(doc, Some(pin(1))), OpenPin::Ready(Some(pin(1))));
    assert_eq!(empty.pin(doc, None), OpenPin::Ready(None));
}

/// Holds `SYNC-243` on the Main thread: the Murmure boot waits for the
/// store, then takes every kept pin, an open's proof since included.
#[test]
fn a_murmure_boot_waits_for_every_kept_pin() {
    let kept = KeptInviters::default();
    let (space, channel) = (Id::<Document>::mint(), Id::<Document>::mint());
    assert_eq!(kept.every(), KeptPins::Waiting);
    kept.signed_in(user(1));
    kept.read(user(1), vec![(space, pin(2))]);
    assert_eq!(kept.keep(channel, pin(3)), Proof::Fresh);
    let KeptPins::Ready(mut every) = kept.every() else {
        panic!("the store answered");
    };
    every.sort_by_key(|(id, _)| *id.as_bytes());
    let mut expected = vec![(space, pin(2)), (channel, pin(3))];
    expected.sort_by_key(|(id, _)| *id.as_bytes());
    assert_eq!(every, expected);
    let empty = signed_in(1, Vec::new());
    assert_eq!(empty.every(), KeptPins::Ready(Vec::new()));
}

/// Holds `SYNC-239` on the Main thread: a kept pin wins over the link's,
/// and a later proof replaces nothing.
#[test]
fn a_kept_pin_wins_over_a_link_and_is_never_replaced() {
    let (doc, fresh) = (Id::<Document>::mint(), Id::<Document>::mint());
    let kept = signed_in(1, vec![(doc, pin(2))]);
    assert_eq!(kept.pin(doc, Some(pin(3))), OpenPin::Ready(Some(pin(2))));
    assert_eq!(kept.keep(doc, pin(3)), Proof::Held);
    assert_eq!(kept.pin(doc, Some(pin(3))), OpenPin::Ready(Some(pin(2))));
    assert_eq!(kept.keep(fresh, pin(3)), Proof::Fresh);
    assert_eq!(kept.keep(fresh, pin(3)), Proof::Held);
    assert_eq!(kept.pin(fresh, None), OpenPin::Ready(Some(pin(3))));
}

/// Holds `SYNC-244` on the Main thread: no pin goes before a session
/// names the user. A second account takes none of the first account's
/// pins, the ones this page proved included.
#[test]
fn a_second_account_reads_none_of_the_first_accounts_pins() {
    let kept = KeptInviters::default();
    let (doc, proved) = (Id::<Document>::mint(), Id::<Document>::mint());
    // An answer before any session goes nowhere.
    kept.read(user(1), vec![(doc, pin(2))]);
    assert_eq!(kept.pin(doc, Some(pin(3))), OpenPin::Waiting);
    assert_eq!(kept.signed_in(user(1)), Load::Needed);
    assert_eq!(kept.signed_in(user(1)), Load::Asked);
    kept.read(user(1), vec![(doc, pin(2))]);
    assert_eq!(kept.keep(proved, pin(4)), Proof::Fresh);
    assert_eq!(kept.pin(doc, Some(pin(3))), OpenPin::Ready(Some(pin(2))));
    // A second account waits for its own answer, and a late answer for
    // the first one is dropped.
    assert_eq!(kept.signed_in(user(5)), Load::Needed);
    assert_eq!(kept.user(), Some(user(5)));
    assert_eq!(kept.pin(doc, Some(pin(3))), OpenPin::Waiting);
    assert_eq!(kept.every(), KeptPins::Waiting);
    kept.read(user(1), vec![(doc, pin(2))]);
    assert_eq!(kept.every(), KeptPins::Waiting);
    kept.read(user(5), Vec::new());
    assert_eq!(kept.pin(doc, Some(pin(3))), OpenPin::Ready(Some(pin(3))));
    assert_eq!(kept.pin(proved, None), OpenPin::Ready(None));
    assert_eq!(kept.every(), KeptPins::Ready(Vec::new()));
}

/// A kept log whose key names `byte`.
fn log(byte: u8) -> ambre_bus::KeptLog {
    ambre_bus::KeptLog {
        anchor: FixedBytes::from_array([1; 32]),
        head: ambre_bus::LogHead {
            position: ambre_core::Seq::new(2),
            previous: Some(FixedBytes::from_array([2; 32])),
        },
        key: FixedBytes::from_array([byte; 16]),
        links: Vec::new(),
        writers: Vec::new(),
    }
}

/// Holds `SYNC-290` on the Main thread. The kept logs of the session's
/// user are held for its opens. A log the worker moved on this page wins
/// over the store's older answer. A second account takes none of the
/// first account's logs.
#[test]
fn the_kept_logs_of_a_user_go_ahead_of_its_opens_alone() {
    let kept = KeptInviters::default();
    let (doc, moved) = (Id::<Document>::mint(), Id::<Document>::mint());
    kept.read_logs(user(1), vec![(doc, log(3))]);
    assert!(kept.logs().is_empty(), "no session names the user yet");
    kept.signed_in(user(1));
    kept.keep_log(moved, log(5));
    kept.read_logs(user(1), vec![(doc, log(3)), (moved, log(4))]);
    let mut logs = kept.logs();
    logs.sort_by_key(|(id, _)| *id.as_bytes());
    let mut expected = vec![(doc, log(3)), (moved, log(5))];
    expected.sort_by_key(|(id, _)| *id.as_bytes());
    assert_eq!(logs, expected);
    assert_eq!(kept.signed_in(user(5)), Load::Needed);
    assert!(kept.logs().is_empty(), "a second account holds none");
}

/// Holds `SYNC-336`. The kept logs go to the Sync worker, then one read
/// of the document list follows them. That listing opens each name under
/// the kept writers. No kept log reads nothing again.
#[test]
fn the_document_list_is_read_again_behind_the_kept_logs() {
    use ambre_logic::app::LogicCommand;
    let kept = KeptInviters::default();
    kept.signed_in(user(1));
    assert!(kept.log_commands().is_empty(), "no kept log");
    let (one, two) = (Id::<Document>::mint(), Id::<Document>::mint());
    kept.read_logs(user(1), vec![(one, log(3)), (two, log(4))]);
    let commands = kept.log_commands();
    assert_eq!(commands.len(), 3);
    assert!(
        commands[..2]
            .iter()
            .all(|command| matches!(command, LogicCommand::KeepLog { .. }))
    );
    assert!(matches!(
        commands[2],
        LogicCommand::Rest {
            cmd: ambre_bus::RestCommand::ListDocuments,
            ..
        }
    ));
}

/// Holds `SYNC-433` on the Main thread: the pin another device proved becomes
/// a kept pin here, and the one this device kept stays.
#[test]
fn the_pins_of_the_account_fill_what_the_device_lacks() {
    let (held, lacked) = (Id::<Document>::mint(), Id::<Document>::mint());
    let kept = signed_in(1, vec![(held, pin(2))]);
    let fresh = kept.keep_account(vec![(held, pin(3)), (lacked, pin(4))]);
    assert_eq!(fresh, [(lacked, pin(4))]);
    assert_eq!(kept.pin(held, None), OpenPin::Ready(Some(pin(2))));
    // A link that names another inviter moves nothing (`SYNC-239`).
    assert_eq!(kept.pin(lacked, Some(pin(5))), OpenPin::Ready(Some(pin(4))));
}
