//! A wire frame carries an update or an ephemeral to the relay. A stored
//! blob is a snapshot or an object as the relay keeps it, and its digest is
//! what a confirmation signs.

use super::*;

/// A socket frame that carries a payload, built by the seal and by nothing
/// else. Its field is private to this module and no conversion fills it. So
/// the socket sends a delta or a presence sample only through
/// [`update_frame`] or [`ephemeral_frame`] (`SYNC-001`, `ZK-001`).
#[derive(Debug)]
pub struct SealedFrame(WsClientMsg);

impl SealedFrame {
    /// The message the frame carries, for the encoder.
    pub(crate) fn message(&self) -> &WsClientMsg {
        &self.0
    }

    /// The signature of a sealed update, which names the delta in the relay's
    /// echo and refusal (`SYNC-147`). `None` for any other sealed message.
    pub(crate) fn update_signature(&self) -> Option<FixedBytes<Signature>> {
        match &self.0 {
            WsClientMsg::Update(update) | WsClientMsg::Routed { update, .. } => {
                Some(update.signature)
            }
            _ => None,
        }
    }
}

/// The role of a blob as object storage returned it: sealed by some writer,
/// and neither verified nor opened yet. `Payload<FetchedBlob>`. Distinct from
/// [`SealedBlob`], which only the local seal builds, so a download never
/// stands in for an upload. [`decode_snapshot_blob`] reads a snapshot from
/// it, and [`open_object`] a media blob. `Debug` prints the length and none
/// of the bytes.
pub enum FetchedBlob {}

impl ambre_core::PayloadKind for FetchedBlob {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("FetchedBlob");
}

/// Bytes bound for object storage, built by the seal and by nothing else. The
/// presigned upload takes this type, so a snapshot or a media blob leaves the
/// worker only sealed under the document key (`SYNC-049`, `ZK-001`).
/// `Debug` prints the length and none of the bytes.
pub struct SealedBlob(Vec<u8>);

impl SealedBlob {
    /// The sealed bytes, for a test that reads them back.
    #[cfg(test)]
    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The SHA-256 digest the upload link of these bytes signs, so the object
    /// store refuses any other body through it (audit `P40`, `SRV-313`).
    pub(crate) fn checksum(&self) -> FixedBytes<ambre_core::ObjectChecksum> {
        ambre_crypto::hash::object_checksum(&self.0)
    }

    /// The body of the upload that sends it.
    pub(crate) fn to_body(&self) -> Payload<crate::http::HttpBody> {
        Payload::new(self.0.clone())
    }

    /// The sealed bytes, moved out, for a test that tampers with them or
    /// serves them back as a download.
    #[cfg(test)]
    pub(crate) fn into_bytes(self) -> Vec<u8> {
        self.0
    }

    /// The sealed bytes, moved out, as the body of a key link.
    pub(crate) fn into_previous_key(self) -> Payload<ambre_core::SealedPreviousKey> {
        Payload::new(self.0)
    }

    /// The sealed bytes as the name of a document, which the relay stores
    /// and never opens.
    pub(crate) fn into_name(self) -> ambre_core::Encoded<ambre_core::SealedName> {
        ambre_core::Encoded::new(self.0)
    }

    /// The size the relay is told, which is the sealed size.
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }
}

/// Lays out a sealed object, the one build of a [`SealedBlob`] outside a
/// snapshot: `layout || key id || author key || signature ||
/// commitment tag || nonce || ciphertext`.
pub(super) fn object_bytes(
    key_id: FixedBytes<KeyId>,
    signing_key: &SigningKey,
    sealed: &Sealed,
) -> SealedBlob {
    let mut out = Vec::with_capacity(
        super::object::OBJECT_HEADER
            .plus(sealed.ciphertext.len())
            .saturating_len()
            .to_usize(),
    );
    out.push(ObjectLayout::CURRENT.byte());
    out.extend_from_slice(key_id.as_array());
    out.extend_from_slice(signing_key.verifying_key().as_bytes());
    out.extend_from_slice(sealed.signature.as_slice());
    out.extend_from_slice(sealed.commitment_tag.as_slice());
    out.extend_from_slice(sealed.nonce.as_slice());
    out.extend_from_slice(sealed.ciphertext.as_bytes());
    SealedBlob(out)
}

impl std::fmt::Debug for SealedBlob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SealedBlob({} bytes)", self.0.len())
    }
}

/// The bytes of a standalone object, in each role that holds one: a blob
/// sealed here or downloaded, a sealed document name, a key link. The header
/// readers take only these, so no other bytes are parsed as an object
/// (`SYNC-138`).
pub trait StoredObject: stored_object::Sealed {
    /// The object as it was laid out, header first.
    fn object(&self) -> &[u8];
}

mod stored_object {
    pub trait Sealed {}
    impl Sealed for super::SealedBlob {}
    impl Sealed for ambre_core::Payload<super::FetchedBlob> {}
    impl Sealed for ambre_core::Encoded<ambre_core::SealedName> {}
    impl Sealed for ambre_core::Payload<ambre_core::SealedPreviousKey> {}
}

impl StoredObject for SealedBlob {
    fn object(&self) -> &[u8] {
        &self.0
    }
}

impl StoredObject for Payload<FetchedBlob> {
    fn object(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl StoredObject for ambre_core::Encoded<ambre_core::SealedName> {
    fn object(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl StoredObject for Payload<ambre_core::SealedPreviousKey> {
    fn object(&self) -> &[u8] {
        self.as_bytes()
    }
}

/// Seals `payload` into an update frame, through [`super::seal_update_as`].
/// A frame that adds a message carries its route beside the sealed update,
/// so the relay can wake the devices of its channel (`PUSH-012`).
///
/// # Errors
///
/// Every error [`super::seal_update_as`] raises.
pub fn update_frame(
    payload: &UpdateFrame,
    public_data: UpdatePublicData,
    doc_key: &DocumentKey,
    signing_key: &SigningKey,
    padding: super::Padding,
) -> Result<SealedFrame, PipelineError> {
    super::seal_update_as(payload, public_data, doc_key, signing_key, padding).map(|update| {
        match payload.posting() {
            Posting::Message(route) => SealedFrame(WsClientMsg::Routed { update, route }),
            Posting::Other => SealedFrame(WsClientMsg::Update(update)),
        }
    })
}

/// Seals `payload` into an ephemeral, through [`seal_ephemeral`].
///
/// # Errors
///
/// Every error [`seal_ephemeral`] raises.
pub fn ephemeral_frame(
    payload: &Payload<EphemeralBytes>,
    public_data: EphemeralPublicData,
    doc_key: &DocumentKey,
    signing_key: &SigningKey,
) -> Result<SealedFrame, PipelineError> {
    seal_ephemeral(payload, public_data, doc_key, signing_key)
        .map(|ephemeral| SealedFrame(WsClientMsg::Ephemeral(ephemeral)))
}

/// Seals `payload` into the snapshot blob object storage holds, through
/// [`seal_snapshot`]: the serialized [`Snapshot`] that
/// [`decode_snapshot_blob`] reads back.
///
/// # Errors
///
/// Every error [`seal_snapshot`] raises, and [`PipelineError::Postcard`] when
/// the snapshot does not serialize.
pub fn snapshot_blob(
    payload: &Payload<SnapshotBytes>,
    public_data: SnapshotPublicData,
    doc_key: &DocumentKey,
    signing_key: &SigningKey,
) -> Result<SealedBlob, PipelineError> {
    let snapshot = seal_snapshot(payload, public_data, doc_key, signing_key)?;
    postcard::to_allocvec(&snapshot)
        .map(SealedBlob)
        .map_err(|_| PipelineError::Postcard)
}

/// A snapshot sealed once to measure it, and kept to seal again under the
/// identifier the relay mints for its upload link (`SYNC-258`). The upload
/// link binds the size, and the identifier is part of the signed public data,
/// so the size comes first. An identifier has one encoded length, so the
/// second seal has the size of the first. `Debug` prints the size alone.
pub struct SnapshotDraft {
    payload: Payload<SnapshotBytes>,
    public_data: SnapshotPublicData,
    doc_key: DocumentKey,
    signing_key: SigningKey,
    size: Count<Octets>,
}

impl std::fmt::Debug for SnapshotDraft {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SnapshotDraft({} bytes)", self.size.get())
    }
}

impl SnapshotDraft {
    /// Seals `payload` once under `public_data`, which runs the wire checks
    /// before anything leaves (`SYNC-022`), and keeps what the final seal
    /// needs.
    ///
    /// # Errors
    ///
    /// Every error [`snapshot_blob`] raises.
    pub fn new(
        payload: Payload<SnapshotBytes>,
        public_data: SnapshotPublicData,
        doc_key: DocumentKey,
        signing_key: SigningKey,
    ) -> Result<Self, PipelineError> {
        let size = Count::<Octets>::of(
            snapshot_blob(&payload, public_data.clone(), &doc_key, &signing_key)?.len(),
        );
        Ok(Self {
            payload,
            public_data,
            doc_key,
            signing_key,
            size,
        })
    }

    /// The size the upload link binds: the size of every seal of this draft.
    pub const fn size(&self) -> Count<Octets> {
        self.size
    }

    /// The horizon every seal of this draft carries, which the upload
    /// metadata names (`SYNC-259`).
    pub const fn covered_seq(&self) -> Seq<Relay> {
        self.public_data.covered_seq
    }

    /// The author's confirmation of `sealed`, the seal under `snapshot_id`.
    /// It signs the document, that identifier, the horizon, the author's key
    /// and the digest of the sealed blob (`AUTHOR-031`).
    pub fn confirm(
        &self,
        snapshot_id: Id<ambre_core::id::Snapshot>,
        sealed: &SealedBlob,
    ) -> BlobConfirmation {
        let blob = blob_digest(sealed);
        sign_confirmation(
            &self.signing_key,
            ambre_protocol::snapshot_confirm::Confirmed {
                document_id: self.public_data.document_id,
                snapshot_id,
                covered_seq: self.public_data.covered_seq,
                author: &self.public_data.pub_key,
                blob: &blob,
                head: None,
            },
        )
    }

    /// Seals the snapshot under `snapshot_id`, the identifier the relay
    /// minted for its upload link.
    ///
    /// # Errors
    ///
    /// Every error [`snapshot_blob`] raises.
    pub fn seal(
        &self,
        snapshot_id: Id<ambre_core::id::Snapshot>,
    ) -> Result<SealedBlob, PipelineError> {
        let public_data = SnapshotPublicData {
            snapshot_id,
            ..self.public_data.clone()
        };
        snapshot_blob(&self.payload, public_data, &self.doc_key, &self.signing_key)
    }
}

/// The digest of a sealed snapshot blob, header to last byte, which a
/// confirmation signs (`AUTHOR-031`, audit `W101`). A blob sealed here and the
/// same bytes downloaded give the same digest.
pub fn blob_digest(blob: &impl StoredObject) -> FixedBytes<ambre_core::SnapshotDigest> {
    ambre_crypto::hash::snapshot_digest(blob.object())
}

/// One confirmation of one sealed blob: the signature over the transcript,
/// and the digest of the blob the transcript names (`AUTHOR-031`). The relay
/// takes both, and keeps the signature alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlobConfirmation {
    /// The signature over the confirmation transcript.
    pub signature: FixedBytes<Signature>,
    /// The digest of the blob the confirmer checked.
    pub blob: FixedBytes<ambre_core::SnapshotDigest>,
    /// The log head the transcript names, if any (`AUTHOR-038`).
    pub head: Option<ambre_protocol::LogHead>,
}

/// Signs the confirmation of `confirmed` under `signing_key`.
pub fn sign_confirmation(
    signing_key: &SigningKey,
    confirmed: ambre_protocol::snapshot_confirm::Confirmed<'_>,
) -> BlobConfirmation {
    let transcript = ambre_protocol::snapshot_confirm::confirm_transcript(confirmed);
    BlobConfirmation {
        signature: ambre_crypto::signature::sign_message(signing_key, &transcript),
        blob: *confirmed.blob,
        head: confirmed.head,
    }
}

/// Seals a media blob into a standalone object bound for object storage, in
/// the layout and under the AAD of [`seal_object`]. The cipher reads the
/// blob where it lies, with no copy into a `Confidential<Plaintext>` first.
///
/// # Errors
///
/// Every error [`seal_object`] raises.
pub fn object_blob(
    plaintext: &Payload<MediaBytes>,
    aad: &Aad,
    doc_key: &DocumentKey,
    signing_key: &SigningKey,
) -> Result<SealedBlob, PipelineError> {
    let key_id = doc_key.id();
    let sealed = envelope::seal_media(plaintext, &object_aad(key_id, aad), doc_key, signing_key)?;
    Ok(object_bytes(key_id, signing_key, &sealed))
}
