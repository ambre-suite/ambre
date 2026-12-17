use super::*;
use std::cell::Cell;

/// The worker keeps the sender of its event queue, so a socket callback or a request
/// task reaches the loop through it.
#[test]
fn the_worker_keeps_the_sender_of_its_event_queue() {
    let (sink, _logic_rx) = LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    let (event_tx, event_rx) = ambre_bus::conduit::unbounded::<SyncEvent>();
    state.set_event_tx(event_tx);
    let held = state.event_tx.clone().expect("the sender is kept");
    assert!(held.send(SyncEvent::CallTick).is_ok());
    assert!(matches!(event_rx.try_recv(), Ok(SyncEvent::CallTick)));
}

/// `SYNC-275`, audit `W204`: a sign-out drops the roots, the pins, the
/// listed channel keys and the plaintext deltas buffered before an
/// open. A task the ended session spawned answers into the queue of
/// that session, which the next one does not read.
#[test]
fn a_sign_out_leaves_nothing_of_the_session_in_the_worker() {
    let (sink, _logic_rx) = LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    let (event_tx, _ended) = ambre_bus::conduit::unbounded::<SyncEvent>();
    state.set_event_tx(event_tx);
    let in_flight = state.event_tx.clone().expect("the sender a task holds");
    let doc = Id::<Document>::mint();
    state.user_id = Some(Id::<User>::mint());
    state.murmure_roots.insert(FixedBytes::from_array([1; 32]));
    state
        .pinned_inviters
        .insert(doc, FixedBytes::from_array([2; 32]));
    state.listed_keys.insert(
        Id::<Channel>::mint(),
        (Id::<Meta>::mint(), DocumentKey::generate()),
    );
    state.typed_opens.insert(doc);
    state
        .pending_pre_session_updates
        .push((doc, Payload::new(b"plaintext".to_vec()), None));

    state.handle_logout();

    assert!(state.user_id.is_none());
    assert!(state.murmure_roots.is_empty());
    assert!(state.pinned_inviters.is_empty());
    assert!(state.listed_keys.is_empty());
    assert!(state.typed_opens.is_empty());
    assert!(state.pending_pre_session_updates.is_empty());
    let next = state
        .next_events
        .take()
        .expect("the queue of the next session");
    let _ = in_flight.send(SyncEvent::CallTick);
    assert!(
        next.try_recv().is_err(),
        "a task of the ended session reaches nothing"
    );
    let current = state
        .event_tx
        .clone()
        .expect("the sender of the next session");
    assert!(current.send(SyncEvent::CallTick).is_ok());
    assert!(matches!(next.try_recv(), Ok(SyncEvent::CallTick)));
}

/// `SYNC-058`: the loop waits without holding the thread. A task beside
/// it, as a socket callback would be, runs while it waits. Closing the
/// commands from that task wakes the loop, which then returns.
#[tokio::test(flavor = "current_thread")]
async fn the_loop_yields_to_the_tasks_beside_it() {
    let local = tokio::task::LocalSet::new();
    local
        .run_until(async {
            let (sink, _logic_rx) = LogicSink::channel();
            let (cmd_tx, cmd_rx) = ambre_bus::conduit::unbounded::<SyncCommand>();
            let looped = tokio::task::spawn_local(run(
                cmd_rx,
                SyncState::new(
                    sink,
                    crate::http::Url::<crate::RelayHost>::new(String::new()),
                ),
            ));
            tokio::task::yield_now().await;

            let ran = Rc::new(Cell::new(false));
            let beside = Rc::clone(&ran);
            tokio::task::spawn_local(async move {
                beside.set(true);
                drop(cmd_tx);
            })
            .await
            .unwrap();
            assert!(ran.get(), "the task beside the loop ran");
            looped.await.unwrap();
        })
        .await;
}

/// `SYNC-058`: the loop hands each command it waits on to the worker. A
/// sign-out sent before the commands close is answered once the loop
/// returns.
#[tokio::test(flavor = "current_thread")]
async fn the_loop_hands_each_command_to_the_worker() {
    let (sink, logic_rx) = LogicSink::channel();
    let (cmd_tx, cmd_rx) = ambre_bus::conduit::unbounded::<SyncCommand>();
    cmd_tx
        .send(SyncCommand::Rest {
            id: Seq::<ambre_bus::Request>::new(7),
            cmd: ambre_bus::RestCommand::Logout,
        })
        .expect("send");
    drop(cmd_tx);
    // The sign-out ends in a task of its own, so the loop runs in a
    // `LocalSet`, and awaiting the set runs that task out.
    let local = tokio::task::LocalSet::new();
    local
        .run_until(run(
            cmd_rx,
            SyncState::new(
                sink,
                crate::http::Url::<crate::RelayHost>::new(String::new()),
            ),
        ))
        .await;
    local.await;
    let answered = std::iter::from_fn(|| logic_rx.try_recv().ok()).any(|event| {
        matches!(
            event,
            LogicEvent::Rest {
                evt: ambre_bus::RestEvent::LoggedOut,
                ..
            }
        )
    });
    assert!(answered, "the sign-out reached the worker");
}
