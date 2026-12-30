use super::*;

fn setup() -> (SyncState, ambre_bus::conduit::Receiver<LogicEvent>) {
    let (sink, rx) = LogicSink::channel();
    let host = crate::http::Url::<crate::RelayHost>::new(String::new());
    (SyncState::new(sink, host), rx)
}

fn pin(byte: u8) -> FixedBytes<InviterPin> {
    FixedBytes::from_array([byte; 32])
}

/// Each document whose open failed since the last read.
fn failed(rx: &ambre_bus::conduit::Receiver<LogicEvent>) -> Vec<Id<Document>> {
    rx.try_iter()
        .filter_map(|event| match event {
            LogicEvent::DocumentOpenFailed { document_id, .. } => Some(document_id),
            _ => None,
        })
        .collect()
}

fn unpinned(state: &mut SyncState, document_id: Id<Document>, doc_type: DocType) {
    state.handle_sync_event(SyncEvent::OpenUnpinned {
        document_id,
        doc_type,
    });
}

/// Holds `SYNC-427`, `SYNC-428`: an open with no pin waits for the pins of the account.
/// It opens again under the one that names it, and fails with none.
#[test]
fn an_open_with_no_pin_waits_for_the_pins_of_the_account() {
    let (mut state, rx) = setup();
    let (named, unnamed, closed) = (
        Id::<Document>::mint(),
        Id::<Document>::mint(),
        Id::<Document>::mint(),
    );
    unpinned(&mut state, named, DocType::Prose);
    unpinned(&mut state, unnamed, DocType::Murmure);
    unpinned(&mut state, closed, DocType::Trame);
    assert!(failed(&rx).is_empty(), "each open waits");
    state.handle_command(SyncCommand::CloseDocument {
        document_id: closed,
    });

    state.handle_command(SyncCommand::AccountInviters {
        pins: vec![(named, pin(7))],
    });
    assert_eq!(state.pinned_inviters.get(&named), Some(&pin(7)));
    assert!(state.documents.contains_key(&named), "it opened again");
    assert_eq!(failed(&rx), [unnamed]);

    // The pins are in: a later refusal waits for nothing.
    unpinned(&mut state, closed, DocType::Trame);
    assert_eq!(failed(&rx), [closed]);
    // A pin that comes after the failure opens the document anew.
    state.handle_command(SyncCommand::AccountInviters {
        pins: vec![(closed, pin(8))],
    });
    assert!(state.documents.contains_key(&closed));
}

/// Holds `SYNC-428`: the pin arrives while the open that lacks it still runs.
/// The refusal that follows opens the document again, and fails nothing.
#[test]
fn a_pin_that_overtakes_the_refusal_opens_the_document_again() {
    let (mut state, rx) = setup();
    let doc = Id::<Document>::mint();
    state.handle_command(SyncCommand::AccountInviters {
        pins: vec![(doc, pin(7))],
    });
    assert!(!state.documents.contains_key(&doc));
    unpinned(&mut state, doc, DocType::Murmure);
    assert!(state.documents.contains_key(&doc), "it opened again");
    assert!(failed(&rx).is_empty());
}

/// Holds `SYNC-427`: a session whose settings document never answers, or
/// does not open, holds no open back.
#[test]
fn an_open_fails_at_once_when_no_settings_document_answers() {
    let (mut state, rx) = setup();
    let doc = Id::<Document>::mint();
    unpinned(&mut state, doc, DocType::Prose);
    state.handle_sync_event(SyncEvent::NoSettings);
    assert_eq!(failed(&rx), [doc]);

    let (mut state, rx) = setup();
    let settings = Id::<Document>::mint();
    state.handle_command(SyncCommand::OpenDocument {
        document_id: settings,
        doc_type: DocType::Settings,
        meta: None,
    });
    unpinned(&mut state, doc, DocType::Prose);
    assert!(failed(&rx).is_empty());
    state.handle_sync_event(SyncEvent::OpenDocumentFailed {
        document_id: settings,
        cause: OpenFailure::Transient,
    });
    assert_eq!(failed(&rx), [settings, doc]);
}
