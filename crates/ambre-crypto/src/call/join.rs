//! The signed join of a participant to a call.

use super::*;

/// What a participant claims when it joins a call, before its signature.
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
    /// The time of the join, on the clock of the joiner.
    pub at: Instant<Authored>,
    /// The index of the participant session.
    pub sender: Seq<SenderIndex>,
    /// The X25519 key of this join, drawn for this call alone.
    pub exchange: FixedBytes<ExchangePublicKey>,
}

/// The bytes a join signature covers: the domain, then each field of the claim.
struct JoinTranscript(Vec<u8>);

impl Transcript for JoinTranscript {
    fn covered_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl JoinClaim {
    fn transcript(&self) -> JoinTranscript {
        let mut bytes = Vec::with_capacity(JOIN_DOMAIN.len() + 136);
        bytes.extend_from_slice(JOIN_DOMAIN);
        bytes.extend_from_slice(self.call.as_bytes());
        bytes.extend_from_slice(self.channel.as_bytes());
        bytes.extend_from_slice(self.member.as_bytes());
        bytes.extend_from_slice(self.identity.as_slice());
        bytes.extend_from_slice(&self.at.get().to_be_bytes());
        bytes.extend_from_slice(&self.sender.get().to_be_bytes());
        bytes.extend_from_slice(self.exchange.as_slice());
        JoinTranscript(bytes)
    }
}

/// A join claim and the signature of its member's identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedJoin {
    claim: JoinClaim,
    signature: FixedBytes<Signature>,
}

impl SignedJoin {
    /// Signs `claim` with `identity`, whose public half the claim names.
    ///
    /// # Errors
    ///
    /// [`CryptoError::InvalidSignature`] when `identity` is not the key the claim names.
    pub fn sign(identity: &SigningKey, claim: JoinClaim) -> Result<Self, CryptoError> {
        if identity.verifying_key().to_bytes() != *claim.identity.as_array() {
            return Err(CryptoError::InvalidSignature);
        }
        let signature = crate::signature::sign_message(identity, &claim.transcript());
        Ok(Self { claim, signature })
    }

    /// The claim, once the identity it names verifies the signature.
    ///
    /// # Errors
    ///
    /// [`CryptoError::InvalidSignature`] when the signature does not verify.
    pub fn verified(&self) -> Result<&JoinClaim, CryptoError> {
        crate::signature::verify_message(
            &self.claim.identity,
            &self.claim.transcript(),
            &self.signature,
        )?;
        Ok(&self.claim)
    }

    /// The bytes the relay carries. The version byte comes first, then each field of the
    /// claim at its fixed length in the order of the transcript, then the signature. Every
    /// signed join has one size.
    #[must_use]
    pub fn to_bytes(&self) -> Payload<SignedJoins> {
        let transcript = self.claim.transcript();
        let fields = transcript
            .covered_bytes()
            .get(JOIN_DOMAIN.len()..)
            .unwrap_or_default();
        let mut bytes = Vec::with_capacity(SIGNED_JOIN_LEN);
        bytes.push(CALL_FORMAT_VERSION);
        bytes.extend_from_slice(fields);
        bytes.extend_from_slice(self.signature.as_slice());
        Payload::new(bytes)
    }

    /// The signed join `bytes` spell. It reads the fields alone: [`SignedJoin::verified`]
    /// checks the signature.
    ///
    /// # Errors
    ///
    /// [`CryptoError::InvalidKeyLength`] for bytes of another length, and
    /// [`CryptoError::UnversionedWrap`] for a first byte no layout names.
    pub fn from_bytes(bytes: &Payload<SignedJoins>) -> Result<Self, CryptoError> {
        let bytes: &[u8; SIGNED_JOIN_LEN] = bytes
            .as_bytes()
            .try_into()
            .map_err(|_| CryptoError::InvalidKeyLength)?;
        let (&version, bytes) = bytes.split_first().ok_or(CryptoError::InvalidKeyLength)?;
        if version != CALL_FORMAT_VERSION {
            return Err(CryptoError::UnversionedWrap);
        }
        let (call, rest) = bytes
            .split_first_chunk::<16>()
            .ok_or(CryptoError::InvalidKeyLength)?;
        let (channel, rest) = rest
            .split_first_chunk::<16>()
            .ok_or(CryptoError::InvalidKeyLength)?;
        let (member, rest) = rest
            .split_first_chunk::<16>()
            .ok_or(CryptoError::InvalidKeyLength)?;
        let (identity, rest) = rest
            .split_first_chunk::<32>()
            .ok_or(CryptoError::InvalidKeyLength)?;
        let (at, rest) = rest
            .split_first_chunk::<8>()
            .ok_or(CryptoError::InvalidKeyLength)?;
        let (sender, rest) = rest
            .split_first_chunk::<8>()
            .ok_or(CryptoError::InvalidKeyLength)?;
        let (exchange, signature) = rest
            .split_first_chunk::<32>()
            .ok_or(CryptoError::InvalidKeyLength)?;
        let signature: &[u8; 64] = signature
            .try_into()
            .map_err(|_| CryptoError::InvalidKeyLength)?;
        Ok(Self {
            claim: JoinClaim {
                call: Id::from_bytes(*call),
                channel: Id::from_bytes(*channel),
                member: Id::from_bytes(*member),
                identity: FixedBytes::from_array(*identity),
                at: Instant::new(u64::from_be_bytes(*at)),
                sender: Seq::new(u64::from_be_bytes(*sender)),
                exchange: FixedBytes::from_array(*exchange),
            },
            signature: FixedBytes::from_array(*signature),
        })
    }

    /// A copy whose claim another participant rewrote, for a test of the refusal.
    #[cfg(test)]
    pub(crate) fn with_claim(&self, claim: JoinClaim) -> Self {
        Self {
            claim,
            signature: self.signature,
        }
    }
}
