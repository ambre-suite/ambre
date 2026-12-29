// ambre-sync/src/sharing/directory.rs
use super::*;

// ============================================================================
// Pure transforms for the document-sharing flow (invite + revoke key rotation).
//
// These hold the crypto-glue logic -- hex/base64 decoding, X25519 ECDH key
// wrapping, and server-response mapping -- with NO IO. The surrounding handlers
// in `lib.rs` only do `fetch` (wasm-only) plus queue plumbing. Pulling the
// decisions out here makes them unit-testable natively (`cargo test`), without
// a browser or a live server. ECDH primitive correctness itself is covered by
// `ambre-crypto` (`wrap_unwrap_roundtrip`); here we test the GLUE: peer-key
// selection, the `nonce || ciphertext` wire format, and best-effort rotation.
// ============================================================================

/// A copy of version 2 of `doc_key` for the test account of `peer_pub`. The
/// test account of the exchange key `my_xk` wraps it, with the anchor sealed
/// beside the key (`SYNC-104`). Both accounts take the signing key and the
/// X-Wing key of [`test_signing`] and [`test_post_quantum`].
///
/// `document` is the document whose rows carry the copy: the `meta` of a
/// channel, or the document itself (`SRV-272`). The wrap binds it, so the
/// relay cannot serve the copy as one of another document (audit `P59`).
#[cfg(test)]
pub(crate) fn wrap_anchored_b64(
    my_xk: &StaticSecret,
    peer_pub: &FixedBytes<ambre_core::ExchangePublicKey>,
    document: Id<Document>,
    doc_key: &DocumentKey,
    anchor: Option<FixedBytes<EntryDigest>>,
) -> Result<ambre_core::Encoded<ambre_core::WrappedDocKey>, ambre_crypto::CryptoError> {
    let wrapper = test_signing(&own_exchange_key(my_xk));
    let (_, xwing, _) = test_post_quantum(peer_pub);
    ambre_crypto::kem_wrap::KemWrapper::new(wrapper).wrap(
        &test_signing(peer_pub),
        &xwing,
        document,
        doc_key,
        anchor.as_ref(),
    )
}

/// The keys this client opens its own copy of a document key with. A wrap
/// of version 1 meets the exchange key. A wrap of version 2 encapsulates to
/// the X-Wing key, and binds the signing key (`SYNC-345`).
#[derive(Clone)]
pub(crate) struct OwnKeys {
    exchange: StaticSecret,
    post_quantum: Option<PostQuantumOwn>,
}

/// The half of [`OwnKeys`] a wrap of version 2 needs.
#[derive(Clone)]
struct PostQuantumOwn {
    xwing: std::rc::Rc<ambre_crypto::XWingKey>,
    xwing_pub: FixedBytes<ambre_core::XWingPublicKey>,
    signing: FixedBytes<ambre_core::PublicKey>,
}

impl OwnKeys {
    /// The keys of a session: its exchange key, its X-Wing key and its
    /// signing key, all derived from the Master Seed.
    pub(crate) fn of(
        exchange: StaticSecret,
        xwing: std::rc::Rc<ambre_crypto::XWingKey>,
        signing: FixedBytes<ambre_core::PublicKey>,
    ) -> Self {
        let xwing_pub = xwing.public_key();
        Self {
            exchange,
            post_quantum: Some(PostQuantumOwn {
                xwing,
                xwing_pub,
                signing,
            }),
        }
    }

    /// The keys of a test that opens copies of version 1 alone.
    #[cfg(test)]
    pub(crate) fn classical(exchange: StaticSecret) -> Self {
        Self::with(exchange, None)
    }

    /// The keys a test derives for the exchange key `exchange`, its signing
    /// key included (`test_signing`).
    #[cfg(test)]
    pub(crate) fn test(exchange: &StaticSecret) -> Self {
        Self::for_test(exchange.clone(), test_signing(&own_exchange_key(exchange)))
    }

    /// The keys of a test member of the exchange key `exchange` and the
    /// signing key `signing`, with the X-Wing key of [`test_post_quantum`].
    #[cfg(test)]
    pub(crate) fn for_test(
        exchange: StaticSecret,
        signing: FixedBytes<ambre_core::PublicKey>,
    ) -> Self {
        let (xwing, _, _) = test_post_quantum(&own_exchange_key(&exchange));
        Self::of(exchange, xwing, signing)
    }

    /// `exchange`, with the X-Wing key and the signing key of the session
    /// when it holds them.
    pub(crate) fn with(
        exchange: StaticSecret,
        post_quantum: Option<(
            std::rc::Rc<ambre_crypto::XWingKey>,
            FixedBytes<ambre_core::PublicKey>,
        )>,
    ) -> Self {
        match post_quantum {
            Some((xwing, signing)) => Self::of(exchange, xwing, signing),
            None => Self {
                exchange,
                post_quantum: None,
            },
        }
    }

    /// The exchange key, which a wrap of version 1 meets.
    pub(crate) fn exchange(&self) -> &StaticSecret {
        &self.exchange
    }

    /// Opens `wrapped`, a copy of `document`'s key for this client. The wrap
    /// binds the signing key of its wrapper, `wrapper_signing`. A copy of any
    /// version but 2 is refused (`SYNC-347`).
    pub(crate) fn open(
        &self,
        document: Id<Document>,
        wrapped: &ambre_core::Encoded<ambre_core::WrappedDocKey>,
        wrapper_signing: Option<&FixedBytes<ambre_core::PublicKey>>,
    ) -> Result<(DocumentKey, Option<FixedBytes<EntryDigest>>), SyncError> {
        let own = self.post_quantum.as_ref().ok_or(SyncError::Crypto(
            ambre_crypto::CryptoError::UnversionedWrap,
        ))?;
        // A row that names no wrapper is a copy this client wrapped itself.
        let wrapper_signing = wrapper_signing.unwrap_or(&own.signing);
        let ends = ambre_crypto::kem_wrap::WrapEnds {
            wrapper: wrapper_signing,
            recipient: &own.signing,
            recipient_xwing: &own.xwing_pub,
        };
        Ok(ambre_crypto::kem_wrap::open_kem_wrap(
            &own.xwing, ends, document, wrapped,
        )?)
    }
}

impl OwnKeys {
    /// This client as the recipient of a copy of version 2: its signing key
    /// and its X-Wing key. `None` for a session without its X-Wing key.
    pub(crate) fn recipient(&self) -> Option<Recipient> {
        self.post_quantum.as_ref().map(|own| Recipient {
            signing: own.signing,
            xwing: own.xwing_pub,
        })
    }
}

/// The member a copy of version 2 goes to. It holds the signing key the log
/// binds to them, and the X-Wing key whose digest the log signs (`SYNC-369`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Recipient {
    pub(crate) signing: FixedBytes<ambre_core::PublicKey>,
    pub(crate) xwing: FixedBytes<ambre_core::XWingPublicKey>,
}

/// Wraps `doc_key` of `document` for `recipient` at version 2, through the
/// batch `wrapper` (`SYNC-345`, `SYNC-346`). The anchor of the membership log
/// is sealed beside the key (`SYNC-104`).
///
/// # Errors
///
/// The wrap's error: an X-Wing key that is no valid key, or the AEAD.
pub(crate) fn wrap_for(
    wrapper: &mut ambre_crypto::kem_wrap::KemWrapper,
    recipient: &Recipient,
    document: Id<Document>,
    doc_key: &DocumentKey,
    anchor: Option<FixedBytes<EntryDigest>>,
) -> Result<ambre_core::Encoded<ambre_core::WrappedDocKey>, SyncError> {
    Ok(wrapper.wrap(
        &recipient.signing,
        &recipient.xwing,
        document,
        doc_key,
        anchor.as_ref(),
    )?)
}

/// The member of a served row as a recipient of version 2, once the log
/// vouches for its keys. The log binds the row's signing key to the member.
/// The row's X-Wing key hashes, with its exchange and ML-DSA-65 keys, to the
/// digest the log signs for a member it keeps (`SYNC-369`). `None` for any
/// other row: a member the log removed, or keys the relay alone serves.
pub(crate) fn vouched_recipient(log: &Log, row: &http::DocumentMemberEntry) -> Option<Recipient> {
    let signing = *row.signing_pub_key.key()?;
    let digest = http::served_member_keys(
        &row.exchange_pub_key,
        &row.xwing_pub_key,
        &row.mldsa_pub_key,
    )?;
    let xwing = *row.xwing_pub_key.key()?;
    let present = log.present_keys_digest(row.user_id) == Some(digest);
    (log.member_of(&signing) == Some(row.user_id) && present)
        .then_some(Recipient { signing, xwing })
}

/// One served row, as [`unwrap_own`] reads it: the member's exchange key,
/// its copy, and the exchange key and the signing key of its wrapper.
pub(crate) type ServedCopy<'a> = (
    &'a FixedBytes<ambre_core::ExchangePublicKey>,
    &'a ambre_core::Encoded<ambre_core::WrappedDocKey>,
    Option<&'a FixedBytes<ambre_core::ExchangePublicKey>>,
    Option<&'a FixedBytes<ambre_core::PublicKey>>,
);

/// Unwraps our own copy of the key among `rows`, and the log anchor sealed
/// with it.
///
/// Our row is the one carrying our exchange key. The copy opens with our
/// X-Wing key, and binds the signing key of its wrapper (`SYNC-345`). A row
/// with no wrapper recorded is a copy we wrapped ourselves. The copy must be
/// a wrap of version 2 (`SYNC-347`) for `document`, the document whose rows
/// these are (audit `P59`).
pub(crate) fn unwrap_own<'a>(
    own: &OwnKeys,
    document: Id<Document>,
    rows: impl IntoIterator<Item = ServedCopy<'a>>,
) -> Result<(DocumentKey, Option<FixedBytes<EntryDigest>>), SyncError> {
    let ours = own_exchange_key(&own.exchange);
    let (_, enc, _, wrapper_signing) = rows
        .into_iter()
        .find(|(row, _, _, _)| **row == ours)
        .ok_or(SyncError::OwnRowMissing)?;
    own.open(document, enc, wrapper_signing)
}

/// The X25519 public key of `secret`: this user's own exchange key.
pub(crate) fn own_exchange_key(secret: &StaticSecret) -> FixedBytes<ambre_core::ExchangePublicKey> {
    FixedBytes::from_array(x25519_dalek::PublicKey::from(secret).to_bytes())
}

/// The digest of the exchange key and of the two post-quantum keys
/// `master_seed` derives, which an entry about this user signs (`SYNC-369`).
pub(crate) fn own_member_keys(
    master_seed: &ambre_crypto::MasterSeed,
    exchange_key: &StaticSecret,
) -> FixedBytes<ambre_core::MemberKeysDigest> {
    ambre_protocol::member_keys_digest(
        &own_exchange_key(exchange_key),
        &master_seed.derive_xwing_key().public_key(),
        &master_seed.derive_mldsa_key().public_key(),
    )
}

/// The post-quantum keys a test derives for the account of the exchange key
/// `exchange`: those of the Master Seed whose bytes are `exchange`. Each
/// account then holds real keys a wrap of version 2 encapsulates to, and a
/// test finds them again from its exchange key alone.
#[cfg(test)]
pub(crate) fn test_post_quantum(
    exchange: &FixedBytes<ambre_core::ExchangePublicKey>,
) -> (
    std::rc::Rc<ambre_crypto::XWingKey>,
    FixedBytes<ambre_core::XWingPublicKey>,
    FixedBytes<ambre_core::MlDsaPublicKey>,
) {
    type Derived = (
        std::rc::Rc<ambre_crypto::XWingKey>,
        FixedBytes<ambre_core::XWingPublicKey>,
        FixedBytes<ambre_core::MlDsaPublicKey>,
    );
    thread_local! {
        static DERIVED: std::cell::RefCell<std::collections::HashMap<[u8; 32], Derived>> =
            std::cell::RefCell::default();
    }
    DERIVED.with(|derived| {
        derived
            .borrow_mut()
            .entry(*exchange.as_array())
            .or_insert_with(|| {
                let seed = ambre_crypto::MasterSeed::from_array(*exchange.as_array());
                let xwing = std::rc::Rc::new(seed.derive_xwing_key());
                let xwing_pub = xwing.public_key();
                (xwing, xwing_pub, seed.derive_mldsa_key().public_key())
            })
            .clone()
    })
}

/// The signing key a test derives for the account of the exchange key
/// `exchange`, from the same Master Seed as [`test_post_quantum`].
#[cfg(test)]
pub(crate) fn test_signing(
    exchange: &FixedBytes<ambre_core::ExchangePublicKey>,
) -> FixedBytes<ambre_core::PublicKey> {
    let seed = ambre_crypto::MasterSeed::from_array(*exchange.as_array());
    FixedBytes::from_array(seed.derive_signing_key().verifying_key().to_bytes())
}

/// The digest a test names for the account of the exchange key `exchange`,
/// over the keys of [`test_post_quantum`] (`SYNC-369`).
#[cfg(test)]
pub(crate) fn test_member_keys(
    exchange: &FixedBytes<ambre_core::ExchangePublicKey>,
) -> FixedBytes<ambre_core::MemberKeysDigest> {
    let (_, xwing, mldsa) = test_post_quantum(exchange);
    ambre_protocol::member_keys_digest(exchange, &xwing, &mldsa)
}

/// The X-Wing key of [`test_post_quantum`] for the exchange key that
/// serializes to `exchange`, in hexadecimal, as a test relay serves it. An
/// exchange key that does not parse gets a key of its first byte.
#[cfg(test)]
pub(crate) fn xwing_hex(exchange: &impl serde::Serialize) -> String {
    match parsed_exchange(exchange) {
        Some(key) => hex::encode(test_post_quantum(&key).1.as_slice()),
        None => first_hex_byte(exchange).repeat(1216),
    }
}

/// The ML-DSA-65 key of [`test_post_quantum`] for the exchange key that
/// serializes to `exchange`, in hexadecimal.
#[cfg(test)]
pub(crate) fn mldsa_hex(exchange: &impl serde::Serialize) -> String {
    match parsed_exchange(exchange) {
        Some(key) => hex::encode(test_post_quantum(&key).2.as_slice()),
        None => first_hex_byte(exchange).repeat(1952),
    }
}

/// The exchange key `exchange` serializes to, when it is one.
#[cfg(test)]
fn parsed_exchange(
    exchange: &impl serde::Serialize,
) -> Option<FixedBytes<ambre_core::ExchangePublicKey>> {
    serde_json::from_value(serde_json::to_value(exchange).ok()?).ok()
}

/// The first byte of the hexadecimal `exchange` serializes to.
#[cfg(test)]
fn first_hex_byte(exchange: &impl serde::Serialize) -> String {
    let text = serde_json::to_value(exchange).expect("a key serializes");
    text.as_str().expect("a key serializes as text")[..2].to_owned()
}

/// The user who signs the entries a change appends (`SYNC-132`).
pub(crate) struct Author {
    pub user_id: Id<User>,
    pub signing_key: SigningKey,
    /// The digest of the author's own keys, which an entry about the author
    /// signs (`SYNC-369`).
    pub member_keys: FixedBytes<ambre_core::MemberKeysDigest>,
}

impl Author {
    /// The public half of the author's signing key.
    pub(crate) fn public(&self) -> FixedBytes<ambre_core::PublicKey> {
        FixedBytes::from_array(self.signing_key.verifying_key().to_bytes())
    }
}

/// The log a members answer serves, walked from the anchor sealed with our
/// own copy of the key (`SYNC-104`). The anchor is `None` when our row does
/// not unwrap or carries none.
pub(crate) fn served_log(
    document_id: Id<Document>,
    own: &OwnKeys,
    resp: &http::DocumentMembersResponse,
) -> (Log, Option<FixedBytes<EntryDigest>>) {
    served_log_under(document_id, own, resp, &LogRule::document())
}

/// [`served_log`], under the rule of the document's log (`SYNC-106`).
pub(crate) fn served_log_under(
    document_id: Id<Document>,
    own: &OwnKeys,
    resp: &http::DocumentMembersResponse,
    rule: &LogRule,
) -> (Log, Option<FixedBytes<EntryDigest>>) {
    // A row whose exchange key does not parse is no row of ours to unwrap.
    let rows = resp.members.iter().filter_map(|m| {
        Some((
            m.exchange_pub_key.key()?,
            &m.doc_key_enc,
            m.wrapper_exchange_pub_key.key(),
            m.wrapper_signing_pub_key.key(),
        ))
    });
    let anchor = unwrap_own(own, document_id, rows)
        .ok()
        .and_then(|(_, anchor)| anchor);
    (
        walk_served_under(document_id, anchor, &resp.log, rule),
        anchor,
    )
}

/// Walks the entries a members answer serves from `anchor`, under the rule
/// of the document's log (`SYNC-106`). A public channel's `meta` admits a
/// self-join and heeds its space; any other log does neither.
pub(crate) fn walk_served_under(
    document_id: Id<Document>,
    anchor: Option<FixedBytes<EntryDigest>>,
    texts: &[ambre_core::Encoded<ambre_core::EncodedLogEntry>],
    rule: &LogRule,
) -> Log {
    let entries = membership_log::decode(texts);
    Log::walk_under(document_id, anchor, &entries, rule)
}

/// Walks the log a members answer serves before a key from that answer may
/// become current: a fetched rotation and an open (audit `W200`).
///
/// A log the session holds `held` for walks from that footing, through its
/// head, and the served wrap must seal the same anchor. Any other log walks
/// from `anchor`, the anchor the served wrap seals, as a first open does.
/// Returns the walked log, and the footing at its head when one was held.
///
/// # Errors
///
/// [`SyncError::LogDiverged`] in three cases. `held` is a footing of another
/// log. The valid walk does not pass through its head. The served wrap seals
/// another anchor. The relay rooted another log, or cut this one before an
/// entry this client walked, such as a revoke.
pub(crate) fn walk_from_footing(
    held: Option<Footing>,
    log_document: Id<Document>,
    anchor: Option<FixedBytes<EntryDigest>>,
    texts: &[ambre_core::Encoded<ambre_core::EncodedLogEntry>],
    rule: &LogRule,
) -> Result<(Log, Option<Footing>), SyncError> {
    let Some(held) = held else {
        return Ok((walk_served_under(log_document, anchor, texts, rule), None));
    };
    if held.document() != log_document {
        return Err(SyncError::LogDiverged);
    }
    let walked = held.walk(texts, rule)?;
    if anchor != Some(walked.anchor()) {
        return Err(SyncError::LogDiverged);
    }
    let footing = walked.footing();
    Ok((walked.into_log(), Some(footing)))
}

/// The entry `draft` makes after `log`, signed by `author`, in request form.
/// `None` for a document whose log is empty: it predates the log, and no
/// entry of it could link to a first one. The log stands on the footing of
/// an open, so the entry follows no log the relay rooted (audit `P26`).
pub(super) fn entry_after(
    log: &AnchoredLog,
    draft: Draft,
    author: &Author,
) -> Result<Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>, SyncError> {
    entry_at(log.log().next(), draft, author)
}

/// The entry `draft` makes at `next`, signed by `author`, in request form.
/// `None` at the empty head, as [`entry_after`] states.
pub(super) fn entry_at(
    next: LogHead,
    draft: Draft,
    author: &Author,
) -> Result<Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>, SyncError> {
    entry_at_capped(next, draft, None, author)
}

/// [`entry_at`], with the cap a revoke names (`SYNC-300`).
fn entry_at_capped(
    next: LogHead,
    draft: Draft,
    cap: Option<Seq<DeltaAuthor>>,
    author: &Author,
) -> Result<Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>, SyncError> {
    Ok(entry_at_channel_capped(
        next,
        draft,
        Marks {
            cap,
            ..Marks::default()
        },
        author,
    )?
    .entry)
}

/// The entries a removal posts, in request form: the removal itself, then
/// the continuations that carry the caps one entry cannot (`SYNC-319`).
#[derive(Default)]
pub(crate) struct RemovalEntries {
    pub entry: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    pub continued: Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

/// [`entry_at_capped`], with the cap of the member in each other document of
/// the channel (`SYNC-311`). It names the snapshots of the member that stand
/// (`SYNC-401`). What one entry cannot hold takes
/// continuations after it (`SYNC-319`).
pub(super) fn entry_at_channel_capped(
    next: LogHead,
    draft: Draft,
    marks: Marks,
    author: &Author,
) -> Result<RemovalEntries, SyncError> {
    if next.is_empty() {
        return Ok(RemovalEntries::default());
    }
    let entries = membership_log::sign_channel_capped(
        draft,
        marks,
        next,
        author.user_id,
        &author.signing_key,
    )?;
    let mut encoded = entries
        .iter()
        .map(membership_log::encode)
        .collect::<Result<Vec<_>, _>>()?
        .into_iter();
    Ok(RemovalEntries {
        entry: encoded.next(),
        continued: encoded.collect(),
    })
}

/// What a creation posts: the creator's copy of a new document's key, and
/// the first two entries of its log in request form.
pub(crate) struct Creation {
    /// The creator's own copy, which seals the digest of `entry` as the
    /// anchor (`SYNC-104`).
    pub(crate) doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// The creation, the first entry (`SYNC-132`).
    pub(crate) entry: ambre_core::Encoded<ambre_core::EncodedLogEntry>,
    /// The seal, the second entry: it commits to the digest of the copy
    /// (`SYNC-376`).
    pub(crate) seal: ambre_core::Encoded<ambre_core::EncodedLogEntry>,
}

/// The creation of `document_id` under `doc_key` by `author`. The creator
/// signs the first entry, and its own copy seals that entry's digest as the
/// anchor (`SYNC-104`). The copy cannot then appear in the entry it seals, so
/// a second entry, the seal, commits to its digest (`SYNC-376`).
pub(crate) fn creation(
    document_id: Id<Document>,
    doc_key: &DocumentKey,
    own: &OwnKeys,
    author: &Author,
) -> Result<Creation, SyncError> {
    let recipient = own.recipient().ok_or(SyncError::NoPostQuantumKeys)?;
    let draft = |act, wrap| Draft {
        document: document_id,
        member: author.user_id,
        member_key: author.public(),
        member_keys: author.member_keys,
        wrap,
        act,
        role: Role::Owner,
        key: Some(doc_key.id()),
    };
    let entry = membership_log::sign(
        draft(MembershipAct::Create, None),
        LogHead::EMPTY,
        author.user_id,
        &author.signing_key,
    )?;
    let anchor = membership_log::digest(&entry).ok_or(SyncError::NoDigest)?;
    // The creator's own copy, at version 2 (`SYNC-345`).
    let mut wrapper = ambre_crypto::kem_wrap::KemWrapper::new(author.public());
    let doc_key_enc = wrap_for(&mut wrapper, &recipient, document_id, doc_key, Some(anchor))?;
    let wrap = ambre_crypto::kem_wrap::wrap_digest(&doc_key_enc);
    let after = LogHead {
        position: ambre_protocol::place_after(1),
        previous: Some(anchor),
    };
    let seal = membership_log::sign(
        draft(MembershipAct::Seal, Some(wrap)),
        after,
        author.user_id,
        &author.signing_key,
    )?;
    Ok(Creation {
        doc_key_enc,
        entry: membership_log::encode(&entry)?,
        seal: membership_log::encode(&seal)?,
    })
}

/// Builds the `POST /documents/{id}/share` body: wraps `doc_key` of
/// `document` at version 2 for `recipient`, the invitee, under the signing key
/// `wrapper` of the inviter (`SYNC-345`). The wrap seals the log `anchor`
/// beside the key (`SYNC-104`). `sign` signs the entry the body carries,
/// given the digest of the copy (`SYNC-371`).
#[expect(
    clippy::too_many_arguments,
    reason = "each part of the share is its own typed value, and none groups"
)]
pub(crate) fn build_invite_request(
    wrapper: FixedBytes<ambre_core::PublicKey>,
    recipient: &Recipient,
    document: Id<Document>,
    invitee: InviteeName,
    doc_key: &DocumentKey,
    role: Role,
    anchor: Option<FixedBytes<EntryDigest>>,
    sign: impl FnOnce(
        FixedBytes<ambre_core::WrapDigest>,
    )
        -> Result<Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>, SyncError>,
) -> Result<http::InviteRequest, SyncError> {
    let (invitee_email, invitee_id) = match invitee {
        InviteeName::Email(email) => (Some(email), None),
        InviteeName::Id(id) => (None, Some(id)),
    };
    let mut kem = ambre_crypto::kem_wrap::KemWrapper::new(wrapper);
    let doc_key_enc = wrap_for(&mut kem, recipient, document, doc_key, anchor)?;
    // The entry commits to the copy it carries (`SYNC-371`).
    let entry = sign(ambre_crypto::kem_wrap::wrap_digest(&doc_key_enc))?;
    Ok(http::InviteRequest {
        invitee_email,
        invitee_id,
        role,
        doc_key_enc,
        // The relay refuses the copy if a rotation replaced this key
        // between the read and the post (`SYNC-143`).
        key_id: doc_key.id(),
        entry,
    })
}

/// Re-wraps `new_doc_key` of `document` for every remaining member after a
/// revoke (the rotate payload), with the anchor of `anchored` sealed beside
/// it (`SYNC-104`). `document` is the document whose rows the copies land
/// on, which each wrap binds (audit `P59`).
///
/// A copy goes to the X-Wing key a row serves under two conditions. The log
/// of `anchored` binds the row's signing key to its member. It also signs
/// the digest of its keys for a member it keeps (`SYNC-198`, `SYNC-369`). So a
/// row the relay adds, or a key it swaps, receives no copy, this client's
/// own row included. That log stands
/// on the footing of an open, so the relay roots none of it (audit `P26`).
///
/// A member whose served key is malformed, unsigned, or refused by the wrap
/// cannot be re-wrapped for. The rotation goes on for the others, and that member is
/// returned in the second list so the caller reports it (`SYNC-043`).
/// Nothing is skipped in silence, and nothing is encrypted to a key that did
/// not parse.
pub(crate) fn rotate_entries_for(
    wrapper: &mut ambre_crypto::kem_wrap::KemWrapper,
    document: Id<Document>,
    new_doc_key: &DocumentKey,
    anchored: &AnchoredLog,
    members: &[http::DocumentMemberEntry],
) -> (
    Vec<http::RotateKeyEntry>,
    Vec<ambre_core::Validated<ambre_core::DisplayName>>,
) {
    let anchor = Some(anchored.anchor());
    let log = anchored.log();
    let mut unwrapped = Vec::new();
    let entries = members
        .iter()
        .filter_map(|m| {
            // The keys served on the row, kept only when the log signs them
            // for that member (`SYNC-198`, `SYNC-369`).
            let wrapped = vouched_recipient(log, m).ok_or(()).and_then(|recipient| {
                wrap_for(wrapper, &recipient, document, new_doc_key, anchor).map_err(|_| ())
            });
            match wrapped {
                Ok(doc_key_enc) => Some(http::RotateKeyEntry {
                    user_id: m.user_id,
                    doc_key_enc,
                }),
                Err(()) => {
                    unwrapped.push(m.display_name.clone());
                    None
                }
            }
        })
        .collect();
    (entries, unwrapped)
}

/// Builds the presence directory (Ed25519 signing key -> canonical `Id<User>`)
/// from any members response, given each entry's `(user_id, signing_pub_key)`
/// (`ambre-spec-membership.md`). Both the open path and the member-list path
/// feed it, hence the pair input rather than one of the two entry structs.
/// The identifier parsed when the response was read. A row whose signing key
/// did not parse is skipped, never given a guessed identity (`SYNC-015`). The
/// count of skipped rows is logged, and none of the keys.
pub(crate) fn presence_directory<'a>(
    entries: impl IntoIterator<Item = (Id<User>, Option<&'a FixedBytes<ambre_core::PublicKey>>)>,
) -> Vec<(FixedBytes<ambre_core::PublicKey>, Id<User>)> {
    let mut skipped = 0usize;
    let directory = entries
        .into_iter()
        .filter_map(|(user_id, signing_pub_key)| {
            let key = signing_pub_key.copied();
            if key.is_none() {
                skipped = skipped.saturating_add(1);
            }
            key.map(|key| (key, user_id))
        })
        .collect();
    if skipped > 0 {
        crate::log::warning!(
            "[Sync] presence directory skipped {skipped} rows whose signing key did not parse"
        );
    }
    directory
}

/// [`presence_directory`], keeping only the rows whose key `log` binds to
/// their member (`SYNC-215`). The relay cannot credit one member's delta or
/// cursor to another by serving that member's row with a foreign key.
pub(crate) fn presence_directory_under<'a>(
    log: &Log,
    entries: impl IntoIterator<Item = (Id<User>, Option<&'a FixedBytes<ambre_core::PublicKey>>)>,
) -> Vec<(FixedBytes<ambre_core::PublicKey>, Id<User>)> {
    let directory = presence_directory(entries);
    let held = directory.len();
    let bound: Vec<_> = directory
        .into_iter()
        .filter(|(key, member)| log.binds(key, *member))
        .collect();
    if bound.len() < held {
        crate::log::warning!(
            "[Sync] presence directory dropped {} rows whose key the log binds to no such member",
            held.saturating_sub(bound.len())
        );
    }
    bound
}

/// Picks this client's own role out of a members response, given `(user_id,
/// role)` pairs and our canonical `Id<User>` (architecture).
///
/// Every failure path -- no session id, no row for us, a role that is not a
/// document one -- yields `Role::Viewer`. That is the safe direction for a UX
/// gate. It hides affordances we may in fact have, whereas guessing `Owner`
/// would offer edits the server then rejects. An unknown role word never gets
/// here: it refused the answer when it was read (`SRV-180`).
pub(crate) fn own_role(
    entries: impl IntoIterator<Item = (Id<User>, Role)>,
    my_user_id: Option<Id<User>>,
) -> Role {
    let Some(me) = my_user_id else {
        return Role::Viewer;
    };
    entries
        .into_iter()
        .find(|(user_id, _)| *user_id == me)
        .map(|(_, role)| role)
        .filter(|role| role.is_valid_for_document())
        .unwrap_or(Role::Viewer)
}

/// Maps server member entries into bus `MemberInfo` (plaintext name/email,
/// typed role). Each identifier and each role was parsed when the response was
/// read, so a malformed one refused the whole answer there. An invented id
/// would name a person nothing can act on (`SYNC-038`).
///
/// Each row carries what `log` says of it. A verified row shows the role of
/// its latest valid entry, whatever the relay's row says (`SYNC-110`).
pub(crate) fn map_members(entries: Vec<http::DocumentMemberEntry>, log: &Log) -> Vec<MemberInfo> {
    entries
        .into_iter()
        .map(|m| {
            let (standing, logged) = log.standing(m.user_id);
            MemberInfo {
                user_id: m.user_id,
                display_name: m.display_name,
                email: m.email,
                role: logged.unwrap_or(m.role),
                standing,
                consent: m.consent,
                avatar: m.avatar,
            }
        })
        .collect()
}

// ============================================================================
// Transport boundary + orchestration tasks.
//
// The three sharing handlers in `lib.rs` used to inline their `fetch` calls and
// their queue plumbing inside a `spawn_local`. That made the orchestration --
// which call fires when, which error maps to which event -- reachable only from
// a real browser. Abstracting the HTTP surface behind `ShareHttp` lets the tasks
// below run on `tokio` in native tests against a `FakeHttp`. Every error branch
// is asserted without a browser or a live server. Production wires the real
// `GlooHttp` (fetch + Bearer/refresh via `AuthContext`); the handlers keep only
// their synchronous preconditions and the `spawn_local`.
// ============================================================================

/// The HTTP operations the sharing tasks need, abstracted over the transport.
/// Authentication (Bearer token + refresh-on-401) is the implementation's
/// concern, not the task's -- the real impl carries an `AuthContext`.
pub(crate) trait ShareHttp {
    async fn get_json<T: DeserializeOwned>(
        &self,
        url: &crate::http::Url<http::Route>,
    ) -> Result<T, http::HttpError>;
    async fn post_json<B: Serialize, R: DeserializeOwned>(
        &self,
        url: &crate::http::Url<http::Route>,
        body: &B,
    ) -> Result<R, http::HttpError>;
    async fn delete<B: Serialize>(
        &self,
        url: &crate::http::Url<http::Route>,
        body: &B,
    ) -> Result<(), http::HttpError>;
    async fn patch<B: Serialize>(
        &self,
        url: &crate::http::Url<http::Route>,
        body: &B,
    ) -> Result<(), http::HttpError>;
}

/// Production transport: authenticated `gloo_net` fetch (wasm at runtime, but it
/// compiles natively too). Thin pass-through to the `http` helpers.
pub(crate) struct GlooHttp {
    pub auth: http::AuthContext,
}

impl ShareHttp for GlooHttp {
    async fn get_json<T: DeserializeOwned>(
        &self,
        url: &crate::http::Url<http::Route>,
    ) -> Result<T, http::HttpError> {
        http::get_json_auth::<T>(url, self.auth.clone()).await
    }
    async fn post_json<B: Serialize, R: DeserializeOwned>(
        &self,
        url: &crate::http::Url<http::Route>,
        body: &B,
    ) -> Result<R, http::HttpError> {
        http::post_json_auth::<B, R>(url, body, self.auth.clone()).await
    }
    async fn delete<B: Serialize>(
        &self,
        url: &crate::http::Url<http::Route>,
        body: &B,
    ) -> Result<(), http::HttpError> {
        http::delete_json_auth(url, body, self.auth.clone()).await
    }
    async fn patch<B: Serialize>(
        &self,
        url: &crate::http::Url<http::Route>,
        body: &B,
    ) -> Result<(), http::HttpError> {
        http::patch_json_auth(url, body, self.auth.clone()).await
    }
}

/// Sends a `LogicEvent::ApiError`, the error path of the sharing tasks. It
/// names the request `id`, so the view that asked shows it (`SYNC-417`).
pub(super) fn api_error(
    logic_tx: &LogicSink,
    id: Seq<Request>,
    request: ApiRequest,
    failure: ApiFailure,
) {
    let _ = logic_tx.send(LogicEvent::ApiError {
        id: Some(id),
        request,
        failure,
    });
}

/// Tells the Sync loop the footing a write left, so the next write stands
/// on the head this client signed (audit `P27`).
pub(super) fn advanced(
    event_tx: &ambre_bus::conduit::UnboundedSender<SyncEvent>,
    document_id: Id<Document>,
    footing: Footing,
) {
    let _ = event_tx.send(SyncEvent::FootingAdvanced {
        document_id,
        footing,
    });
}

/// Reports `error` as the failure of `request`, which was sent as `id`.
pub(super) fn failed(
    logic_tx: &LogicSink,
    id: Seq<Request>,
    request: ApiRequest,
    error: impl http::Reported,
) {
    crate::log::warning!("Sync: {} failed: {error}", request.as_str());
    api_error(logic_tx, id, request, error.failure());
}
