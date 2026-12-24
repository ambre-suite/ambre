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

/// `SYNC-373`: a removal holds under the signature of a present owner
/// of the space alone. One by another key, one over another space and
/// one whose signature names another channel take no entry out.
#[test]
fn a_removal_holds_under_an_owner_of_the_space_alone() {
    let (owner, stranger) = (signer(1), signer(2));
    let space = Id::<Space>::mint();
    let channels: Vec<Id<Channel>> = (0..4).map(|_| Id::<Channel>::mint()).collect();
    let forged = http::CatalogueRemovalEntry {
        channel: channels[3],
        ..removal(&owner, space, channels[2])
    };
    let removals = [
        removal(&owner, space, channels[0]),
        removal(&stranger, space, channels[1]),
        removal(&owner, Id::<Space>::mint(), channels[2]),
        forged,
    ];
    let keys: HashSet<_> = [FixedBytes::from_array(owner.verifying_key().to_bytes())].into();
    assert_eq!(removed_under(space, &removals, &keys), [channels[0]]);
    assert!(removed_under(space, &removals, &HashSet::new()).is_empty());
}

/// A relay that answers each read with the next of `answers`, in order.
struct Reads {
    answers: std::cell::RefCell<std::collections::VecDeque<serde_json::Value>>,
}

impl ShareHttp for Reads {
    async fn get_json<T: serde::de::DeserializeOwned>(
        &self,
        _: &http::Url<http::Route>,
    ) -> Result<T, http::HttpError> {
        let answer = self.answers.borrow_mut().pop_front().expect("one read");
        Ok(serde_json::from_value(answer).expect("the shape of the answer"))
    }
    async fn post_json<B: serde::Serialize, R: serde::de::DeserializeOwned>(
        &self,
        _: &http::Url<http::Route>,
        _: &B,
    ) -> Result<R, http::HttpError> {
        panic!("a listing writes nothing")
    }
    async fn delete<B: serde::Serialize>(
        &self,
        _: &http::Url<http::Route>,
        _: &B,
    ) -> Result<(), http::HttpError> {
        panic!("a listing deletes nothing")
    }
    async fn patch<B: serde::Serialize>(
        &self,
        _: &http::Url<http::Route>,
        _: &B,
    ) -> Result<(), http::HttpError> {
        panic!("a listing changes nothing")
    }
}

/// `SYNC-373`: a listing under a footing reads the log of the space, and takes
/// out the entry its owner removed. An editor signs the removal of the other,
/// and that entry stays. With no footing no removal holds, and the
/// log is not read.
#[tokio::test]
async fn a_listing_takes_out_the_entry_the_owner_of_the_space_removed() {
    use crate::membership_log::tests::{DOC, Person, append};
    let (owner, editor) = (Person::new(1), Person::new(2));
    let mut entries = Vec::new();
    append(
        &mut entries,
        &owner,
        &owner,
        ambre_protocol::MembershipAct::Create,
        ambre_core::Role::Owner,
    );
    append(
        &mut entries,
        &owner,
        &editor,
        ambre_protocol::MembershipAct::Invite,
        ambre_core::Role::Editor,
    );
    let log: Vec<_> = entries
        .iter()
        .map(|entry| crate::membership_log::encode(entry).expect("an entry"))
        .collect();
    let space = Id::<Space>::from_document(DOC);
    let anchor = entries.first().and_then(crate::membership_log::digest);
    let footing = Footing::sealed_in_catalogue(DOC, anchor.expect("a first entry"));
    let (kept, gone) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let listing = serde_json::json!({
        "channels": [kept.to_string()],
        "removals": [removal(&owner.key, space, gone), removal(&editor.key, space, kept)],
    });
    let members = serde_json::json!({ "members": [], "log": log });
    let root = http::Url::<http::ApiRoot>::of(
        http::UrlScheme::Https,
        &http::Url::<http::RelayHost>::new("relay.test".to_owned()),
    );
    for (footing, answers, removed) in [
        (Some(footing), vec![listing.clone(), members], vec![gone]),
        (None, vec![listing], Vec::new()),
    ] {
        let relay = Reads {
            answers: std::cell::RefCell::new(answers.into()),
        };
        let listed = list_space_channels(&relay, &root, space, footing, &LogRule::document())
            .await
            .expect("a listing");
        assert_eq!(listed.channels, [kept]);
        assert_eq!(listed.removed, removed);
        assert!(relay.answers.borrow().is_empty(), "each answer is read");
    }
}
