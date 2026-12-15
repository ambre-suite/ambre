//! The header fields of one slot of a receiver, across switches of layer and of sender.
//!
//! Each layer of a simulcast track, and each sender, numbers its packets and its pictures on its
//! own. The receiver sees one track per slot. So the SFU shifts the fields of each new feed to
//! continue where the last one stopped (`CALL-040`, `CALL-048`). It reads the VP8 payload
//! descriptor alone, which the seal of a chunk leaves in clear. str0m copies the rest of the
//! payload unchanged (`CALL-032`).

use std::fmt;

use std::marker::PhantomData;

use std::num::Wrapping;

use std::ops::{Add, Sub};

use std::time::Instant;

use str0m::media::Frequency;

use str0m::rtp::{RtpPacket, SeqNo, Vp8Descriptor, Vp8Patch};

/// The header fields of one slot, rewritten across switches.
mod fields;
pub use fields::{
    Clock, Field, Mark, Offset, PictureId, Rewrite, Rewritten, Sequence, Timestamp, Tl0Index,
};
/// The unit tests of the header rewrite.
#[cfg(test)]
mod tests;
