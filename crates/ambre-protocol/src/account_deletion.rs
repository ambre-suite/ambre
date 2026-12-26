//! What a deletion of an account sends, and what its proof signs (`SRV-476`).
//!
//! A session alone does not authorize it: a stolen session would erase the
//! account of its owner. The client opens the sealed seed with the passphrase.
//! The signing key of the account then signs the account and the salt of that
//! seal. No sign-in at a provider is asked, so an account whose
//! provider is gone can still be deleted.

use ambre_core::id::{Channel, Document, Id, User};
use ambre_core::{DeletionStanding, DocType, FixedBytes, MasterKeySalt, Signature};

use crate::transcript::SignedTranscript;

/// The domain the transcript opens with, so the signature serves no other use.
pub const DELETION_DOMAIN: &[u8] = b"ambre-account-deletion-v1";

/// The body of a deletion of an account.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct AccountDeletion {
    /// The salt of the sealed seed the passphrase opened. Each seal draws a
    /// fresh salt, so a proof made before a passphrase change deletes nothing.
    pub sealed_under: FixedBytes<MasterKeySalt>,
    /// The Ed25519 signature of the account's signing key over
    /// [`deletion_transcript`], hex.
    pub signature: FixedBytes<Signature>,
}

/// What the deletion of an account takes, and what it waits for (`SRV-474`).
///
/// The relay answers it in the codec of the socket, not in JSON. A JSON
/// reader of it weighs 6 KB in the Sync worker.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeletionPlan {
    pub documents: Vec<Holding>,
    /// The name of each organization that needs another owner first.
    pub organizations: Vec<String>,
}

/// One document, space or channel the account holds.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Holding {
    pub id: Id<Document>,
    pub doc_type: DocType,
    pub standing: DeletionStanding,
    /// The channel the document is the `meta` of.
    pub channel: Option<Id<Channel>>,
}

impl DeletionPlan {
    /// The holdings that stand as `standing`.
    pub fn standing(&self, standing: DeletionStanding) -> impl Iterator<Item = &Holding> {
        self.documents
            .iter()
            .filter(move |holding| holding.standing == standing)
    }

    /// The holdings that stay with others: the user leaves each one, or
    /// declines it.
    pub fn departures(&self) -> impl Iterator<Item = &Holding> {
        self.documents.iter().filter(|holding| {
            matches!(
                holding.standing,
                DeletionStanding::Leave | DeletionStanding::Decline
            )
        })
    }

    /// Whether nothing waits for a transfer or a delete.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.organizations.is_empty() && self.standing(DeletionStanding::Settle).next().is_none()
    }
}

/// The bytes a deletion signs: the domain, the account, then the salt. The two
/// last have one length each, so no two inputs share a transcript.
#[must_use]
pub fn deletion_transcript(
    account: &Id<User>,
    sealed_under: &FixedBytes<MasterKeySalt>,
) -> SignedTranscript {
    SignedTranscript::new([DELETION_DOMAIN, account.as_bytes(), sealed_under.as_slice()].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SRV-474`: a plan crosses the codec unchanged, and a word that waits
    /// holds the deletion.
    #[test]
    fn a_plan_crosses_the_codec_unchanged() {
        let holding = |standing, channel| Holding {
            id: Id::mint(),
            doc_type: DocType::Murmure,
            standing,
            channel,
        };
        let mut plan = DeletionPlan {
            documents: vec![
                holding(DeletionStanding::Goes, None),
                holding(DeletionStanding::Leave, None),
                holding(DeletionStanding::Decline, Some(Id::mint())),
            ],
            organizations: Vec::new(),
        };
        let bytes = postcard::to_allocvec(&plan).unwrap();
        assert_eq!(postcard::from_bytes::<DeletionPlan>(&bytes).unwrap(), plan);
        assert_eq!(plan.departures().count(), 2);
        assert!(plan.is_settled());
        plan.organizations.push("Atelier".to_owned());
        assert!(!plan.is_settled());
        plan.organizations.clear();
        plan.documents.push(holding(DeletionStanding::Settle, None));
        assert!(!plan.is_settled());
    }

    /// `SRV-476`: the proof names the account and the seal, under a domain of
    /// its own.
    #[test]
    fn the_transcript_names_the_account_and_the_seal() {
        let id = |b| Id::<User>::from_bytes([b; 16]);
        let salt = |b| FixedBytes::<MasterKeySalt>::from_array([b; 32]);
        let base = deletion_transcript(&id(1), &salt(2));
        assert!(base.as_bytes().starts_with(DELETION_DOMAIN));
        assert_eq!(base.as_bytes().len(), DELETION_DOMAIN.len() + 16 + 32);
        assert_ne!(base, deletion_transcript(&id(9), &salt(2)));
        assert_ne!(base, deletion_transcript(&id(1), &salt(9)));
    }
}
