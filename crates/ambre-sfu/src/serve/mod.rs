//! The SFU process: one UDP socket for the media, and a WebSocket for the signalling.
//!
//! The signalling listens on a port of its own, never on the relay (`CALL-036`, `SRV-049`).
//! A browser opens `/call` and sends the admission the relay issued it as the first frame, so
//! no address holds the token. The SFU verifies it, answers the TURN servers with a credential
//! minted for the participant's pseudonym, then reads the offer. It answers it, then sends
//! every offer the room needs when it gains a track. One task owns the [`Sfu`]: the sockets
//! hand it datagrams and commands, so no lock guards a connection.
//!
//! A seat lives while the relay renews its admission (audit `N25`). The client hands each
//! renewal on the same socket, and the SFU ends a seat whose last admission expired. It
//! seats one connection per member of a room: a join of a member ends the older seat.
//!
//! A renewal that keeps its seat also answers a fresh TURN credential once the last one nears
//! its expiry (audit `P60`). The page restarts ICE with it, so its next allocation opens under
//! a credential coturn still admits (`CALL-154`).
//!
//! One socket costs the SFU a bounded share (audit `N39`). A message past
//! [`SIGNAL_MESSAGE_MAX`] closes the socket. An admission serves one socket alone, so it mints
//! one TURN credential. A socket waits
//! `ADMISSION_DEADLINE` for its admission, then
//! as long again for its offer.

use std::net::SocketAddr;

use std::sync::Arc;

use std::time::{Duration, Instant};

use ambre_core::{
    Count, FixedBytes, MemberPseudonym, Octets, ParticipantPseudonym, Payload, RoomPseudonym,
    SenderIndex, Seq, TimeSpan, UnixSec, Validated,
};

use ambre_protocol::signaling::{
    Admission as Claims, CallParticipants, PARTICIPANT_CAP, SESSION_DESCRIPTION_MAX,
    SessionDescription, SfuMsg as Wire, VideoChoice,
};

use axum::Router;

use axum::extract::{ConnectInfo, State};

use axum::http::{HeaderMap, StatusCode};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};

use axum::response::{IntoResponse, Response};

use axum::routing::get;

use str0m::change::{SdpAnswer, SdpOffer};

use tokio::net::{TcpListener, UdpSocket};

use tokio::sync::{mpsc, oneshot};

use crate::admit::AdmissionKey;

use crate::forward::{Participant, Room, Sfu, Signal};

use crate::metrics::{Admission, Direction, SFU};

use crate::turn::TurnServers;

use ambre_core::NarrowCount;

use ambre_metrics::{ScrapeAccess, Whole};

/// The bounds of the signalling: the waiting sockets and the messages of each seat.
mod limits;
/// The process: its sockets, its admission and its sessions.
mod process;
use limits::{SIGNAL_QUEUE, SignalBudget, Spent, Waiting, WaitingPlace, client_address};
#[cfg(test)]
use process::{ADMISSION_DEADLINE, unix_now};
pub use process::{Addresses, Admitting, SIGNAL_MESSAGE_MAX, run};
/// The unit tests of the process.
#[cfg(test)]
mod tests;
