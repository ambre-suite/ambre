// ambre-sync/src/worker.rs
// ============================================================================
// Sync Web Worker entry point (wasm only).
//
// This crate compiles to a standalone `cdylib` that runs in its OWN wasm
// instance inside a dedicated Web Worker. That instance is separate from the
// Main instance (UI + Logic). It owns all crypto, the WebSocket and HTTP I/O,
// and talks to Main exclusively over `postMessage`:
//
//   Main  --(postcard SyncCommand bytes, Transferable ArrayBuffer)-->  here
//   here  --(postcard LogicEvent  bytes, Transferable ArrayBuffer)-->  Main
//
// Inbound bytes are decoded in `onmessage` and pushed into an in-worker
// `ambre_bus::conduit::unbounded` queue feeding [`crate::run_wasm`]. Outbound
// events go through a [`crate::LogicSink`] that encodes and posts them back. The
// loop awaits its queues, so the event loop stays free for WebSocket / fetch
// callbacks.
// ============================================================================

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{DedicatedWorkerGlobalScope, MessageEvent};

use ambre_bus::start::WorkerPost;
use ambre_bus::{LogicEvent, SyncCommand};
use ambre_core::Payload;

use crate::{LogicSink, run_wasm};

/// Copy a JS `ArrayBuffer` (the `postMessage` payload) into a [`WorkerPost`].
fn array_buffer_to_post(data: &JsValue) -> Payload<WorkerPost> {
    Payload::<WorkerPost>::new(js_sys::Uint8Array::new(data).to_vec())
}

/// Copy `post` into a fresh `Uint8Array` and `postMessage` its backing
/// `ArrayBuffer` to Main, transferring it (zero-copy move, no structured clone).
fn post_bytes(scope: &DedicatedWorkerGlobalScope, post: &Payload<WorkerPost>) {
    let bytes = post.as_bytes();
    let array = js_sys::Uint8Array::new_with_length(bytes.len() as u32);
    array.copy_from(bytes);
    let buffer = array.buffer();
    let transfer = js_sys::Array::of1(&buffer);
    if let Err(e) = scope.post_message_with_transfer(&buffer, &transfer) {
        crate::log::warning!("[Sync] post_message to Main failed: {e:?}");
    }
}

#[expect(
    clippy::expect_used,
    reason = "a Sync worker outside a dedicated worker scope has no channel to report on"
)]
#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();

    let scope: DedicatedWorkerGlobalScope = js_sys::global()
        .dyn_into()
        .expect("Sync worker must run in a DedicatedWorkerGlobalScope");

    // Same-origin worker => its host is the app host (API + WS are proxied
    // same-origin; see the cross-origin isolation note in the spec).
    let api_base = crate::http::Url::<crate::RelayHost>::new(scope.location().host());
    // The page's own scheme, read where the browser hands it out
    // (`SYNC-271`).
    let page_scheme = match scope.location().protocol().as_str() {
        "https:" => Some(crate::http::UrlScheme::Https),
        "http:" => Some(crate::http::UrlScheme::Http),
        _ => None,
    };
    let url_scheme = crate::http::UrlScheme::of_page(page_scheme, &api_base);

    // Outbound sink: encode each LogicEvent and post it back to Main.
    let sink_scope = scope.clone();
    let logic_sink = LogicSink::new(
        move |event: LogicEvent| match postcard::to_allocvec(&event) {
            Ok(bytes) => post_bytes(&sink_scope, &Payload::<WorkerPost>::new(bytes)),
            Err(e) => crate::log::error!("[Sync] failed to encode LogicEvent: {e}"),
        },
    );

    // Inbound: onmessage decodes SyncCommand bytes and feeds the select loop.
    let (cmd_tx, cmd_rx) = ambre_bus::conduit::unbounded::<SyncCommand>();
    let call_ports = crate::call_link::CallPorts::default();
    let ports = call_ports.clone();
    let onmessage = Closure::<dyn FnMut(MessageEvent)>::new(move |e: MessageEvent| {
        let post = array_buffer_to_post(&e.data());
        match postcard::from_bytes::<SyncCommand>(post.as_bytes()) {
            Ok(cmd) => {
                // A join of a call brings the port of the call worker in its transfer list.
                // The port is held before the command queues, so the command finds it
                // (`CALL-064`). The port of any other command is dropped (`CALL-182`).
                if let Ok(port) = e.ports().get(0).dyn_into::<web_sys::MessagePort>() {
                    if crate::call_port::brings_port(&cmd) {
                        ports.offer(crate::call_link::CallPort::over(port));
                    } else {
                        crate::log::warning!("[Sync] a port came with no call command; dropped");
                    }
                }
                let _ = cmd_tx.send(cmd);
            }
            Err(err) => crate::log::error!("[Sync] failed to decode SyncCommand: {err}"),
        }
    });
    scope.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
    // Leak the closure: it lives for the whole worker lifetime.
    onmessage.forget();

    // Readiness handshake: the inbound `onmessage` is now installed, so every
    // SyncCommand Main posts from here on is guaranteed to be delivered. Main
    // buffers all commands until it sees this sentinel. That closes the startup
    // race where a command posted during the worker's async wasm bootstrap
    // (before `onmessage` existed) was silently dropped. The boot `DevLogin` was
    // the notable one: its loss left the session key unset and every
    // `OpenDocument` queued forever behind the loading overlay (`SYNC-057`).
    post_bytes(&scope, &ambre_bus::start::ANNOUNCEMENT);

    crate::spawn(run_wasm(
        cmd_rx, logic_sink, api_base, url_scheme, call_ports,
    ));
}
