//! The forwarding core: one str0m connection per participant, and the packets between them.
//!
//! The core does no I/O. A driver hands it each datagram and each tick, and sends what it
//! answers (`serve.rs` over a UDP socket, the tests over an in-memory link). It forwards in RTP
//! mode: it copies the payload of each packet, and never reassembles a frame (`CALL-032`).

use std::collections::{HashMap, VecDeque};

use std::net::SocketAddr;

use std::time::{Duration, Instant};

use ambre_core::{
    Count, Issuer, KeyIdentifier, Payload, PayloadKind, PictureKind, Rule, SenderIndex, Seq,
    SeqKind, Validated,
};

use ambre_protocol::signaling::VideoChoice;

use str0m::bwe::Bitrate;

use str0m::change::{SdpAnswer, SdpOffer, SdpPendingOffer};

use str0m::error::IceError;

use str0m::format::{Codec, PayloadParams};

use str0m::media::Rid;

use str0m::media::{Direction, KeyframeRequestKind, MediaKind, Mid};

use str0m::net::{DatagramRecv, Protocol, Receive, Transmit};

use str0m::rtp::{RtpPacket, RtpWrite, Vp8Descriptor};

use str0m::{Candidate, Event, IceConnectionState, Input, Output, Rtc, RtcError};

use crate::congestion::Congestion;

use crate::layer::{AUDIO_SLOTS, Candidate as Choice, Layer, Meter, Offered, choose, rates};

use crate::layer::{SCREEN_SLOTS, Slots, VIDEOS_PER_RECEIVER};

use crate::participant_config;

use crate::rewrite::{Clock, Rewrite};

use ambre_core::NarrowCount;

/// The steps of one participant connection and the seat check of its packets.
mod member;
/// The steps of the forwarding core.
mod sfu;
/// The rooms, the fragments, the feeds and the slots each receiver forwards.
mod slots;
use slots::{
    CHOICE_PERIOD, Congested, Connections, Feed, Hold, KEYFRAME_RETRY, Member, OutState,
    PARALLEL_FROM, Propagated, Role, SPEECH_LEVEL, Slot, Threads, Track, TrackIn, WORKERS, assign,
    forwarded, named_ufrag, without_candidates,
};
pub use slots::{
    Datagram, INITIAL_ESTIMATE, JoinError, Participant, ROUTES_PER_PARTICIPANT, Room, Routes, Sfu,
    Signal, Ufrag,
};
/// The unit tests of the forwarding core.
#[cfg(test)]
mod tests;
