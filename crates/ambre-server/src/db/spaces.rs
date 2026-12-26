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

/// Every space whose document holds a row of `user`, by identifier
/// (`SRV-216`). One whose delete began is left out (`SRV-487`).
pub async fn list_member_spaces(
    pool: &PgPool,
    user: &Id<User>,
) -> Result<Vec<Id<Space>>, AppError> {
    let ids: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT s.id FROM spaces s JOIN document_members m ON m.document_id = s.id \
         WHERE m.user_id = $1 \
           AND NOT EXISTS (SELECT 1 FROM document_deletions x WHERE x.document_id = s.id) \
         ORDER BY s.id",
    )
    .bind(id_to_uuid(*user))
    .fetch_all(pool)
    .await?;
    Ok(ids.into_iter().map(uuid_row_to_id).collect())
}

/// Every user holding a row of `document`, when it is a space; none for any
/// other document (`SRV-218`).
pub async fn space_members(
    pool: &PgPool,
    document: &Id<Document>,
) -> Result<Vec<Id<User>>, AppError> {
    let ids: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT m.user_id FROM spaces s JOIN document_members m ON m.document_id = s.id \
         WHERE s.id = $1 ORDER BY m.user_id",
    )
    .bind(id_to_uuid(*document))
    .fetch_all(pool)
    .await?;
    Ok(ids.into_iter().map(uuid_row_to_id).collect())
}

/// The channels the relay holds as public in `space`, by identifier.
pub async fn list_space_public_channels(
    pool: &PgPool,
    space: &Id<Space>,
) -> Result<Vec<Id<Channel>>, AppError> {
    let ids: Vec<uuid::Uuid> =
        sqlx::query_scalar("SELECT id FROM channels WHERE space_id = $1 AND is_public ORDER BY id")
            .bind(id_to_uuid(*space))
            .fetch_all(pool)
            .await?;
    Ok(ids.into_iter().map(uuid_row_to_id).collect())
}
