use super::pad::Padding;
use super::*;

/// Payloads at or below this size skip compression: zstd framing would add more
/// bytes than it saves, and the CPU is wasted.
pub(super) const COMPRESS_THRESHOLD: ambre_core::Count<ambre_core::Octets> =
    ambre_core::Count::new(256);

/// Maximum decompression ratio accepted on the inbound path, output bytes per
/// compressed byte. zstd routinely
/// reaches 1000:1+ on adversarial input, so a bomb-shaped plaintext could OOM
/// the WASM Sync worker. The DocumentKey is shared with every collaborator, so a
/// malicious-but-authorized peer can craft such a plaintext *after* passing
/// AEAD/commitment/signature verification (H9). We bound the output at
/// `max(body.len() * MAX_DECOMPRESS_RATIO, MIN_DECOMPRESS_CEILING)`, capped by
/// [`ABSOLUTE_DECOMPRESS_CAP`], and reject anything larger before it fully
/// allocates.
pub(super) const MAX_DECOMPRESS_RATIO: usize = 200;

/// Floor for the per-message decompression ceiling. Tiny legitimate messages (a
/// few compressed bytes expanding to a normal delta) are never rejected by
/// the ratio bound alone.
pub(super) const MIN_DECOMPRESS_CEILING: Count<Octets> = Count::<Octets>::new(1 << 20); // 1 MiB

/// Hard upper bound on any single decompressed message, regardless of the
/// ratio-derived ceiling. Matches the client-memory pillar (< 100 MB per doc).
const ABSOLUTE_DECOMPRESS_CAP: Count<Octets> = Count::<Octets>::new(64 << 20); // 64 MiB

/// Compression scheme of a sealed plaintext, encoded as the first plaintext byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum CompressionVersion {
    Raw = 0x00,
    Zstd = 0x01,
    /// [`Self::Raw`], its body padded to a bucket (`ZK-067`).
    RawPadded = 0x02,
    /// [`Self::Zstd`], its body padded to a bucket (`ZK-067`).
    ZstdPadded = 0x03,
}

impl CompressionVersion {
    /// The byte that opens the plaintext.
    pub(super) const fn byte(self) -> u8 {
        self as u8
    }

    /// The scheme `byte` names, refused when no build writes it.
    pub(super) fn from_byte(byte: u8) -> Result<Self, PipelineError> {
        match byte {
            0x00 => Ok(Self::Raw),
            0x01 => Ok(Self::Zstd),
            0x02 => Ok(Self::RawPadded),
            0x03 => Ok(Self::ZstdPadded),
            other => Err(PipelineError::UnknownVersion(other)),
        }
    }

    /// The same scheme, its body padded to a bucket.
    pub(super) const fn padded(self) -> Self {
        match self {
            Self::Raw | Self::RawPadded => Self::RawPadded,
            Self::Zstd | Self::ZstdPadded => Self::ZstdPadded,
        }
    }

    /// The same scheme, its body as it stands.
    pub(super) const fn unpadded(self) -> Self {
        match self {
            Self::Raw | Self::RawPadded => Self::Raw,
            Self::Zstd | Self::ZstdPadded => Self::Zstd,
        }
    }

    /// Whether a length and a padding follow the version byte.
    pub(super) const fn is_padded(self) -> bool {
        matches!(self, Self::RawPadded | Self::ZstdPadded)
    }
}

/// Failure of the compression/crypto pipeline. Any variant means the caller
/// (Sync) drops the message and raises a `SyncWarning`.
#[derive(Debug, Error)]
pub enum PipelineError {
    #[error("crypto failure: {0}")]
    Crypto(#[from] CryptoError),
    #[error("unknown compression version: {0:#x}")]
    UnknownVersion(u8),
    #[error("decompression failed")]
    Decompress,
    /// A body too long for the length a padded plaintext carries.
    #[error("a body too long to pad")]
    TooLong,
    #[error("decompressed size exceeds the per-message ceiling")]
    DecompressTooLarge,
    #[error("public data serialization failed")]
    Postcard,
    #[error("snapshot validation failed: {0}")]
    Validation(#[from] ambre_protocol::error::ValidationError),
    #[error("the snapshot names another document")]
    WrongDocument,
    #[error("the snapshot seals another identifier than the one asked for")]
    WrongSnapshot,
    #[error("the snapshot seals another horizon than the one the relay served")]
    WrongHorizon,
    #[error("the snapshot was signed by another key than the author its trust names")]
    WrongAuthor,
    #[error("a sealed object is shorter than its header")]
    ShortObject,
    #[error("the payload names another key than the one given")]
    WrongKey,
    #[error("unknown sealed object layout: {0:#x}")]
    UnknownLayout(u8),
    #[error("an update body is too short for its parts")]
    ShortBody,
    #[error("an update body carries an activity summary this build cannot read")]
    UnknownSummary,
    #[error("an activity summary past its bounds: {0}")]
    Summary(#[from] SummaryError),
    #[error("the signer holds no writing role in the verified log")]
    NotAWriter,
    #[error("the log of the document walks again, or roots outside its space")]
    LogUnsettled,
    #[error("the snapshot folds a delta past the cap a revoke set on its writer")]
    PastCap,
}

impl PipelineError {
    /// The warning a frame refused for this error raises. A missed re-key
    /// and a forged signature each read apart from a corrupt frame
    /// (`SYNC-091`).
    pub(crate) const fn warning(&self) -> ambre_bus::sync_warning::SyncWarningCode {
        use ambre_bus::sync_warning::SyncWarningCode;
        match self {
            Self::Crypto(CryptoError::InvalidSignature) => SyncWarningCode::SignatureRefused,
            Self::WrongKey => SyncWarningCode::KeyNotHeld,
            Self::NotAWriter | Self::PastCap => SyncWarningCode::WriterRefused,
            _ => SyncWarningCode::DecryptFailed,
        }
    }
}

// -- Update body ---------------------------------------------------------------

/// The marker byte of an update body: whether an activity summary follows it
/// (`SYNC-113`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum SummaryMarker {
    /// No activity summary: the delta follows the marker.
    Absent = 0x00,
    /// The activity summary follows the marker, then the delta.
    Present = 0x01,
}

impl SummaryMarker {
    /// The byte the body carries.
    pub(super) const fn byte(self) -> u8 {
        self as u8
    }

    /// The marker `byte` names, refused when no build writes it.
    fn from_byte(byte: u8) -> Result<Self, PipelineError> {
        match byte {
            0x00 => Ok(Self::Absent),
            0x01 => Ok(Self::Present),
            _ => Err(PipelineError::UnknownSummary),
        }
    }
}

/// What an update carries inside its ciphertext: the session nonce of its
/// author, its activity summary when one was written, then the delta
/// (`SYNC-112`, `SYNC-113`).
#[derive(Debug, PartialEq, Eq)]
pub struct UpdateBody {
    /// The session nonce the author's PeerID derives from.
    pub nonce: FixedBytes<SessionNonce>,
    /// What the update says of itself, for a client that does not hold the
    /// document (`RESID-014`).
    pub summary: Option<ActivitySummary>,
    /// The Loro update, opaque to the envelope.
    pub delta: Payload<ambre_core::DeltaBytes>,
}

/// The plaintext an update seals: the session nonce of its author, the summary
/// marker, the summary when there is one, then the delta (`SYNC-113`). A delta
/// alone is a [`ambre_core::DeltaBytes`] and never one of these, so a delta
/// cannot leave unframed. Only [`update_body`] frames one, and only
/// [`open_update`] yields one from the relay, for [`split_update_body`] to
/// check. It holds document plaintext, so `Debug` prints the length alone.
///
/// A frame is a transient on the way to the seal or out of the open: the
/// delta it carries lives on as a [`ambre_core::DeltaBytes`]. The Sync worker
/// runs no destructor (`ARCH-015`), so an owner that drops a frame wipes it
/// through [`UpdateFrame::wipe`].
#[derive(Clone, PartialEq, Eq)]
pub struct UpdateFrame(Vec<u8>);

impl UpdateFrame {
    /// The framed bytes, as the seal compresses them.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The framed bytes, owned, for a fuzz target that reads them back.
    #[cfg(any(test, feature = "fuzz"))]
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }

    /// Wipes the frame as its owner drops it, through `Secret::wipe`.
    pub(crate) fn wipe(self) {
        ambre_core::Secret::wipe(self.0);
    }

    /// How many bytes it holds.
    #[must_use]
    pub fn len(&self) -> ambre_core::Count<ambre_core::Octets> {
        ambre_core::Count::of(self.0.len())
    }

    /// What the update posts, read from its own summary. An update whose
    /// summary says new content adds a message, and the relay may wake the
    /// devices of its channel. Any other update, a summary that does not
    /// read included, adds none (`PUSH-019`, `PUSH-020`).
    #[must_use]
    pub fn posting(&self) -> Posting {
        let summary = FixedBytes::<SessionNonce>::split_from(&self.0)
            .and_then(|(_, rest)| rest.split_first())
            .filter(|(marker, _)| {
                matches!(
                    SummaryMarker::from_byte(**marker),
                    Ok(SummaryMarker::Present)
                )
            })
            .and_then(|(_, rest)| ActivitySummary::decode(rest).ok());
        match summary {
            Some((summary, _)) if summary.kind == ambre_core::activity::ActivityKind::Content => {
                let channel = match summary.mentions_all {
                    ambre_core::activity::MentionScope::All => ChannelMention::Named,
                    ambre_core::activity::MentionScope::Named => ChannelMention::Unnamed,
                };
                Posting::Message(PushRoute::of(summary.mentions, channel))
            }
            _ => Posting::Other,
        }
    }

    /// Bytes taken as a frame without the framing, for a test that seals a
    /// malformed body.
    #[cfg(test)]
    pub(crate) fn from_bytes(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }
}

/// What an update posts, as the relay reads it beside the sealed update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Posting {
    /// A new message, and who it names (`PUSH-002`).
    Message(Option<PushRoute>),
    /// An edit, a reaction or any other update.
    Other,
}

impl std::fmt::Debug for UpdateFrame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "UpdateFrame({} bytes)", self.0.len())
    }
}

/// The body of an update: the nonce, the summary marker, the summary when there
/// is one, then the delta. It is the payload the seal compresses and encrypts,
/// so the nonce and the summary stay inside (`SYNC-113`).
///
/// # Errors
///
/// [`PipelineError::Summary`] for a summary past its bounds.
pub fn update_body(
    nonce: &FixedBytes<SessionNonce>,
    summary: Option<&ActivitySummary>,
    delta: &Payload<ambre_core::DeltaBytes>,
) -> Result<UpdateFrame, PipelineError> {
    let summary = summary.map(ActivitySummary::encode).transpose()?;
    let summary_len = summary.as_ref().map_or(0, Vec::len);
    // A capacity hint over buffers already in memory: the sum stays below the
    // bound, and saturating states it.
    let mut body = Vec::with_capacity(
        FixedBytes::<SessionNonce>::SIZE
            .saturating_len()
            .to_usize()
            .saturating_add(1)
            .saturating_add(summary_len)
            .saturating_add(delta.as_bytes().len()),
    );
    body.extend_from_slice(nonce.as_slice());
    match summary {
        Some(summary) => {
            body.push(SummaryMarker::Present.byte());
            body.extend_from_slice(&summary);
        }
        None => body.push(SummaryMarker::Absent.byte()),
    }
    body.extend_from_slice(delta.as_bytes());
    Ok(UpdateFrame(body))
}

/// Splits an opened update into its nonce, its summary and its delta, the last
/// step of the open. A body too short for its parts, or one whose marker no
/// build writes, is refused.
///
/// # Errors
///
/// [`PipelineError::ShortBody`], [`PipelineError::UnknownSummary`] and
/// [`PipelineError::Summary`].
pub fn split_update_body(body: UpdateFrame) -> Result<UpdateBody, PipelineError> {
    // The frame is read in place, then wiped on success and on each refusal.
    let split = split_frame(&body.0);
    body.wipe();
    split
}

fn split_frame(body: &[u8]) -> Result<UpdateBody, PipelineError> {
    let (nonce, rest) =
        FixedBytes::<SessionNonce>::split_from(body).ok_or(PipelineError::ShortBody)?;
    let (&marker, rest) = rest.split_first().ok_or(PipelineError::ShortBody)?;
    let (summary, delta) = match SummaryMarker::from_byte(marker)? {
        SummaryMarker::Absent => (None, rest),
        SummaryMarker::Present => {
            let (summary, delta) = ActivitySummary::decode(rest)?;
            (Some(summary), delta)
        }
    };
    Ok(UpdateBody {
        nonce,
        summary,
        delta: Payload::new(delta.to_vec()),
    })
}

/// The body of a presence sample: the session nonce of its sender's open,
/// then the sample. It is the payload the seal encrypts, so the relay never
/// reads the nonce (`SYNC-287`, audit `P22`). The nonce tells two opens of
/// one author apart, and each open counts its samples from 1.
#[must_use]
pub fn presence_body(
    session: &FixedBytes<SessionNonce>,
    sample: &Payload<EphemeralBytes>,
) -> Payload<EphemeralBytes> {
    let mut body = Vec::with_capacity(
        FixedBytes::<SessionNonce>::SIZE
            .saturating_len()
            .to_usize()
            .saturating_add(sample.as_bytes().len()),
    );
    body.extend_from_slice(session.as_slice());
    body.extend_from_slice(sample.as_bytes());
    Payload::new(body)
}

/// One opened presence sample: the session nonce of its sender's open, and
/// the sample Logic reads.
#[derive(Debug)]
pub struct PresenceBody {
    /// The session nonce of the open that sent the sample.
    pub session: FixedBytes<SessionNonce>,
    /// The sample, opaque to the envelope.
    pub sample: Payload<EphemeralBytes>,
}

/// Splits an opened presence sample into its session nonce and its sample.
///
/// # Errors
///
/// [`PipelineError::ShortBody`] for a body shorter than a nonce.
pub fn split_presence_body(body: &Payload<EphemeralBytes>) -> Result<PresenceBody, PipelineError> {
    let (session, sample) =
        FixedBytes::<SessionNonce>::split_from(body.as_bytes()).ok_or(PipelineError::ShortBody)?;
    Ok(PresenceBody {
        session,
        sample: Payload::new(sample.to_vec()),
    })
}

/// Refuses a key other than the one the metadata names (`SYNC-125`). On the
/// seal it keeps a payload from naming a key that did not seal it. On the open
/// it refuses before any cryptography.
pub(super) fn check_key(
    named: FixedBytes<KeyId>,
    doc_key: &DocumentKey,
) -> Result<(), PipelineError> {
    if named == doc_key.id() {
        Ok(())
    } else {
        Err(PipelineError::WrongKey)
    }
}

// -- Compression layer ---------------------------------------------------------

/// Compresses `data` when it exceeds [`COMPRESS_THRESHOLD`], returning the
/// scheme and the (possibly compressed) body.
pub(super) fn compress(data: &[u8]) -> (CompressionVersion, Vec<u8>) {
    if ambre_core::Count::of(data.len()) > COMPRESS_THRESHOLD {
        (
            CompressionVersion::Zstd,
            compress_to_vec(data, CompressionLevel::Fastest),
        )
    } else {
        (CompressionVersion::Raw, data.to_vec())
    }
}

/// Reverses [`compress`] given the scheme and body.
pub(super) fn decompress(
    version: CompressionVersion,
    body: &[u8],
) -> Result<Vec<u8>, PipelineError> {
    match version.unpadded() {
        CompressionVersion::Zstd => decompress_zstd_bounded(body),
        _ => Ok(body.to_vec()),
    }
}

/// Streams a zstd body into memory with a hard output ceiling (H9). The ceiling
/// is derived from the compressed length and [`MAX_DECOMPRESS_RATIO`], floored
/// at [`MIN_DECOMPRESS_CEILING`] and capped at [`ABSOLUTE_DECOMPRESS_CAP`]. We
/// read in bounded chunks and abort as soon as the accumulated output would
/// exceed the ceiling. A decompression bomb never allocates the full output.
fn decompress_zstd_bounded(body: &[u8]) -> Result<Vec<u8>, PipelineError> {
    // MIN_DECOMPRESS_CEILING < ABSOLUTE_DECOMPRESS_CAP by construction, so clamp
    // never panics.
    let ceiling = Count::<Octets>::of(body.len().saturating_mul(MAX_DECOMPRESS_RATIO))
        .clamp(MIN_DECOMPRESS_CEILING, ABSOLUTE_DECOMPRESS_CAP);

    // The frame decoder runs block by block, with no `std::io::Read` adapter.
    // The adapter boxes each decoder error into an `io::Error`. That links
    // the `Display` and `Debug` of every ruzstd error into the Sync worker,
    // and this function drops the error anyway.
    let mut source = body;
    let mut decoder = ruzstd::decoding::FrameDecoder::new();
    // The frame names its own window, and the decoder holds that window
    // before `collect` hands a byte out. A window past the ceiling is refused
    // at the header, so a frame never sizes the decoder past it (audit
    // `W704`).
    decoder.set_max_window_size(ceiling.get());
    decoder
        .init(&mut source)
        .map_err(|_| PipelineError::Decompress)?;

    // Never pre-allocate the whole ceiling. Grow the buffer one block at a
    // time, and stop once the output passes the ceiling. The decoder retains
    // its window until the frame ends, so `out` holds the bytes past it.
    //
    // A refused body leaves a partial plaintext in `out`, and `Secret::wipe`
    // wipes it, and each block's copy too. The decoder's own block and window
    // buffers, and each buffer `out` outgrows, drop unwiped, out of the
    // wrapper's reach.
    let mut out = Vec::new();
    let refusal = loop {
        if let Some(block) = decoder.collect() {
            out.extend_from_slice(&block);
            ambre_core::Secret::wipe(block);
        }
        if Count::<Octets>::of(out.len()) > ceiling {
            break PipelineError::DecompressTooLarge;
        }
        if decoder.is_finished() {
            return Ok(out);
        }
        if decoder
            .decode_blocks(
                &mut source,
                ruzstd::decoding::BlockDecodingStrategy::UptoBlocks(1),
            )
            .is_err()
        {
            break PipelineError::Decompress;
        }
    };
    ambre_core::Secret::wipe(out);
    Err(refusal)
}

// -- Generic seal / open over the (version || body) plaintext ------------------

fn seal_payload(
    payload: &[u8],
    aad: &Aad,
    doc_key: &DocumentKey,
    signing_key: &SigningKey,
) -> Result<Sealed, PipelineError> {
    seal_padded(payload, aad, doc_key, signing_key, Padding::Exact)
}

/// [`seal_payload`], its plaintext grown to a bucket under
/// [`Padding::Buckets`] (`ZK-067`).
fn seal_padded(
    payload: &[u8],
    aad: &Aad,
    doc_key: &DocumentKey,
    signing_key: &SigningKey,
    padding: Padding,
) -> Result<Sealed, PipelineError> {
    // The body is a plaintext too, compressed or not. It is wiped once it is
    // copied into the sealed plaintext, before the seal can fail. The sealed
    // plaintext drops under its wrapper on every path. The zstd encoder's own
    // buffers drop unwiped, out of reach of both.
    let (version, body) = compress(payload);
    let plaintext = super::pad::plaintext(version, &body, padding);
    ambre_core::Secret::wipe(body);
    let plaintext = ambre_core::Confidential::<ambre_core::Plaintext>::new(plaintext?);
    Ok(envelope::seal(&plaintext, aad, doc_key, signing_key)?)
}

fn open_payload(
    sealed: &Sealed,
    aad: &Aad,
    doc_key: &DocumentKey,
    author_pub: &FixedBytes<PublicKey>,
) -> Result<OpenedPayload, PipelineError> {
    // The opened bytes are lent, with no copy, through the door `ARCH-047`
    // admits. They are still compressed, and the wrapper wipes them as it
    // drops, on the error paths too. The zstd decoder copies them on the
    // way, into its block and window buffers and into each buffer the
    // output outgrows. Those copies are out of the wrapper's reach.
    let opened = envelope::open(sealed, aad, doc_key, author_pub)?;
    opened.with_plaintext(|plaintext| {
        let (version, body) = super::pad::body_of(plaintext)?;
        decompress(version, body).map(OpenedPayload)
    })
}

/// A payload opened and decompressed, before its caller names its role. Each
/// open moves it into the one role it reads, with no copy on the way. The
/// role keeps the bytes in the clear for the document model. A wipe here
/// would find an emptied buffer, so it is left out (`ARCH-047`).
struct OpenedPayload(Vec<u8>);

impl OpenedPayload {
    /// The payload as the frame of an update, for [`split_update_body`].
    fn into_frame(self) -> UpdateFrame {
        UpdateFrame(self.0)
    }

    /// The payload as a full CRDT state.
    fn into_snapshot(self) -> Payload<SnapshotBytes> {
        Payload::new(self.0)
    }

    /// The payload as one presence sample.
    fn into_ephemeral(self) -> Payload<EphemeralBytes> {
        Payload::new(self.0)
    }
}

pub(super) fn aad_of<T: serde::Serialize>(public_data: &T) -> Result<Aad, PipelineError> {
    postcard::to_allocvec(public_data)
        .map(Aad::new)
        .map_err(|_| PipelineError::Postcard)
}

/// Rebuilds a [`Sealed`] from a wire message's envelope fields.
pub(super) fn sealed_from(
    ciphertext: &Payload<Ciphertext>,
    nonce: &FixedBytes<Nonce>,
    commitment_tag: &FixedBytes<CommitmentTag>,
    signature: &FixedBytes<Signature>,
) -> Sealed {
    Sealed {
        nonce: *nonce,
        ciphertext: ciphertext.clone(),
        commitment_tag: *commitment_tag,
        signature: *signature,
    }
}

fn message_parts(
    sealed: Sealed,
) -> (
    Payload<Ciphertext>,
    FixedBytes<Nonce>,
    FixedBytes<CommitmentTag>,
    FixedBytes<Signature>,
) {
    (
        sealed.ciphertext,
        sealed.nonce,
        sealed.commitment_tag,
        sealed.signature,
    )
}

// -- Update --------------------------------------------------------------------

/// Compresses, encrypts and signs `payload` into an [`Update`] of its exact
/// size, as the tests build one.
#[cfg(test)]
pub fn seal_update(
    payload: &UpdateFrame,
    public_data: UpdatePublicData,
    doc_key: &DocumentKey,
    signing_key: &SigningKey,
) -> Result<Update, PipelineError> {
    seal_update_as(payload, public_data, doc_key, signing_key, Padding::Exact)
}

/// [`seal_update`], its plaintext padded as `padding` says (`ZK-067`).
pub fn seal_update_as(
    payload: &UpdateFrame,
    public_data: UpdatePublicData,
    doc_key: &DocumentKey,
    signing_key: &SigningKey,
    padding: Padding,
) -> Result<Update, PipelineError> {
    check_key(public_data.key_id, doc_key)?;
    let aad = aad_of(&public_data)?;
    let sealed = seal_padded(payload.as_bytes(), &aad, doc_key, signing_key, padding)?;
    let (ciphertext, nonce, commitment_tag, signature) = message_parts(sealed);
    crate::log::debug!(
        "[Pipeline] seal_update: {} bytes plaintext -> {} bytes ciphertext",
        payload.len(),
        ciphertext.as_bytes().len(),
    );
    Ok(Update {
        ciphertext,
        nonce,
        public_data,
        commitment_tag,
        signature,
    })
}

/// Verifies, decrypts and decompresses an [`Update`] back to its CRDT payload.
pub fn open_update(update: &Update, doc_key: &DocumentKey) -> Result<UpdateFrame, PipelineError> {
    check_key(update.public_data.key_id, doc_key)?;
    let aad = aad_of(&update.public_data)?;
    let sealed = sealed_from(
        &update.ciphertext,
        &update.nonce,
        &update.commitment_tag,
        &update.signature,
    );
    let frame = open_payload(&sealed, &aad, doc_key, &update.public_data.pub_key)?.into_frame();
    crate::log::debug!(
        "[Pipeline] open_update: {} bytes ciphertext -> {} bytes plaintext",
        update.ciphertext.as_bytes().len(),
        frame.len(),
    );
    Ok(frame)
}

/// Whether the author `update` names signed it, checked alone. A frame
/// sealed under a key this client does not hold proves its author this way,
/// so the log head it carries still counts (`SYNC-207`).
#[must_use]
pub fn update_signed(update: &Update) -> bool {
    aad_of(&update.public_data).is_ok_and(|aad| {
        ambre_crypto::signature::verify(
            &update.public_data.pub_key,
            &update.nonce,
            &update.ciphertext,
            &aad,
            &update.commitment_tag,
            &update.signature,
        )
        .is_ok()
    })
}

// -- Snapshot ------------------------------------------------------------------

/// Compresses, encrypts and signs `payload` into a [`Snapshot`].
pub fn seal_snapshot(
    payload: &Payload<SnapshotBytes>,
    public_data: SnapshotPublicData,
    doc_key: &DocumentKey,
    signing_key: &SigningKey,
) -> Result<Snapshot, PipelineError> {
    check_key(public_data.key_id, doc_key)?;
    let aad = aad_of(&public_data)?;
    let sealed = seal_payload(payload.as_bytes(), &aad, doc_key, signing_key)?;
    let (ciphertext, nonce, commitment_tag, signature) = message_parts(sealed);
    let snapshot = Snapshot {
        ciphertext,
        nonce,
        public_data,
        commitment_tag,
        signature,
    };
    // Enforce the wire invariants before upload: the Blind Relay never sees this
    // struct (snapshots go client-to-S3), so this is the only enforcement point.
    snapshot.validate()?;
    Ok(snapshot)
}

/// What the relay names for a snapshot it serves: its identifier, and the
/// horizon its row records. The open holds the blob to both, because the
/// replay starts after that horizon (`SYNC-257`, `SYNC-259`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServedSnapshot {
    /// The identifier the client asked for.
    pub snapshot_id: Id<ambre_core::id::Snapshot>,
    /// The last relay number the relay says the snapshot folds in.
    pub covered_seq: Seq<Relay>,
}

/// Decodes a stored snapshot blob, the serialized [`Snapshot`] object storage
/// holds. It refuses another document's, another snapshot than the one
/// `served` names (`SYNC-257`), and a horizon other than the served one
/// (`SYNC-259`), before any decryption. The caller reads the key it names
/// before opening it (`SYNC-045`, `SYNC-119`). The signature covers the
/// identifier and the horizon, so a refusal here is final once the open
/// verifies it.
///
/// # Errors
///
/// * [`PipelineError::Postcard`] for bytes that are not a snapshot.
/// * [`PipelineError::WrongDocument`] for another document's.
/// * [`PipelineError::WrongSnapshot`] for another snapshot of the document.
/// * [`PipelineError::WrongHorizon`] for a sealed horizon the relay did not
///   serve.
pub fn decode_snapshot_blob(
    blob: &Payload<FetchedBlob>,
    document_id: Id<Document>,
    served: ServedSnapshot,
) -> Result<Snapshot, PipelineError> {
    let snapshot: Snapshot =
        postcard::from_bytes(blob.as_bytes()).map_err(|_| PipelineError::Postcard)?;
    if snapshot.public_data.document_id != document_id {
        return Err(PipelineError::WrongDocument);
    }
    if snapshot.public_data.snapshot_id != served.snapshot_id {
        return Err(PipelineError::WrongSnapshot);
    }
    if snapshot.public_data.covered_seq != served.covered_seq {
        return Err(PipelineError::WrongHorizon);
    }
    Ok(snapshot)
}

/// Verifies, decrypts and decompresses a [`Snapshot`] back to its CRDT payload.
pub fn open_snapshot(
    snapshot: &Snapshot,
    doc_key: &DocumentKey,
) -> Result<Payload<SnapshotBytes>, PipelineError> {
    check_key(snapshot.public_data.key_id, doc_key)?;
    let aad = aad_of(&snapshot.public_data)?;
    let sealed = sealed_from(
        &snapshot.ciphertext,
        &snapshot.nonce,
        &snapshot.commitment_tag,
        &snapshot.signature,
    );
    open_payload(&sealed, &aad, doc_key, &snapshot.public_data.pub_key)
        .map(OpenedPayload::into_snapshot)
}

// -- Ephemeral -----------------------------------------------------------------

/// Compresses, encrypts and signs `payload` into an [`Ephemeral`].
pub fn seal_ephemeral(
    payload: &Payload<EphemeralBytes>,
    public_data: EphemeralPublicData,
    doc_key: &DocumentKey,
    signing_key: &SigningKey,
) -> Result<Ephemeral, PipelineError> {
    check_key(public_data.key_id, doc_key)?;
    let aad = aad_of(&public_data)?;
    let sealed = seal_payload(payload.as_bytes(), &aad, doc_key, signing_key)?;
    let (ciphertext, nonce, commitment_tag, signature) = message_parts(sealed);
    Ok(Ephemeral {
        ciphertext,
        nonce,
        public_data,
        commitment_tag,
        signature,
    })
}

/// Whether the sender `ephemeral` names signed it, checked alone. A sample
/// under a key this client lacks proves its sender this way. Its log head
/// then still counts (`SYNC-263`).
#[must_use]
pub fn ephemeral_signed(ephemeral: &Ephemeral) -> bool {
    aad_of(&ephemeral.public_data).is_ok_and(|aad| {
        ambre_crypto::signature::verify(
            &ephemeral.public_data.pub_key,
            &ephemeral.nonce,
            &ephemeral.ciphertext,
            &aad,
            &ephemeral.commitment_tag,
            &ephemeral.signature,
        )
        .is_ok()
    })
}

/// Verifies, decrypts and decompresses an [`Ephemeral`] back to its payload.
pub fn open_ephemeral(
    ephemeral: &Ephemeral,
    doc_key: &DocumentKey,
) -> Result<Payload<EphemeralBytes>, PipelineError> {
    check_key(ephemeral.public_data.key_id, doc_key)?;
    let aad = aad_of(&ephemeral.public_data)?;
    let sealed = sealed_from(
        &ephemeral.ciphertext,
        &ephemeral.nonce,
        &ephemeral.commitment_tag,
        &ephemeral.signature,
    );
    open_payload(&sealed, &aad, doc_key, &ephemeral.public_data.pub_key)
        .map(OpenedPayload::into_ephemeral)
}

ambre_core::define_layout_version! {
    /// The layout of a standalone object, its first byte (`SYNC-138`). The
    /// relay keeps a blob across releases, so a reader must tell an older
    /// layout from a forged one. Every object of a release shares it, so it
    /// says nothing of the content.
    pub(super) enum ObjectLayout {
        /// The key id, the author key, the signature, the commitment tag and
        /// the nonce, then the ciphertext.
        V1 = 1,
    }
    current = V1;
}
