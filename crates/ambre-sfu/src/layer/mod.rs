//! The layer choice: which layer of each video track the SFU forwards to one receiver.
//!
//! The choice reads the downlink estimate of the receiver, which str0m derives from the
//! transport-wide feedback of that receiver. It runs per receiver, and knows no other one, so a
//! drop for one receiver never moves the layer of another (`CALL-043`).

use std::time::{Duration, Instant};

use ambre_core::{Count, Octets};

use ambre_core::NarrowCount;

use str0m::bwe::Bitrate;

use str0m::media::Rid;

/// The layer each video slot forwards, under the downlink estimate.
mod choice;
pub use choice::{
    AUDIO_SLOTS, Candidate, Layer, Meter, Offered, Rates, SCREEN_SLOTS, SILENCE, Slots,
    VIDEOS_PER_RECEIVER, choose, rates,
};
/// The unit tests of the layer choice.
#[cfg(test)]
mod tests;
