//! The entry points of the worker. The select loop waits on the commands and
//! the internal events. One call spawns a task on the event loop of the
//! browser.

use super::*;

/// Runs `task` on the event loop of the worker.
///
/// The task is boxed here. So `spawn_local` keeps one copy of its scheduler
/// for the worker, not one per future type (`ambre-spec-budgets.md` section 5).
// A spawned task runs on the event loop of the browser, and a host test
// runs it on its own `LocalSet`, so cargo-mutants skips the two functions.
#[cfg_attr(test, mutants::skip)]
pub(super) fn spawn(task: impl std::future::Future<Output = ()> + 'static) {
    spawn_boxed(Box::pin(task));
}

/// The one call into `spawn_local`, over the boxed future of [`spawn`].
#[cfg_attr(test, mutants::skip)]
#[inline(never)]
fn spawn_boxed(task: std::pin::Pin<Box<dyn std::future::Future<Output = ()>>>) {
    // A host test has no browser event loop, so its tasks run on the
    // `LocalSet` of the test.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    drop(tokio::task::spawn_local(task));
    #[cfg(not(all(test, not(target_arch = "wasm32"))))]
    wasm_bindgen_futures::spawn_local(task);
}

/// Async entry point for the Sync worker (`ambre-sync-worker` calls this from
/// `spawn_local`). Single-worker model:
///
/// - `cmd_rx`: in-worker `conduit` queue fed by the worker's `onmessage` handler
///   (decoded `SyncCommand`s relayed from the Main instance via `postMessage`).
/// - `logic_sink`: emits `LogicEvent`s back to Main (postMessage).
///
/// Internally it creates the event bus (`event_tx`/`event_rx`) into which WS /
/// HTTP callbacks push `SyncEvent`s, then `select!`s over both `recv`
/// futures. The worker's JS event loop stays free for WebSocket / fetch
/// callbacks.
#[cfg(target_arch = "wasm32")]
pub(crate) async fn run_wasm(
    cmd_rx: ambre_bus::conduit::Receiver<SyncCommand>,
    logic_sink: LogicSink,
    api_base: Url<RelayHost>,
    url_scheme: http::UrlScheme,
    call_ports: call_link::CallPorts,
) {
    crate::log::info!("Ambre Sync worker starting (wasm async)");
    let mut state = SyncState::new(logic_sink, api_base);
    state.url_scheme = url_scheme;
    state.call_ports = call_ports;
    run(cmd_rx, state).await;
    crate::log::info!("Ambre Sync worker exiting (command channel closed)");
}

/// The worker's loop: one wait over the commands relayed in and the events
/// of its own socket and requests. Between them it yields, so the tasks
/// beside it keep running (`SYNC-058`). It returns once the commands close.
#[cfg_attr(
    not(any(test, target_arch = "wasm32")),
    expect(
        dead_code,
        reason = "only the wasm worker entry point and the tests drive the loop"
    )
)]
pub(super) async fn run(cmd_rx: ambre_bus::conduit::Receiver<SyncCommand>, mut state: SyncState) {
    use futures_util::future::FutureExt;

    let (event_tx, mut event_rx) = ambre_bus::conduit::unbounded::<SyncEvent>();
    state.set_event_tx(event_tx);

    loop {
        // A sign-out started the queue of the next session: the queue of
        // the session that ended is dropped unread (audit `W204`).
        if let Some(next) = state.next_events.take() {
            event_rx = next;
        }
        futures_util::select! {
            cmd = cmd_rx.recv().fuse() => match cmd {
                Ok(cmd) => state.handle_command(cmd),
                // Command queue closed: the Main instance is gone (teardown).
                Err(_) => break,
            },
            ev = event_rx.recv().fuse() => match ev {
                Ok(ev) => state.handle_sync_event(ev),
                // `state` holds the sender, so the queue closes only once it lets the
                // sender go. A closed queue stays ready and would spin the loop without a
                // yield, so the loop reads the commands alone from then on.
                Err(_) => {
                    while let Ok(cmd) = cmd_rx.recv().await {
                        state.handle_command(cmd);
                    }
                    break;
                }
            },
        }
    }
}
