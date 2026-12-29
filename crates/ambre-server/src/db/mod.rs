use crate::error::AppError;
use ambre_core::FixedBytes;
use ambre_core::id::{
    Channel, Document, Id, Lease, Message, Meta, Org, Segment, Snapshot, Space, User,
};
use sqlx::{PgPool, Row};

// Query functions are split by domain into sibling modules; each reaches the
// shared imports and the private uuid bridges of `decode` via `use super::*`.
// All items are re-globbed so every `db::*` path stays valid.
/// The deletion of an account.
mod account;
/// The avatar picture of an account: the id of its current object.
mod avatar;
/// The one read of a call the database answers: its channel's membership.
mod calls;
/// The membership of a channel, its direct messages and its deletion.
mod channel_membership;
/// The queries of a space, its channels, their segments and their threads.
mod channels;
/// The consent of a member added to a direct message, and the caps of an account.
mod consent;
/// The queries of the snapshots and the media of a document.
mod content;
/// The bridges between a stored column and the typed value a row holds.
mod decode;
/// The queries of the delta index, its inline tail and its trim.
mod deltas;
/// The queries of a document row, its creation and its deletion.
mod documents;
/// Who left a direct message, as its log names them.
mod former_members;
/// The queries of the rotation of a document key and its chain of links.
mod key_rotation;
/// How many rows one query may return.
mod limit;
/// The queries of the members of a document and their log.
mod members;
/// The queries of an organization, its members and its recovery.
mod orgs;
/// The two post-quantum public keys of an account.
mod post_quantum;
/// The push subscriptions of each device and the relay's copy of the levels.
mod push;
/// The queries of the read cursors and the activity of a channel.
mod read_cursors;
/// The retention record and the documents it expires.
mod retention;
/// The leases that finalize and fold a closed segment.
mod segment_leases;
/// The sessions of an account, one row per sign-in.
mod sessions;
/// The queries of the settings document of a user.
mod settings;
/// The register of the spaces.
mod spaces;
/// The bytes the storage cap counts for an account.
mod storage;
/// The state of a document in the trash, and the marks of its erasure.
mod trash;
/// The queries of an account, its sign-in and its keys.
mod users;

pub use account::{
    Asked, SharedDocuments, account_deleted, delete_account, due_account_erasures,
    end_account_erasure, holdings, sole_owned_orgs,
};
pub use avatar::{avatar_of, readable_avatar, set_avatar};
pub use calls::is_channel_member;
pub use channel_membership::{
    DirectMessage, NewDirectMessage, add_channel_member_if_absent, channel_departures,
    channel_document_kind, channel_place, find_or_create_direct_message,
    private_channels_of_member,
};
pub use channels::{
    NewChannel, ThreadErasureRow, channel_of_document, close_segment, documents_sharing_members,
    get_channel, held_thread, list_channel_documents, list_member_channels, list_thread_erasures,
    member_role, record_lock, record_thread_erasures, register_amendments, register_channel,
    register_thread, retired_unlocked_segments, segment_locked, standing_role,
};
use channels::{decode_kind, insert_channel_document};
#[cfg(test)]
pub use consent::{CHANNELS_PER_ACCOUNT, DIRECT_MESSAGES_PER_DAY, PENDING_REQUESTS_PER_ACCOUNT};
pub use consent::{
    Consent, InvitePlace, accept_direct_request, decline_direct_request, list_direct_requests,
    pending_direct_head, pending_direct_meta,
};
#[cfg(test)]
pub(super) use content::vouched_by;
pub use content::{
    Deltas, DigestPin, MediaErase, SignedConfirmation, SnapshotStatus, Snapshots, confirm_snapshot,
    create_snapshot, delete_snapshot, document_holds_media, drop_pending_snapshot,
    erase_media_claim, find_compactable_snapshots, get_latest_snapshot, get_reference_snapshot,
    get_snapshot, insert_media, outlives_its_member, pin_upload_digest, served_horizon,
    standing_snapshots,
};
use decode::{
    PgId, PgKey, PgOptBytes, PgOptId, PgOptSeq, PgOptState, PgTimeLeft, decode_clock,
    decode_display_name, decode_display_names, decode_doc_type, decode_exchange_key, decode_key_id,
    decode_member_count, decode_opt_exchange_key, decode_opt_key, decode_role, decode_role_opt,
    decode_salt, decode_seq, uuid_row_to_id,
};
pub(crate) use decode::{decode_key, id_to_uuid};
pub use deltas::{
    InlineCap, InlineInsert, NewUpdate, UpdateRow, attach_wire, durable_seq, get_clock_state,
    get_updates_after, idle_inline_documents, insert_inline_update, insert_update,
    lock_inline_tail, point_rows_at_batch, purge_superseded_updates,
};
pub use documents::{
    DocumentRow, DocumentRows, Insertion, Shelf, begin_deletion, create_document, delete_document,
    delete_late_deltas, end_deletion, get_document, list_documents_for_user, pending_deletions,
    rename_document,
};
pub use former_members::{FormerMember, former_members};
pub use key_rotation::{
    Rotation, document_key_links, revoke_and_rotate, rotate_document_keys, rotation_owed,
};
pub use limit::{QueryLimit, clamped_limit};
pub use members::{
    ChannelRemoval, Claim, LogEntry, NewMember, RemovalEntries, Removed, SignedChannels,
    SpaceLeave, add_document_member, document_claim, get_document_member, holds_owner,
    invite_document_member, list_document_members, membership_log, remove_document_member,
    update_document_member_role,
};
use members::{
    access_document, append_entry, delete_member, lock_document, record_removal, upsert_member,
};
#[cfg(test)]
pub use orgs::ShareTotal;
pub use orgs::{
    OrgMemberRow, OrgMembershipRow, OrgName, OrganizationRow, ShamirParams, ShareThreshold,
    add_org_member, create_organization, delete_organization, get_member_escrowed_key,
    get_org_member, get_organization, list_org_members, list_user_organizations, log_org_recovery,
    remove_org_member, update_org_member_role, update_organization,
};
use post_quantum::decode as decode_opt_role;
pub use post_quantum::post_quantum_keys;
pub use push::{
    PushTarget, drop_subscription, owns_subscription, push_targets, set_push_level,
    subscribe_device, unsubscribe_device,
};
pub use read_cursors::{ActivityRow, channel_activity, set_read_cursor, set_read_cursors};
pub use retention::{clear_retention, expired_documents, record_retention, retention_set_at};
pub use segment_leases::{
    FinalizeLease, FoldLease, FoldTerms, LeaseTerms, commit_finalization, commit_fold, settle_fold,
    take_finalize_lease, take_fold_lease,
};
pub use sessions::{
    Caller, SignedIn, close_session, end_other_sessions, end_session, list_sessions, name_session,
    open_session, purge_sessions, session_is_live, use_session,
};
pub use settings::{SettingsClaim, claim_settings_document, settings_document};
pub use spaces::{is_space, list_member_spaces, list_space_public_channels, register_space};
pub use storage::{
    Unsized, record_size, stored_bytes_of_owner, stored_bytes_of_user, unsized_blobs,
};
pub use trash::{
    Erased, Erasure, Restore, begin_erasure, decides, members_of, restore_document, trash_document,
    trash_reach,
};
use trash::{decided, waits};
pub(super) use users::map_email_conflict;
pub use users::{
    DevKeys, EmailProof, OidcSignIn, ReclaimNotice, UserRow, UserSearch, Validated,
    address_standing, dev_upsert_user, get_user, get_user_by_email, replace_master_key,
    search_users, sign_in_from_oidc,
};
#[cfg(test)]
pub use users::{create_user, upsert_user_from_oidc};

/// The queries of the store against a live database.
#[cfg(test)]
mod tests;
