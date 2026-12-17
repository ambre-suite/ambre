//! The identifier of a message, derived from the operation that creates its
//! map (`MURMURE-002`, audit `W408`).

use ambre_core::id::{Document, Id, Message};
use loro::{ContainerID, ContainerType};
use sha2::{Digest, Sha256};

/// The domain of the digest an identifier derives from.
const MESSAGE_ID_DOMAIN: &[u8] = b"ambre-murmure-message-id-v1";

/// The identifier of the message whose map is `map`, in the document
/// `document`. `None` for a container that is no map an operation created.
///
/// Loro names a map by the PeerID and the counter of the operation that
/// created it, and the PeerID is bound to its signer. The identifier is the
/// SHA-256 of both and of the document, cut to the 16 bytes of a version 8
/// UUID. So no other map claims it, in this document or another, whatever
/// order a peer reads the deltas in.
pub(crate) fn message_id(document: Id<Document>, map: &ContainerID) -> Option<Id<Message>> {
    let ContainerID::Normal {
        peer,
        counter,
        container_type: ContainerType::Map,
    } = map
    else {
        return None;
    };
    let digest = Sha256::new()
        .chain_update(MESSAGE_ID_DOMAIN)
        .chain_update(document.as_bytes())
        .chain_update(peer.to_be_bytes())
        .chain_update(counter.to_be_bytes())
        .finalize();
    let mut bytes = [0; 16];
    bytes.copy_from_slice(digest.get(..16)?);
    // The version and the variant of RFC 9562, version 8.
    bytes[6] = (bytes[6] & 0x0f) | 0x80;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Some(Id::<Message>::from_bytes(bytes))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "identity_tests.rs"]
mod tests;
