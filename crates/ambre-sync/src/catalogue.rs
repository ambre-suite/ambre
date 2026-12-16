//! The removal of a catalogue entry, signed and verified (`SYNC-373`,
//! `SRV-431`).
//!
//! A client once removed each entry the relay no longer listed. A relay that
//! hid a channel so made a space admin sign its loss (audit W450). An owner
//! or an admin of the space now signs the removal when it deletes a public
//! channel, and the relay keeps it. A client takes a removal only under the
//! signature of a present owner or admin. The log of the space says who they
//! are, walked from the footing of its open. The relay alone thus never
//! takes an entry out.

use ambre_core::id::{Channel, Id, Space};
use ambre_core::{FixedBytes, Signature};

use crate::http;
use crate::key_vouch::Footing;
use crate::membership_log::LogRule;
use crate::sharing::{Author, ShareHttp};

/// What the listing of a space answers once its removals are checked.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Listed {
    /// The channels the relay holds as public in the space.
    pub channels: Vec<Id<Channel>>,
    /// The channels whose removal a present owner or admin signed.
    pub removed: Vec<Id<Channel>>,
}

/// The signature `author` puts on the removal of `channel_id` from the
/// catalogue of `space_id`.
pub(crate) fn sign_removal(
    author: &Author,
    space_id: Id<Space>,
    channel_id: Id<Channel>,
) -> FixedBytes<Signature> {
    let transcript = ambre_protocol::catalogue_removal::removal_transcript(space_id, channel_id);
    FixedBytes::from_array(
        ed25519_dalek::Signer::sign(&author.signing_key, transcript.as_bytes()).to_bytes(),
    )
}

/// Whether `removal` carries a signature of its signer over the removal of
/// its channel from the catalogue of `space_id`.
fn verifies(space_id: Id<Space>, removal: &http::CatalogueRemovalEntry) -> bool {
    let transcript =
        ambre_protocol::catalogue_removal::removal_transcript(space_id, removal.channel);
    let signature = ed25519_dalek::Signature::from_bytes(removal.signature.as_array());
    ed25519_dalek::VerifyingKey::from_bytes(removal.signer.as_array())
        .and_then(|key| key.verify_strict(transcript.as_bytes(), &signature))
        .is_ok()
}

/// The channels of `removals` whose removal a key of `keys` signed, in the
/// order listed.
pub(crate) fn removed_under(
    space_id: Id<Space>,
    removals: &[http::CatalogueRemovalEntry],
    keys: &std::collections::HashSet<FixedBytes<ambre_core::PublicKey>>,
) -> Vec<Id<Channel>> {
    removals
        .iter()
        .filter(|removal| keys.contains(&removal.signer) && verifies(space_id, removal))
        .map(|removal| removal.channel)
        .collect()
}

/// The channels the relay holds as public in `space_id`, and the removals
/// it keeps that a present owner or admin of the space signed. With no
/// footing of the space, or a log that does not stand on it, no removal
/// holds, and every entry stays (`SYNC-373`).
///
/// # Errors
/// The error of the listing request. A failure of the log leaves the
/// removals out and fails nothing.
pub(crate) async fn list_space_channels<H: ShareHttp>(
    http: &H,
    root: &http::Url<http::ApiRoot>,
    space_id: Id<Space>,
    footing: Option<Footing>,
    rule: &LogRule,
) -> Result<Listed, http::HttpError> {
    let listing: http::SpaceChannelsResponse = http
        .get_json(&root.route(format!("/spaces/{space_id}/channels")))
        .await?;
    let removed = match (footing, listing.removals.is_empty()) {
        (Some(footing), false) => {
            let members: Result<http::DocumentMembersResponse, _> = http
                .get_json(&root.route(format!("/documents/{}/members", space_id.document_id())))
                .await;
            members
                .ok()
                .and_then(|members| footing.walk(&members.log, rule).ok())
                .map(|walked| {
                    removed_under(space_id, &listing.removals, &walked.log().removal_keys())
                })
                .unwrap_or_default()
        }
        _ => Vec::new(),
    };
    Ok(Listed {
        channels: listing.channels,
        removed,
    })
}

/// The unit tests of the catalogue removals.
#[cfg(test)]
#[path = "catalogue_tests.rs"]
mod tests;
