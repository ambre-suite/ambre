//! The multiplexed document socket: one connection per client session.
//!
//! Endpoint: `GET /api/ws`, upgraded to a WebSocket. Each connection holds a
//! set of subscribed documents. A Murmure channel travels as its documents,
//! so it has no subscription of its own. `Subscribe` and `Unsubscribe` add or
//! remove one. An update is checked (its Ed25519 signature, and its clock
//! through Lua), numbered, stored in Postgres and broadcast through Redis
//! PubSub.

use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::IntoResponse;
use futures_util::{SinkExt, StreamExt};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

use ambre_core::id::{Channel, Document, Id, User};
use ambre_core::{Bounded, FixedBytes, PublicKey, RefusalCode, Sec, TimeSpan};
use ambre_protocol::ws::{CloseCode, RelayClose, WsClientMsg, WsServerMsg};

use crate::payload::{self, StoredPayload};

use crate::auth;
use crate::db;
use crate::error::AppError;
use crate::redis_ops;
use crate::state::AppState;
use crate::ws::pubsub_hub::{ConnectionId, Topic};

/// The membership a socket holds on each document it watches.
mod access;
use access::*;

/// The call socket, an endpoint of its own (`SRV-049`).
mod call;
pub use call::call_upgrade;

/// The handlers of each message a document socket receives.
mod message;
use message::*;

/// The paged replay of the deltas a client lacks.
mod replay;
use replay::*;

/// The document socket from its upgrade to its close.
mod session;
use session::AUTH_DEADLINE;
#[cfg(test)]
pub(crate) use session::PANIC_DOCUMENT;
pub use session::ws_upgrade;

/// The envelope signature check, in a file that holds no log line (`SRV-001`).
mod signature;
use signature::*;

/// What one document socket holds while it lives.
mod state;
use state::*;

/// The token bucket that bounds the inbound messages of one socket.
mod token_bucket;
use token_bucket::TokenBucket;

/// The load run of the write path, by hand.
#[cfg(test)]
mod typist_load;
