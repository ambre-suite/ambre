//! The Sync worker. It runs in its own wasm instance, a dedicated Web Worker
//! apart from the Main instance (UI + Logic). It owns every key, the one
//! session WebSocket and the HTTP calls, and seals and opens every payload.
//! [`SyncState`] is its owner type.

// A length, count, sequence or offset here comes from the relay, a peer or the
// local store. So an overflow, a wrap or an arithmetic panic is refused. A test
// asserts by panicking, so the lint stops at its boundary, as the panic lints
// of `clippy.toml` do (`ARCH-028`).
#![cfg_attr(not(test), deny(clippy::arithmetic_side_effects))]

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use web_sys::WebSocket;
#[cfg(target_arch = "wasm32")]
use web_sys::{CloseEvent, MessageEvent};

use ambre_bus::ActivitySummary;
use ambre_bus::sync_warning::SyncWarningCode;
use ambre_bus::{
    ApiFailure, ApiRequest, Confidential, DocType, DocumentSummary, LogicEvent, MemberInfo,
    OpenFailure, Plaintext, RecoveryWords, Request, RestCommand, RestEvent, Role, SignedDelta,
    SnapshotPurpose, SnapshotVerdict, SyncCommand,
};
use ambre_core::id::{Channel, Document, Id, Lease, Message, Meta, Segment, Snapshot, Space, User};
use ambre_core::{Bounded, Count, FixedBytes, KeyId, Payload, PublicKey, SessionNonce};
use ambre_crypto::{DocumentKey, MasterSeed};
use ambre_protocol::messages::{DeltaAuthor, Ephemerals, Relay, Seq, Update};
use ambre_protocol::public_data::{EphemeralPublicData, SnapshotPublicData, UpdatePublicData};
use ambre_protocol::ws::{CloseCode, WsClientMsg, WsServerMsg, encode_client_msg};
#[cfg(target_arch = "wasm32")]
use ambre_protocol::ws::{WireFrame, decode_server_msg};
use ed25519_dalek::SigningKey;
use x25519_dalek::StaticSecret;

/// The opens that wait for the inviter pins of the account.
mod account_pins;
/// What a document applied of each author's deltas, and the caps it checks them against.
mod applied;
/// The session handlers: sign-in, unlock, key setup and sign-out.
mod auth;
/// The avatar picture of the user, and the pictures of the users it shares a document with.
mod avatar;
/// The picture the user chose, cropped, scaled and encoded as an avatar.
mod avatar_picture;
/// The sender keys of one call.
mod call;
/// The call of one participant session, as the worker drives it.
mod call_client;
/// The transport of a call: the relay's call socket, the SFU socket and the channel's log.
mod call_link;
/// The port the sender keys leave on, and the ports the join commands bring.
mod call_port;
/// Who is in a call, for a reader of its call message.
mod call_roster;
/// The census of a removal: the open of each document a removal caps.
mod census;
/// The key chain of one document.
mod chain;
/// The channels and spaces of Murmure: their opens, their creations and their names.
mod channels;
/// The fetch of a converter module.
mod converter;
/// The read cursors this session owes the relay.
mod cursors;
/// The deletion of the account.
mod deletion;
/// The dispatch of the commands of the Logic thread, and of its relayed requests.
mod dispatch;
/// Passphrase-sealed `.ambre` files.
mod docfile;
/// The sync session of one open document: its keys, its quarantine and its replay guards.
mod document;
/// The document handlers over HTTP REST: list, create, rename and delete.
mod documents;
/// The erasure of a thread name that no document of the channel answers.
mod erasure;
/// Why a step of the worker failed, as a value the caller matches.
mod error;
/// The internal events that reach the select loop from socket callbacks and spawned tasks.
mod event;
/// The finalization of a closing segment.
mod finalize;
/// The fold of the amendments of a final segment.
mod fold;
/// The sealed open path, as the fuzz targets drive it.
#[cfg(feature = "fuzz")]
pub mod fuzz;
/// The counters that tell a late answer from the current one.
mod generation;
/// The HTTP layer: the relay's routes, the session tokens and the requests.
mod http;
/// The JSON read of the worker.
mod json;
/// The session a device keeps across a page reload.
mod kept;
/// What this client keeps of each membership log.
mod kept_log;
/// Whether the key a members answer hands this client is one a writer chose.
mod key_vouch;
/// The socket's lifecycle as a state machine over an injected clock.
mod lifecycle;
/// The light subscription of a document the Logic thread evicted.
mod light;
/// The seal of the local store.
mod local_store;
/// The log of the worker.
mod log;
/// The media handlers: upload, download and erasure of sealed blobs.
mod media;
/// The member handlers: invites, revokes and the member listings.
mod members;
/// The signed membership log of one document.
mod membership_log;
/// An in-memory WebSocket transport, for tests that run without WASM or network.
pub mod mock;
/// A blind relay in memory, for tests that run without a server.
pub mod mock_relay;
/// Which numbers of the relay reached a document.
mod numbers;
/// The check of the peer registry entries a document folded (`AUTHOR-043`).
mod peers;
/// Compression and the cryptographic envelope of the three wire messages.
mod pipeline;
/// The name sealed beside a document, and the category of its channel.
mod placed_name;
/// The push subscription of this device (`ambre-spec-push.md`).
mod push;
/// What this client sent, and what it owes, around a rotation.
mod rekey;
/// The renewal of the access token ahead of its expiry.
mod renewal;
/// The select loop of the worker, and the tasks it spawns beside it.
mod run;
/// The open sessions of the account, and the end of this one.
mod sessions;
/// The settings document of the signed-in user.
mod settings;
/// The transforms of the sharing flow, with no IO: key wraps, log walks and member maps.
mod sharing;
/// The sink of the events the worker hands the Logic thread, and the step a failure asks for.
mod sink;
/// The fetch of an announced snapshot, one per document.
mod snapshot_fetch;
/// Which snapshot a cold open trusts whole.
mod snapshot_trust;
/// The rotation of a space's public channels once the space key rotates.
mod space_rotation;
/// The state the worker owns: the session, its socket and its open documents.
mod state;
/// The inbound and outbound updates of a document, its opens and its quarantine.
mod updates;
/// The one way a key becomes the key of a document (`SYNC-357`).
mod vouched;
/// The session socket: its opening, its callbacks, its reconnects and its replays.
mod websocket;
/// A log entry the relay withholds from this client.
mod withheld;
/// The Web Worker entry point: the postMessage bridge to the Main instance.
#[cfg(target_arch = "wasm32")]
mod worker;

/// The encoding of an avatar picture, for the wasm-tier test of
/// `PROFILE-012`.
#[cfg(target_arch = "wasm32")]
#[doc(hidden)]
pub use avatar_picture::encode_avatar;
use documents::Shelf;
/// The metered read of an answer body, for the wasm-tier test of `SYNC-278`.
#[cfg(target_arch = "wasm32")]
#[doc(hidden)]
pub use http::metered_body_len;
pub use http::{RelayHost, Url, UrlKind};
/// The lock every tab takes to renew the kept session, for the wasm-tier
/// test of `SRV-330`.
#[cfg(target_arch = "wasm32")]
#[doc(hidden)]
pub use kept::web::strictly_exclusive;
pub use sink::{LogicSink, SendError};
use state::{ClientUpdate, InboundHold, KeySetupDebt, LogWalk};
pub use state::{OpenDocuments, SyncState};

use applied::Applied;
#[cfg(test)]
use applied::{APPLIED_HEADS_PER_AUTHOR, AppliedHeads};
use document::CappedUpload;
#[cfg(test)]
use document::{APPLIED_WINDOW, MAX_EPHEMERAL_REMOTE_AUTHORS};
use document::{
    Existence, FallbackStart, HeldSnapshot, InitialReplay, LazyCreate, OpenedCheck, PendingCheck,
    QUARANTINE_LIMIT, StartBlob, SyncDocumentState, Unvouched, trim_held,
};
use event::{Reauth, SyncEvent};
#[cfg(test)]
use run::run;
#[cfg(target_arch = "wasm32")]
use run::run_wasm;
use run::spawn;
use sink::auth_failed;

/// What a document applied of each author, and the caps it holds.
#[cfg(test)]
mod applied_tests;
/// The ephemeral samples of a document: replay counters and author directory.
#[cfg(test)]
mod ephemeral_tests;
/// The select loop: it yields to the tasks beside it and drops a session at sign-out.
#[cfg(test)]
mod run_tests;
/// The frames a document seals and the samples it opens.
#[cfg(test)]
mod seal_tests;
/// The sink: a failure that asks for a step reaches Logic as that step.
#[cfg(test)]
mod setup_tests;
