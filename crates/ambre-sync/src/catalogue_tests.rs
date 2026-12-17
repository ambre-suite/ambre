use super::*;
use std::collections::HashSet;

/// The key of a member who signs, from a seed of `fill` bytes.
fn signer(fill: u8) -> ed25519_dalek::SigningKey {
    ed25519_dalek::SigningKey::from_bytes(&[fill; 32])
}

/// The removal `key` signs of `channel` from the catalogue of `space`.
fn removal(
    key: &ed25519_dalek::SigningKey,
    space: Id<Space>,
    channel: Id<Channel>,
) -> http::CatalogueRemovalEntry {
    let transcript = ambre_protocol::catalogue_removal::removal_transcript(space, channel);
    http::CatalogueRemovalEntry {
        channel,
        signer: FixedBytes::from_array(key.verifying_key().to_bytes()),
        signature: FixedBytes::from_array(
            ed25519_dalek::Signer::sign(key, transcript.as_bytes()).to_bytes(),
        ),
    }
}

/// `SYNC-373`: a removal holds under the signature of a present owner or
/// admin of the space alone. One by another key, one over another space and
/// one whose signature names another channel take no entry out.
#[test]
fn a_removal_holds_under_an_owner_or_an_admin_of_the_space_alone() {
    let (admin, stranger) = (signer(1), signer(2));
    let space = Id::<Space>::mint();
    let channels: Vec<Id<Channel>> = (0..4).map(|_| Id::<Channel>::mint()).collect();
    let forged = http::CatalogueRemovalEntry {
        channel: channels[3],
        ..removal(&admin, space, channels[2])
    };
    let removals = [
        removal(&admin, space, channels[0]),
        removal(&stranger, space, channels[1]),
        removal(&admin, Id::<Space>::mint(), channels[2]),
        forged,
    ];
    let keys: HashSet<_> = [FixedBytes::from_array(admin.verifying_key().to_bytes())].into();
    assert_eq!(removed_under(space, &removals, &keys), [channels[0]]);
    assert!(removed_under(space, &removals, &HashSet::new()).is_empty());
}
