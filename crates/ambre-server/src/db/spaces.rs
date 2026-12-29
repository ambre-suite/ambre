// ambre-server/src/db/spaces.rs
// The register of the spaces: which documents are one, and who holds a row of
// it (`ambre-spec-server.md` section 3).

use super::*;

/// Hold `space` as a space. A second registration changes nothing.
pub async fn register_space(pool: &PgPool, space: &Id<Space>) -> Result<(), AppError> {
    sqlx::query("INSERT INTO spaces (id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(id_to_uuid(*space))
        .execute(pool)
        .await?;
    Ok(())
}

/// Whether the relay holds `space` as a space.
pub async fn is_space(pool: &PgPool, space: &Id<Space>) -> Result<bool, AppError> {
    let held = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM spaces WHERE id = $1)")
        .bind(id_to_uuid(*space))
        .fetch_one(pool)
        .await?;
    Ok(held)
}

/// Every space whose document holds a row of `user`, by identifier
/// (`SRV-216`). One in the trash, or whose delete began, is left out
/// (`SRV-487`).
pub async fn list_member_spaces(
    pool: &PgPool,
    user: &Id<User>,
) -> Result<Vec<Id<Space>>, AppError> {
    let ids: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT s.id FROM spaces s JOIN document_members m ON m.document_id = s.id \
         JOIN documents d ON d.id = s.id \
         WHERE m.user_id = $1 AND d.trashed_at IS NULL \
           AND NOT EXISTS (SELECT 1 FROM document_deletions x WHERE x.document_id = s.id) \
         ORDER BY s.id",
    )
    .bind(id_to_uuid(*user))
    .fetch_all(pool)
    .await?;
    Ok(ids.into_iter().map(uuid_row_to_id).collect())
}

/// The channels the relay holds as public in `space`, by identifier, each
/// with the shelf it stands on.
pub async fn list_space_public_channels(
    pool: &PgPool,
    space: &Id<Space>,
) -> Result<Vec<(Id<Channel>, super::Shelf)>, AppError> {
    let rows: Vec<(uuid::Uuid, bool)> = sqlx::query_as(
        "SELECT c.id, COALESCE(d.trashed_at IS NOT NULL, false) FROM channels c \
         LEFT JOIN channel_documents k ON k.channel_id = c.id AND k.kind = 'meta' \
         LEFT JOIN documents d ON d.id = k.document_id \
         WHERE c.space_id = $1 AND c.is_public ORDER BY c.id",
    )
    .bind(id_to_uuid(*space))
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, trashed)| {
            let shelf = if trashed {
                super::Shelf::Trash
            } else {
                super::Shelf::Live
            };
            (uuid_row_to_id(id), shelf)
        })
        .collect())
}
