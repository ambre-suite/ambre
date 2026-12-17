//! An invite runs in two phases (`ambre-spec-key-verification.md`). The first
//! fetches the exchange key of the invitee for the Main thread to trust. The
//! second fetches it again, compares it with the pinned one, and only then
//! wraps the document key.

use super::*;

/// Inputs for [`invite_task`], gathered from `SyncState` before spawning.
pub(crate) struct InviteParams {
    pub id: Seq<Request>,
    pub document_id: Id<Document>,
    pub url_scheme: crate::http::UrlScheme,
    pub api_base: crate::http::Url<crate::http::RelayHost>,
    /// The email phase 1 searched, or `None` for a member known by id.
    pub invitee_email: Option<ambre_core::Email>,
    /// The user phase 1 answered, whom the user confirmed.
    pub invitee: Id<User>,
    pub role: Role,
    pub doc_key: DocumentKey,
    /// The exchange key the user pinned in TOFU phase 1
    /// (`ambre-spec-key-verification.md`). Sync re-fetched key must still equal it, or the
    /// wrap is refused.
    pub expect_exchange_pub_key: FixedBytes<ambre_core::ExchangePublicKey>,
    /// The signing key the fingerprint the user confirmed covered, when this
    /// session showed one beside `expect_exchange_pub_key` (audit `P44`).
    /// The re-fetched signing key must equal it, or the wrap is refused.
    pub expect_signing_pub_key: Option<FixedBytes<ambre_core::PublicKey>>,
    /// Signs the invitation's entry in the log.
    pub author: Author,
    /// Where the log the open accepted stands (audit `P26`).
    pub footing: Footing,
    /// The rule the log walks under (`SYNC-106`).
    pub rule: LogRule,
}

/// Invite orchestration: search the invitee by email, ECDH-wrap the document key
/// for them, POST the share. Success -> `SyncEvent::InviteSent`; every failure ->
/// `LogicEvent::ApiError` with the leg-specific code.
///
/// The re-fetched exchange key is compared against `expect_exchange_pub_key` (the
/// value pinned in phase 1) **before** wrapping. This closes the TOCTOU hole
/// where a compromised server serves an honest key to the fingerprint check and a
/// substituted one to the wrap. A mismatch fails the invite; nothing is ever
/// wrapped to an unconfirmed key.
pub(crate) async fn invite_task<H: ShareHttp>(
    http: &H,
    p: InviteParams,
    event_tx: &ambre_bus::conduit::UnboundedSender<SyncEvent>,
    logic_tx: &LogicSink,
) {
    let invitee = match invitee_keys(http, &p).await {
        Ok(keys) => keys,
        Err(code) => {
            return api_error(logic_tx, ApiRequest::InviteToDocument, code);
        }
    };
    // TOFU pin: the re-fetched keys must match the ones confirmed in phase 1.
    // The fingerprint covered the signing key too, which the entry binds to
    // the invitee (audit `P44`).
    let signing_swapped = p
        .expect_signing_pub_key
        .is_some_and(|shown| shown != invitee.signing_pubkey);
    if invitee.exchange_pubkey != p.expect_exchange_pub_key || signing_swapped {
        crate::log::warning!("Sync: invitee key changed since confirmation; invite refused");
        return api_error(
            logic_tx,
            ApiRequest::InviteToDocument,
            ApiFailure::Local(LocalFailure::PinMismatch(p.invitee)),
        );
    }
    // The invitation's entry names the invitee by identity and signing key.
    let invitee_id = p.invitee;
    let invitee_key = invitee.signing_pubkey;
    let members_url = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base)
        .route(format!("/documents/{}/members", p.document_id));
    let invite_url = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base)
        .route(format!("/documents/{}/share", p.document_id));
    let mut tries = ambre_core::Count::<RotationTries>::ZERO;
    let posted = loop {
        // Bounded by `ROTATION_TRIES`: the loop gives up at that count.
        tries = tries.incremented();
        // The entry takes the place after the log the relay serves now.
        let members = match http
            .get_json::<http::DocumentMembersResponse>(&members_url)
            .await
        {
            Ok(resp) => resp,
            Err(e) => {
                crate::log::warning!("Sync: get members failed: {e}");
                return api_error(logic_tx, ApiRequest::InviteToDocument, e.failure());
            }
        };
        // The log stands on the footing of the open, never on the anchor of
        // this answer (audit `P26`).
        let log = match p.footing.walk(&members.log, &p.rule) {
            Ok(log) => log,
            Err(e) => return failed(logic_tx, ApiRequest::InviteToDocument, e),
        };
        // A signing key the log binds to another member binds nobody else:
        // every walk would stop at the entry (audit `P58`).
        if log.log().binds_elsewhere(invitee_id, &invitee_key) {
            crate::log::warning!(
                "Sync: the invitee's signing key is another member's; invite refused"
            );
            return api_error(
                logic_tx,
                ApiRequest::InviteToDocument,
                ApiFailure::Local(LocalFailure::PinMismatch(p.invitee)),
            );
        }
        // An account with no post-quantum key gets no entry: the relay
        // refuses one that names no digest of its keys (`SYNC-369`).
        let (Some(member_keys), Some(xwing)) = (invitee.member_keys, invitee.xwing_pubkey) else {
            return failed(
                logic_tx,
                ApiRequest::InviteToDocument,
                SyncError::NoPostQuantumKeys,
            );
        };
        // The copy goes to the X-Wing key whose digest the entry signs, under
        // the signing key the entry binds (`SYNC-345`, `SYNC-369`).
        let recipient = Recipient {
            signing: invitee_key,
            xwing,
        };
        // A member keeps the keys the log signs for life, after a revoke too.
        // They derive from the Master Seed, and the relay writes them once.
        // Another pair is a key of the relay's choice, which the next rotation
        // would wrap for (`SYNC-324`, `SYNC-326`).
        if log.log().holds_other_keys(
            invitee_id,
            &invitee_key,
            &invitee.exchange_pubkey,
            &member_keys,
        ) {
            crate::log::warning!(
                "Sync: the relay served other keys for a member the log bound; invite refused"
            );
            return api_error(
                logic_tx,
                ApiRequest::InviteToDocument,
                ApiFailure::Local(LocalFailure::KeyReplaced(invitee_id)),
            );
        }
        let draft = Draft {
            document: p.document_id,
            member: invitee_id,
            member_key: invitee_key,
            // The key the user confirmed: the invite wraps for it alone.
            member_exchange_key: invitee.exchange_pubkey,
            member_keys,
            wrap: None,
            act: MembershipAct::Invite,
            role: p.role,
            key: Some(p.doc_key.id()),
        };
        let body = match build_invite_request(
            p.author.public(),
            &recipient,
            log.footing().document(),
            invitee_named(&p),
            &p.doc_key,
            p.role,
            Some(log.anchor()),
            |wrap| {
                entry_after(
                    &log,
                    Draft {
                        wrap: Some(wrap),
                        ..draft
                    },
                    &p.author,
                )
            },
        ) {
            Ok(req) => req,
            Err(message) => return failed(logic_tx, ApiRequest::InviteToDocument, message),
        };
        let footing = log.after(body.entry.as_ref());
        match http
            .post_json::<_, http::InviteResponse>(&invite_url, &body)
            .await
        {
            // Another entry took the place first: read the log again.
            Err(e) if e.is(RefusalCode::LogMoved) && tries < ROTATION_TRIES => {}
            posted => break (posted, footing),
        }
    };
    let (posted, footing) = posted;
    match posted {
        Ok(resp) => {
            let _ = event_tx.send(SyncEvent::InviteSent {
                id: p.id,
                document_id: p.document_id,
                user_id: resp.user_id,
                display_name: resp.display_name,
                // The invitee's link pins the key that signed the entry
                // (`SYNC-208`).
                inviter: ambre_crypto::inviter_pin(&p.author.public()),
                invitee: ambre_crypto::inviter_pin(&invitee_key),
            });
            advanced(event_tx, p.document_id, footing);
        }
        // A rotation landed first: the copy wraps a key the relay refuses.
        // Nothing was added, and an invitation sent again wraps the new key.
        Err(e) if e.is(RefusalCode::KeyChanged) => {
            api_error(logic_tx, ApiRequest::InviteToDocument, e.failure());
        }
        Err(e) => failed(logic_tx, ApiRequest::InviteToDocument, e),
    }
}

/// The keys the relay serves now for the invitee of `p`.
struct InviteeKeys {
    exchange_pubkey: FixedBytes<ambre_core::ExchangePublicKey>,
    signing_pubkey: FixedBytes<ambre_core::PublicKey>,
    /// The digest of the served exchange key and post-quantum keys, `None`
    /// when the relay served no post-quantum key (`SYNC-369`).
    member_keys: Option<FixedBytes<ambre_core::MemberKeysDigest>>,
    /// The X-Wing key the invite wraps the copy to, whose digest the entry
    /// signs (`SYNC-345`).
    xwing_pubkey: Option<FixedBytes<ambre_core::XWingPublicKey>>,
}

/// The digest of `exchange` and of the post-quantum keys a lookup served.
fn served_digest(
    exchange: &FixedBytes<ambre_core::ExchangePublicKey>,
    xwing: Option<&FixedBytes<ambre_core::XWingPublicKey>>,
    mldsa: Option<&FixedBytes<ambre_core::MlDsaPublicKey>>,
) -> Option<FixedBytes<ambre_core::MemberKeysDigest>> {
    Some(ambre_protocol::member_keys_digest(exchange, xwing?, mldsa?))
}

/// Fetch the keys of the confirmed invitee again, the way phase 1 found
/// them. An email is searched, and must still name the confirmed user
/// (`SYNC-161`). An id is asked for its keys alone (`SYNC-172`).
async fn invitee_keys<H: ShareHttp>(http: &H, p: &InviteParams) -> Result<InviteeKeys, ApiFailure> {
    let Some(email) = &p.invitee_email else {
        let url = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base)
            .route(format!("/users/{}/pubkeys", p.invitee));
        return match http.get_json::<http::PubkeysResponse>(&url).await {
            Ok(served) => Ok(InviteeKeys {
                member_keys: served_digest(
                    &served.exchange_pubkey,
                    served.xwing_pubkey.as_ref(),
                    served.mldsa_pubkey.as_ref(),
                ),
                xwing_pubkey: served.xwing_pubkey,
                exchange_pubkey: served.exchange_pubkey,
                signing_pubkey: served.signing_pubkey,
            }),
            Err(e) => {
                crate::log::warning!("Sync: key fetch failed: {e}");
                Err(e.failure())
            }
        };
    };
    let search_url = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base).route(
        format!("/users/search?query={}", email.as_str().replace('@', "%40")),
    );
    let users = match http.get_json::<http::UserSearchResult>(&search_url).await {
        Ok(resp) => resp.users,
        Err(e) => {
            crate::log::warning!("Sync: user search failed: {e}");
            return Err(e.failure());
        }
    };
    let Some(invitee) = users.into_iter().find(|u| u.email == *email) else {
        return Err(ApiFailure::Local(LocalFailure::UserNotFound));
    };
    // The email must still name the user confirmed in phase 1, whom a
    // notice of the channel may already name.
    if invitee.id != p.invitee {
        return Err(ApiFailure::Local(LocalFailure::InviteeChanged));
    }
    Ok(InviteeKeys {
        member_keys: served_digest(
            &invitee.exchange_pubkey,
            invitee.xwing_pubkey.as_ref(),
            invitee.mldsa_pubkey.as_ref(),
        ),
        xwing_pubkey: invitee.xwing_pubkey,
        exchange_pubkey: invitee.exchange_pubkey,
        signing_pubkey: invitee.signing_pubkey,
    })
}

/// How the share names its invitee: by the email phase 1 searched, else by
/// the id alone (`SRV-224`).
fn invitee_named(p: &InviteParams) -> InviteeName {
    match &p.invitee_email {
        Some(email) => InviteeName::Email(email.clone()),
        None => InviteeName::Id(p.invitee),
    }
}

/// The one name a share carries for its invitee.
pub(crate) enum InviteeName {
    Email(ambre_core::Email),
    Id(Id<User>),
}

/// Inputs for [`fetch_invitee_key_task`] (TOFU phase 1).
pub(crate) struct FetchInviteeKeyParams {
    pub id: Seq<Request>,
    pub document_id: Id<Document>,
    pub url_scheme: crate::http::UrlScheme,
    pub api_base: crate::http::Url<crate::http::RelayHost>,
    pub invitee_email: ambre_core::Email,
}

/// TOFU phase 1 (`ambre-spec-key-verification.md`): resolve the invitee by email and
/// fetch their exchange key, compute its fingerprint, and answer with
/// `SyncEvent::InviteeKeyReady`. **No key is wrapped and nothing is shared** --
/// the Main thread makes the trust decision before phase 2 (`invite_task`).
/// Every failure maps to `LogicEvent::ApiError`.
pub(crate) async fn fetch_invitee_key_task<H: ShareHttp>(
    http: &H,
    p: FetchInviteeKeyParams,
    event_tx: &ambre_bus::conduit::UnboundedSender<SyncEvent>,
    logic_tx: &LogicSink,
) {
    let search_url =
        crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base).route(format!(
            "/users/search?query={}",
            p.invitee_email.as_str().replace('@', "%40")
        ));
    let users = match http.get_json::<http::UserSearchResult>(&search_url).await {
        Ok(resp) => resp.users,
        Err(e) => {
            crate::log::warning!("Sync: user search failed: {e}");
            return api_error(logic_tx, ApiRequest::FetchInviteeKey, e.failure());
        }
    };
    let Some(invitee) = users.iter().find(|u| u.email == p.invitee_email) else {
        return api_error(
            logic_tx,
            ApiRequest::FetchInviteeKey,
            ApiFailure::Local(LocalFailure::UserNotFound),
        );
    };
    let exchange_pub_key = invitee.exchange_pubkey;
    // The string the user compares covers every public key the relay serves
    // for the account (`CHROME-626`, audits `P44`, `R-05`). Those are the
    // signing key the invite binds, the exchange key and the two
    // post-quantum keys. An account with no post-quantum key shows none.
    let (Some(xwing), Some(mldsa)) = (invitee.xwing_pubkey, invitee.mldsa_pubkey) else {
        return failed(
            logic_tx,
            ApiRequest::FetchInviteeKey,
            SyncError::NoPostQuantumKeys,
        );
    };
    let fingerprint = ambre_crypto::fingerprint_v3(
        &ambre_crypto::IdentityKeys {
            exchange: exchange_pub_key,
            signing: invitee.signing_pubkey,
        },
        &ambre_crypto::PostQuantumKeys { xwing, mldsa },
    );
    // The pin is filed under this id. An invented one would make the invitee
    // new on every invitation, and a substituted key would read as a first
    // contact (`CHROME-074`).
    let _ = event_tx.send(SyncEvent::InviteeKeyReady {
        id: p.id,
        document_id: p.document_id,
        user_id: invitee.id,
        display_name: invitee.display_name.clone(),
        email: invitee.email.clone(),
        email_proof: invitee.email_proof,
        exchange_pub_key,
        signing_pub_key: invitee.signing_pubkey,
        fingerprint,
    });
}

/// Inputs for [`fetch_member_key_task`].
pub(crate) struct FetchMemberKeyParams {
    pub id: Seq<Request>,
    pub user_id: Id<User>,
    pub url_scheme: crate::http::UrlScheme,
    pub api_base: crate::http::Url<crate::http::RelayHost>,
}

/// Fetch the exchange key the relay serves for a user the client already
/// names, and answer with `SyncEvent::MemberKeyReady`. Nothing is wrapped:
/// the Main thread compares the key with the pin first. The answer carries
/// the id the request named, never one the relay returns.
pub(crate) async fn fetch_member_key_task<H: ShareHttp>(
    http: &H,
    p: FetchMemberKeyParams,
    event_tx: &ambre_bus::conduit::UnboundedSender<SyncEvent>,
    logic_tx: &LogicSink,
) {
    let url = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base)
        .route(format!("/users/{}/pubkeys", p.user_id));
    let served = match http.get_json::<http::PubkeysResponse>(&url).await {
        Ok(served) => served,
        Err(e) => {
            crate::log::warning!("Sync: key fetch failed: {e}");
            return api_error(logic_tx, ApiRequest::FetchMemberKey, e.failure());
        }
    };
    let exchange_pub_key = served.exchange_pubkey;
    // The fingerprint of version 3, as for an invitee (`CHROME-626`).
    let (Some(xwing), Some(mldsa)) = (served.xwing_pubkey, served.mldsa_pubkey) else {
        return failed(
            logic_tx,
            ApiRequest::FetchMemberKey,
            SyncError::NoPostQuantumKeys,
        );
    };
    let _ = event_tx.send(SyncEvent::MemberKeyReady {
        id: p.id,
        user_id: p.user_id,
        fingerprint: ambre_crypto::fingerprint_v3(
            &ambre_crypto::IdentityKeys {
                exchange: exchange_pub_key,
                signing: served.signing_pubkey,
            },
            &ambre_crypto::PostQuantumKeys { xwing, mldsa },
        ),
        exchange_pub_key,
        signing_pub_key: served.signing_pubkey,
    });
}
