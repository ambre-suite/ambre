// ambre-server/src/db/avatar.rs
// The avatar picture of an account: the id of its current object
// (`ambre-spec-profile.md section 3`).

use super::*;
use ambre_core::id::Avatar;

/// The id of the picture `user` set, or `None` for the initials.
pub async fn avatar_of(pool: &PgPool, user: &Id<User>) -> Result<Option<Id<Avatar>>, AppError> {
    let found: Option<Option<uuid::Uuid>> =
        sqlx::query_scalar("SELECT avatar FROM users WHERE id = $1")
            .bind(id_to_uuid(*user))
            .fetch_optional(pool)
            .await?;
    Ok(found.flatten().map(uuid_row_to_id))
}

/// Points the account of `user` at the picture `avatar`, or at none, and
/// answers the id it held before. The row lock orders two confirmations, so
/// each reads the pointer the other wrote.
pub async fn set_avatar(
    pool: &PgPool,
    user: &Id<User>,
    avatar: Option<&Id<Avatar>>,
) -> Result<Option<Id<Avatar>>, AppError> {
    let uid = id_to_uuid(*user);
    let mut tx = pool.begin().await?;
    let current: Option<Option<uuid::Uuid>> =
        sqlx::query_scalar("SELECT avatar FROM users WHERE id = $1 FOR UPDATE")
            .bind(uid)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(current) = current else {
        return Err(AppError::NotFound {
            resource: crate::error::Resource::User,
        });
    };
    sqlx::query("UPDATE users SET avatar = $2 WHERE id = $1")
        .bind(uid)
        .bind(avatar.map(|id| id_to_uuid(*id)))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(current.map(uuid_row_to_id))
}

/// The id of the picture of `owner` that `caller` may read, or `None`.
///
/// The owner reads their own. Any other caller reads it only while they are a
/// member of a document where the owner holds an accepted membership. A
/// pending membership, such as a request for a direct message, shows nothing
/// (`PROFILE-009`). An owner with no picture answers `None` too, so the
/// caller cannot tell the two apart.
pub async fn readable_avatar(
    pool: &PgPool,
    caller: &Id<User>,
    owner: &Id<User>,
) -> Result<Option<Id<Avatar>>, AppError> {
    let found: Option<Option<uuid::Uuid>> = sqlx::query_scalar(
        "SELECT u.avatar FROM users u WHERE u.id = $2 AND (u.id = $1 OR EXISTS ( \
           SELECT 1 FROM document_members mine \
           JOIN document_members theirs ON theirs.document_id = mine.document_id \
           WHERE mine.user_id = $1 AND theirs.user_id = $2 AND NOT theirs.pending))",
    )
    .bind(id_to_uuid(*caller))
    .bind(id_to_uuid(*owner))
    .fetch_optional(pool)
    .await?;
    Ok(found.flatten().map(uuid_row_to_id))
}
