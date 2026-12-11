//! The host test of the Logic thread's entry point.

use super::*;

/// `ARCH-009`: a Logic thread that cannot bind its doorbell says so to the
/// UI thread before it returns. `ARCH-015`: on that way out it sends nothing
/// to the relay and writes nothing to local persistence.
#[cfg(test)]
#[test]
fn a_logic_thread_that_cannot_wait_emits_a_fatal_event() {
    let bell = Doorbell::new();
    let taken = bell.clone();
    let bound = std::thread::spawn(move || taken.bind().is_some()).join();
    assert!(matches!(bound, Ok(true)), "another thread holds the bell");
    let (_from_ui_tx, from_ui) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<4>());
    let (to_ui, ui) = test_link();
    let (to_sync, sync) = test_link();
    let (_from_sync_tx, from_sync) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<4>());
    let (to_persist, persist) = test_link();
    run(
        bell,
        from_ui,
        to_ui,
        to_sync,
        from_sync,
        to_persist,
        converter_thread::ConverterThreads::on_demand(converter_thread::ConverterSpawner::new(
            move || Some(converter_thread::converter_channels(&Doorbell::new()).0),
        )),
    );
    let told: Vec<_> = ui.try_iter().collect();
    assert!(
        matches!(told.as_slice(), [UiEvent::FatalError { .. }]),
        "one fatal event, then the end: {told:?}"
    );
    assert!(
        sync.try_recv().is_err(),
        "the failing thread sent to the relay"
    );
    assert!(
        persist.try_recv().is_err(),
        "the failing thread wrote the document"
    );
}

/// `SYNC-337`: the link of the session reaches the view as Sync reported
/// it, with no document open.
#[cfg(test)]
#[test]
fn the_link_of_the_session_reaches_the_view() {
    let (to_ui, ui) = test_link();
    let (to_sync, _sync) = test_link();
    let (to_persist, _persist) = test_link();
    let mut state = LogicState::new(to_ui, to_sync, to_persist);
    for connected in [
        ambre_core::LinkState::Disconnected,
        ambre_core::LinkState::Connected,
    ] {
        state.handle_logic_event(LogicEvent::RelayLink { connected });
    }
    let told: Vec<_> = ui.try_iter().collect();
    assert!(
        matches!(
            told.as_slice(),
            [
                UiEvent::RelayLink {
                    connected: ambre_core::LinkState::Disconnected
                },
                UiEvent::RelayLink {
                    connected: ambre_core::LinkState::Connected
                },
            ]
        ),
        "{told:?}"
    );
}
