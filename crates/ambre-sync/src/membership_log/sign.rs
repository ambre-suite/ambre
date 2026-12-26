//! An entry is drafted, signed under the head it extends, and encoded for
//! the relay.

use super::*;

/// What an entry records, before its place in the log and its signature.
#[derive(Clone)]
pub(crate) struct Draft {
    pub document: Id<Document>,
    pub member: Id<User>,
    pub member_key: FixedBytes<PublicKey>,
    /// The digest of the member's keys, which the entry signs (`SYNC-369`).
    pub member_keys: FixedBytes<ambre_core::MemberKeysDigest>,
    /// The digest of the wrap the entry carries, which it signs (`SYNC-371`).
    pub wrap: Option<FixedBytes<ambre_core::WrapDigest>>,
    pub act: MembershipAct,
    pub role: Role,
    pub key: Option<FixedBytes<KeyId>>,
}

/// Signs `draft` as the entry after `next`, by `author` (`SYNC-132`).
///
/// # Errors
///
/// The encoder's error, which a well-formed entry never reaches.
pub(crate) fn sign(
    draft: Draft,
    next: LogHead,
    author: Id<User>,
    signing_key: &SigningKey,
) -> Result<MembershipEntry, SerializationError> {
    sign_capped(draft, None, next, author, signing_key)
}

/// Signs `draft` as [`sign`] does, with `cap` on a revoke. The cap is the
/// highest clock of the revoked member's deltas the author applied
/// (`SYNC-300`). On a departure, it is the highest clock of its own deltas
/// (`SYNC-306`).
///
/// # Errors
///
/// The encoder's error, which a well-formed entry never reaches.
pub(crate) fn sign_capped(
    draft: Draft,
    cap: Option<Seq<DeltaAuthor>>,
    next: LogHead,
    author: Id<User>,
    signing_key: &SigningKey,
) -> Result<MembershipEntry, SerializationError> {
    sign_one(
        &draft,
        Marks {
            cap,
            ..Marks::default()
        },
        next,
        author,
        signing_key,
    )
}

/// Signs `draft` as [`sign_capped`] does, with the cap of the member in each
/// other document of a channel whose `meta` keeps the log (`SYNC-311`). The
/// caps are put in ascending document order.
///
/// It names the snapshots of the member that stand (`SYNC-401`), in ascending
/// order.
///
/// The first entry carries `cap`, the first `DOCUMENT_CAPS_MAX` caps and the
/// first `STANDING_SNAPSHOTS_MAX` snapshots. Each further run of either takes
/// a continuation after it: the same revoke, with no key and no cap of its
/// own (`SYNC-319`). Each entry thus keeps the
/// bytes an update carries within its budget row, whatever the size of the
/// channel. The entries chain, each after the one before it.
///
/// # Errors
///
/// The encoder's error, which a well-formed entry never reaches.
pub(crate) fn sign_channel_capped(
    draft: Draft,
    mut marks: Marks,
    next: LogHead,
    author: Id<User>,
    signing_key: &SigningKey,
) -> Result<Vec<MembershipEntry>, SerializationError> {
    marks.document_caps.sort_by_key(|c| *c.document.as_bytes());
    marks
        .standing
        .sort_unstable_by(ambre_protocol::StandingSnapshot::order);
    marks.standing.dedup();
    let run = |most: u32| usize::try_from(most).unwrap_or(usize::MAX);
    let (document_caps, standing) = (marks.document_caps, marks.standing);
    let mut caps = document_caps.chunks(run(ambre_protocol::DOCUMENT_CAPS_MAX.get()));
    let mut names = standing.chunks(run(ambre_protocol::STANDING_SNAPSHOTS_MAX.get()));
    let mut runs = std::iter::from_fn(|| {
        let (caps, names) = (caps.next(), names.next());
        (caps.is_some() || names.is_some()).then(|| {
            (
                caps.unwrap_or_default().to_vec(),
                names.unwrap_or_default().to_vec(),
            )
        })
    });
    let (document_caps, standing) = runs.next().unwrap_or_default();
    let mut entries = vec![sign_one(
        &draft,
        Marks {
            cap: marks.cap,
            elsewhere: marks.elsewhere,
            document_caps,
            standing,
        },
        next,
        author,
        signing_key,
    )?];
    for (document_caps, standing) in runs {
        // The next place, after the entry signed last.
        let head = entries
            .last()
            .and_then(|last| {
                digest(last).map(|d| LogHead {
                    position: last.position.next(),
                    previous: Some(d),
                })
            })
            .ok_or(SerializationError::NotCanonical)?;
        let continued = Draft {
            key: None,
            ..draft.clone()
        };
        entries.push(sign_one(
            &continued,
            Marks {
                document_caps,
                standing,
                ..Marks::default()
            },
            head,
            author,
            signing_key,
        )?);
    }
    Ok(entries)
}

/// What a removal records of the member it ends, beside the act.
#[derive(Clone, Debug, Default)]
pub(crate) struct Marks {
    /// The cap in the document of the log.
    pub cap: Option<Seq<DeltaAuthor>>,
    /// The cap in each other document of the channel (`SYNC-311`).
    pub document_caps: Vec<ambre_protocol::DocumentCap>,
    /// The cap in every document no cap names (`SYNC-315`).
    pub elsewhere: ambre_protocol::Elsewhere,
    /// The snapshots of the member that stand (`SYNC-401`).
    pub standing: Vec<ambre_protocol::StandingSnapshot>,
}

#[cfg(test)]
impl Marks {
    /// The caps of a removal that names no standing snapshot.
    pub(crate) fn caps(
        cap: Option<Seq<DeltaAuthor>>,
        elsewhere: ambre_protocol::Elsewhere,
        document_caps: Vec<ambre_protocol::DocumentCap>,
    ) -> Self {
        Self {
            cap,
            document_caps,
            elsewhere,
            standing: Vec::new(),
        }
    }
}

/// Signs one entry of `draft` at `next`, with its marks.
pub(super) fn sign_one(
    draft: &Draft,
    marks: Marks,
    next: LogHead,
    author: Id<User>,
    signing_key: &SigningKey,
) -> Result<MembershipEntry, SerializationError> {
    let mut entry = MembershipEntry {
        document: draft.document,
        position: next.position,
        member: draft.member,
        member_key: draft.member_key,
        member_keys: draft.member_keys,
        wrap: draft.wrap,
        act: draft.act,
        role: draft.role,
        key: draft.key,
        previous: next.previous,
        author,
        cap: marks.cap,
        document_caps: marks.document_caps,
        elsewhere: marks.elsewhere,
        standing: marks.standing,
        signature: FixedBytes::<Signature>::from_array([0; ENTRY_SIGNATURE_LEN]),
    };
    let bytes = entry.signed_bytes()?;
    entry.signature = ambre_crypto::signature::sign_message(signing_key, &bytes);
    Ok(entry)
}

/// The form an entry takes in a request: its encoding, in base64.
///
/// # Errors
///
/// The encoder's error.
pub(crate) fn encode(
    entry: &MembershipEntry,
) -> Result<ambre_core::Encoded<ambre_core::EncodedLogEntry>, SerializationError> {
    entry.encode()
}

/// The entries a members answer carries, up to the first that does not
/// decode. The walk could not pass it anyway.
pub(crate) fn decode(
    texts: &[ambre_core::Encoded<ambre_core::EncodedLogEntry>],
) -> Vec<MembershipEntry> {
    texts
        .iter()
        .map_while(|text| MembershipEntry::decode(text).ok())
        .collect()
}
