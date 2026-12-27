//! The one read of a call the database answers: the membership of its channel
//! (`ambre-spec-call-media.md` section 3). The state of a call lives in the ephemeral store
//! under a time to live, and no table holds a call (`SRV-250`).

use super::*;

/// Whether `user` is a member of `channel`: a member row on its `meta` document (`SRV-047`).
/// A channel in the trash has none.
///
/// # Errors
/// A database error.
pub async fn is_channel_member(
    pool: &PgPool,
    channel: &Id<Channel>,
    user: &Id<User>,
) -> Result<bool, AppError> {
    let found: Option<i32> = sqlx::query_scalar(concat!(
        "SELECT 1 FROM channel_documents k JOIN documents d ON d.id = k.document_id \
         JOIN document_members m ON m.document_id = k.document_id \
         WHERE k.channel_id = $1 AND k.kind = 'meta' AND m.user_id = $2 AND NOT m.pending \
           AND NOT ",
        waits!()
    ))
    .bind(id_to_uuid(*channel))
    .bind(id_to_uuid(*user))
    .fetch_optional(pool)
    .await?;
    Ok(found.is_some())
}
