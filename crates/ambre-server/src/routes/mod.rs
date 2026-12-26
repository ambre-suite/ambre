/// The deletion of an account, and a departure from a document that stays.
mod account;
/// The answer bodies several routes share.
mod answers;
/// The sign-in routes: the provider exchange, the development sign-in and the refresh.
mod auth;
/// The avatar picture of an account: its link, its confirmation, its removal and its read.
mod avatar;
/// The roster of a call.
mod calls;
/// The routes of a space, its channels, their segments and their threads.
mod channels;
/// The routes of the members of a document, and of the role of one.
mod document_members;
/// The routes of the account, a document row and the search of a user.
mod documents;
/// The chain of key links of a document and a rotation with no removal.
mod key_links;
/// The routes of the master keys of an account.
mod keys;
/// The limits of the instance, as the relay answers them to a member.
mod limits;
/// The routes of the media a document holds.
mod media;
/// The membership entry a route carries, and the checks it passes.
mod membership_entry;
/// The routes of an organization, its members and its recovery.
mod orgs;
/// The push subscription of a device and the relay's copy of the levels.
mod push;
/// The routes of the read cursors and the activity of a channel.
mod read_cursors;
/// The router of every `/api` route.
mod router;
/// The routes of the open sessions of an account.
mod sessions;
/// The routes of the settings document of an account.
mod settings;
/// The routes that share a document and rotate its key.
mod share;
/// The routes of the snapshots and deltas a document syncs.
mod sync;
/// The routes of the trash of a user.
mod trash;

/// The route tests.
#[cfg(test)]
mod tests;

pub use account::{delete_account, deletion_plan, departure_head};
pub(crate) use answers::wire;
pub use answers::{DocumentRows, Done};
pub use auth::{auth_config, dev_login, oidc_callback, oidc_login, refresh};
pub use avatar::{avatar_upload_url, confirm_avatar, read_avatar, remove_avatar};
#[cfg(test)]
pub use calls::RosterQuery;
pub use calls::call_roster;
pub use channels::{
    accept_direct_request, close_segment, create_channel, create_direct_message,
    decline_direct_head, decline_direct_request, delete_channel, erase_thread, finalize_segment,
    fold_segment, join_channel, join_channel_head, list_channel_documents, list_direct_requests,
    list_member_channels, list_space_channels, list_thread_erasures, register_amendments,
    register_thread, take_finalize_lease, take_fold_lease, thread_receipt,
};
pub use document_members::{list_document_members, update_document_member_role};
#[cfg(test)]
pub use documents::{CreateDocumentRequest, RenameDocumentRequest};
pub use documents::{
    create_document, delete_document, get_document, get_pubkeys, list_documents, logout, me,
    rename_document, search_users,
};
pub use keys::{get_master_keys, rotate_master_keys, store_master_keys, store_post_quantum_keys};
pub use limits::get_limits;
pub use media::{media_confirm_upload, media_download_url, media_erase, media_upload_url};
pub use orgs::{
    add_member, create_org, delete_org, get_org, list_members, list_orgs, recover_master_key,
    remove_member, update_member_role, update_org,
};
pub use push::{get_push_key, set_push_level, subscribe, unsubscribe};
pub use read_cursors::{get_activity, mark_read, set_read_cursor};
pub use router::api_router;
pub use sessions::{end_other_sessions, end_session, list_sessions, name_session};
pub use settings::{claim_settings_document, get_settings_document};
pub use share::{
    invite_to_document, list_key_links, revoke_and_rotate, revoke_from_document,
    rotate_document_key,
};
pub(super) use share::{notify_removed, space_admin_of_public_meta};
#[cfg(test)]
pub use sync::ConfirmSnapshotRequest;
pub use sync::{
    confirm_snapshot, create_snapshot, get_deltas, get_snapshot_metadata, report_snapshot,
    snapshot_download_url, snapshot_upload_id, snapshot_upload_url,
};
pub use trash::{empty_trash, erase_document, list_trash, restore_document};
