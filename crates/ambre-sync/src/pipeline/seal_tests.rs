use super::*;

/// A forged signature, a key not held and a signer with no writing role
/// each raise a warning of their own. Any other refusal reads as a
/// frame that does not decrypt.
#[test]
fn each_refusal_of_a_frame_raises_its_own_warning() {
    use ambre_bus::sync_warning::SyncWarningCode;
    let cases = [
        (
            PipelineError::Crypto(CryptoError::InvalidSignature),
            SyncWarningCode::SignatureRefused,
        ),
        (PipelineError::WrongKey, SyncWarningCode::KeyNotHeld),
        (PipelineError::NotAWriter, SyncWarningCode::WriterRefused),
        (PipelineError::ShortBody, SyncWarningCode::DecryptFailed),
    ];
    for (error, warning) in cases {
        assert_eq!(error.warning(), warning, "{error}");
    }
}

/// A frame and a sealed blob count their bytes, and their `Debug`
/// prints the count alone, never a byte of what they hold.
#[test]
fn a_frame_and_a_blob_print_their_size_alone() {
    let frame = UpdateFrame::from_bytes(b"secret".to_vec());
    assert_eq!(frame.len().get(), 6);
    assert_eq!(format!("{frame:?}"), "UpdateFrame(6 bytes)");
    let blob = object_blob(
        &Payload::new(b"secret".to_vec()),
        &ambre_core::Aad::of(b"aad"),
        &DocumentKey::generate(),
        &SigningKey::from_bytes(&[7; 32]),
    )
    .expect("seal");
    assert_eq!(
        format!("{blob:?}"),
        format!("SealedBlob({} bytes)", blob.len())
    );
    assert_eq!(blob.to_body().as_bytes(), blob.as_bytes());
}
use ambre_core::PublicKey;
use ambre_core::activity::ActivityKind;
use ambre_core::authorship::SESSION_NONCE_LEN;
use ambre_core::id::{self, User};
use ambre_crypto::MasterSeed;
use ambre_protocol::messages::{DeltaAuthor, Ephemerals, Seq};

/// Plaintext as the object seal takes it.
fn secret(bytes: &[u8]) -> Confidential<Plaintext> {
    Confidential::<Plaintext>::new(bytes.to_vec())
}

/// Object bytes as a download returns them.
fn fetched(bytes: &[u8]) -> Payload<FetchedBlob> {
    Payload::<FetchedBlob>::new(bytes.to_vec())
}

/// Bytes sealed as a frame as they stand, framed or not.
fn frame(bytes: &[u8]) -> UpdateFrame {
    UpdateFrame::from_bytes(bytes.to_vec())
}

fn keys() -> (DocumentKey, SigningKey, FixedBytes<PublicKey>) {
    let doc_key = DocumentKey::from_array([0x11; 32]);
    let signing = MasterSeed::from_array([0x22; 32]).derive_signing_key();
    let author = FixedBytes::from_array(signing.verifying_key().to_bytes());
    (doc_key, signing, author)
}

/// The identifier of the key [`keys`] returns.
fn key_id() -> FixedBytes<KeyId> {
    DocumentKey::from_array([0x11; 32]).id()
}

fn update_pd(author: FixedBytes<PublicKey>) -> UpdatePublicData {
    UpdatePublicData {
        document_id: Id::<Document>::mint(),
        pub_key: author,
        key_id: key_id(),
        snapshot_id: Id::<id::Snapshot>::mint(),
        clock: Seq::<DeltaAuthor>::new(1),
        log_head: ambre_protocol::LogHead::EMPTY,
        log_entry: None,
    }
}

/// `SYNC-206`: the log head rides under the signature. A head rewritten
/// in transit fails the signature checked alone, and fails the open.
#[test]
fn a_rewritten_log_head_breaks_the_signature() {
    let (doc_key, signing, author) = keys();
    let mut public_data = update_pd(author);
    public_data.log_head = ambre_protocol::LogHead::EMPTY.after(FixedBytes::from_array([3; 32]));
    let mut update = seal_update(&frame(b"d"), public_data, &doc_key, &signing).unwrap();
    assert!(update_signed(&update));
    update.public_data.log_head = ambre_protocol::LogHead::EMPTY;
    assert!(!update_signed(&update));
    assert!(matches!(
        open_update(&update, &doc_key),
        Err(PipelineError::Crypto(CryptoError::InvalidSignature))
    ));
}

/// `SYNC-218`: the entry that proves the head rides under the signature
/// too. A relay that strips it, or swaps it, breaks the signature.
#[test]
fn a_stripped_log_entry_breaks_the_signature() {
    use crate::membership_log::tests::{Person, created};
    let (doc_key, signing, author) = keys();
    let entries = created(&Person::new(1), &Person::new(2));
    let mut public_data = update_pd(author);
    public_data.log_entry = entries.last().cloned().map(Box::new);
    let mut update = seal_update(&frame(b"d"), public_data, &doc_key, &signing).unwrap();
    assert!(update_signed(&update));
    update.public_data.log_entry = entries.first().cloned().map(Box::new);
    assert!(!update_signed(&update));
    update.public_data.log_entry = None;
    assert!(!update_signed(&update));
}

/// `SYNC-262`: the head and the entry a presence sample carries ride
/// under its signature. A relay that rewrites either one, or strips
/// the entry, breaks the signature, alone and at the open.
#[test]
fn a_rewritten_presence_head_breaks_the_signature() {
    use crate::membership_log::tests::{Person, created};
    let (doc_key, signing, author) = keys();
    let entries = created(&Person::new(1), &Person::new(2));
    let public_data = EphemeralPublicData {
        document_id: Id::<Document>::mint(),
        pub_key: author,
        key_id: key_id(),
        counter: Seq::<Ephemerals>::new(1),
        log_head: crate::membership_log::ServedHeads::of(&entries).last(),
        log_entry: entries.last().cloned().map(Box::new),
    };
    let sealed = seal_ephemeral(
        &Payload::new(b"c".to_vec()),
        public_data,
        &doc_key,
        &signing,
    )
    .unwrap();
    assert!(ephemeral_signed(&sealed));
    let mut head = sealed.clone();
    head.public_data.log_head = ambre_protocol::LogHead::EMPTY;
    let mut swapped = sealed.clone();
    swapped.public_data.log_entry = entries.first().cloned().map(Box::new);
    let mut stripped = sealed;
    stripped.public_data.log_entry = None;
    for forged in [head, swapped, stripped] {
        assert!(!ephemeral_signed(&forged));
        assert!(matches!(
            open_ephemeral(&forged, &doc_key),
            Err(PipelineError::Crypto(CryptoError::InvalidSignature))
        ));
    }
}

#[test]
fn roundtrip_update_small() {
    let (doc_key, signing, author) = keys();
    let payload = b"small crdt delta";
    let update = seal_update(&frame(payload), update_pd(author), &doc_key, &signing).unwrap();
    assert_eq!(open_update(&update, &doc_key).unwrap().as_bytes(), payload);
}

#[test]
fn roundtrip_snapshot_large_compresses() {
    let (doc_key, signing, author) = keys();
    let payload = vec![0x7Au8; 4096]; // highly compressible
    let pd = SnapshotPublicData {
        document_id: Id::<Document>::mint(),
        pub_key: author,
        key_id: key_id(),
        snapshot_id: Id::<id::Snapshot>::mint(),
        covered_seq: Seq::<Relay>::new(7),
        parent_snapshot_proof: None,
        parent_snapshot_update_clocks: Vec::new(),
    };
    let snapshot = seal_snapshot(&Payload::new(payload.to_vec()), pd, &doc_key, &signing).unwrap();
    // Compressed ciphertext is far smaller than the 4 KiB plaintext.
    assert!(snapshot.ciphertext.as_bytes().len() < payload.len());
    assert_eq!(open_snapshot(&snapshot, &doc_key).unwrap(), payload);
}

/// The seal runs the wire checks a relay never runs on a snapshot
/// (`SYNC-022`). A parent clock list naming one author twice is refused
/// with the check's own error, and nothing is returned to upload.
#[test]
fn a_snapshot_that_fails_a_wire_check_is_never_sealed() {
    use ambre_protocol::error::ValidationError;

    let (doc_key, signing, author) = keys();
    let pd = SnapshotPublicData {
        document_id: Id::<Document>::mint(),
        pub_key: author,
        key_id: key_id(),
        snapshot_id: Id::<id::Snapshot>::mint(),
        covered_seq: Seq::<Relay>::new(7),
        parent_snapshot_proof: None,
        parent_snapshot_update_clocks: vec![
            (author, Seq::<DeltaAuthor>::new(1)),
            (author, Seq::<DeltaAuthor>::new(2)),
        ],
    };
    assert!(matches!(
        seal_snapshot(&Payload::new(b"board".to_vec()), pd, &doc_key, &signing),
        Err(PipelineError::Validation(
            ValidationError::DuplicatePublicKey
        ))
    ));
}

/// The frame with its four sealed parts blanked: what the relay reads of
/// it, the public metadata and the shape around it.
fn readable_part(update: &Update) -> Vec<u8> {
    let mut blank = update.clone();
    blank.ciphertext = Payload::<Ciphertext>::new(Vec::new());
    blank.nonce = FixedBytes::from_array([0u8; 24]);
    blank.commitment_tag = FixedBytes::from_array([0u8; 32]);
    blank.signature = FixedBytes::from_array([0u8; 64]);
    postcard::to_allocvec(&blank).unwrap()
}

/// A compressed payload and a raw one leave the same readable bytes. The
/// version that tells them apart opens as the first plaintext byte
/// (`SYNC-020`). A version byte moved beside the ciphertext would tell the
/// relay how compressible a document is.
#[test]
fn the_compression_version_is_sealed_inside_the_ciphertext() {
    let (doc_key, signing, author) = keys();
    let pd = update_pd(author);
    let raw = seal_update(&frame(b"short"), pd.clone(), &doc_key, &signing).unwrap();
    let packed = seal_update(&frame(&[0x7Au8; 4096]), pd, &doc_key, &signing).unwrap();
    assert_eq!(readable_part(&raw), readable_part(&packed));

    for (update, version) in [
        (&raw, CompressionVersion::Raw.byte()),
        (&packed, CompressionVersion::Zstd.byte()),
    ] {
        let aad = aad_of(&update.public_data).unwrap();
        let sealed = sealed_from(
            &update.ciphertext,
            &update.nonce,
            &update.commitment_tag,
            &update.signature,
        );
        let plaintext = envelope::open(&sealed, &aad, &doc_key, &update.public_data.pub_key)
            .unwrap()
            .into_plaintext();
        assert_eq!(plaintext[0], version);
    }
}

/// The session nonce rides inside the ciphertext (`SYNC-112`). One delta
/// sealed under two nonces shows the relay the same readable part. Each
/// opens back to its own nonce and the delta.
#[test]
fn the_session_nonce_is_sealed_inside_the_ciphertext() {
    let (doc_key, signing, author) = keys();
    let pd = update_pd(author);
    let first = FixedBytes::<SessionNonce>::from_array([1; SESSION_NONCE_LEN]);
    let second = FixedBytes::<SessionNonce>::from_array([2; SESSION_NONCE_LEN]);
    let seal = |nonce: &FixedBytes<SessionNonce>| {
        seal_update(
            &update_body(nonce, None, &b"delta".to_vec().into()).unwrap(),
            pd.clone(),
            &doc_key,
            &signing,
        )
        .unwrap()
    };
    let (a, b) = (seal(&first), seal(&second));
    assert_eq!(readable_part(&a), readable_part(&b));
    for (update, nonce) in [(&a, first), (&b, second)] {
        let body = split_update_body(open_update(update, &doc_key).unwrap()).unwrap();
        assert_eq!(
            body,
            UpdateBody {
                nonce,
                summary: None,
                delta: Payload::new(b"delta".to_vec())
            }
        );
    }
}

/// The activity summary rides inside the ciphertext (`SYNC-113`). The
/// relay reads the same part with or without one, and no mentioned
/// member's bytes. The open hands the summary back beside the delta.
#[test]
fn the_activity_summary_is_sealed_inside_the_ciphertext() {
    let (doc_key, signing, author) = keys();
    let pd = update_pd(author);
    let nonce = FixedBytes::<SessionNonce>::from_array([1; SESSION_NONCE_LEN]);
    let mentioned = Id::<User>::from_bytes([0xA7; 16]);
    let summary = ActivitySummary {
        kind: ActivityKind::Content,
        mentions: vec![mentioned],
        mentions_all: ambre_bus::MentionScope::Named,
        anchor: None,
        call: None,
    };
    let seal = |summary: Option<&ActivitySummary>| {
        let body = update_body(&nonce, summary, &b"delta".to_vec().into()).unwrap();
        seal_update(&body, pd.clone(), &doc_key, &signing).unwrap()
    };
    let (with, without) = (seal(Some(&summary)), seal(None));
    assert_eq!(readable_part(&with), readable_part(&without));
    let wire = serde_json::to_vec(&with).unwrap();
    assert!(
        !wire.windows(16).any(|w| w == mentioned.as_bytes()),
        "a mentioned member reaches the relay in the clear"
    );
    let body = split_update_body(open_update(&with, &doc_key).unwrap()).unwrap();
    assert_eq!(
        body,
        UpdateBody {
            nonce,
            summary: Some(summary),
            delta: Payload::new(b"delta".to_vec())
        }
    );
}

/// A body too short for the nonce and the marker is refused, and so is a
/// marker no build writes, or a summary cut short.
#[test]
fn an_update_body_short_of_its_parts_is_refused() {
    assert!(matches!(
        split_update_body(frame(&[0; SESSION_NONCE_LEN])),
        Err(PipelineError::ShortBody)
    ));
    let mut body = update_body(
        &FixedBytes::<SessionNonce>::from_array([1; SESSION_NONCE_LEN]),
        None,
        &b"d".to_vec().into(),
    )
    .unwrap()
    .into_bytes();
    if let Some(marker) = body.get_mut(FixedBytes::<SessionNonce>::SIZE.saturating_len().to_usize())
    {
        *marker = 2;
    }
    assert!(matches!(
        split_update_body(UpdateFrame::from_bytes(body)),
        Err(PipelineError::UnknownSummary)
    ));
    let mut cut = vec![1; FixedBytes::<SessionNonce>::SIZE.saturating_len().to_usize()];
    cut.extend_from_slice(&[SummaryMarker::Present.byte(), 0, 0]);
    assert!(matches!(
        split_update_body(UpdateFrame::from_bytes(cut)),
        Err(PipelineError::Summary(SummaryError::Short))
    ));
    let empty = split_update_body(
        update_body(
            &FixedBytes::<SessionNonce>::from_array([1; 16]),
            None,
            &b"".to_vec().into(),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(empty.delta.is_empty());
}

/// `SYNC-258`: a draft seals the identifier the relay minted, at the size
/// it measured, whatever the identifier and whether the payload
/// compresses or not. `SYNC-257`: the blob opens under that identifier
/// alone.
#[test]
fn a_draft_seals_the_minted_identifier_at_its_measured_size() {
    let (doc_key, signing, author) = keys();
    let document_id = Id::<Document>::mint();
    for len in [1_usize, 127, 128, 4_096, 70_000] {
        let payload: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
        let pd = SnapshotPublicData {
            document_id,
            pub_key: author,
            key_id: key_id(),
            snapshot_id: Id::<id::Snapshot>::genesis(document_id),
            covered_seq: Seq::<Relay>::new(7),
            parent_snapshot_proof: None,
            parent_snapshot_update_clocks: Vec::new(),
        };
        let draft = SnapshotDraft::new(
            Payload::new(payload.clone()),
            pd,
            doc_key.clone(),
            signing.clone(),
        )
        .unwrap();
        let minted = Id::<id::Snapshot>::mint();
        let blob = draft.seal(minted).unwrap();
        assert_eq!(Count::<Octets>::of(blob.len()), draft.size(), "{len} bytes");
        let fetched = Payload::<FetchedBlob>::new(blob.into_bytes());
        let served = |covered| ServedSnapshot {
            snapshot_id: minted,
            covered_seq: Seq::<Relay>::new(covered),
        };
        let opened = decode_snapshot_blob(&fetched, document_id, served(7)).unwrap();
        assert_eq!(
            open_snapshot(&opened, &doc_key).unwrap().as_bytes(),
            payload.as_slice()
        );
        assert!(matches!(
            decode_snapshot_blob(
                &fetched,
                document_id,
                ServedSnapshot {
                    snapshot_id: Id::<id::Snapshot>::mint(),
                    ..served(7)
                }
            ),
            Err(PipelineError::WrongSnapshot)
        ));
        // `SYNC-259`: a horizon short of the sealed one, or past it.
        for covered in [6, 8] {
            assert!(matches!(
                decode_snapshot_blob(&fetched, document_id, served(covered)),
                Err(PipelineError::WrongHorizon)
            ));
        }
    }
}

/// The debug form of a draft prints its measured size alone: no byte of
/// the payload, the document key or the signing key.
#[test]
fn the_debug_form_of_a_draft_prints_its_size_alone() {
    let (doc_key, signing, author) = keys();
    let document_id = Id::<Document>::mint();
    let pd = SnapshotPublicData {
        document_id,
        pub_key: author,
        key_id: key_id(),
        snapshot_id: Id::<id::Snapshot>::genesis(document_id),
        covered_seq: Seq::<Relay>::new(7),
        parent_snapshot_proof: None,
        parent_snapshot_update_clocks: Vec::new(),
    };
    let draft = SnapshotDraft::new(Payload::new(vec![0x5A; 64]), pd, doc_key, signing).unwrap();
    assert_eq!(
        format!("{draft:?}"),
        format!("SnapshotDraft({} bytes)", draft.size().get())
    );
}

/// What the upload sends holds no byte run of the plaintext. It opens
/// back to it, a snapshot blob and a media blob alike (`SYNC-049`,
/// `ZK-001`).
#[test]
fn a_blob_bound_for_storage_is_sealed() {
    let (doc_key, signing, author) = keys();
    let document_id = Id::<Document>::mint();
    let plaintext = b"a picture's bytes, or a document's whole state, in the clear";
    let contains = |hay: &[u8]| {
        hay.windows(16)
            .any(|w| plaintext.windows(16).any(|p| p == w))
    };

    let snapshot_id = Id::<id::Snapshot>::mint();
    let pd = SnapshotPublicData {
        document_id,
        pub_key: author,
        key_id: key_id(),
        snapshot_id,
        covered_seq: Seq::<Relay>::new(7),
        parent_snapshot_proof: None,
        parent_snapshot_update_clocks: Vec::new(),
    };
    let snapshot =
        snapshot_blob(&Payload::new(plaintext.to_vec()), pd, &doc_key, &signing).unwrap();
    assert!(!contains(snapshot.as_bytes()));
    let decoded = decode_snapshot_blob(
        &Payload::<FetchedBlob>::new(snapshot.as_bytes().to_vec()),
        document_id,
        ServedSnapshot {
            snapshot_id,
            covered_seq: Seq::<Relay>::new(7),
        },
    )
    .unwrap();
    assert_eq!(open_snapshot(&decoded, &doc_key).unwrap(), plaintext);

    let aad = name_aad(document_id);
    let object = object_blob(&Payload::new(plaintext.to_vec()), &aad, &doc_key, &signing).unwrap();
    assert!(!contains(object.as_bytes()));
    assert_eq!(object.len(), object.as_bytes().len());
    assert_eq!(
        open_object(&object, &aad, &doc_key)
            .unwrap()
            .into_plaintext(),
        plaintext
    );
}

#[test]
fn roundtrip_ephemeral() {
    let (doc_key, signing, author) = keys();
    let payload = b"cursor@42";
    let pd = EphemeralPublicData {
        document_id: Id::<Document>::mint(),
        pub_key: author,
        key_id: key_id(),
        counter: Seq::<Ephemerals>::new(7),
        log_head: ambre_protocol::LogHead::EMPTY,
        log_entry: None,
    };
    let eph = seal_ephemeral(&Payload::new(payload.to_vec()), pd, &doc_key, &signing).unwrap();
    assert_eq!(open_ephemeral(&eph, &doc_key).unwrap(), payload);
}

/// Each wire message names the key that sealed it, and a seal refuses
/// metadata that names another one (`SYNC-125`).
#[test]
fn a_frame_names_the_key_that_sealed_it() {
    let (doc_key, signing, author) = keys();
    let update = seal_update(&frame(b"delta"), update_pd(author), &doc_key, &signing).unwrap();
    assert_eq!(update.public_data.key_id, doc_key.id());

    let other = DocumentKey::from_array([0x44; 32]);
    assert!(matches!(
        seal_update(&frame(b"delta"), update_pd(author), &other, &signing),
        Err(PipelineError::WrongKey)
    ));
    assert!(matches!(
        open_update(&update, &other),
        Err(PipelineError::WrongKey)
    ));
}

/// A name or a blob names in its header the key that sealed it, and the
/// header cannot be rewritten to name another (`SYNC-125`).
#[test]
fn an_object_names_the_key_that_sealed_it() {
    let (doc_key, signing, _) = keys();
    let sealed = seal_object(
        &secret(b"Budget 2027"),
        &ambre_core::Aad::of(b"aad"),
        &doc_key,
        &signing,
    )
    .unwrap();
    assert_eq!(object_key(&sealed).unwrap(), doc_key.id());

    let other = DocumentKey::from_array([0x44; 32]);
    assert!(matches!(
        open_object(&sealed, &ambre_core::Aad::of(b"aad"), &other),
        Err(PipelineError::WrongKey)
    ));

    // A header rewritten to name another key no longer opens under it.
    let mut renamed = seal_object(
        &secret(b"Budget 2027"),
        &ambre_core::Aad::of(b"aad"),
        &other,
        &signing,
    )
    .unwrap()
    .into_bytes();
    let key_at = ObjectLayout::SIZE.saturating_len().to_usize();
    renamed[key_at..key_at + FixedBytes::<KeyId>::SIZE.saturating_len().to_usize()]
        .copy_from_slice(doc_key.id().as_array());
    assert!(open_object(&fetched(&renamed), &ambre_core::Aad::of(b"aad"), &doc_key).is_err());
}

/// An object of a layout this build does not read is refused by that
/// layout (`SYNC-138`). Its length, its key and its signature are never
/// looked at.
#[test]
fn an_unknown_object_layout_is_refused_before_any_check() {
    let (doc_key, signing, _) = keys();
    let mut later = seal_object(
        &secret(b"a picture"),
        &ambre_core::Aad::of(b"aad"),
        &doc_key,
        &signing,
    )
    .unwrap()
    .into_bytes();
    assert_eq!(later[0], ObjectLayout::V1.byte());
    later[0] = ObjectLayout::V1.byte() + 1;
    let later = fetched(&later);
    assert!(matches!(
        open_object(&later, &ambre_core::Aad::of(b"aad"), &doc_key),
        Err(PipelineError::UnknownLayout(2))
    ));
    assert!(matches!(
        object_key(&later),
        Err(PipelineError::UnknownLayout(2))
    ));
    // One byte alone: the layout is the first thing read.
    assert!(matches!(
        open_object(
            &fetched(&[ObjectLayout::V1.byte() + 1]),
            &ambre_core::Aad::of(b"aad"),
            &doc_key
        ),
        Err(PipelineError::UnknownLayout(2))
    ));
    assert!(matches!(
        open_object(&fetched(&[]), &ambre_core::Aad::of(b"aad"), &doc_key),
        Err(PipelineError::ShortObject)
    ));
}

#[test]
fn compression_threshold() {
    let small = vec![0u8; COMPRESS_THRESHOLD.get() as usize];
    let (v_small, _) = compress(&small);
    assert_eq!(v_small, CompressionVersion::Raw);

    let large = vec![0u8; COMPRESS_THRESHOLD.get() as usize + 1];
    let (v_large, body) = compress(&large);
    assert_eq!(v_large, CompressionVersion::Zstd);
    assert_eq!(decompress(v_large, &body).unwrap(), large);
}

#[test]
fn decompress_bomb_rejected() {
    // A few hundred compressed bytes expanding to 8 MiB is well past the 1
    // MiB floor with a small body. The ratio-derived ceiling rejects it.
    let bomb = vec![0u8; 8 << 20];
    let compressed = compress_to_vec(bomb.as_slice(), CompressionLevel::Fastest);
    assert!(compressed.len() * MAX_DECOMPRESS_RATIO < bomb.len());
    assert!(matches!(
        decompress(CompressionVersion::Zstd, &compressed),
        Err(PipelineError::DecompressTooLarge)
    ));
}

/// `SYNC-009`: a frame that declares a window past the ceiling is refused at
/// its header, before any block grows the decoder. Run-length blocks of 128
/// KiB each would otherwise fill a 128 MiB window from a few kilobytes
/// (audit `W704`).
#[test]
fn a_window_past_the_ceiling_is_refused_at_the_header() {
    // Magic, a descriptor with no content size, and a window of 2^27 bytes.
    let mut frame = vec![0x28, 0xB5, 0x2F, 0xFD, 0x00, 0x88];
    for last in std::iter::repeat_n(false, 1_024).chain([true]) {
        // A run-length block of 131 072 bytes of zero.
        let header: u32 = u32::from(last) | (1 << 1) | (131_072 << 3);
        frame.extend_from_slice(&header.to_le_bytes()[..3]);
        frame.push(0);
    }
    assert!(matches!(
        decompress(CompressionVersion::Zstd, &frame),
        Err(PipelineError::Decompress)
    ));
}

/// The ceiling is inclusive: an output of exactly the floor opens, and
/// one byte more is refused.
#[test]
fn an_output_at_the_ceiling_opens_and_one_byte_past_is_refused() {
    let floor = usize::try_from(MIN_DECOMPRESS_CEILING.get()).expect("fits");
    let at = vec![0u8; floor];
    let compressed = compress_to_vec(at.as_slice(), CompressionLevel::Fastest);
    assert!(
        compressed.len() * MAX_DECOMPRESS_RATIO < floor,
        "the floor binds"
    );
    assert_eq!(
        decompress(CompressionVersion::Zstd, &compressed).unwrap(),
        at
    );
    let past = vec![0u8; floor + 1];
    let compressed = compress_to_vec(past.as_slice(), CompressionLevel::Fastest);
    assert!(matches!(
        decompress(CompressionVersion::Zstd, &compressed),
        Err(PipelineError::DecompressTooLarge)
    ));
}

#[test]
fn decompress_within_ceiling_ok() {
    // A legitimate ~4 KiB payload round-trips unaffected by the bound.
    let payload = vec![0x5Au8; 4096];
    let compressed = compress_to_vec(payload.as_slice(), CompressionLevel::Fastest);
    assert_eq!(
        decompress(CompressionVersion::Zstd, &compressed).unwrap(),
        payload
    );
}

/// A payload of many blocks opens whole: the decoder runs one block at a
/// time and the output gathers each block past the window.
#[test]
fn a_payload_of_many_blocks_round_trips() {
    let payload: Vec<u8> = (0u32..600_000)
        .map(|i| u8::try_from(i.wrapping_mul(2_654_435_761) >> 24).expect("one byte"))
        .collect();
    let compressed = compress_to_vec(payload.as_slice(), CompressionLevel::Fastest);
    assert_eq!(
        decompress(CompressionVersion::Zstd, &compressed).unwrap(),
        payload
    );
}

/// A frame cut short, or a body that is no frame, is refused as a failed
/// decompression, never as an output past the ceiling.
#[test]
fn a_truncated_frame_is_refused() {
    let payload = vec![0x5Au8; 4096];
    let compressed = compress_to_vec(payload.as_slice(), CompressionLevel::Fastest);
    let cut = compressed
        .get(..compressed.len() - 3)
        .expect("a longer frame");
    assert!(matches!(
        decompress(CompressionVersion::Zstd, cut),
        Err(PipelineError::Decompress)
    ));
    assert!(matches!(
        decompress(CompressionVersion::Zstd, b"not a zstd frame"),
        Err(PipelineError::Decompress)
    ));
}

#[test]
fn decompress_unknown_version_rejected() {
    assert!(matches!(
        CompressionVersion::from_byte(0xFF),
        Err(PipelineError::UnknownVersion(0xFF))
    ));
}

#[test]
fn wrong_document_key_rejected() {
    let (doc_key, signing, author) = keys();
    let update = seal_update(&frame(b"secret"), update_pd(author), &doc_key, &signing).unwrap();
    let other = DocumentKey::from_array([0x44; 32]);
    assert!(open_update(&update, &other).is_err());
}

#[test]
fn tampered_document_id_rejected() {
    let (doc_key, signing, author) = keys();
    let mut update = seal_update(&frame(b"secret"), update_pd(author), &doc_key, &signing).unwrap();
    // Forge the routing metadata: signature still passes (attacker re-signs is
    // not modeled here), but the aad-bound commitment/AEAD no longer match.
    update.public_data.document_id = Id::<Document>::mint();
    assert!(open_update(&update, &doc_key).is_err());
}

/// A standalone object carries the author signature and the commitment
/// tag, and each is checked on the open (`SYNC-018`).
#[test]
fn a_sealed_object_carries_the_signature_and_the_tag() {
    use ambre_crypto::signature;

    let (doc_key, signing, _) = keys();
    let aad = &ambre_core::Aad::of(b"ambre-media");
    let sealed = seal_object(&secret(b"a picture"), aad, &doc_key, &signing).unwrap();
    assert_eq!(
        open_object(&sealed, aad, &doc_key)
            .unwrap()
            .into_plaintext(),
        b"a picture"
    );
    let sealed = sealed.into_bytes();

    // The signature: one flipped byte, and the author no longer signed it.
    let signature_at = ObjectLayout::SIZE
        .plus(FixedBytes::<KeyId>::SIZE)
        .plus(FixedBytes::<PublicKey>::SIZE)
        .saturating_len()
        .to_usize();
    let mut forged = sealed.clone();
    forged[signature_at] ^= 1;
    assert!(matches!(
        open_object(&fetched(&forged), aad, &doc_key),
        Err(PipelineError::Crypto(CryptoError::InvalidSignature))
    ));

    // The tag: a wrong one, re-signed so the signature passes, still fails.
    let tag_at = signature_at + FixedBytes::<Signature>::SIZE.saturating_len().to_usize();
    let nonce_at = tag_at
        + FixedBytes::<CommitmentTag>::SIZE
            .saturating_len()
            .to_usize();
    let header_len = OBJECT_HEADER.saturating_len().to_usize();
    let mut moved = sealed.clone();
    moved[tag_at] ^= 1;
    let tag = FixedBytes::<CommitmentTag>::from_slice(&moved[tag_at..nonce_at]).unwrap();
    let nonce = FixedBytes::<Nonce>::from_slice(&moved[nonce_at..header_len]).unwrap();
    let body = Payload::<ambre_core::Ciphertext>::new(moved[header_len..].to_vec());
    let bound = object_aad(doc_key.id(), aad);
    let resigned = signature::sign(&signing, &nonce, &body, &bound, &tag);
    moved[signature_at..tag_at].copy_from_slice(resigned.as_slice());
    assert!(matches!(
        open_object(&fetched(&moved), aad, &doc_key),
        Err(PipelineError::Crypto(CryptoError::CommitmentMismatch))
    ));

    // Too short to hold the header.
    assert!(matches!(
        open_object(&fetched(&sealed[..header_len - 1]), aad, &doc_key),
        Err(PipelineError::ShortObject)
    ));
}

/// A name sealed for one document does not open under another, even one
/// that holds the same key (`SYNC-068`).
#[test]
fn a_name_opens_under_its_own_document_only() {
    let (doc_key, signing, _) = keys();
    let own = Id::<Document>::mint();
    let sealed = seal_object(&secret(b"Budget 2027"), &name_aad(own), &doc_key, &signing).unwrap();
    assert_eq!(
        open_object(&sealed, &name_aad(own), &doc_key)
            .unwrap()
            .into_plaintext(),
        b"Budget 2027"
    );
    assert!(open_object(&sealed, &name_aad(Id::<Document>::mint()), &doc_key).is_err());
}

/// A name the build before the typed layout sealed: `layout || key id ||
/// author key || signature || commitment tag || nonce || ciphertext`. The
/// relay keeps such objects across releases, so each later build reads its
/// header and opens it.
#[test]
fn an_object_the_old_code_sealed_still_reads_and_opens() {
    let (doc_key, _, author) = keys();
    let id = Id::<Document>::from_bytes([7; 16]);
    let sealed = hex::decode(
        "01b6e14f706ce523ebafb9bf6eb3cbeb9a9baf2dea5ae773139d2499db2dd2ac\
         92bbc3240f24e943973cea139eed5162b6778951fb570716916c42c0cc88465a\
         9fb25cc10cb41b75948d220a81172bfa6d9eca4481d7f078f020364a7ddc484e\
         50398b47023371369177cfd328459f5c04cba8ec92312677c2ca9f706c4e2d52\
         f91e2d47354e6d833e7b12136c92d10e4f4d3856b7f787bb2da2d508f26c3c4d\
         8876ffa08bc6b42302ca3d36b85c61954f077ce20d9469edff91c361d3b358d5\
         720a7c78",
    )
    .unwrap();
    assert_eq!(sealed.first(), Some(&1));
    let sealed = Payload::<FetchedBlob>::new(sealed);
    assert_eq!(object_key(&sealed).unwrap(), doc_key.id());
    assert_eq!(object_author(&sealed).unwrap(), author);
    assert_eq!(
        open_object(&sealed, &name_aad(id), &doc_key)
            .unwrap()
            .into_plaintext(),
        b"Budget 2027"
    );
}

/// A media blob the build before the typed header splits sealed. Its
/// header still reads, and it still opens under its own document and
/// address.
#[test]
fn a_media_blob_the_old_code_sealed_still_reads_and_opens() {
    let (doc_key, _, author) = keys();
    let id = Id::<Document>::from_bytes([7; 16]);
    let address = FixedBytes::<ambre_core::MediaAddress>::from_array([0xab; 32]);
    let sealed = Payload::<FetchedBlob>::new(
        hex::decode(
            "01b6e14f706ce523ebafb9bf6eb3cbeb9a9baf2dea5ae773139d2499db2dd2ac\
             92bbc3240f24e943973cea139eed5162b6955be778488e42b9ef1c4243d0d692\
             d12fb0ef81fe774113caf4de8eb443efc6e6176caeaa5e5ad6726969c619cd90\
             fb58db3615fa0f646a3b99200fe6c61f08d8010365a843a2f20863acfee9326c\
             8f9fcc3f08d46abefb510db0b7ddc66146292306f736cb20066be817d78d3722\
             3eb83fe56b4825ab50d04c9f9f33538dc7627042df7ac1d9e6a4bdf237baa85b\
             2ed451",
        )
        .unwrap(),
    );
    assert_eq!(object_key(&sealed).unwrap(), doc_key.id());
    assert_eq!(object_author(&sealed).unwrap(), author);
    assert_eq!(
        open_object(&sealed, &media_aad(id, &address), &doc_key)
            .unwrap()
            .into_plaintext(),
        b"\x89PNG media"
    );
}

/// The body of an update as the build before the typed nonce split laid
/// it out. It holds the session nonce, the summary marker, the summary
/// when there is one, then the delta. Each later build writes and reads
/// these bytes.
#[test]
fn an_update_body_keeps_the_bytes_of_the_old_layout() {
    let nonce = FixedBytes::<SessionNonce>::from_array([0x5a; SESSION_NONCE_LEN]);
    let delta = Payload::<ambre_core::DeltaBytes>::new(b"delta".to_vec());
    let summary = ActivitySummary {
        kind: ActivityKind::Content,
        mentions: vec![Id::<User>::from_bytes([0xA7; 16])],
        mentions_all: ambre_bus::MentionScope::Named,
        anchor: None,
        call: None,
    };
    for (summary, golden) in [
        (None, "5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a0064656c7461"),
        (
            Some(summary),
            "5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a01000001a7a7a7a7a7a7a7a7a7a7a7a7a7a7a7a70064656c7461",
        ),
    ] {
        let body = update_body(&nonce, summary.as_ref(), &delta).unwrap();
        assert_eq!(hex::encode(body.as_bytes()), golden);
        let read = split_update_body(frame(&hex::decode(golden).unwrap())).unwrap();
        assert_eq!(
            read,
            UpdateBody {
                nonce,
                summary,
                delta: delta.clone()
            }
        );
    }
}

/// `PUSH-019`, `PUSH-020`: a frame whose summary says new content posts a
/// message and carries who it names. An edit, a reaction or a frame with no
/// summary posts none, so the relay wakes no device for it.
#[test]
fn only_new_content_posts_a_message_and_names_its_mentions() {
    use ambre_core::activity::{ActivityKind, MentionScope};
    use ambre_core::id::User;
    let nonce = FixedBytes::<SessionNonce>::from_array([3; 16]);
    let delta: Payload<ambre_core::DeltaBytes> = b"delta".to_vec().into();
    let ada = Id::<User>::from_bytes([1; 16]);
    let summary = |kind, mentions: Vec<Id<User>>, scope| ActivitySummary {
        kind,
        mentions,
        mentions_all: scope,
        anchor: None,
        call: None,
    };
    let posting = |summary: Option<ActivitySummary>| {
        update_body(&nonce, summary.as_ref(), &delta)
            .expect("within bounds")
            .posting()
    };
    assert_eq!(
        posting(Some(summary(
            ActivityKind::Content,
            vec![ada, ada],
            MentionScope::Named
        ))),
        Posting::Message(Some(PushRoute::Members(vec![ada])))
    );
    assert_eq!(
        posting(Some(summary(
            ActivityKind::Content,
            vec![ada],
            MentionScope::All
        ))),
        Posting::Message(Some(PushRoute::Channel))
    );
    assert_eq!(
        posting(Some(summary(
            ActivityKind::Content,
            Vec::new(),
            MentionScope::Named
        ))),
        Posting::Message(None)
    );
    for kind in [
        ActivityKind::Edit,
        ActivityKind::Reaction,
        ActivityKind::Other,
    ] {
        assert_eq!(
            posting(Some(summary(kind, vec![ada], MentionScope::All))),
            Posting::Other,
            "{kind:?}"
        );
    }
    assert_eq!(posting(None), Posting::Other);
    assert_eq!(
        UpdateFrame::from_bytes(Vec::new()).posting(),
        Posting::Other
    );
}
