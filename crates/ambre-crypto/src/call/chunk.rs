use super::*;

/// The private suite of RFC 9605 the chunks use: ChaCha20-Poly1305, HKDF-SHA256.
const SUITE: u16 = 0xF001;
/// The config byte of the header: an 8-byte key identifier, then an 8-byte counter. The SFU
/// reads it too, so `ambre-core` holds it.
/// The length of the header: the config byte, the key identifier, the counter.
pub(super) const HEADER_LEN: usize = 17;
/// The length of the Poly1305 tag.
pub(super) const TAG_LEN: usize = 16;
/// The length of the ChaCha20-Poly1305 nonce, and of the salt of RFC 9605.
const SALT_LEN: usize = 12;
/// The largest clear audio chunk a sealed chunk carries. Opus at a constant 64 kbit/s writes 160 bytes
/// per 20 ms.
pub(super) const AUDIO_CLEAR_CAP: usize = 160;
/// The padded plaintext of an audio chunk: the length, then the clear chunk and its padding.
const AUDIO_BODY_LEN: usize = 2 + AUDIO_CLEAR_CAP;
/// The most ratchets a receiver derives to reach the generation a chunk names.
pub(super) const MAX_RATCHETS: ambre_core::Count<ambre_core::Ratchets> = ambre_core::Count::new(64);
/// The delay between a leave and the fresh key in use: the target of the call sender key
/// switch row of `ambre-spec-budgets.md section 1`. A sender seals under its fresh key once the
/// delay passed after it drew the key (`CALL-027`). A receiver retires the older epochs of that
/// sender once the delay passed after the fresh key reached it (`CALL-135`). It also retires
/// them once the delay passed after a removal, fresh key or not (`CALL-157`).
pub const SWITCH_DELAY: TimeSpan<Ms> = TimeSpan::new(5_000);
/// The most openers a receiver keeps per sender, the newest ones.
pub(super) const OPENERS_PER_SENDER: ambre_core::Count<Openers> = ambre_core::Count::new(8);

/// A number of chunk openers a receiver keeps.
pub(super) enum Openers {}

impl ambre_core::CountKind for Openers {
    type Repr = u64;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Openers");
}

/// What the seal adds to a video chunk: the header and the tag, and no padding (`ZK-028`).
pub const VIDEO_OVERHEAD: Count<Octets> = Count::new((HEADER_LEN + TAG_LEN) as u64);

// A change of the header, the body or the tag fails the build until the figure moves too.
const _: () = assert!(AUDIO_CHUNK_SIZE.get() == (HEADER_LEN + AUDIO_BODY_LEN + TAG_LEN) as u64);

/// The label of the ratchet of a sender key.
const RATCHET_LABEL: &[u8] = b"ambre-call-ratchet-v1";
/// The domain of the signed join of a call.
pub(super) const JOIN_DOMAIN: &[u8] = b"ambre-call-join-v2";
/// The domain of the key that wraps a sender key, and the additional data of the wrap.
pub(super) const WRAP_DOMAIN: &[u8] = b"ambre-call-wrap-v2";
/// The domain of the pair key two participants derive from one encapsulation each way.
pub(super) const PAIR_DOMAIN: &[u8] = b"ambre-call-pair-v1";
/// The layout a signed join and a wrap open with on the wire, as their first byte
/// (`CALL-168`, audit `PQ-08`). A second layout takes a second variant, and a reader refuses a
/// byte no variant names before it reads a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CallFormat {
    /// The join of an X-Wing key under the composite signature of Ed25519 and ML-DSA-65,
    /// and the wrap under the pair key of two encapsulations (`CALL-169`). Byte 1 named the
    /// join of an X25519 key and the wrap of one exchange, which no reader takes now.
    V2,
    /// One encapsulation to the X-Wing key of a join, one half of a pair key.
    Encapsulation,
}

impl CallFormat {
    /// The byte the layout is spelled with.
    pub(super) const fn byte(self) -> u8 {
        match self {
            Self::V2 => 2,
            Self::Encapsulation => 3,
        }
    }

    /// The layout `byte` spells, or `None` for a byte no layout writes.
    pub(super) const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            2 => Some(Self::V2),
            3 => Some(Self::Encapsulation),
            _ => None,
        }
    }
}
/// The length of a signed join on the wire, field by field. The version byte comes first.
/// The call, the channel and the member take 16 bytes each, and the Ed25519 identity 32.
/// The keys of the account follow: X25519 32, X-Wing 1 216 and ML-DSA-65 1 952. The time
/// and the sender index take 8 each, and the X-Wing key of the join 1 216. The Ed25519
/// signature takes 64, then the ML-DSA-65 signature 3 309.
pub(super) const SIGNED_JOIN_LEN: usize =
    1 + 16 * 3 + 32 + 32 + 1216 + 1952 + 8 + 8 + 1216 + 64 + 3309;
/// The length of an encapsulation on the wire: its format byte, then the ciphertext.
pub(super) const ENCAPSULATION_LEN: usize = 1 + 1120;
/// The most departed sender indexes a wrap carries, the newest ones (`CALL-157`).
pub(super) const DEPARTURE_SLOTS: usize = 16;
/// The length of a wrap on the wire. It holds the version byte, the 24-byte nonce, the 8-byte
/// generation and the 32-byte key. The count of departures and their slots follow, then the 8-byte place of the log
/// its sender heeded, then the 16-byte tag. Every wrap has one size, whatever the count.
pub(super) const WRAP_LEN: usize = 1 + 24 + WRAP_PLAIN_LEN + 16;
/// The plaintext of a wrap: the generation, the key, the count, each slot, then the place.
pub(super) const WRAP_PLAIN_LEN: usize = 8 + 32 + DEPARTURES_LEN + 8;
/// The departures in a wrap: the count, then each slot.
pub(super) const DEPARTURES_LEN: usize = 1 + 8 * DEPARTURE_SLOTS;

/// Why a chunk was not sealed or not opened. The receiver drops a chunk on any of them,
/// and tells no sender which.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ChunkError {
    /// The bytes are no chunk of this format: too short, or another config byte.
    #[error("malformed chunk")]
    Malformed,
    /// No key the receiver holds, or derives, matches the key identifier.
    #[error("no key for the chunk")]
    UnknownKey,
    /// The counter falls outside the replay window of its key, or the key saw it already.
    #[error("replayed chunk")]
    Replayed,
    /// The tag does not verify: another key, another header or changed bytes.
    #[error("chunk does not open")]
    Unopened,
    /// A clear audio chunk larger than the fixed size.
    #[error("chunk too large")]
    ChunkTooLarge,
    /// The key identifier names an epoch of its sender older than one a chunk opened under.
    /// A newer epoch retires every older key of that sender (`CALL-125`).
    #[error("retired key")]
    Retired,
    /// A track this version seals nothing of, or a chunk handed to the door of another track.
    #[error("track not carried")]
    TrackNotCarried,
    /// The keyframe bit of a VP8 chunk and the kind its encoder names differ (`CALL-097`).
    #[error("keyframe bit and kind differ")]
    KindMismatch,
    /// The key identifier names a field past the width of the header.
    #[error("key identifier out of range")]
    KeyIdentifierOutOfRange,
}

/// The sender key of one participant session, at one generation.
///
/// The bytes are drawn from the generator of the OS, ratcheted or unwrapped. No other door
/// builds one, so no sender key derives from a channel key or a document key (`CALL-002`).
/// The Sync worker and the call worker share one key, so it holds one [`Secret`] behind an
/// [`Arc`], wiped when the last owner drops it.
#[derive(Clone, Debug)]
pub struct SenderKey(Arc<Secret<[u8; 32]>>);

impl SenderKey {
    /// A fresh key from the generator of the OS.
    #[must_use]
    pub fn generate() -> Self {
        Self(Arc::new(Secret::filled(|key: &mut [u8; 32]| {
            random::fill(key);
        })))
    }

    /// The key one generation up: HKDF-SHA256 over this key. A holder of the new key
    /// derives nothing of this one.
    #[must_use]
    pub fn ratcheted(&self) -> Self {
        Self(Arc::new(expand_32(self.0.expose(), RATCHET_LABEL)))
    }

    /// The key a handoff or a wrap opened, already in its [`Secret`]. Only the two doors of
    /// `call/` that read a key back call it: [`KeyHandoff::from_port`] and
    /// [`unwrap_sender_key`] (`CALL-002`).
    pub(super) fn from_secret(key: Secret<[u8; 32]>) -> Self {
        Self(Arc::new(key))
    }

    /// The raw key, for this module alone.
    pub(super) fn bytes(&self) -> &[u8; 32] {
        self.0.expose()
    }
}

/// HKDF-SHA256 with an empty salt over `ikm`, expanded to 32 bytes under `info`.
#[expect(
    clippy::expect_used,
    reason = "HKDF-SHA256 expands up to 8160 bytes, and 32 is far below that"
)]
pub(super) fn expand_32(ikm: &[u8], info: &[u8]) -> Secret<[u8; 32]> {
    let hk = Hkdf::<Sha256>::new(None, ikm);
    Secret::filled(|out: &mut [u8; 32]| {
        hk.expand(info, out)
            .expect("HKDF-SHA256 expand of 32 bytes is within the output limit");
    })
}

/// The key and the salt of one key identifier, by the key schedule of RFC 9605, wiped
/// when dropped.
pub(super) struct ChunkKey(Secret<([u8; 32], [u8; SALT_LEN])>);

impl ChunkKey {
    /// Derives the key and the salt of `kid` from the sender key, or `None` for a key
    /// identifier past the width of the header.
    #[expect(
        clippy::expect_used,
        reason = "HKDF-SHA256 expands up to 8160 bytes, and 32 is far below that"
    )]
    pub(super) fn derive(sender_key: &SenderKey, kid: KeyIdentifier) -> Option<Self> {
        let spelled = kid.to_bytes()?;
        // The pseudorandom key stays in the HKDF state, which the primitive does not wipe,
        // as `ambre-spec-zero-knowledge.md section 2` states of every derivation.
        let (_, hk) = Hkdf::<Sha256>::extract(None, sender_key.bytes());
        let label = |name: &[u8]| {
            let mut info = Vec::with_capacity(name.len() + 10);
            info.extend_from_slice(name);
            info.extend_from_slice(spelled.as_slice());
            info.extend_from_slice(&SUITE.to_be_bytes());
            info
        };
        Some(Self(Secret::filled(
            |(key, salt): &mut ([u8; 32], [u8; SALT_LEN])| {
                hk.expand(&label(b"SFrame 1.0 Secret key "), key)
                    .expect("HKDF-SHA256 expand of 32 bytes is within the output limit");
                hk.expand(&label(b"SFrame 1.0 Secret salt "), salt)
                    .expect("HKDF-SHA256 expand of 12 bytes is within the output limit");
            },
        )))
    }

    /// The nonce of `counter`: the salt XOR the counter, left-padded to 12 bytes.
    pub(super) fn nonce(&self, counter: Seq<ChunkCounter>) -> chacha20poly1305::Nonce {
        let mut nonce = self.0.expose().1;
        for (byte, count) in nonce
            .iter_mut()
            .skip(SALT_LEN - 8)
            .zip(counter.get().to_be_bytes())
        {
            *byte ^= count;
        }
        nonce.into()
    }

    pub(super) fn cipher(&self) -> ChaCha20Poly1305 {
        ChaCha20Poly1305::new((&self.0.expose().0).into())
    }
}

#[cfg(test)]
impl ChunkKey {
    /// A key and a salt given whole, as an AEAD test vector names them. At counter 0 the
    /// nonce is the salt itself.
    pub(super) fn from_parts(key: [u8; 32], salt: [u8; SALT_LEN]) -> Self {
        Self(Secret::filled(|(k, s): &mut ([u8; 32], [u8; SALT_LEN])| {
            *k = key;
            *s = salt;
        }))
    }
}

/// The header of a chunk: what the SFU and the receiver read before any key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkHeader {
    /// Which key sealed the chunk.
    pub kid: KeyIdentifier,
    /// The counter of the chunk under that key.
    pub counter: Seq<ChunkCounter>,
}

impl ChunkHeader {
    /// Reads the header of an audio chunk, which carries no clear prefix.
    ///
    /// # Errors
    ///
    /// [`ChunkError::Malformed`] for bytes too short to hold a header and a tag, another
    /// config byte, or a key identifier with no track.
    pub fn read_audio(chunk: &Payload<SealedChunk>) -> Result<Self, ChunkError> {
        Self::read_past(chunk, Count::new(0))
    }

    /// Reads the header of a VP8 chunk, past the clear prefix its keyframe bit names, and
    /// answers that prefix too. A prefix of another length moves the header, so the config byte
    /// or the tag refuses the chunk (`CALL-098`).
    ///
    /// # Errors
    ///
    /// [`ChunkError::Malformed`] for an empty chunk, and as [`Self::read_audio`] past the prefix.
    pub fn read_video(chunk: &Payload<SealedChunk>) -> Result<(Count<Octets>, Self), ChunkError> {
        let (_, prefix) = vp8_prefix(chunk).ok_or(ChunkError::Malformed)?;
        Self::read_past(chunk, prefix).map(|header| (prefix, header))
    }

    /// Reads the header that starts `prefix` bytes into `chunk`.
    fn read_past(chunk: &Payload<SealedChunk>, prefix: Count<Octets>) -> Result<Self, ChunkError> {
        let bytes = usize::try_from(prefix.get())
            .ok()
            .and_then(|prefix| chunk.as_bytes().get(prefix..))
            .ok_or(ChunkError::Malformed)?;
        let (&config, rest) = bytes.split_first().ok_or(ChunkError::Malformed)?;
        let (kid, rest) =
            FixedBytes::<KeyIdentifierBytes>::split_from(rest).ok_or(ChunkError::Malformed)?;
        let (counter, rest) = rest.split_first_chunk::<8>().ok_or(ChunkError::Malformed)?;
        if config != CONFIG_BYTE || rest.len() < TAG_LEN {
            return Err(ChunkError::Malformed);
        }
        Ok(Self {
            kid: KeyIdentifier::from_bytes(&kid).ok_or(ChunkError::Malformed)?,
            counter: Seq::new(u64::from_be_bytes(*counter)),
        })
    }
}

/// The one door from a clear chunk to a sealed chunk, for one key identifier.
///
/// It holds the counter of its key and issues each one once, so one key never seals two
/// chunks under one counter (`CALL-005`). No caller hands it a counter.
pub struct ChunkSealer {
    kid: KeyIdentifier,
    spelled: FixedBytes<KeyIdentifierBytes>,
    key: ChunkKey,
    counters: Issuer<ChunkCounter>,
}

impl ChunkSealer {
    /// A sealer of the chunks of `kid` under `sender_key`, at the generation `kid` names.
    ///
    /// # Errors
    ///
    /// [`ChunkError::KeyIdentifierOutOfRange`] for a sender index or a generation past the
    /// width of the header.
    pub fn new(sender_key: &SenderKey, kid: KeyIdentifier) -> Result<Self, ChunkError> {
        Ok(Self {
            kid,
            spelled: kid.to_bytes().ok_or(ChunkError::KeyIdentifierOutOfRange)?,
            key: ChunkKey::derive(sender_key, kid).ok_or(ChunkError::KeyIdentifierOutOfRange)?,
            counters: Issuer::default(),
        })
    }

    /// The key identifier this sealer writes.
    #[must_use]
    pub const fn kid(&self) -> KeyIdentifier {
        self.kid
    }

    /// Seals one clear audio chunk, padded to [`AUDIO_CHUNK_SIZE`] (`CALL-007`), under the next
    /// counter.
    ///
    /// # Errors
    ///
    /// [`ChunkError::ChunkTooLarge`] for a clear chunk past the fixed size, which is not
    /// sent. [`ChunkError::TrackNotCarried`] for a sealer of another track.
    /// [`ChunkError::Unopened`] when the cipher refuses, which a chunk this size never reaches.
    pub fn seal(
        &mut self,
        clear: &Payload<ClearChunk>,
    ) -> Result<Payload<SealedChunk>, ChunkError> {
        if self.kid.track != Track::Audio {
            return Err(ChunkError::TrackNotCarried);
        }
        let clear = clear.as_bytes();
        let length = u16::try_from(clear.len())
            .ok()
            .filter(|_| clear.len() <= AUDIO_CLEAR_CAP)
            .ok_or(ChunkError::ChunkTooLarge)?;
        let counter = self.counters.issue();
        let mut chunk = Vec::with_capacity(HEADER_LEN + AUDIO_BODY_LEN + TAG_LEN);
        chunk.push(CONFIG_BYTE);
        chunk.extend_from_slice(self.spelled.as_slice());
        chunk.extend_from_slice(&counter.get().to_be_bytes());
        chunk.extend_from_slice(&length.to_be_bytes());
        chunk.extend_from_slice(clear);
        chunk.resize(HEADER_LEN + AUDIO_BODY_LEN, 0);
        let (aad, body) = chunk.split_at_mut(HEADER_LEN);
        let tag = self
            .key
            .cipher()
            .encrypt_in_place_detached(&self.key.nonce(counter), aad, body)
            .map_err(|_| ChunkError::Unopened)?;
        chunk.extend_from_slice(&tag);
        Ok(Payload::new(chunk))
    }
}

impl ChunkSealer {
    /// Seals one clear VP8 chunk of the kind `kind` under the next counter, for a sealer of the
    /// camera or of the screen (`CALL-102`). Its clear prefix leaves unchanged (`CALL-023`), and
    /// the tag covers it with the header (`CALL-006`). The rest is sealed whole, with no padding
    /// (`ZK-028`).
    ///
    /// # Errors
    ///
    /// [`ChunkError::KindMismatch`] for a chunk whose keyframe bit differs from `kind`, and
    /// [`ChunkError::Malformed`] for one shorter than its clear prefix: neither is sent
    /// (`CALL-097`). [`ChunkError::TrackNotCarried`] for a sealer of another track.
    /// [`ChunkError::Unopened`] when the cipher refuses, which no chunk reaches.
    pub fn seal_video(
        &mut self,
        clear: &Payload<ClearChunk>,
        kind: PictureKind,
    ) -> Result<Payload<SealedChunk>, ChunkError> {
        if !matches!(self.kid.track, Track::Camera | Track::Screen) {
            return Err(ChunkError::TrackNotCarried);
        }
        let (named, prefix) = vp8_prefix(clear).ok_or(ChunkError::Malformed)?;
        let clear = clear.as_bytes();
        if named != kind {
            return Err(ChunkError::KindMismatch);
        }
        let (prefix, rest) = usize::try_from(prefix.get())
            .ok()
            .and_then(|prefix| clear.split_at_checked(prefix))
            .ok_or(ChunkError::Malformed)?;
        let counter = self.counters.issue();
        let mut chunk = Vec::with_capacity(clear.len() + HEADER_LEN + TAG_LEN);
        chunk.extend_from_slice(prefix);
        chunk.push(CONFIG_BYTE);
        chunk.extend_from_slice(self.spelled.as_slice());
        chunk.extend_from_slice(&counter.get().to_be_bytes());
        chunk.extend_from_slice(rest);
        let (aad, body) = chunk.split_at_mut(prefix.len() + HEADER_LEN);
        let tag = self
            .key
            .cipher()
            .encrypt_in_place_detached(&self.key.nonce(counter), aad, body)
            .map_err(|_| ChunkError::Unopened)?;
        chunk.extend_from_slice(&tag);
        Ok(Payload::new(chunk))
    }
}

/// The kind the keyframe bit of a VP8 chunk names, and the length of the clear prefix of that
/// kind. The bit is bit 0 of the first byte, clear on a keyframe (RFC 6386 section 9.1). The
/// prefix leads the sealed chunk too, so both forms read it. `None` for an empty chunk.
fn vp8_prefix<K: ambre_core::PayloadKind>(
    chunk: &Payload<K>,
) -> Option<(PictureKind, Count<Octets>)> {
    PictureKind::of_vp8_at(chunk, Count::new(0))
}

/// How the clear bytes of a chunk sit in its sealed form.
#[derive(Clone, Copy)]
pub(super) enum Layout {
    /// No clear prefix, and a plaintext padded to the fixed size (`CALL-007`).
    Audio,
    /// A clear prefix of this length, then the header and the plaintext, unpadded.
    Video(Count<Octets>),
}

/// The counters one key has opened: the highest, and a bit per counter below it, as far
/// as the 128 bits of the map reach.
#[derive(Default)]
pub(super) struct ReplayWindow {
    highest: Seq<ChunkCounter>,
    seen: u128,
}

impl ReplayWindow {
    /// Whether `counter` may still open: above the highest, or inside the window and
    /// unseen (`CALL-026`).
    pub(super) fn admits(&self, counter: Seq<ChunkCounter>) -> bool {
        if counter > self.highest {
            return true;
        }
        let behind = self.highest.get() - counter.get();
        behind < u64::from(u128::BITS) && self.seen & (1u128 << behind) == 0
    }

    /// Records `counter` once it opened. Never before: a forged chunk moves no window.
    pub(super) fn mark(&mut self, counter: Seq<ChunkCounter>) {
        if counter > self.highest {
            let shift = counter.get() - self.highest.get();
            self.seen = if shift >= u64::from(u128::BITS) {
                0
            } else {
                self.seen << shift
            };
            self.highest = counter;
        }
        self.seen |= 1u128 << (self.highest.get() - counter.get());
    }
}

/// The one door from a sealed chunk to a clear chunk, for one key identifier.
pub(super) struct ChunkOpener {
    pub(super) key: ChunkKey,
    pub(super) window: ReplayWindow,
}

impl ChunkOpener {
    /// Opens a chunk this opener's key identifier sealed, laid out as `layout`. The clear chunk
    /// comes back only once the tag verifies (`CALL-022`): the prefix of a video chunk, then its
    /// plaintext.
    pub(super) fn open(
        &mut self,
        header: ChunkHeader,
        chunk: Payload<SealedChunk>,
        layout: Layout,
    ) -> Result<Payload<ClearChunk>, ChunkError> {
        if !self.window.admits(header.counter) {
            return Err(ChunkError::Replayed);
        }
        let prefix = match layout {
            Layout::Audio => 0,
            Layout::Video(prefix) => {
                usize::try_from(prefix.get()).map_err(|_| ChunkError::Malformed)?
            }
        };
        let aad_len = prefix + HEADER_LEN;
        let mut bytes = chunk.into_bytes();
        let tag_at = bytes
            .len()
            .checked_sub(TAG_LEN)
            .filter(|&at| at >= aad_len)
            .ok_or(ChunkError::Malformed)?;
        let tag = bytes.split_off(tag_at);
        let (aad, body) = bytes.split_at_mut(aad_len);
        self.key
            .cipher()
            .decrypt_in_place_detached(
                &self.key.nonce(header.counter),
                aad,
                body,
                chacha20poly1305::Tag::from_slice(&tag),
            )
            .map_err(|_| ChunkError::Unopened)?;
        self.window.mark(header.counter);
        if let Layout::Video(_) = layout {
            // The prefix, then the plaintext: the header leaves the chunk the decoder reads.
            let clear_prefix = aad.get(..prefix).ok_or(ChunkError::Malformed)?;
            return Ok(Payload::new([clear_prefix, &*body].concat()));
        }
        let (length, clear) = body.split_first_chunk::<2>().ok_or(ChunkError::Malformed)?;
        let length = usize::from(u16::from_be_bytes(*length));
        let clear = clear.get(..length).ok_or(ChunkError::Malformed)?.to_vec();
        Ok(Payload::new(clear))
    }
}
