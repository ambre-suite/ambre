//! The signed join of a participant to a call: the X-Wing key of the join under the
//! composite signature of Ed25519 and ML-DSA-65 (`CALL-169`).

use super::*;

/// The three public keys of an account beside its Ed25519 identity. The membership log
/// names their digest, so a participant checks a join against the keys the log signs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountKeys {
    /// The X25519 key of the account.
    pub exchange: FixedBytes<ExchangePublicKey>,
    /// The X-Wing key of the account.
    pub xwing: Box<FixedBytes<XWingPublicKey>>,
    /// The ML-DSA-65 key of the account, which signs the join beside the identity.
    pub mldsa: Box<FixedBytes<MlDsaPublicKey>>,
}

/// What a participant claims when it joins a call, before its signatures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinClaim {
    /// The call joined.
    pub call: Id<Call>,
    /// The channel the call belongs to.
    pub channel: Id<Channel>,
    /// The member who joins.
    pub member: Id<User>,
    /// The Ed25519 identity of the member, which signs the claim.
    pub identity: FixedBytes<PublicKey>,
    /// The other keys of the member's account. Its ML-DSA-65 key signs the claim too.
    pub keys: AccountKeys,
    /// The time of the join, on the clock of the joiner.
    pub at: Instant<Authored>,
    /// The index of the participant session.
    pub sender: Seq<SenderIndex>,
    /// The X-Wing key of this join, drawn for this call alone, to which each other
    /// participant encapsulates once.
    pub kem: Box<FixedBytes<XWingPublicKey>>,
}

/// The bytes both join signatures cover: the domain, then each field of the claim.
struct JoinTranscript(Vec<u8>);

impl Transcript for JoinTranscript {
    fn covered_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl JoinClaim {
    fn transcript(&self) -> JoinTranscript {
        let mut bytes = Vec::with_capacity(JOIN_DOMAIN.len() + SIGNED_JOIN_LEN);
        bytes.extend_from_slice(JOIN_DOMAIN);
        bytes.extend_from_slice(self.call.as_bytes());
        bytes.extend_from_slice(self.channel.as_bytes());
        bytes.extend_from_slice(self.member.as_bytes());
        bytes.extend_from_slice(self.identity.as_slice());
        bytes.extend_from_slice(self.keys.exchange.as_slice());
        bytes.extend_from_slice(self.keys.xwing.as_slice());
        bytes.extend_from_slice(self.keys.mldsa.as_slice());
        bytes.extend_from_slice(&self.at.get().to_be_bytes());
        bytes.extend_from_slice(&self.sender.get().to_be_bytes());
        bytes.extend_from_slice(self.kem.as_slice());
        JoinTranscript(bytes)
    }
}

/// A join claim and the composite signature of its member: Ed25519 and ML-DSA-65 over one
/// transcript. A join verifies only when both do, so neither scheme alone forges one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedJoin {
    claim: JoinClaim,
    signature: FixedBytes<Signature>,
    pq_signature: Box<FixedBytes<MlDsaSignature>>,
}

impl SignedJoin {
    /// Signs `claim` with `identity` and `pq`, whose public halves the claim names.
    ///
    /// # Errors
    ///
    /// [`CryptoError::InvalidSignature`] when either key is not the one the claim names.
    pub fn sign(
        identity: &SigningKey,
        pq: &crate::keys::MlDsaKey,
        claim: JoinClaim,
    ) -> Result<Self, CryptoError> {
        if identity.verifying_key().to_bytes() != *claim.identity.as_array()
            || pq.public_key() != *claim.keys.mldsa
        {
            return Err(CryptoError::InvalidSignature);
        }
        let transcript = claim.transcript();
        let signature = crate::signature::sign_message(identity, &transcript);
        let pq_signature = Box::new(pq.sign(&transcript)?);
        Ok(Self {
            claim,
            signature,
            pq_signature,
        })
    }

    /// The claim, once both keys it names verify their signatures (`CALL-169`).
    ///
    /// # Errors
    ///
    /// [`CryptoError::InvalidSignature`] when either signature does not verify.
    pub fn verified(&self) -> Result<&JoinClaim, CryptoError> {
        let transcript = self.claim.transcript();
        crate::signature::verify_message(&self.claim.identity, &transcript, &self.signature)?;
        crate::keys::verify_ml_dsa(&self.claim.keys.mldsa, &transcript, &self.pq_signature)?;
        Ok(&self.claim)
    }

    /// The bytes the relay carries. The version byte comes first, then each field of the
    /// claim at its fixed length in the order of the transcript, then the two signatures.
    /// Every signed join has one size.
    #[must_use]
    pub fn to_bytes(&self) -> Payload<SignedJoins> {
        let transcript = self.claim.transcript();
        let fields = transcript
            .covered_bytes()
            .get(JOIN_DOMAIN.len()..)
            .unwrap_or_default();
        let mut bytes = Vec::with_capacity(SIGNED_JOIN_LEN);
        bytes.push(CallFormat::V2.byte());
        bytes.extend_from_slice(fields);
        bytes.extend_from_slice(self.signature.as_slice());
        bytes.extend_from_slice(self.pq_signature.as_slice());
        Payload::new(bytes)
    }

    /// The signed join `bytes` spell. It reads the fields alone: [`SignedJoin::verified`]
    /// checks the signatures.
    ///
    /// # Errors
    ///
    /// [`CryptoError::InvalidKeyLength`] for bytes of another length, and
    /// [`CryptoError::UnversionedWrap`] for a first byte that names no join.
    pub fn from_bytes(bytes: &Payload<SignedJoins>) -> Result<Self, CryptoError> {
        let short = || CryptoError::InvalidKeyLength;
        let (&version, _) = bytes.as_bytes().split_first().ok_or_else(short)?;
        if CallFormat::from_byte(version) != Some(CallFormat::V2) {
            return Err(CryptoError::UnversionedWrap);
        }
        if bytes.as_bytes().len() != SIGNED_JOIN_LEN {
            return Err(short());
        }
        let mut rest = bytes.as_bytes().get(1..).ok_or_else(short)?;
        let mut take = |len: usize| -> Result<&[u8], CryptoError> {
            let (head, tail) = rest.split_at_checked(len).ok_or_else(short)?;
            rest = tail;
            Ok(head)
        };
        let id = |bytes: &[u8]| -> Result<[u8; 16], CryptoError> {
            bytes.try_into().map_err(|_| short())
        };
        let word = |bytes: &[u8]| -> Result<u64, CryptoError> {
            Ok(u64::from_be_bytes(bytes.try_into().map_err(|_| short())?))
        };
        let call = id(take(16)?)?;
        let channel = id(take(16)?)?;
        let member = id(take(16)?)?;
        let identity = FixedBytes::from_slice(take(32)?).map_err(|_| short())?;
        let exchange = FixedBytes::from_slice(take(32)?).map_err(|_| short())?;
        let xwing = FixedBytes::from_slice(take(1216)?).map_err(|_| short())?;
        let mldsa = FixedBytes::from_slice(take(1952)?).map_err(|_| short())?;
        let at = word(take(8)?)?;
        let sender = word(take(8)?)?;
        let kem = FixedBytes::from_slice(take(1216)?).map_err(|_| short())?;
        let signature = FixedBytes::from_slice(take(64)?).map_err(|_| short())?;
        let pq_signature = FixedBytes::from_slice(take(3309)?).map_err(|_| short())?;
        Ok(Self {
            claim: JoinClaim {
                call: Id::from_bytes(call),
                channel: Id::from_bytes(channel),
                member: Id::from_bytes(member),
                identity,
                keys: AccountKeys {
                    exchange,
                    xwing: Box::new(xwing),
                    mldsa: Box::new(mldsa),
                },
                at: Instant::new(at),
                sender: Seq::new(sender),
                kem: Box::new(kem),
            },
            signature,
            pq_signature: Box::new(pq_signature),
        })
    }

    /// A copy whose claim another participant rewrote, for a test of the refusal.
    #[cfg(test)]
    pub(crate) fn with_claim(&self, claim: JoinClaim) -> Self {
        Self {
            claim,
            signature: self.signature,
            pq_signature: self.pq_signature.clone(),
        }
    }

    /// A copy whose ML-DSA-65 signature another key made, for a test that one scheme
    /// alone forges no join.
    #[cfg(test)]
    pub(crate) fn with_pq_signature(&self, pq_signature: FixedBytes<MlDsaSignature>) -> Self {
        Self {
            claim: self.claim.clone(),
            signature: self.signature,
            pq_signature: Box::new(pq_signature),
        }
    }
}
