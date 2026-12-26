//! The table the binary nests under `/api`: each path, its method and its
//! handler, with the rate limiter as the outer layer.

use super::*;

/// Every `/api` route, behind the rate limiter. The caller nests it under `/api`,
/// so a handler and the limiter both see the path with that prefix stripped.
///
/// The two provider routes carry the provider as a path segment, which is what
/// their handlers extract (`SRV-172`). A static route such as `/auth/dev/login`
/// takes priority over the segment.
pub fn api_router(
    state: std::sync::Arc<crate::state::AppState>,
) -> axum::Router<std::sync::Arc<crate::state::AppState>> {
    use std::sync::Arc;
    axum::Router::new()
        .route("/auth/{provider}/login", axum::routing::get(oidc_login))
        .route(
            "/auth/{provider}/callback",
            axum::routing::post(oidc_callback),
        )
        .route("/auth/dev/login", axum::routing::post(dev_login))
        .route("/auth/config", axum::routing::get(auth_config))
        .route("/auth/refresh", axum::routing::post(refresh))
        .route("/auth/me", axum::routing::get(me))
        .route("/auth/logout", axum::routing::post(logout))
        .route(
            "/keys/master",
            axum::routing::put(store_master_keys).get(get_master_keys),
        )
        .route(
            "/keys/master/rotate",
            axum::routing::put(rotate_master_keys),
        )
        .route(
            "/keys/post-quantum",
            axum::routing::put(store_post_quantum_keys),
        )
        .route("/users/search", axum::routing::get(search_users))
        .route("/users/{id}/pubkeys", axum::routing::get(get_pubkeys))
        .route("/users/{id}/avatar", axum::routing::get(read_avatar))
        .route(
            "/profile/avatar",
            axum::routing::post(confirm_avatar).delete(remove_avatar),
        )
        .route(
            "/profile/avatar/upload-url",
            axum::routing::post(avatar_upload_url),
        )
        .route(
            "/sessions",
            axum::routing::get(list_sessions).delete(end_other_sessions),
        )
        .route("/sessions/current/name", axum::routing::put(name_session))
        .route("/sessions/{id}", axum::routing::delete(end_session))
        .route(
            "/account/deletion",
            axum::routing::get(deletion_plan).post(delete_account),
        )
        .route(
            "/documents/{id}/departure",
            axum::routing::get(departure_head),
        )
        .route(
            "/settings",
            axum::routing::get(get_settings_document).post(claim_settings_document),
        )
        .route(
            "/documents",
            axum::routing::get(list_documents).post(create_document),
        )
        .route(
            "/documents/{id}",
            axum::routing::get(get_document)
                .delete(delete_document)
                .patch(rename_document),
        )
        .route("/trash", axum::routing::get(list_trash).delete(empty_trash))
        .route("/trash/{id}", axum::routing::delete(erase_document))
        .route("/trash/{id}/restore", axum::routing::post(restore_document))
        .route(
            "/documents/{id}/snapshot",
            axum::routing::get(get_snapshot_metadata).post(create_snapshot),
        )
        .route(
            "/documents/{id}/snapshot/upload-id",
            axum::routing::post(snapshot_upload_id),
        )
        .route(
            "/documents/{id}/snapshot/upload-url",
            axum::routing::post(snapshot_upload_url),
        )
        .route(
            "/documents/{id}/snapshot/download-url",
            axum::routing::post(snapshot_download_url),
        )
        .route(
            "/documents/{id}/snapshots/{snapshot_id}/confirm",
            axum::routing::post(confirm_snapshot),
        )
        .route(
            "/documents/{id}/snapshots/{snapshot_id}/report",
            axum::routing::post(report_snapshot),
        )
        .route("/documents/{id}/deltas", axum::routing::get(get_deltas))
        .route(
            "/documents/{id}/share",
            axum::routing::post(invite_to_document),
        )
        .route(
            "/documents/{id}/share/{uid}",
            axum::routing::delete(revoke_from_document),
        )
        .route(
            "/documents/{id}/revoke",
            axum::routing::post(revoke_and_rotate),
        )
        .route(
            "/documents/{id}/members",
            axum::routing::get(list_document_members),
        )
        .route(
            "/documents/{id}/members/{uid}",
            axum::routing::patch(update_document_member_role),
        )
        .route(
            "/documents/{id}/rotate-key",
            axum::routing::post(rotate_document_key),
        )
        .route(
            "/documents/{id}/key-links",
            axum::routing::get(list_key_links),
        )
        .route(
            "/documents/{id}/media/upload-url",
            axum::routing::post(media_upload_url),
        )
        .route(
            "/documents/{id}/media/download-url",
            axum::routing::post(media_download_url),
        )
        .route(
            "/documents/{id}/media",
            axum::routing::post(media_confirm_upload),
        )
        .route(
            "/documents/{id}/media/{content_hash}",
            axum::routing::delete(media_erase),
        )
        .route(
            "/channels",
            axum::routing::post(create_channel).get(list_member_channels),
        )
        .route(
            "/channels/direct",
            axum::routing::post(create_direct_message),
        )
        .route(
            "/channels/requests",
            axum::routing::get(list_direct_requests),
        )
        .route(
            "/channels/{id}/accept",
            axum::routing::post(accept_direct_request),
        )
        .route(
            "/channels/{id}/decline",
            axum::routing::get(decline_direct_head).post(decline_direct_request),
        )
        .route("/channels/{id}", axum::routing::delete(delete_channel))
        .route(
            "/channels/{id}/documents",
            axum::routing::get(list_channel_documents),
        )
        .route(
            "/channels/{id}/segments",
            axum::routing::post(close_segment),
        )
        .route(
            "/channels/{id}/segments/{segment}/lease",
            axum::routing::post(take_finalize_lease),
        )
        .route(
            "/channels/{id}/segments/{segment}/finalize",
            axum::routing::post(finalize_segment),
        )
        .route(
            "/channels/{id}/segments/{segment}/amendments",
            axum::routing::post(register_amendments),
        )
        .route(
            "/channels/{id}/erasures",
            axum::routing::post(erase_thread).get(list_thread_erasures),
        )
        .route(
            "/channels/{id}/threads",
            axum::routing::post(register_thread),
        )
        .route(
            "/channels/{id}/threads/receipt",
            axum::routing::post(thread_receipt),
        )
        .route(
            "/channels/{id}/segments/{segment}/fold-lease",
            axum::routing::post(take_fold_lease),
        )
        .route(
            "/channels/{id}/segments/{segment}/fold",
            axum::routing::post(fold_segment),
        )
        .route(
            "/spaces/{id}/channels",
            axum::routing::get(list_space_channels),
        )
        .route(
            "/channels/{id}/join",
            axum::routing::post(join_channel).get(join_channel_head),
        )
        .route(
            "/documents/{id}/read-cursor",
            axum::routing::put(set_read_cursor),
        )
        .route("/push/key", axum::routing::get(get_push_key))
        .route("/push/subscriptions", axum::routing::post(subscribe))
        .route(
            "/push/subscriptions/{id}",
            axum::routing::delete(unsubscribe),
        )
        .route(
            "/channels/{id}/push-level",
            axum::routing::put(set_push_level),
        )
        .route("/limits", axum::routing::get(get_limits))
        .route("/activity", axum::routing::get(get_activity))
        .route("/read-cursors/mark-read", axum::routing::post(mark_read))
        .route(
            "/organizations",
            axum::routing::get(list_orgs).post(create_org),
        )
        .route(
            "/organizations/{id}",
            axum::routing::get(get_org)
                .patch(update_org)
                .delete(delete_org),
        )
        .route(
            "/organizations/{id}/members",
            axum::routing::post(add_member).get(list_members),
        )
        .route(
            "/organizations/{id}/members/{uid}",
            axum::routing::delete(remove_member).patch(update_member_role),
        )
        .route(
            "/organizations/{id}/recover/{uid}",
            axum::routing::post(recover_master_key),
        )
        .route("/ws", axum::routing::get(crate::ws::ws_upgrade))
        .route(
            "/calls/{call}/socket",
            axum::routing::get(crate::ws::call_upgrade),
        )
        .route("/call-rosters/{call}", axum::routing::get(call_roster))
        .layer(axum::extract::DefaultBodyLimit::max(
            usize::try_from(ambre_protocol::REQUEST_BODY_MAX.get()).unwrap_or(usize::MAX),
        ))
        .layer({
            let state = state.clone();
            axum::middleware::from_fn(
                move |req: axum::extract::Request, next: axum::middleware::Next| {
                    let state = Arc::clone(&state);
                    async move {
                        crate::middleware::rate_limit::rate_limit_inner(state, req, next).await
                    }
                },
            )
        })
}
