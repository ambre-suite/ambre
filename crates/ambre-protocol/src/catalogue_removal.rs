//! What a removal of a catalogue entry signs (`SRV-431`).
//!
//! A space admin's client once removed each entry the relay no longer
//! listed. A relay that hid a channel so made an admin sign its loss.
//! An owner or an admin of the space now signs the space and the channel
//! when it deletes a public channel. The relay checks and keeps the
//! signature, and a client removes an entry only under one it verifies.

use ambre_core::id::{Channel, Id, Space};

use crate::transcript::SignedTranscript;

/// The domain the transcript opens with, so the signature serves no other use.
pub const REMOVAL_DOMAIN: &[u8] = b"ambre-catalogue-removal-v1";

/// The bytes an owner or an admin signs: the domain, then the space and the
/// channel, each at a fixed length.
#[must_use]
pub fn removal_transcript(space_id: Id<Space>, channel_id: Id<Channel>) -> SignedTranscript {
    let mut transcript = Vec::with_capacity(const { REMOVAL_DOMAIN.len() + 16 + 16 });
    transcript.extend_from_slice(REMOVAL_DOMAIN);
    transcript.extend_from_slice(space_id.as_bytes());
    transcript.extend_from_slice(channel_id.as_bytes());
    SignedTranscript::new(transcript)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A removal names one channel of one space: changing either one changes
    /// what is signed, and the domain sets it apart from an erasure.
    #[test]
    fn the_transcript_names_the_space_and_the_channel() {
        let (space, channel) = (Id::<Space>::mint(), Id::<Channel>::mint());
        let base = removal_transcript(space, channel);
        assert!(base.as_bytes().starts_with(REMOVAL_DOMAIN));
        assert_ne!(base, removal_transcript(Id::<Space>::mint(), channel));
        assert_ne!(base, removal_transcript(space, Id::<Channel>::mint()));
        assert_ne!(
            REMOVAL_DOMAIN,
            crate::thread_erasure::ERASURE_DOMAIN,
            "no erasure reads as a removal"
        );
    }
}
