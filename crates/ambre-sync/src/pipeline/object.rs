//! An object is sealed under a document key with a header that names its
//! layout, its key and its author. A key link seals the previous key of a
//! document under the next one.

use super::*;

/// Bytes before the ciphertext of a standalone object, each part at the size
/// its own type states.
pub(super) const OBJECT_HEADER: Count<Octets> = ObjectLayout::SIZE
    .plus(FixedBytes::<KeyId>::SIZE)
    .plus(FixedBytes::<PublicKey>::SIZE)
    .plus(FixedBytes::<Signature>::SIZE)
    .plus(FixedBytes::<CommitmentTag>::SIZE)
    .plus(FixedBytes::<Nonce>::SIZE);

/// Domain of a sealed document name. The document id follows it in the
/// additional data, so a name opens under its own document only (`SYNC-068`).
const NAME_DOMAIN: &[u8] = b"ambre-doc-name-v2";

/// The additional data of a document name: the domain, then the document id.
pub fn name_aad(document_id: Id<Document>) -> Aad {
    let mut aad = NAME_DOMAIN.to_vec();
    aad.extend_from_slice(document_id.as_bytes());
    Aad::new(aad)
}

/// Domain of a sealed media blob. The document id and the address follow it,
/// so a blob opens under its own document and address only (`SYNC-051`,
/// `SYNC-074`).
const MEDIA_DOMAIN: &[u8] = b"ambre-media-v2";

/// The additional data of a media blob: the domain, the document id, then the
/// address the document stores.
pub fn media_aad(document_id: Id<Document>, address: &FixedBytes<ambre_core::MediaAddress>) -> Aad {
    let mut aad = MEDIA_DOMAIN.to_vec();
    aad.extend_from_slice(document_id.as_bytes());
    aad.extend_from_slice(address.as_array());
    Aad::new(aad)
}

/// The additional data an object is sealed under: the layout and the key
/// identifier its header names, then the caller's own. The signature covers
/// all three, so a header cannot be made to name another layout or key.
pub(super) fn object_aad(key_id: FixedBytes<KeyId>, aad: &Aad) -> Aad {
    let mut bound = vec![ObjectLayout::CURRENT.byte()];
    bound.extend_from_slice(key_id.as_array());
    bound.extend_from_slice(aad.as_bytes());
    Aad::new(bound)
}

/// Refuses an object whose first byte names a layout this build does not read,
/// before anything else in it is trusted (`SYNC-138`).
fn check_layout(bytes: &[u8]) -> Result<(), PipelineError> {
    let byte = bytes.first().copied().ok_or(PipelineError::ShortObject)?;
    match ObjectLayout::from_byte(byte) {
        Some(ObjectLayout::V1) => Ok(()),
        None => Err(PipelineError::UnknownLayout(byte)),
    }
}

/// Seals a payload that travels outside a wire message: a document name or a
/// media blob. It takes the full envelope: the cipher, the commitment tag and the
/// author signature (`SYNC-018`). Nothing is compressed: a name is short, and a
/// blob is a format that is already compressed. The header names the key that
/// sealed it (`SYNC-125`), after the layout it was written in (`SYNC-138`).
///
/// Layout: `layout || key id || author key || signature || commitment tag ||
/// nonce || ciphertext`.
pub fn seal_object(
    plaintext: &Confidential<Plaintext>,
    aad: &Aad,
    doc_key: &DocumentKey,
    signing_key: &SigningKey,
) -> Result<SealedBlob, PipelineError> {
    let key_id = doc_key.id();
    let sealed = envelope::seal(plaintext, &object_aad(key_id, aad), doc_key, signing_key)?;
    Ok(object_bytes(key_id, signing_key, &sealed))
}

/// Splits what [`object_bytes`] laid out, refusing a key other than
/// `doc_key` before any cryptography (`SYNC-125`).
fn object_parts(
    object: &impl StoredObject,
    doc_key: &DocumentKey,
) -> Result<(FixedBytes<KeyId>, FixedBytes<PublicKey>, Sealed), PipelineError> {
    let bytes = object.object();
    check_layout(bytes)?;
    let (_, rest) = bytes.split_first().ok_or(PipelineError::ShortObject)?;
    let (key_id, rest) = FixedBytes::<KeyId>::split_from(rest).ok_or(PipelineError::ShortObject)?;
    let (author, rest) =
        FixedBytes::<PublicKey>::split_from(rest).ok_or(PipelineError::ShortObject)?;
    let (signature, rest) =
        FixedBytes::<Signature>::split_from(rest).ok_or(PipelineError::ShortObject)?;
    let (commitment_tag, rest) =
        FixedBytes::<CommitmentTag>::split_from(rest).ok_or(PipelineError::ShortObject)?;
    let (nonce, ciphertext) =
        FixedBytes::<Nonce>::split_from(rest).ok_or(PipelineError::ShortObject)?;
    check_key(key_id, doc_key)?;
    let sealed = Sealed {
        nonce,
        ciphertext: Payload::<Ciphertext>::new(ciphertext.to_vec()),
        commitment_tag,
        signature,
    };
    Ok((key_id, author, sealed))
}

/// Opens what [`seal_object`] sealed, in the envelope's order: the signature,
/// then the commitment tag, then the cipher.
///
/// # Errors
///
/// * [`PipelineError::UnknownLayout`] when the first byte names a layout this
///   build does not read.
/// * [`PipelineError::ShortObject`] when the bytes cannot hold the header.
/// * [`PipelineError::WrongKey`] when the header names another key.
/// * [`PipelineError::Crypto`] when any of the three checks fails.
pub fn open_object(
    object: &impl StoredObject,
    aad: &Aad,
    doc_key: &DocumentKey,
) -> Result<Confidential<Plaintext>, PipelineError> {
    let (key_id, author, sealed) = object_parts(object, doc_key)?;
    Ok(envelope::open(
        &sealed,
        &object_aad(key_id, aad),
        doc_key,
        &author,
    )?)
}

// -- Key links -----------------------------------------------------------------

/// Domain of a key link. Four fields follow it: the document id, the key it
/// seals, the log head its rotator read and the wraps of its key. So a link
/// opens for its own document, key, head and wraps only. Version 2 added
/// the head (`SYNC-204`), and version 3 the wraps (`SYNC-371`).
const LINK_DOMAIN: &[u8] = b"ambre-key-link-v3";

/// The additional data of a link: the domain, the document id, the
/// identifier of the key it seals, the head (`SYNC-204`), then the wraps
/// (`SYNC-371`). The head takes its place as 8 big-endian bytes, then a
/// presence byte and the digest of the last entry when there is one. The
/// wraps follow as their count in 8 big-endian bytes, then each member and
/// digest.
fn link_aad(
    document_id: Id<Document>,
    previous: FixedBytes<KeyId>,
    head: ambre_protocol::LogHead,
    wraps: &[ambre_protocol::WrapCommit],
) -> Aad {
    let mut aad = LINK_DOMAIN.to_vec();
    aad.extend_from_slice(document_id.as_bytes());
    aad.extend_from_slice(previous.as_array());
    aad.extend_from_slice(&head.position.get().to_be_bytes());
    match head.previous {
        Some(digest) => {
            aad.push(1);
            aad.extend_from_slice(digest.as_array());
        }
        None => aad.push(0),
    }
    aad.extend_from_slice(&(wraps.len() as u64).to_be_bytes());
    for commit in wraps {
        aad.extend_from_slice(commit.member.as_bytes());
        aad.extend_from_slice(commit.wrap.as_array());
    }
    Aad::new(aad)
}

/// Seals `previous` under `next` and signs it: the link a rotation leaves
/// (`SYNC-116`). The sealed bytes take the layout of a standalone object, so
/// their header names `next` and the rotator. `head` is the head of the
/// membership log the rotator read, which the signature covers (`SYNC-204`).
///
/// # Errors
///
/// [`PipelineError::Crypto`] from the envelope.
#[cfg(test)]
pub fn seal_link(
    document_id: Id<Document>,
    previous: &DocumentKey,
    next: &DocumentKey,
    head: ambre_protocol::LogHead,
    signing_key: &SigningKey,
) -> Result<ambre_protocol::KeyLink, PipelineError> {
    seal_link_committing(document_id, (previous, next), head, Vec::new(), signing_key)
}

/// [`seal_link`], committing to `wraps`: the digest of each wrap of `next`
/// the rotation posts (`SYNC-371`). They are put in ascending member order.
///
/// # Errors
///
/// [`PipelineError::Crypto`] from the envelope.
pub fn seal_link_committing(
    document_id: Id<Document>,
    (previous, next): (&DocumentKey, &DocumentKey),
    head: ambre_protocol::LogHead,
    mut wraps: Vec<ambre_protocol::WrapCommit>,
    signing_key: &SigningKey,
) -> Result<ambre_protocol::KeyLink, PipelineError> {
    wraps.sort_by_key(|commit| *commit.member.as_bytes());
    let key = next.id();
    let aad = object_aad(key, &link_aad(document_id, previous.id(), head, &wraps));
    let sealed = next.seal_previous(previous, &aad, signing_key)?;
    Ok(ambre_protocol::KeyLink {
        document_id,
        key,
        previous: previous.id(),
        head,
        wraps,
        sealed: object_bytes(key, signing_key, &sealed).into_previous_key(),
    })
}

/// Opens the key `link` seals, with `next`, the key it starts from. The key
/// that opens must hash to the identifier the link names (`SYNC-120`).
///
/// # Errors
///
/// * [`PipelineError::WrongDocument`] for another document's link.
/// * [`PipelineError::WrongKey`] when `next` is not the key the link starts
///   from, or when what opens is not the key it names.
/// * [`PipelineError::Crypto`] when the signature, the tag or the cipher
///   fails.
pub fn open_link(
    link: &ambre_protocol::KeyLink,
    document_id: Id<Document>,
    next: &DocumentKey,
) -> Result<DocumentKey, PipelineError> {
    if link.document_id != document_id {
        return Err(PipelineError::WrongDocument);
    }
    check_key(link.key, next)?;
    let (key_id, author, sealed) = object_parts(&link.sealed, next)?;
    let aad = object_aad(
        key_id,
        &link_aad(document_id, link.previous, link.head, &link.wraps),
    );
    let previous = next.open_previous(&sealed, &aad, &author)?;
    if previous.id() == link.previous {
        Ok(previous)
    } else {
        Err(PipelineError::WrongKey)
    }
}

/// The key a sealed object names, read from its header without opening it.
///
/// # Errors
///
/// [`PipelineError::UnknownLayout`] when the layout is not one this build
/// reads, and [`PipelineError::ShortObject`] when the bytes cannot hold an
/// identifier.
pub fn object_key(object: &impl StoredObject) -> Result<FixedBytes<KeyId>, PipelineError> {
    let bytes = object.object();
    check_layout(bytes)?;
    bytes
        .split_first()
        .and_then(|(_, rest)| FixedBytes::<KeyId>::split_from(rest))
        .map(|(key_id, _)| key_id)
        .ok_or(PipelineError::ShortObject)
}

/// The key that signed a sealed object, read from its header without opening
/// it. An open checks the signature under this same key, so a filter on it
/// holds (`SYNC-121`).
///
/// # Errors
///
/// [`PipelineError::UnknownLayout`] when the layout is not one this build
/// reads, and [`PipelineError::ShortObject`] when the bytes cannot hold a key.
pub fn object_author(object: &impl StoredObject) -> Result<FixedBytes<PublicKey>, PipelineError> {
    let bytes = object.object();
    check_layout(bytes)?;
    bytes
        .split_first()
        .and_then(|(_, rest)| FixedBytes::<KeyId>::split_from(rest))
        .and_then(|(_, rest)| FixedBytes::<PublicKey>::split_from(rest))
        .map(|(author, _)| author)
        .ok_or(PipelineError::ShortObject)
}
