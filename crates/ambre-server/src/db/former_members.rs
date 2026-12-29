// ambre-server/src/db/former_members.rs
// Who left a direct message, as its log names them (`ambre-spec-server.md section 3`).

use super::*;
use std::collections::HashMap;

/// A user who was in a channel and holds no row of it now (`SRV-504`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FormerMember {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
}

/// For each `meta` of `metas`, the users its log names who hold no row of it
/// now, by name then id (`SRV-504`). `user` is left out, and so is a deleted
/// account.
pub async fn former_members(
    pool: &PgPool,
    metas: &[Id<Document>],
    user: &Id<User>,
) -> Result<HashMap<Id<Document>, Vec<FormerMember>>, AppError> {
    if metas.is_empty() {
        return Ok(HashMap::new());
    }
    let ids: Vec<uuid::Uuid> = metas.iter().copied().map(id_to_uuid).collect();
    let entries: Vec<(uuid::Uuid, Vec<u8>)> = sqlx::query_as(
        "SELECT document_id, entry FROM document_membership_log WHERE document_id = ANY($1)",
    )
    .bind(&ids)
    .fetch_all(pool)
    .await?;
    // An entry this build cannot read names nobody: the listing stands.
    let (metas, users): (Vec<uuid::Uuid>, Vec<uuid::Uuid>) = entries
        .into_iter()
        .filter_map(|(meta, entry)| {
            let entry = ambre_core::Encoded::<ambre_core::EncodedLogEntry>::new(entry);
            let entry = ambre_protocol::MembershipEntry::decode(&entry).ok()?;
            Some((meta, id_to_uuid(entry.member)))
        })
        .unzip();
    let rows: Vec<(uuid::Uuid, uuid::Uuid, String)> = sqlx::query_as(
        "SELECT n.document_id, u.id, u.display_name \
         FROM (SELECT DISTINCT * FROM unnest($1::uuid[], $2::uuid[]) \
               AS named(document_id, user_id)) n \
         JOIN users u ON u.id = n.user_id \
         WHERE n.user_id <> $3 AND NOT EXISTS (SELECT 1 FROM document_members m \
           WHERE m.document_id = n.document_id AND m.user_id = n.user_id) \
         ORDER BY u.display_name, u.id",
    )
    .bind(&metas)
    .bind(&users)
    .bind(id_to_uuid(*user))
    .fetch_all(pool)
    .await?;
    let mut former: HashMap<Id<Document>, Vec<FormerMember>> = HashMap::new();
    for (meta, user_id, name) in rows {
        former
            .entry(uuid_row_to_id(meta))
            .or_default()
            .push(FormerMember {
                user_id: uuid_row_to_id(user_id),
                display_name: decode_display_name(name)?,
            });
    }
    Ok(former)
}
