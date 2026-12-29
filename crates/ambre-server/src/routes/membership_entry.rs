//! The membership entry a route carries: what the route expects of it, and
//! the checks the relay makes before it stores one (`SRV-104`, `SRV-311`).

use ambre_core::Role;
use ambre_core::id::{Document, Id, Meta, User};

use crate::auth;
use crate::db;
use crate::error::AppError;
use crate::state::AppState;
/// What a route expects of the membership entry its request carries.
pub(crate) struct Expected {
    pub act: ambre_protocol::MembershipAct,
    /// The member the change adds, removes or changes.
    pub member: Id<User>,
    /// The role the entry gives, `None` for a removal.
    pub role: Option<Role>,
    /// The key the entry names, when the route knows it. That is the key an
    /// invite wraps, the key a revoke installs, or none for a role change.
    pub key: Option<Option<ambre_core::FixedBytes<ambre_core::KeyId>>>,
}

/// The keys a member registered, which every entry about that member must
/// name (`SRV-311`): the signing key, and the digest of the others.
struct Registered {
    signing: Option<ambre_core::FixedBytes<ambre_core::PublicKey>>,
    /// The digest of the exchange key and the two post-quantum keys, or
    /// none for an account that registered no post-quantum key yet.
    keys: Option<ambre_core::FixedBytes<ambre_core::MemberKeysDigest>>,
}

impl Registered {
    /// The keys `member` registered, or none for an unknown account.
    async fn of(state: &AppState, member: &Id<User>) -> Result<Self, AppError> {
        let user = db::get_user(&state.db, member).await?;
        Ok(match user {
            Some(user) => {
                let post_quantum = db::post_quantum_keys(&state.db, member).await?;
                // A wrap goes to the X-Wing key whose digest the log signs
                // (`SYNC-369`), as a v1 wrap goes to its exchange key.
                let keys = match (
                    &user.exchange_pubkey,
                    &post_quantum.xwing,
                    &post_quantum.mldsa,
                ) {
                    (Some(exchange), Some(xwing), Some(mldsa)) => {
                        Some(ambre_protocol::member_keys_digest(exchange, xwing, mldsa))
                    }
                    _ => None,
                };
                Self {
                    signing: user.signing_pubkey,
                    // A rotation wraps for the keys the log signs
                    // (`SYNC-198`). An entry under other keys than the
                    // registered ones would leave the member without a copy
                    // at the next rotation, and nobody would see why.
                    keys,
                }
            }
            None => Self {
                signing: None,
                keys: None,
            },
        })
    }
}

/// Decodes `sent` and checks that it records the change `expected` names,
/// under the keys the member registered, signed by the caller. Every
/// membership entry of a request passes these checks (`SRV-104`,
/// `SRV-311`).
fn verified_entry(
    auth: &auth::AuthSession,
    doc_id: Id<Document>,
    sent: &ambre_core::Encoded<ambre_core::EncodedLogEntry>,
    expected: &Expected,
    registered: &Registered,
) -> Result<ambre_protocol::MembershipEntry, AppError> {
    use ed25519_dalek::{Signature, VerifyingKey};
    let entry = ambre_protocol::MembershipEntry::decode(sent)
        .map_err(|e| AppError::BadRequest(format!("entry: {e}")))?;
    let first = entry.act == ambre_protocol::MembershipAct::Create;
    let records = entry.well_formed()
        && entry.document == doc_id
        && entry.author == auth.user_id
        && entry.member == expected.member
        && entry.act == expected.act
        && expected.role.is_none_or(|role| entry.role == role)
        && expected.key.is_none_or(|key| entry.key == key)
        && first == (entry.position == ambre_core::Seq::ZERO)
        && registered
            .signing
            .as_ref()
            .map(ambre_core::FixedBytes::as_slice)
            == Some(entry.member_key.as_slice())
        && registered.keys.as_ref() == Some(&entry.member_keys);
    if !records {
        return Err(AppError::BadRequest(
            "entry: does not record this change".into(),
        ));
    }
    let signed = entry
        .signed_bytes()
        .map_err(|e| AppError::BadRequest(format!("entry: {e}")))?;
    let signature = Signature::from_bytes(entry.signature.as_array());
    VerifyingKey::from_bytes(auth.signing_pubkey.as_array())
        .and_then(|key| key.verify_strict(signed.as_bytes(), &signature))
        .map_err(|_| AppError::InvalidSignature)?;
    Ok(entry)
}

/// Checks the seal a creation carries beside its first entry: the caller
/// seals its own copy as owner (`SRV-434`, `SYNC-376`). The digest of the
/// copy is the clients' to check, as every digest is.
pub(crate) async fn checked_seal(
    state: &AppState,
    auth: &auth::AuthSession,
    doc_id: Id<Document>,
    seal: Option<&ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
) -> Result<db::LogEntry, AppError> {
    let expected = Expected {
        act: ambre_protocol::MembershipAct::Seal,
        member: auth.user_id,
        role: Some(Role::Owner),
        key: None,
    };
    checked_entry(state, auth, doc_id, seal, expected)
        .await?
        .ok_or_else(|| AppError::BadRequest("a creation needs its seal".into()))
}

/// Decodes and checks the signed membership entry a request carries
/// (`SRV-104`). The entry must record the change the route makes, about
/// the member it names and under the two keys that member registered
/// (`SRV-311`). The caller must have signed it with their own key. The
/// relay checks the signature and nothing past it: the digests are the
/// clients' to walk.
pub(crate) async fn checked_entry(
    state: &AppState,
    auth: &auth::AuthSession,
    doc_id: Id<Document>,
    entry: Option<&ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    expected: Expected,
) -> Result<Option<db::LogEntry>, AppError> {
    let Some(sent) = entry else {
        return Ok(None);
    };
    let registered = Registered::of(state, &expected.member).await?;
    let entry = verified_entry(auth, doc_id, sent, &expected, &registered)?;
    Ok(Some(db::LogEntry {
        position: entry.position,
        bytes: sent.clone(),
    }))
}

/// Checks the entry of a removal and the continuations that follow it
/// (`SRV-104`, `SRV-339`). One entry holds at most `DOCUMENT_CAPS_MAX`
/// document caps and `STANDING_SNAPSHOTS_MAX` standing snapshots. A larger
/// removal carries the rest in continuations.
///
/// Each continuation passes the checks of the entry. It is also a revoke of
/// the same member at the same role. It installs no key, sets no own cap,
/// and holds at least one document cap or one standing snapshot. It stands
/// at the place after the entry before it.
///
/// # Errors
///
/// * [`AppError::BadRequest`] for continuations without an entry, or for a
///   continuation that fails a check.
/// * [`AppError::InvalidSignature`] for an entry the caller did not sign.
pub(crate) async fn checked_removal(
    state: &AppState,
    auth: &auth::AuthSession,
    doc_id: Id<Document>,
    entry: Option<&ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    continued: &[ambre_core::Encoded<ambre_core::EncodedLogEntry>],
    expected: Expected,
) -> Result<db::RemovalEntries, AppError> {
    let Some(sent) = entry else {
        if !continued.is_empty() {
            return Err(AppError::BadRequest(
                "continued: a continuation follows the entry of its removal".into(),
            ));
        }
        return Ok(db::RemovalEntries::default());
    };
    let registered = Registered::of(state, &expected.member).await?;
    let removal = verified_entry(auth, doc_id, sent, &expected, &registered)?;
    let follows = Expected {
        act: ambre_protocol::MembershipAct::Revoke,
        member: expected.member,
        role: Some(removal.role),
        key: Some(None),
    };
    let documents = |entry: &ambre_protocol::MembershipEntry| -> Vec<Id<Document>> {
        let caps = entry.document_caps.iter().map(|c| c.document);
        caps.chain(entry.standing.iter().map(|s| s.document))
            .collect()
    };
    let mut capped = documents(&removal);
    let mut place = removal.position;
    let mut entries = Vec::with_capacity(continued.len());
    for text in continued {
        place = place.next();
        let next = verified_entry(auth, doc_id, text, &follows, &registered)?;
        let empty = next.document_caps.is_empty() && next.standing.is_empty();
        if next.position != place || next.cap.is_some() || empty {
            return Err(AppError::BadRequest(
                "continued: not the cap continuation of this removal".into(),
            ));
        }
        capped.extend(documents(&next));
        entries.push(db::LogEntry {
            position: next.position,
            bytes: text.clone(),
        });
    }
    grouped_caps(state, doc_id, &capped).await?;
    Ok(db::RemovalEntries {
        entry: Some(db::LogEntry {
            position: removal.position,
            bytes: sent.clone(),
        }),
        continued: entries,
        ..db::RemovalEntries::default()
    })
}

/// The entries a removal from a space carries for one channel of that space,
/// as the body of the request names them (`SRV-491`).
#[derive(serde::Deserialize)]
pub struct ChannelRemovalRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub meta_id: Id<Meta>,
    pub entry: ambre_core::Encoded<ambre_core::EncodedLogEntry>,
    #[serde(default)]
    pub continued: Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

/// Checks the entries a removal of `member` from a space carries for its
/// channels, each as [`checked_removal`] does (`SRV-491`). They install no
/// key: each channel owes its rotation. A caller who removes somebody else
/// must own each channel they sign for.
///
/// # Errors
///
/// * [`AppError::BadRequest`] past [`ambre_protocol::SPACE_REMOVALS_MAX`]
///   channels, or for an entry that fails a check.
/// * [`AppError::Forbidden`] for a channel the caller may not sign for.
pub(crate) async fn with_channel_removals(
    state: &AppState,
    auth: &auth::AuthSession,
    member: Id<User>,
    space: db::RemovalEntries,
    channels: &[ChannelRemovalRequest],
) -> Result<db::RemovalEntries, AppError> {
    let sent = ambre_core::Count::<ambre_core::SpaceRemovals>::of(channels.len());
    if sent > ambre_protocol::SPACE_REMOVALS_MAX {
        return Err(AppError::BadRequest(
            "channels: too many for one removal".into(),
        ));
    }
    let mut checked = Vec::with_capacity(channels.len());
    for channel in channels {
        let meta = channel.meta_id.document_id();
        if member != auth.user_id
            // A channel in the trash loses the member too (`SRV-503`).
            && db::standing_role(&state.db, &meta, &auth.user_id).await? != Some(Role::Owner)
        {
            return Err(AppError::Forbidden);
        }
        let expected = Expected {
            act: ambre_protocol::MembershipAct::Revoke,
            member,
            role: None,
            key: Some(None),
        };
        let text = Some(&channel.entry);
        let entries =
            checked_removal(state, auth, meta, text, &channel.continued, expected).await?;
        checked.extend(entries.entry.map(|entry| db::ChannelRemoval {
            meta: channel.meta_id,
            entry,
            continued: entries.continued,
        }));
    }
    // A member who signs their own departure of the space signs every one of
    // its channels. A log that predates the entries signs none.
    let signed = if member == auth.user_id && space.entry.is_some() {
        db::SignedChannels::Every
    } else {
        db::SignedChannels::Named
    };
    Ok(db::RemovalEntries {
        channels: checked,
        signed,
        ..space
    })
}

/// Refuses a removal on the log of a channel's `meta` whose caps or standing
/// snapshots name a document that the channel does not group (`SRV-358`). A census reads such
/// a cap as proof that the document stood in the channel, so no erasure
/// covers it (`SYNC-329`). A cap the relay never checked would let one member
/// block every later removal. The log of any other document keeps its caps
/// unchecked: no census reads them.
///
/// # Errors
///
/// [`AppError::BadRequest`] for a cap outside the channel.
async fn grouped_caps(
    state: &AppState,
    doc_id: Id<Document>,
    capped: &[Id<Document>],
) -> Result<(), AppError> {
    if capped.is_empty() {
        return Ok(());
    }
    let Some(channel) = db::channel_of_document(&state.db, &doc_id).await? else {
        return Ok(());
    };
    let grouped = db::list_channel_documents(&state.db, &channel).await?;
    let is_meta = grouped
        .iter()
        .any(|d| d.document_id == doc_id && d.kind == ambre_core::ChannelDocumentKind::Meta);
    let all_grouped = capped
        .iter()
        .all(|document| grouped.iter().any(|d| d.document_id == *document));
    if is_meta && !all_grouped {
        return Err(AppError::BadRequest(
            "entry: a cap names no document of the channel".into(),
        ));
    }
    Ok(())
}
