//! The exchange key of one call, the wrap of a sender key to one recipient, and the
//! departures a wrap carries.

use super::*;

/// The X25519 key a participant draws for one call, to receive the wraps of the others.
pub struct CallExchangeKey(StaticSecret);

impl std::fmt::Debug for CallExchangeKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CallExchangeKey([REDACTED])")
    }
}

impl CallExchangeKey {
    /// A fresh key from the generator of the OS.
    #[must_use]
    pub fn generate() -> Self {
        let secret = Secret::filled(|bytes: &mut [u8; 32]| random::fill(bytes));
        Self(StaticSecret::from(*secret.expose()))
    }

    /// The public half, which the signed join carries.
    #[must_use]
    pub fn public(&self) -> FixedBytes<ExchangePublicKey> {
        FixedBytes::from_array(ExchangePoint::from(&self.0).to_bytes())
    }

    /// The secret half, for a test that builds a wrap by hand.
    #[cfg(test)]
    pub(super) fn secret(&self) -> &StaticSecret {
        &self.0
    }
}

/// Who a wrap goes from and to, inside one call. The wrap binds all three.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WrapBinding {
    /// The call.
    pub call: Id<Call>,
    /// The participant whose sender key the wrap carries.
    pub sender: Seq<SenderIndex>,
    /// The participant the wrap is for.
    pub recipient: Seq<SenderIndex>,
}

/// A sender key wrapped to one recipient: a nonce, then the sealed generation and key.
/// The relay forwards it and learns its size alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrappedSenderKey {
    pub(super) nonce: FixedBytes<ambre_core::Nonce>,
    pub(super) ciphertext: Payload<ambre_core::Ciphertext>,
}

impl WrappedSenderKey {
    /// The bytes the relay forwards: the version byte, the nonce, then the ciphertext.
    #[must_use]
    pub fn size(&self) -> ambre_core::Count<Octets> {
        ambre_core::Count::new(
            (1 + self.nonce.as_slice().len() as u64).saturating_add(self.ciphertext.len().get()),
        )
    }
}

impl WrappedSenderKey {
    /// The bytes the relay forwards: the version byte, the nonce, then the ciphertext and its
    /// tag.
    #[must_use]
    pub fn to_bytes(&self) -> Payload<SenderKeyWraps> {
        let mut bytes = Vec::with_capacity(WRAP_LEN);
        bytes.push(CALL_FORMAT_VERSION);
        bytes.extend_from_slice(self.nonce.as_slice());
        bytes.extend_from_slice(self.ciphertext.as_bytes());
        Payload::new(bytes)
    }

    /// The wrap `bytes` spell. It opens nothing: [`unwrap_sender_key`] does.
    ///
    /// # Errors
    ///
    /// [`CryptoError::InvalidKeyLength`] for bytes of another length, and
    /// [`CryptoError::UnversionedWrap`] for a first byte no layout names.
    pub fn from_bytes(bytes: &Payload<SenderKeyWraps>) -> Result<Self, CryptoError> {
        let bytes: &[u8; WRAP_LEN] = bytes
            .as_bytes()
            .try_into()
            .map_err(|_| CryptoError::InvalidKeyLength)?;
        let (&version, bytes) = bytes.split_first().ok_or(CryptoError::InvalidKeyLength)?;
        if version != CALL_FORMAT_VERSION {
            return Err(CryptoError::UnversionedWrap);
        }
        let (nonce, ciphertext) = bytes
            .split_first_chunk::<24>()
            .ok_or(CryptoError::InvalidKeyLength)?;
        Ok(Self {
            nonce: FixedBytes::from_array(*nonce),
            ciphertext: Payload::new(ciphertext.to_vec()),
        })
    }
}

/// The key that wraps a sender key from `sender` to `recipient`: X25519, then
/// HKDF-SHA256 over the binding and both public keys.
pub(super) fn wrap_key(
    shared: &crate::ecdh::SharedSecret,
    binding: WrapBinding,
    sender: &FixedBytes<ExchangePublicKey>,
    recipient: &FixedBytes<ExchangePublicKey>,
) -> DocumentKey {
    let mut info = Vec::with_capacity(WRAP_DOMAIN.len() + 96);
    info.extend_from_slice(WRAP_DOMAIN);
    info.extend_from_slice(binding.call.as_bytes());
    info.extend_from_slice(&binding.sender.get().to_be_bytes());
    info.extend_from_slice(&binding.recipient.get().to_be_bytes());
    info.extend_from_slice(sender.as_slice());
    info.extend_from_slice(recipient.as_slice());
    DocumentKey::from_secret(expand_32(shared.as_bytes(), &info))
}

/// The sender indexes a participant had departed when it drew a key: the sessions that key
/// was never wrapped to. The wrap carries them, so a receiver tells a key drawn after a
/// removal from one drawn before it, without the fresh wrap (`CALL-157`).
///
/// It keeps the `DEPARTURE_SLOTS` newest indexes. A receiver reads an index that fell out
/// as one the sender did not depart. A long call fails toward silence, never toward an
/// older key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Departures(Vec<Seq<SenderIndex>>);

impl Departures {
    /// Adds `sender`, which the participant departed. The oldest index falls out past the
    /// slots of a wrap.
    pub fn depart(&mut self, sender: Seq<SenderIndex>) {
        if self.0.contains(&sender) {
            return;
        }
        if self.0.len() >= DEPARTURE_SLOTS {
            self.0.remove(0);
        }
        self.0.push(sender);
    }

    /// Whether the participant had departed one of `sessions` when it drew the key.
    #[must_use]
    pub fn names_any(&self, sessions: &[Seq<SenderIndex>]) -> bool {
        sessions.iter().any(|s| self.0.contains(s))
    }

    /// The count byte, then each slot as a big-endian `u64`, zeros past the count.
    fn write(&self, out: &mut Vec<u8>) {
        let count = self.0.len().min(DEPARTURE_SLOTS);
        out.push(u8::try_from(count).unwrap_or(0));
        for slot in 0..DEPARTURE_SLOTS {
            let index = self.0.get(slot).map_or(0, |index| index.get());
            out.extend_from_slice(&index.to_be_bytes());
        }
    }

    /// Reads back what [`Departures::write`] wrote, or `None` for a count past the slots.
    fn read(bytes: &[u8]) -> Option<Self> {
        let (&count, slots) = bytes.split_first()?;
        let count = usize::from(count);
        if count > DEPARTURE_SLOTS || slots.len() != 8 * DEPARTURE_SLOTS {
            return None;
        }
        let (slots, _) = slots.as_chunks::<8>();
        let indexes = slots
            .iter()
            .take(count)
            .map(|slot| Seq::new(u64::from_be_bytes(*slot)))
            .collect();
        Some(Self(indexes))
    }
}

/// What a wrap opens to: the generation, the departures of the sender and the key. It also
/// holds the place of the membership log the sender had walked when it drew the key.
#[derive(Debug)]
pub struct OpenedWrap {
    pub generation: Seq<KeyGeneration>,
    pub departures: Departures,
    pub heeded: Seq<LogPlaces>,
    pub key: SenderKey,
}

/// Wraps `key` at `generation` from the holder of `own` to the holder of `recipient`
/// alone (`CALL-016`). The wrap carries the `departures` of the sender when it drew the
/// key (`CALL-157`). It also carries `heeded`, the place after the last entry of the
/// membership log the sender had walked then. A receiver closes a key drawn under a log
/// that held no removal it heeded (`CALL-159`).
///
/// # Errors
///
/// [`CryptoError::WeakPublicKey`] for a low-order `recipient`, and
/// [`CryptoError::EncryptionFailed`] from the AEAD.
pub fn wrap_sender_key(
    own: &CallExchangeKey,
    recipient: &FixedBytes<ExchangePublicKey>,
    binding: WrapBinding,
    generation: Seq<KeyGeneration>,
    departures: &Departures,
    heeded: Seq<LogPlaces>,
    key: &SenderKey,
) -> Result<WrappedSenderKey, CryptoError> {
    let shared = crate::ecdh::shared_secret(&own.0, recipient)?;
    let kek = wrap_key(&shared, binding, &own.public(), recipient);
    let plaintext = Secret::filled(|plain: &mut Vec<u8>| {
        plain.reserve_exact(WRAP_PLAIN_LEN);
        plain.extend_from_slice(&generation.get().to_be_bytes());
        plain.extend_from_slice(key.bytes());
        departures.write(plain);
        plain.extend_from_slice(&heeded.get().to_be_bytes());
    });
    let (nonce, ciphertext) =
        crate::aead::seal(plaintext.expose(), &ambre_core::Aad::of(WRAP_DOMAIN), &kek)?;
    Ok(WrappedSenderKey { nonce, ciphertext })
}

/// Opens a wrap the holder of `sender` made for the holder of `own`.
///
/// # Errors
///
/// [`CryptoError::WeakPublicKey`] for a low-order `sender`. [`CryptoError::AeadFailed`]
/// for a wrap made for another binding or another recipient.
/// [`CryptoError::InvalidKeyLength`] for a plaintext of another size or a count of
/// departures past the slots.
pub fn unwrap_sender_key(
    own: &CallExchangeKey,
    sender: &FixedBytes<ExchangePublicKey>,
    binding: WrapBinding,
    wrapped: &WrappedSenderKey,
) -> Result<OpenedWrap, CryptoError> {
    let shared = crate::ecdh::shared_secret(&own.0, sender)?;
    let kek = wrap_key(&shared, binding, sender, &own.public());
    let opened = crate::aead::open(
        &wrapped.nonce,
        &wrapped.ciphertext,
        &ambre_core::Aad::of(WRAP_DOMAIN),
        &kek,
    )?;
    let plain = opened.secret().expose();
    if plain.len() != WRAP_PLAIN_LEN {
        return Err(CryptoError::InvalidKeyLength);
    }
    let (generation, rest) = plain
        .split_first_chunk::<8>()
        .ok_or(CryptoError::InvalidKeyLength)?;
    let (key, rest) = rest
        .split_first_chunk::<32>()
        .ok_or(CryptoError::InvalidKeyLength)?;
    let (departures, heeded) = rest
        .split_at_checked(DEPARTURES_LEN)
        .ok_or(CryptoError::InvalidKeyLength)?;
    let departures = Departures::read(departures).ok_or(CryptoError::InvalidKeyLength)?;
    let heeded: &[u8; 8] = heeded
        .try_into()
        .map_err(|_| CryptoError::InvalidKeyLength)?;
    let key = Secret::try_filled(|out: &mut [u8; 32]| {
        out.copy_from_slice(key);
        Ok::<(), CryptoError>(())
    })?;
    Ok(OpenedWrap {
        generation: Seq::new(u64::from_be_bytes(*generation)),
        departures,
        heeded: Seq::new(u64::from_be_bytes(*heeded)),
        key: SenderKey::from_secret(key),
    })
}
