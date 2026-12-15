//! The congestion control of one receiver, of Ambre's own.
//!
//! str0m hands the SFU the transport-wide feedback of each receiver. The SFU hands str0m the
//! target back, so the pacer and the padding follow it (`vendor/str0m/PATCH.md`). The target is
//! the lower of two bounds:
//!
//! * the delay bound, the GCC design of libwebrtc as str0m ports it (`delay.rs`): a growing queue
//!   delay lowers it, and nothing else does;
//! * the loss bound, which a loss above 10 % lowers, as the GCC draft states. Up to 10 % of loss
//!   holds it, so a random loss of a few percent leaves the target where the delay puts it
//!   (`CALL-044`).
//!
//! A decrease sets the target under the acknowledged rate, and the target then grows back by
//! about one packet per round trip. A drop on a delay step with no lasting congestion would
//! hold for many seconds. So the controller probes while the delay bound reads no overuse and a
//! higher layer exists. It paces above the next layer step for a short span. The target takes
//! that step when the link carries it with no overuse (`CALL-050`).

use std::collections::VecDeque;

use std::time::{Duration, Instant};

use ambre_core::{Count, Octets};

use str0m::bwe::{Bitrate, TwccAck};

use self::delay::{Arrival, DelayControl};

use ambre_core::NarrowCount;

/// The loss bound, the acknowledged rate and the probe of one receiver.
mod control;
pub use control::{Congestion, Packets};
#[cfg(test)]
use control::{MAX_TARGET, PROBE_SEND};
/// The delay-based estimator, ported from str0m and libwebrtc.
mod delay;
/// The unit tests of the congestion control.
#[cfg(test)]
mod tests;
