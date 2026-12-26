//! The members answer of an open hands the document key. The key is taken
//! only once its log vouches for it, and a failed answer names its cause.

use super::*;

ambre_core::define_flag! {
    /// Whether the walked log bound this client's user and no one else
    /// (`SETTINGS-067`).
    pub enum BoundAlone {
        /// The log binds another member too, or none.
        Shared,
        /// The log binds this client's user alone.
        Alone,
    }
}

impl SyncState {
    /// Reads the key, the directory and our role out of ONE members answer
    /// (`SYNC-092`).
    ///
    /// A key that fails to unwrap is an authentication error, and no key is
    /// generated in its place (`SYNC-012`). A generated key would fork the
    /// document in silence. An absent or unparsable own row reads as `Viewer`,
    /// the safe direction for a gate the server enforces anyway.
    ///
    /// The log walks from the anchor sealed with our copy (`SYNC-104`). A log
    /// that does not verify leaves the open as it is (`SYNC-111`). It walks
    /// under `rule`, the rule of the document's log (`SYNC-106`), as the log
    /// of `document_id`: the `meta` of a document of a channel (`SYNC-229`).
    /// `roots` is what this client holds out of band for the open. It holds
    /// the inviter the invite link pinned (`SYNC-205`), the roots of the
    /// session for a Murmure open (`SYNC-235`), and this client's own key
    /// (`SYNC-210`). `held` is the footing the session holds for that log:
    /// a reopen walks from it, never from the anchor of the served wrap
    /// (audit `W200`).
    ///
    /// # Errors
    ///
    /// No wrap opens under `own`: the key has not reached this
    /// device (`SYNC-173`). Or the served log does not extend `held`: the
    /// relay cut it or rooted another one, which is
    /// [`OpenFailure::KeyUnsigned`], a fault of the relay.
    pub(crate) fn opened_from_members(
        resp: &http::MembersResponse,
        (document_id, checked): (Id<Document>, Id<Document>),
        own: &crate::sharing::OwnKeys,
        my_user_id: Option<Id<User>>,
        rule: &membership_log::LogRule,
        roots: &crate::key_vouch::Roots,
        held: Option<crate::key_vouch::Footing>,
    ) -> Result<OpenedMembers, (OpenFailure, String)> {
        let (doc_key, anchor) = Self::unwrap_anchored(own, document_id, &resp.members)
            .map_err(|error| (OpenFailure::KeyNotReceived, error.to_string()))?;
        let (log, _) =
            crate::sharing::walk_from_footing(held, document_id, anchor, &resp.log, rule)
                .map_err(|error| (OpenFailure::KeyUnsigned, error.to_string()))?;
        // The walked log names the role of a member it verifies, whatever
        // the relay serves. A member it removed writes nothing. The relay's
        // word stands for a row the log does not reach alone (`SYNC-368`,
        // audit `W432`).
        let served = || {
            crate::sharing::own_role(resp.members.iter().map(|m| (m.user_id, m.role)), my_user_id)
        };
        let role = match my_user_id.map(|me| log.standing(me)) {
            Some((ambre_bus::MemberStanding::Verified, Some(role))) => Some(role)
                .filter(|role| role.is_valid_for_document())
                .unwrap_or(Role::Viewer),
            Some((ambre_bus::MemberStanding::Revoked, _)) => Role::Viewer,
            Some((
                ambre_bus::MemberStanding::Verified | ambre_bus::MemberStanding::Unverified,
                _,
            ))
            | None => served(),
        };
        let signing_keys = crate::sharing::presence_directory_under(
            &log,
            resp.members
                .iter()
                .map(|m| (m.user_id, m.signing_pub_key.key())),
        );
        Ok(OpenedMembers {
            doc_key,
            signing_keys,
            role,
            rotation_owed: resp.rotation_owed,
            // The caps of a revoke bind the document they name (`SYNC-311`).
            writers: membership_log::Writers::of_in(&log, checked),
            confirmers: membership_log::Confirmers::of_in(&log, checked),
            departed: log.owing_departure(roots.catalogue),
            link_signers: log.link_signers(),
            named_key: my_user_id.and_then(|me| log.wraps(me)),
            vouch: crate::key_vouch::KeyVouch::of(
                &log,
                rule,
                &crate::sharing::own_exchange_key(own.exchange()),
                &resp.members,
                roots,
                resp.rotation_owed,
            )
            .held_by(my_user_id),
            word: membership_log::SpaceWord::of(&log),
            heads: log.heads(),
            members: log.member_pins(),
            alone: <BoundAlone as ambre_core::flag::Flag>::from_bool(
                my_user_id.is_some_and(|me| log.binds_only(me)),
            ),
        })
    }

    /// Whether the key we unwrapped is the one our invitation names, or one
    /// the chain walks back to it from (`SYNC-124`). A rotation since the
    /// invitation installed the newer key. A key the relay swapped in reaches
    /// no link back. With no named key, the log does not verify our row, and
    /// the open goes on (`SYNC-111`).
    ///
    /// # Errors
    ///
    /// The reason the key is refused: the chain does not reach the named
    /// key, so the key has not reached this device (`SYNC-173`).
    pub(crate) fn named_key_holds(
        document_id: Id<Document>,
        doc_key: &DocumentKey,
        named_key: Option<FixedBytes<ambre_core::KeyId>>,
        links: &[ambre_protocol::KeyLink],
    ) -> Result<(), (OpenFailure, String)> {
        let Some(named) = named_key else {
            return Ok(());
        };
        let chain = crate::chain::Chain::new(document_id, links.iter().cloned());
        match chain.recover(doc_key, named) {
            Some(_) => Ok(()),
            None => Err((
                OpenFailure::KeyNotReceived,
                "the document key is not the one the invitation names".into(),
            )),
        }
    }
}

/// What a path that unwraps a key outside an open holds to run the checks of
/// an open (audit `P45`).
pub(crate) struct KeyCheck {
    /// The document whose members answer serves the key.
    pub document_id: Id<Document>,
    /// The document whose log and links vouch for the key (`SYNC-229`).
    pub log_document: Id<Document>,
    pub own: crate::sharing::OwnKeys,
    pub my_user_id: Option<Id<User>>,
    pub rule: membership_log::LogRule,
    pub roots: crate::key_vouch::Roots,
    /// The footing the session holds for the log, if any (audit `W200`).
    pub held: Option<crate::key_vouch::Footing>,
    pub url_scheme: crate::http::UrlScheme,
    pub api_base: crate::http::Url<crate::http::RelayHost>,
    pub auth: http::AuthContext,
}

/// The key a document not open seals under: the members answer the relay
/// serves now, once the checks of an open pass on it. They read the log,
/// the wrapper, the pin or the roots, the links and the chain (`SYNC-200` to
/// `SYNC-202`). A rename of such a document seals its name under this key
/// alone (`SYNC-284`, audit `P45`). `transport` is the browser's `fetch`, or
/// a script in a host test.
///
/// # Errors
///
/// The failure to read the members or the key links, and the failure of
/// [`crate::error::SyncError::KeyOutOfReach`] when any check refuses the key.
pub(crate) async fn members_key_via(
    transport: &impl http::Transport,
    check: KeyCheck,
) -> Result<crate::vouched::Vouched, crate::http::Failed> {
    use crate::http::Reported as _;
    let members_url =
        crate::http::Url::<crate::http::ApiRoot>::of(check.url_scheme, &check.api_base)
            .route(format!("/documents/{}/members", check.document_id));
    let resp =
        http::get_json_auth_via::<http::MembersResponse>(transport, &members_url, &check.auth)
            .await
            .map_err(|e| e.at("the members answer"))?;
    checked_members_key_via(transport, check, &resp).await
}

/// The checks of [`members_key_via`] on the members answer `resp`.
async fn checked_members_key_via(
    transport: &impl http::Transport,
    check: KeyCheck,
    resp: &http::MembersResponse,
) -> Result<crate::vouched::Vouched, crate::http::Failed> {
    use crate::http::Reported as _;
    let refused = |step: &str| crate::error::SyncError::KeyOutOfReach.at(step);
    let opened = SyncState::opened_from_members(
        resp,
        (check.log_document, check.document_id),
        &check.own,
        check.my_user_id,
        &check.rule,
        &check.roots,
        check.held,
    )
    .map_err(|_| refused("the members answer"))?;
    let links = http::try_fetch_key_links_via(
        transport,
        check.url_scheme,
        &check.api_base,
        check.document_id,
        &check.auth,
    )
    .await
    .map_err(|e| e.at("the key links"))?;
    let links = crate::chain::signed_by_writers(links, &opened.link_signers);
    SyncState::named_key_holds(
        check.log_document,
        &opened.doc_key,
        opened.named_key,
        &links,
    )
    .map_err(|_| refused("the named key"))?;
    opened
        .vouch
        .vouch(check.log_document, opened.doc_key, &links)
        .map_err(|_| refused("the checks of an open"))
}

/// What a 404 on the members of a document means for its open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Absence {
    /// Nobody ever sent it: it is this client's own, not created yet.
    OpensLocal,
    /// The relay held it, so the open fails.
    Fails(OpenFailure),
}

/// What a 404 on a document means. An invite link that pinned an inviter
/// proves a log on the relay, so the 404 is the relay's word alone
/// (`SYNC-279`, audit `W208`). A document whose log this device walked
/// was on the relay, and is erased since. Opened local-only, the unsent edit
/// of a member would create it again under its own id (`SYNC-381`).
pub(super) fn absence(
    doc_type: DocType,
    roots: &crate::key_vouch::Roots,
    walked: crate::LogWalk,
) -> Absence {
    if roots.pin.is_some() {
        return Absence::Fails(OpenFailure::KeyNotReceived);
    }
    let trashable = matches!(doc_type, DocType::Prose | DocType::Trame | DocType::Toile);
    if trashable && walked == crate::LogWalk::Walked {
        return Absence::Fails(OpenFailure::Refused {
            code: Some(ambre_core::RefusalCode::NotFound),
        });
    }
    Absence::OpensLocal
}

/// What an open whose log passed adds to the roots of the session: the
/// members the log keeps, for a Murmure open alone (`SYNC-237`). A Prose,
/// Trame or Toile open stands on its own link, and roots nothing.
pub(super) fn roots_vouched(
    doc_type: DocType,
    members: Vec<FixedBytes<ambre_core::InviterPin>>,
) -> Option<SyncEvent> {
    match doc_type {
        DocType::Murmure => Some(SyncEvent::RootsVouched { roots: members }),
        DocType::Prose | DocType::Trame | DocType::Toile | DocType::Settings => None,
    }
}

/// What the open of a document from the relay carries off the select loop.
pub(super) struct RelayOpen {
    pub(super) api_base: crate::http::Url<crate::http::RelayHost>,
    pub(super) url_scheme: crate::http::UrlScheme,
    pub(super) doc_id: Id<Document>,
    pub(super) doc_type: DocType,
    pub(super) own: Option<crate::sharing::OwnKeys>,
    pub(super) auth: http::AuthContext,
    /// Picks our own row out of the members answer. `None` only before the
    /// session is ready, which the open waits for on the wasm path.
    pub(super) my_user_id: Option<Id<User>>,
    pub(super) rule: membership_log::LogRule,
    /// The document whose log and links vouch for the key: the `meta` of the
    /// channel that groups the document, or the document itself (`SYNC-229`).
    pub(super) log_document: Id<Document>,
    /// The key of a snapshot this user confirmed alone (`AUTHOR-022`).
    pub(super) own_key: Option<FixedBytes<PublicKey>>,
    /// The horizon of the local copy, when one exists (`RESID-010`).
    pub(super) resume: Option<Seq<Relay>>,
    /// What this client holds out of band to root the log on (`SYNC-205`,
    /// `SYNC-210`, `SYNC-235`).
    pub(super) roots: crate::key_vouch::Roots,
    /// Where the session left the log of `log_document`, when it walked it
    /// before: a reopen walks from there (audit `W200`).
    pub(super) held: Option<crate::key_vouch::Footing>,
    /// Whether this device ever walked that log (`SYNC-381`).
    pub(super) walked: crate::LogWalk,
    /// The Logic thread, which takes the pin the log proved to the local
    /// store (`SYNC-238`).
    pub(super) logic_tx: LogicSink,
}

/// What an open reads out of one members answer (`SYNC-092`).
pub(crate) struct OpenedMembers {
    pub doc_key: DocumentKey,
    pub signing_keys: Vec<(FixedBytes<ambre_core::PublicKey>, Id<User>)>,
    pub role: Role,
    pub rotation_owed: ambre_core::RotationDebt,
    /// The keys the membership log lets sign a delta or a snapshot
    /// (`SYNC-211`).
    pub writers: membership_log::Writers,
    /// The keys whose confirmation of a snapshot an open trusts
    /// (`AUTHOR-030`).
    pub confirmers: membership_log::Confirmers,
    /// The latest departure that owes a rotation (`SYNC-223`).
    pub departed: Option<Seq<ambre_protocol::LogPlaces>>,
    /// Who may sign a key link, head by head (`SYNC-204`).
    pub link_signers: membership_log::LinkSigners,
    /// The key the entry that added us names, when the log verifies our row
    /// (`SYNC-123`).
    pub named_key: Option<FixedBytes<ambre_core::KeyId>>,
    /// What the log says of the key and of the copy (`SYNC-200`,
    /// `SYNC-348`).
    pub vouch: crate::key_vouch::KeyVouch,
    /// What the log says a channel listed in this space must heed.
    pub word: membership_log::SpaceWord,
    /// The heads of the log the answer served (`SYNC-207`).
    pub heads: membership_log::ServedHeads,
    /// The pins of the members the log keeps (`SYNC-237`).
    pub members: Vec<FixedBytes<ambre_core::InviterPin>>,
    /// Whether the log bound this client's user and no one else, which a
    /// settings document must (`SETTINGS-067`).
    pub alone: BoundAlone,
}

/// What the members request says about a document being opened (`SYNC-040`).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum MembersAnswer<T> {
    /// The server holds the document, and its members ride the answer.
    Exists(T),
    /// The server answered that it holds no such document: the open is local-only.
    Absent,
    /// The request failed, so nothing is known about the document. The
    /// relay's answer, a refusal among them, is kept whole.
    Failed(crate::http::HttpError),
}

impl<T> MembersAnswer<T> {
    /// Classifies the outcome of the members request. Only a `404` is an absent
    /// document; a transport or decoding failure is never read as one.
    pub(crate) fn classify(outcome: Result<Option<T>, crate::http::HttpError>) -> Self {
        match outcome {
            Ok(Some(members)) => Self::Exists(members),
            Ok(None) => Self::Absent,
            Err(error) => Self::Failed(error),
        }
    }
}

/// Why an open that met `error` on its members request failed. A relay that
/// refused the request itself refused the open. Any other failure may clear
/// on a later open (`SYNC-173`).
pub(crate) fn members_failure_cause(error: &crate::http::HttpError) -> OpenFailure {
    match error.failure() {
        ApiFailure::Relay { status, code } if status.is_client_error() => {
            OpenFailure::Refused { code }
        }
        _ => OpenFailure::Transient,
    }
}

/// What an open that met `error` on its members request logs. A relay that
/// refused, or whose answer does not read, was reached.
pub(crate) fn log_members_failure(document_id: Id<Document>, error: &crate::http::HttpError) {
    match error.failure() {
        ApiFailure::Relay { .. } => {
            crate::log::warning!(
                "Sync: the relay refused the members request of {document_id:?}: {error}"
            );
        }
        ApiFailure::Unreadable { .. } => {
            crate::log::warning!(
                "Sync: the members answer of {document_id:?} does not read: {error}"
            );
        }
        ApiFailure::Local(_) | ApiFailure::NoAnswer => {
            crate::log::warning!(
                "Sync: the server could not be reached for {document_id:?}: {error}"
            );
        }
    }
}
