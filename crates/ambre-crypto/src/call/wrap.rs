//! The X-Wing key of one call and the pair key of two participants. Each derives it from
//! one encapsulation each way. Then the wrap of a sender key to one recipient, and the
//! departures a wrap carries.

use super::*;

/// The X-Wing key a participant draws for one call, to which each other participant
/// encapsulates once (`CALL-169`). It wipes its seed when it drops, and implements no
/// `Clone`.
pub struct CallKemKey(x_wing::DecapsulationKey);

impl std::fmt::Debug for CallKemKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CallKemKey([REDACTED])")
    }
}

impl CallKemKey {
    /// A fresh key from the generator of the OS.
    #[must_use]
    pub fn generate() -> Self {
        let seed = Secret::filled(|bytes: &mut [u8; 32]| random::fill(bytes));
        Self(<x_wing::DecapsulationKey as x_wing::KeyInit>::new(
            seed.expose().into(),
        ))
    }

    /// The public half, which the signed join carries.
    #[must_use]
    pub fn public(&self) -> FixedBytes<XWingPublicKey> {
        use x_wing::KeyExport as _;
        FixedBytes::from_array(
            x_wing::Decapsulator::encapsulation_key(&self.0)
                .to_bytes()
                .0,
        )
    }

    /// The half of a pair key that `encapsulation` carries, which another participant made
    /// to this key. X-Wing rejects nothing: a ciphertext made for another key gives another
    /// secret, so the wraps under that pair key do not open.
    #[must_use]
    pub fn decapsulate(&self, encapsulation: &Encapsulation) -> PairHalf {
        let ct: x_wing::Ciphertext = (*encapsulation.ct.as_array()).into();
        let shared = x_wing::Decapsulate::decapsulate(&self.0, &ct);
        let secret = Secret::filled(|out: &mut [u8; 32]| out.copy_from_slice(&shared));
        Secret::wipe(shared);
        PairHalf {
            ct: encapsulation.ct.clone(),
            secret,
        }
    }
}

/// One encapsulation to the X-Wing key of another participant's join. The relay forwards
/// it as an opaque wrap frame to that participant alone, and learns its size alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Encapsulation {
    ct: Box<FixedBytes<XWingCiphertext>>,
}

impl Encapsulation {
    /// The bytes the relay forwards: the format byte of an encapsulation, then the
    /// ciphertext.
    #[must_use]
    pub fn to_bytes(&self) -> Payload<SenderKeyWraps> {
        let mut bytes = Vec::with_capacity(ENCAPSULATION_LEN);
        bytes.push(CallFormat::Encapsulation.byte());
        bytes.extend_from_slice(self.ct.as_slice());
        Payload::new(bytes)
    }

    /// The encapsulation `bytes` spell, or `None` for bytes of another format or length.
    #[must_use]
    pub fn from_bytes(bytes: &Payload<SenderKeyWraps>) -> Option<Self> {
        (bytes.as_bytes().len() == ENCAPSULATION_LEN).then_some(())?;
        let (&format, ct) = bytes.as_bytes().split_first()?;
        (CallFormat::from_byte(format)? == CallFormat::Encapsulation).then_some(())?;
        Some(Self {
            ct: Box::new(FixedBytes::from_slice(ct).ok()?),
        })
    }
}

/// One half of a pair key: the ciphertext of one encapsulation and its shared secret,
/// wiped when dropped.
pub struct PairHalf {
    ct: Box<FixedBytes<XWingCiphertext>>,
    secret: Secret<[u8; 32]>,
}

impl std::fmt::Debug for PairHalf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PairHalf([REDACTED])")
    }
}

/// Encapsulates once to `peer`, the X-Wing key of another participant's join. It answers
/// what the relay forwards to that participant, and the half this participant keeps.
///
/// # Errors
///
/// [`CryptoError::WeakPublicKey`] for bytes that are no X-Wing key.
pub fn encapsulate(
    peer: &FixedBytes<XWingPublicKey>,
) -> Result<(Encapsulation, PairHalf), CryptoError> {
    let key = x_wing::EncapsulationKey::try_from(peer.as_slice())
        .map_err(|_| CryptoError::WeakPublicKey)?;
    // X-Wing takes 64 uniform bytes per encapsulation, fresh from the platform source and
    // wiped once used.
    let draw = Secret::filled(|draw: &mut Vec<u8>| {
        draw.resize(x_wing::ENCAPSULATION_RANDOMNESS_SIZE, 0);
        random::fill(draw);
    });
    let randomness =
        <&x_wing::kem::common::array::ArrayN<u8, 64>>::try_from(draw.expose().as_slice())
            .map_err(|_| CryptoError::InvalidKeyLength)?;
    let (ct, shared) = key.encapsulate_deterministic(randomness);
    let secret = Secret::filled(|out: &mut [u8; 32]| out.copy_from_slice(&shared));
    Secret::wipe(shared);
    let ct: [u8; x_wing::CIPHERTEXT_SIZE] = ct.into();
    let ct = Box::new(FixedBytes::from_array(ct));
    Ok((Encapsulation { ct: ct.clone() }, PairHalf { ct, secret }))
}

/// One participant of a pair: its sender index and the X-Wing key of its join. It also
/// holds the half of the pair key it encapsulated to the other.
#[derive(Clone, Copy, Debug)]
pub struct PairSide<'a> {
    pub sender: Seq<SenderIndex>,
    pub kem: &'a FixedBytes<XWingPublicKey>,
    pub sent: &'a PairHalf,
}

/// The key two participants of a call share: HKDF-SHA256 over the two shared secrets, one
/// encapsulation each way between their signed joins (`CALL-169`). Both derive it alike:
/// the side of the lower sender index comes first.
pub struct PairKey(Secret<[u8; 32]>);

impl std::fmt::Debug for PairKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PairKey([REDACTED])")
    }
}

impl PairKey {
    /// The pair key of `call` between `a` and `b`, in either order. The info binds the
    /// call, both sender indexes, both join keys and both ciphertexts.
    #[must_use]
    pub fn derive(call: Id<Call>, a: PairSide<'_>, b: PairSide<'_>) -> Self {
        let (low, high) = if a.sender <= b.sender { (a, b) } else { (b, a) };
        let ikm = Secret::filled(|ikm: &mut Vec<u8>| {
            ikm.reserve_exact(64);
            ikm.extend_from_slice(low.sent.secret.expose());
            ikm.extend_from_slice(high.sent.secret.expose());
        });
        let mut info = Vec::with_capacity(PAIR_DOMAIN.len() + 16 + 16 + 2 * (1216 + 1120));
        info.extend_from_slice(PAIR_DOMAIN);
        info.extend_from_slice(call.as_bytes());
        info.extend_from_slice(&low.sender.get().to_be_bytes());
        info.extend_from_slice(&high.sender.get().to_be_bytes());
        info.extend_from_slice(low.kem.as_slice());
        info.extend_from_slice(high.kem.as_slice());
        info.extend_from_slice(low.sent.ct.as_slice());
        info.extend_from_slice(high.sent.ct.as_slice());
        Self(expand_32(ikm.expose(), &info))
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
        bytes.push(CallFormat::V2.byte());
        bytes.extend_from_slice(self.nonce.as_slice());
        bytes.extend_from_slice(self.ciphertext.as_bytes());
        Payload::new(bytes)
    }

    /// The wrap `bytes` spell. It opens nothing: [`unwrap_sender_key`] does.
    ///
    /// # Errors
    ///
    /// [`CryptoError::InvalidKeyLength`] for bytes of another length, and
    /// [`CryptoError::UnversionedWrap`] for a first byte that names no wrap.
    pub fn from_bytes(bytes: &Payload<SenderKeyWraps>) -> Result<Self, CryptoError> {
        let (&version, _) = bytes
            .as_bytes()
            .split_first()
            .ok_or(CryptoError::InvalidKeyLength)?;
        if CallFormat::from_byte(version) != Some(CallFormat::V2) {
            return Err(CryptoError::UnversionedWrap);
        }
        let bytes: &[u8; WRAP_LEN] = bytes
            .as_bytes()
            .try_into()
            .map_err(|_| CryptoError::InvalidKeyLength)?;
        let (_, bytes) = bytes.split_first().ok_or(CryptoError::InvalidKeyLength)?;
        let (nonce, ciphertext) = bytes
            .split_first_chunk::<24>()
            .ok_or(CryptoError::InvalidKeyLength)?;
        Ok(Self {
            nonce: FixedBytes::from_array(*nonce),
            ciphertext: Payload::new(ciphertext.to_vec()),
        })
    }
}

/// The key that wraps a sender key from `binding.sender` to `binding.recipient`:
/// HKDF-SHA256 over the pair key, under the binding.
pub(super) fn wrap_key(pair: &PairKey, binding: WrapBinding) -> DocumentKey {
    let mut info = Vec::with_capacity(WRAP_DOMAIN.len() + 32);
    info.extend_from_slice(WRAP_DOMAIN);
    info.extend_from_slice(binding.call.as_bytes());
    info.extend_from_slice(&binding.sender.get().to_be_bytes());
    info.extend_from_slice(&binding.recipient.get().to_be_bytes());
    DocumentKey::from_secret(expand_32(pair.0.expose(), &info))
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

/// Wraps `key` at `generation` to the recipient of `binding` alone, under the pair key the
/// two share (`CALL-016`, `CALL-169`). The wrap carries the `departures` of the sender when
/// it drew the key (`CALL-157`). It also carries `heeded`, the place after the last entry
/// of the membership log the sender had walked then. A receiver closes a key drawn under a
/// log that held no removal it heeded (`CALL-159`).
///
/// # Errors
///
/// [`CryptoError::EncryptionFailed`] from the AEAD.
pub fn wrap_sender_key(
    pair: &PairKey,
    binding: WrapBinding,
    generation: Seq<KeyGeneration>,
    departures: &Departures,
    heeded: Seq<LogPlaces>,
    key: &SenderKey,
) -> Result<WrappedSenderKey, CryptoError> {
    let kek = wrap_key(pair, binding);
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

/// Opens a wrap the sender of `binding` made for this participant, under the pair key the
/// two share.
///
/// # Errors
///
/// [`CryptoError::AeadFailed`] for a wrap made for another binding or under another pair
/// key. [`CryptoError::InvalidKeyLength`] for a plaintext of another size or a count of
/// departures past the slots.
pub fn unwrap_sender_key(
    pair: &PairKey,
    binding: WrapBinding,
    wrapped: &WrappedSenderKey,
) -> Result<OpenedWrap, CryptoError> {
    let kek = wrap_key(pair, binding);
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
