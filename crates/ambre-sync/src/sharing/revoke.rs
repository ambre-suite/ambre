//! A revoke wraps a fresh key for every member but the one removed, and posts
//! both in one request (`SYNC-126`). A leave deletes this user's own share
//! and posts no key (`SYNC-127`).

use super::space::{Leaver, OpenCopies};
use super::*;

/// How many times a rotation is posted when members keep joining between its
/// read and its post (`SYNC-143`). Each try reads the members again.
pub(crate) const ROTATION_TRIES: ambre_core::Count<RotationTries> = ambre_core::Count::new(3);

/// The posts of one rotation, the first included.
pub(crate) enum RotationTries {}

impl ambre_core::NarrowCount for RotationTries {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("RotationTries");
}

/// Inputs for [`revoke_task`], gathered from `SyncState` before spawning.
pub(crate) struct RevokeParams {
    pub id: Seq<Request>,
    pub document_id: Id<Document>,
    pub user_id: Id<User>,
    pub url_scheme: crate::http::UrlScheme,
    pub api_base: crate::http::Url<crate::http::RelayHost>,
    /// The key the revoke replaces, sealed under the new one (`SYNC-116`).
    pub previous: DocumentKey,
    /// Signs the link the revoke leaves, and its entry in the log.
    pub author: Author,
    /// Where the log the open accepted stands (audit `P26`).
    pub footing: Footing,
    /// The rule the log walks under (`SYNC-106`).
    pub rule: LogRule,
    /// The highest clock of each author's deltas the document applied. The
    /// revoke caps its member at its own (`SYNC-300`).
    pub applied: std::collections::HashMap<FixedBytes<ambre_core::PublicKey>, Seq<DeltaAuthor>>,
    /// What each other open document of the channel applied, when the
    /// document is the `meta` of a channel. The revoke caps its member in
    /// each one at its own clock there (`SYNC-311`).
    pub channel_applied: Vec<(Id<Document>, Applied)>,
    /// The open documents of the channels of a space (`SYNC-403`).
    pub open: OpenCopies,
}

/// The highest clock of each author's deltas one document applied.
pub(crate) type Applied =
    std::collections::HashMap<FixedBytes<ambre_core::PublicKey>, Seq<DeltaAuthor>>;

/// The cap of the member with the signing key `key`, in each document of
/// `applied`. It is the highest clock of their deltas there, or zero
/// (`SYNC-311`).
fn document_caps(
    key: Option<FixedBytes<ambre_core::PublicKey>>,
    applied: &[(Id<Document>, Applied)],
) -> Vec<ambre_protocol::DocumentCap> {
    applied
        .iter()
        .map(|(document, clocks)| ambre_protocol::DocumentCap {
            document: *document,
            cap: key
                .and_then(|key| clocks.get(&key).copied())
                .unwrap_or(Seq::<DeltaAuthor>::new(0)),
        })
        .collect()
}

/// The snapshots of the member with the signing key `member` a removal names
/// as standing, among the `rows` the relay lists (`SYNC-401`). Every
/// removal goes through here, a departure included.
///
/// Each one carries a signature over its document, its horizon and its
/// digest (`SYNC-402`). The member signed it. Or a member `log` still holds
/// signed it over a snapshot whose author is the member. A row that proves
/// neither is left out, and so is one outside `documents`, the documents the
/// removal caps. With `None` the removal caps no list of documents, and names
/// what it can prove in any of them.
///
/// The blob is not read, so the name says that the snapshot stood, and
/// nothing of its content.
pub(super) fn standing_of(
    rows: &[Box<serde_json::value::RawValue>],
    member: &FixedBytes<ambre_core::PublicKey>,
    log: &Log,
    documents: Option<&[Id<Document>]>,
) -> Vec<ambre_protocol::StandingSnapshot> {
    use ambre_protocol::snapshot_confirm::{Confirmed, confirm_transcript};
    rows.iter()
        .filter_map(|row| {
            let row = serde_json::Deserializer::from_slice(row.get().as_bytes());
            let listed =
                crate::json::read_whole::<ambre_protocol::snapshot_confirm::ListedSnapshot>(row)
                    .ok()?;
            let signed = &listed.confirmation;
            let theirs = signed.confirmer == *member
                || (listed.author == *member && log.holds_key(&signed.confirmer));
            let blob = signed.blob?;
            let transcript = confirm_transcript(Confirmed {
                document_id: listed.document_id,
                snapshot_id: listed.snapshot_id,
                covered_seq: listed.covered_seq,
                author: &listed.author,
                blob: &blob,
                head: signed.head,
            });
            let proved = theirs
                && documents.is_none_or(|held| held.contains(&listed.document_id))
                && ambre_crypto::signature::verify_message(
                    &signed.confirmer,
                    &transcript,
                    &signed.signature,
                )
                .is_ok();
            proved.then_some(ambre_protocol::StandingSnapshot {
                document: listed.document_id,
                blob,
            })
        })
        .collect()
}

/// The documents a removal on the log of `document` caps, beside `others`.
fn capped_with(
    document: Id<Document>,
    others: &[ambre_protocol::DocumentCap],
) -> Vec<Id<Document>> {
    std::iter::once(document)
        .chain(others.iter().map(|other| other.document))
        .collect()
}

/// Revoke orchestration: fetch the members, generate a fresh `DocumentKey` and
/// wrap it for everyone but the member removed. Then POST the removal with
/// every copy in one request (`SYNC-126`). The relay applies both or neither,
/// so a failure leaves the member in and the key unchanged (`SYNC-041`).
/// Success -> `SyncEvent::RevocationComplete` (the caller swaps the local key);
/// every failure -> `LogicEvent::ApiError`.
pub(crate) async fn revoke_task<H: ShareHttp>(
    http: &H,
    p: RevokeParams,
    event_tx: &ambre_bus::conduit::UnboundedSender<SyncEvent>,
    logic_tx: &LogicSink,
) {
    let members_url = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base)
        .route(format!(
            "/documents/{}/members?standing={}",
            p.document_id, p.user_id
        ));
    let revoke_url = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base)
        .route(format!("/documents/{}/revoke", p.document_id));
    let mut tries = ambre_core::Count::<RotationTries>::ZERO;
    let (new_doc_key, unwrapped, link, footing) = loop {
        // Bounded by `ROTATION_TRIES`: the loop gives up at that count.
        tries = tries.incremented();
        // Each try draws its own key, so a copy a refused try wrapped for a
        // member set of its read opens nothing later (`SYNC-352`).
        let new_doc_key = crate::vouched::Vouched::generate();
        let resp = match http
            .get_json::<http::DocumentMembersResponse>(&members_url)
            .await
        {
            Ok(resp) => resp,
            Err(e) => {
                crate::log::warning!("Sync: get members failed: {e}");
                return api_error(logic_tx, p.id, ApiRequest::RevokeFromDocument, e.failure());
            }
        };
        // The log stands on the footing of the open (audits `P26`, `P27`).
        let log = match p.footing.walk(&resp.log, &p.rule) {
            Ok(log) => log,
            Err(e) => return failed(logic_tx, p.id, ApiRequest::RevokeFromDocument, e),
        };
        // Compared parsed, so a spelling of the same id cannot keep the member in.
        let others = document_caps(log.log().present_key(p.user_id), &p.channel_applied);
        let standing = log
            .log()
            .present_key(p.user_id)
            .map_or_else(Vec::new, |key| {
                let documents = capped_with(p.document_id, &others);
                standing_of(&resp.standing, &key, log.log(), Some(&documents))
            });
        let (removed, staying): (Vec<_>, Vec<_>) = resp
            .members
            .into_iter()
            .partition(|m| m.user_id == p.user_id);
        let (removal, channels) = match removed.first().map(|m| {
            let member_key = m
                .signing_pub_key
                .key()
                .copied()
                .ok_or(SyncError::Malformed(Part::SigningKey))?;
            let member_keys =
                http::served_member_keys(&m.exchange_pub_key, &m.xwing_pub_key, &m.mldsa_pub_key)
                    .ok_or(SyncError::NoPostQuantumKeys)?;
            let draft = Draft {
                document: p.document_id,
                member: p.user_id,
                member_key,
                member_keys,
                // The link commits to the wraps of the new key (`SYNC-371`).
                wrap: None,
                act: MembershipAct::Revoke,
                role: m.role,
                key: Some(new_doc_key.id()),
            };
            // The cap is the member's latest delta this client applied,
            // under the key the log holds for them (`SYNC-300`). On the log
            // of a channel's `meta`, each other open document of the channel
            // takes the cap of its own clocks (`SYNC-311`).
            let key = log.log().present_key(p.user_id);
            let cap = key
                .and_then(|key| p.applied.get(&key).copied())
                .unwrap_or(Seq::<DeltaAuthor>::new(0));
            // Every other document of the log takes zero, so a document the
            // census missed takes no write of the member (`SYNC-315`). A
            // log no other document walks loses nothing by it.
            let removal = entry_at_channel_capped(
                log.log().next(),
                draft,
                Marks {
                    cap: Some(cap),
                    document_caps: others,
                    elsewhere: ambre_protocol::Elsewhere::Zero,
                    standing,
                },
                &p.author,
            )?;
            let leaver = Leaver {
                user_id: p.user_id,
                key: member_key,
                member_keys,
            };
            let listed = resp.channels.as_ref();
            let channels = p
                .open
                .channel_removals(listed, log.log(), leaver, &p.author)?;
            Ok::<_, SyncError>((removal, channels))
        }) {
            Some(Ok(removal)) => removal,
            // The walked log holds the member present, and the relay hid the
            // row. A rotation without the signed revoke would leave the
            // member in the log (`SYNC-353`).
            None if log.log().present_key(p.user_id).is_some() => {
                return failed(
                    logic_tx,
                    p.id,
                    ApiRequest::RevokeFromDocument,
                    SyncError::PresentRowMissing,
                );
            }
            // No row and no present member: the relay refuses the removal
            // itself.
            None => (RemovalEntries::default(), Vec::new()),
            Some(Err(e)) => return failed(logic_tx, p.id, ApiRequest::RevokeFromDocument, e),
        };
        let (keys, unwrapped) = rotate_entries_for(
            &mut ambre_crypto::kem_wrap::KemWrapper::new(p.author.public()),
            log.footing().document(),
            &new_doc_key,
            &log,
            &staying,
        );
        // The link signs the head this try read, so each try seals its own
        // (`SYNC-204`). It commits to the copies it posts (`SYNC-371`).
        let link = match link_to(
            p.document_id,
            (&p.previous, &new_doc_key),
            log.log().next(),
            &keys,
            &p.author.signing_key,
        ) {
            Ok(link) => link,
            Err(e) => return failed(logic_tx, p.id, ApiRequest::RevokeFromDocument, e),
        };
        let footing = log.after_run(removal.entry.as_ref(), &removal.continued);
        let body = http::RevokeRequest {
            user_id: p.user_id,
            keys,
            members: staying.into_iter().map(|m| m.user_id).collect(),
            link: link.1.clone(),
            entry: removal.entry,
            continued: removal.continued,
            channels,
        };
        match http
            .post_json::<_, http::WriteAnswer>(&revoke_url, &body)
            .await
            .and_then(|answer| answer.expect(ambre_core::WriteStatus::Revoked))
        {
            Ok(()) => break (new_doc_key, unwrapped, link, footing),
            // A member joined between the read and the post, or another
            // entry took the place of this one, and the relay changed
            // nothing. The next try reads them again (`SYNC-143`).
            Err(e)
                if (e.is(RefusalCode::MembersChanged) || e.is(RefusalCode::LogMoved))
                    && tries < ROTATION_TRIES => {}
            Err(e) => {
                crate::log::warning!("Sync: revoke failed: {e}");
                return api_error(logic_tx, p.id, ApiRequest::RevokeFromDocument, e.failure());
            }
        }
    };

    let _ = event_tx.send(SyncEvent::RevocationComplete {
        id: p.id,
        document_id: p.document_id,
        new_doc_key,
        link: link.0,
    });
    advanced(event_tx, p.document_id, footing);
    // The rotation went through for everyone else. A member it could not
    // re-wrap for has lost the document; the user who revoked is told who
    // (`SYNC-043`).
    if !unwrapped.is_empty() {
        let _ = logic_tx.send(LogicEvent::KeyNotShared {
            document_id: p.document_id,
            members: unwrapped,
        });
    }
}

/// Inputs for [`leave_task`].
pub(crate) struct LeaveParams {
    pub id: Seq<Request>,
    pub document_id: Id<Document>,
    /// This user, who signs their own revoke: a departure removes no one else.
    pub author: Author,
    pub url_scheme: crate::http::UrlScheme,
    pub api_base: crate::http::Url<crate::http::RelayHost>,
    pub own: OwnKeys,
    /// The last clock this user wrote in the document, which the departure
    /// names as its cap (`SYNC-306`).
    pub cap: Seq<DeltaAuthor>,
    /// Where the log stands for this client, when the session walked it.
    /// The departure then signs after a walk that passes through that head
    /// (`SYNC-356`, audit `W613`).
    pub footing: Option<Footing>,
    /// The rule the log walks under.
    pub rule: LogRule,
    /// The open documents of the channels of a space (`SYNC-403`).
    pub open: OpenCopies,
}

/// What a departure records of this user, beside the act.
#[derive(Default)]
pub(crate) struct Written {
    /// The cap in the document of the log.
    pub cap: Option<Seq<DeltaAuthor>>,
    /// The cap in each other document of the channel.
    pub others: Vec<ambre_protocol::DocumentCap>,
    /// The cap in every document no cap names.
    pub elsewhere: ambre_protocol::Elsewhere,
    /// The open documents of the channels of a space (`SYNC-403`).
    pub open: OpenCopies,
}

/// Departure orchestration: DELETE this user's own share with the revoke they
/// sign, and nothing else. No key is generated and none is posted, so the
/// members who stay never trust a key the leaver chose (`SYNC-127`,
/// `SYNC-130`). The relay records the rotation as owed. Success ->
/// `SyncEvent::DocumentLeft`; failure -> `LogicEvent::ApiError`.
pub(crate) async fn leave_task<H: ShareHttp>(
    http: &H,
    p: LeaveParams,
    event_tx: &ambre_bus::conduit::UnboundedSender<SyncEvent>,
    logic_tx: &LogicSink,
) {
    let left = leave_document(
        http,
        p.document_id,
        &p.author,
        Written {
            cap: Some(p.cap),
            others: Vec::new(),
            elsewhere: ambre_protocol::Elsewhere::Zero,
            open: p.open,
        },
        &crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base),
        &p.own,
        p.footing.map(|footing| (footing, &p.rule)),
    )
    .await;
    match left {
        Ok(()) => {
            let _ = event_tx.send(SyncEvent::DocumentLeft {
                id: p.id,
                document_id: p.document_id,
            });
        }
        Err(e) => failed(logic_tx, p.id, ApiRequest::LeaveDocument, e),
    }
}

/// DELETEs this user's own share of `document_id` with the revoke they sign
/// on the log the relay serves, capped at `cap` (`SYNC-306`). A log that
/// moved meanwhile is read again. With a footing `held`, the served log walks
/// from it, so a log cut or forked before that head signs nothing
/// (`SYNC-356`).
///
/// The departure of a space signs for each channel of it too, in the same
/// request (`SYNC-403`).
pub(crate) async fn leave_document<H: ShareHttp>(
    http: &H,
    document_id: Id<Document>,
    author: &Author,
    written: Written,
    root: &crate::http::Url<crate::http::ApiRoot>,
    own: &OwnKeys,
    held: Option<(Footing, &LogRule)>,
) -> Result<(), SyncError> {
    let me = author.user_id;
    let members_url = root.route(format!("/documents/{document_id}/members?standing={me}"));
    let url = root.route(format!("/documents/{document_id}/share/{me}"));
    // A departure with no cap lists no document, and names what stands in
    // any of them (`SYNC-390`).
    let documents = (written.elsewhere == ambre_protocol::Elsewhere::Zero)
        .then(|| capped_with(document_id, &written.others));
    let mut tries = ambre_core::Count::<RotationTries>::ZERO;
    loop {
        // Bounded by `ROTATION_TRIES`: the loop gives up at that count.
        tries = tries.incremented();
        let resp = http
            .get_json::<http::DocumentMembersResponse>(&members_url)
            .await?;
        let member_key = author.public();
        let leaver = Leaver {
            user_id: me,
            key: member_key,
            member_keys: author.member_keys,
        };
        let sign = |log: &Log| {
            let names = standing_of(&resp.standing, &member_key, log, documents.as_deref());
            let channels =
                written
                    .open
                    .channel_removals(resp.channels.as_ref(), log, leaver, author)?;
            Ok::<_, SyncError>((log.next(), names, channels))
        };
        let (next, standing, channels) = match held {
            Some((footing, rule)) => sign(footing.walk(&resp.log, rule)?.log())?,
            None => sign(&served_log(document_id, own, &resp).0)?,
        };
        let role = resp
            .members
            .iter()
            .find(|m| m.user_id == me)
            .map_or(Role::Viewer, |m| m.role);
        let draft = Draft {
            document: document_id,
            member: me,
            member_key,
            member_keys: author.member_keys,
            wrap: None,
            act: MembershipAct::Revoke,
            role,
            key: None,
        };
        // A departure removes this user alone, and writes no key. With no
        // footing held it signs after the served log, which a relay that cut
        // it refuses anyway.
        // Its cap binds the deltas this user's key signs after it, whoever
        // holds that key then (`SYNC-306`).
        // Every other document of the log takes zero (`SYNC-315`).
        let removal = entry_at_channel_capped(
            next,
            draft,
            Marks {
                cap: written.cap,
                document_caps: written.others.clone(),
                elsewhere: written.elsewhere,
                standing,
            },
            author,
        )?;
        let body = http::LeaveRequest {
            entry: removal.entry,
            continued: removal.continued,
            channels,
        };
        match http.delete(&url, &body).await {
            Ok(()) => return Ok(()),
            Err(e) if e.is(RefusalCode::LogMoved) && tries < ROTATION_TRIES => {}
            Err(e) => return Err(e.into()),
        }
    }
}

/// Inputs for [`leave_channel_task`], gathered from `SyncState` before
/// spawning.
pub(crate) struct ChannelLeaveParams {
    pub channel_id: Id<Channel>,
    /// This user, who signs their own revoke on the channel's `meta`.
    pub author: Author,
    pub url_scheme: crate::http::UrlScheme,
    pub api_base: crate::http::Url<crate::http::RelayHost>,
    pub own: OwnKeys,
    /// Each document open here, the document whose log it walks, and the
    /// last clock this user wrote in it (`SYNC-306`, `SYNC-311`).
    pub written: Vec<(Id<Document>, Id<Document>, Seq<DeltaAuthor>)>,
}

/// Leave a channel. Find its `meta`, the document whose rows are its members,
/// then leave that document as any other. The members who stay owe the
/// rotation (`SYNC-127`, `SYNC-130`).
///
/// Each document of the channel numbers the clocks of an author on its own.
/// The departure thus caps this user in each open document of the channel,
/// the `meta` included, at the clock of that document (`SYNC-311`).
///
/// Nothing lands on any failure. The caller hears the reason.
pub(crate) async fn leave_channel_task<H: ShareHttp>(
    http: &H,
    p: ChannelLeaveParams,
) -> Result<(), http::HttpError> {
    let (scheme, base) = (p.url_scheme, &p.api_base);
    let url = crate::http::Url::<crate::http::ApiRoot>::of(scheme, base)
        .route(format!("/channels/{}/documents", p.channel_id));
    let listed = http
        .get_json::<http::ChannelDocumentsResponse>(&url)
        .await?;
    let meta = crate::channels::channel_documents(&listed.documents)
        .into_iter()
        .find(|d| d.kind == ChannelDocumentKind::Meta)
        .ok_or(http::HttpError::Local(LocalFailure::NoMetaDocument))?
        .document_id;
    let cap = p
        .written
        .iter()
        .find(|(document, _, _)| *document == meta)
        .map(|(_, _, clock)| *clock);
    let others = p
        .written
        .iter()
        .filter(|(document, log, _)| *log == meta && *document != meta)
        .map(|(document, _, clock)| ambre_protocol::DocumentCap {
            document: *document,
            cap: *clock,
        })
        .collect();
    leave_document(
        http,
        meta,
        &p.author,
        Written {
            cap,
            others,
            elsewhere: ambre_protocol::Elsewhere::Zero,
            open: OpenCopies::default(),
        },
        &crate::http::Url::<crate::http::ApiRoot>::of(scheme, base),
        &p.own,
        None,
    )
    .await
    .map_err(http::HttpError::from)
}
