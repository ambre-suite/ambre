// ambre-server/src/routes/channels/requests.rs
use super::*;

// The requests of a direct message (`ambre-spec-server.md section 3`). A
// member added by someone who shares no space with them is asked first. They
// list what waits for them, then accept or decline each (audit `W641`).

/// One direct message that waits for the caller to answer, as their listing
/// of requests answers it.
#[derive(Debug, serde::Serialize)]
pub struct DirectRequestJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub channel_id: Id<id::Channel>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub meta_id: Id<Meta>,
    /// Who added the caller, which a client shows as "X wants to message
    /// you".
    #[serde(with = "ambre_core::serde_id::text")]
    pub from: Id<User>,
    pub from_name: ambre_core::Validated<ambre_core::DisplayName>,
    /// The display names of the other members, the caller left out, by name
    /// then id.
    pub peers: Vec<ambre_core::Validated<ambre_core::DisplayName>>,
}

/// The requests of the caller.
#[derive(Debug, serde::Serialize)]
pub struct DirectRequestsJson {
    pub requests: Vec<DirectRequestJson>,
}

/// `GET /api/channels/requests`: every direct message that waits for the
/// caller to answer, oldest first (`SRV-440`). It names no key: the caller
/// reads none before they accept (`SRV-435`).
pub async fn list_direct_requests(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
) -> Result<axum::Json<DirectRequestsJson>, AppError> {
    let requests = db::list_direct_requests(&state.db, &auth.user_id)
        .await?
        .into_iter()
        .map(|row| DirectRequestJson {
            channel_id: row.channel,
            meta_id: row.meta,
            from: row.from,
            from_name: row.from_name,
            peers: row.peers,
        })
        .collect();
    Ok(axum::Json(DirectRequestsJson { requests }))
}

/// `POST /api/channels/{id}/accept`: the caller joins a direct message that
/// asked them (`SRV-438`). Their clients then learn of it as the share of its
/// `meta`, as any member does (`SRV-192`).
///
/// A channel that holds no pending row of the caller answers a 403, so the
/// route tells a stranger nothing of which channels exist.
pub async fn accept_direct_request(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<Id<id::Channel>>,
) -> Result<impl IntoResponse, AppError> {
    let channel_id = ids.into_inner();
    let meta = db::accept_direct_request(&state.db, &channel_id, &auth.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    tracing::debug!(channel_id = %channel_id, by = %auth.user_id, "direct message accepted");
    super::handlers::share_notice(&state, &auth.user_id, meta.document_id()).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/channels/{id}/decline`: the end of the log of `meta`, to a
/// member it asks, with the role of their row (`SRV-447`). A pending member
/// reads no log through the member routes (`SRV-435`), so this is what the
/// removal they sign extends. It names no key. A channel that holds no
/// pending row of the caller answers a 403.
pub async fn decline_direct_head(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<Id<id::Channel>>,
) -> Result<axum::Json<super::handlers::JoinHeadJson>, AppError> {
    let channel_id = ids.into_inner();
    let (meta, role) = db::pending_direct_head(&state.db, &channel_id, &auth.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    let log = db::membership_log(&state.db, &meta).await?;
    Ok(axum::Json(super::handlers::JoinHeadJson {
        meta_id: Id::<Meta>::from_document(meta),
        role,
        length: ambre_protocol::place_after(log.len()),
        last: log.last().cloned(),
    }))
}

/// `POST /api/channels/{id}/decline`: the caller leaves a direct message
/// that asked them, and its row goes (`SRV-439`).
///
/// The relay served them no key, so the channel owes no rotation. The members
/// who stay read the rows again (`SRV-177`). A channel the decline left with
/// no row goes with its documents. A channel that holds no pending row of the
/// caller answers a 403.
pub async fn decline_direct_request(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<Id<id::Channel>>,
    body: Json<crate::routes::share::RemovalRequest>,
) -> Result<impl IntoResponse, AppError> {
    let channel_id = ids.into_inner();
    let meta = db::pending_direct_meta(&state.db, &channel_id, &auth.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    // The decliner signs their own removal, so the log and the rows agree
    // (`SRV-439`).
    let expected = crate::routes::share::Expected {
        act: ambre_protocol::MembershipAct::Revoke,
        member: auth.user_id,
        role: None,
        key: Some(None),
    };
    let request = body.get();
    let entries = crate::routes::share::checked_removal(
        &state,
        &auth,
        meta,
        request.entry.as_ref(),
        &request.continued,
        expected,
    )
    .await?;
    let sweep_due = crate::deletion::sweep_due(&state);
    let declined =
        db::decline_direct_request(&state.db, &channel_id, &auth.user_id, &entries, sweep_due)
            .await?
            .ok_or(AppError::Forbidden)?;
    tracing::debug!(channel_id = %channel_id, by = %auth.user_id, "direct message declined");
    if declined.deleted.is_empty() {
        crate::routes::share::members_changed(&state, &declined.meta.document_id()).await;
    } else {
        crate::deletion::empty_marked(&state, &declined.deleted, sweep_due).await;
    }
    Ok(StatusCode::NO_CONTENT)
}
