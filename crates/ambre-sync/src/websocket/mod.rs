use ambre_core::{Bounded, RefusalCode};
use ambre_core::{Ms, TimeSpan};

use super::*;
use crate::rekey::Refusal;

pub(crate) use replay::{AskSlot, ReplayAsk, ReplayStops};
#[cfg(test)]
use replay::{REPLAY_RETRY_LIMIT, replay_retry_delay};

/// The demultiplex of the frames the relay sends on the session socket.
mod inbound;
/// The select loop's reaction to each internal event.
mod react;
/// The replay of a document's missing history: its asks, their spacing and the budget of its stops.
mod replay;
/// The key a rotation hands this client, and a frame the relay refused for a rotation owed.
mod rotated;
/// The socket, its callbacks, its reconnect and its held frames.
mod socket;
#[cfg(test)]
use socket::frame_fits;
/// The unit tests of the socket.
#[cfg(test)]
#[path = "socket_tests.rs"]
mod tests;
