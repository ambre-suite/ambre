//! The two post-quantum public keys an account holds beside its classical
//! pair (`SRV-410`). An account set up before they existed holds none.

use super::*;

/// The X-Wing key and the ML-DSA-65 key of an account, each `None` until the
/// account registers it.
#[derive(Debug)]
pub struct PostQuantumKeys {
    pub xwing: Option<FixedBytes<ambre_core::XWingPublicKey>>,
    pub mldsa: Option<FixedBytes<ambre_core::MlDsaPublicKey>>,
}

/// The post-quantum keys of `user_id`. An account the store does not hold
/// reads as one that holds none: the caller reads the account row first.
///
/// # Errors
///
/// A database error, or a stored key of another width than its role.
pub async fn post_quantum_keys(
    pool: &PgPool,
    user_id: &Id<User>,
) -> Result<PostQuantumKeys, AppError> {
    let row = sqlx::query("SELECT xwing_pubkey, mldsa_pubkey FROM users WHERE id = $1")
        .bind(id_to_uuid(*user_id))
        .fetch_optional(pool)
        .await?;
    let Some(row) = row else {
        return Ok(PostQuantumKeys {
            xwing: None,
            mldsa: None,
        });
    };
    Ok(PostQuantumKeys {
        xwing: decode(row.try_get("xwing_pubkey")?)?,
        mldsa: decode(row.try_get("mldsa_pubkey")?)?,
    })
}

/// A stored key of the role `R`, or `None` for a NULL column. Any other width
/// is a decode error, as for the classical keys.
pub(super) fn decode<R: ambre_core::FixedRole>(
    bytes: Option<Vec<u8>>,
) -> Result<Option<FixedBytes<R>>, sqlx::Error> {
    bytes
        .map(|bytes| FixedBytes::from_slice(&bytes))
        .transpose()
        .map_err(|e| sqlx::Error::Decode(Box::new(e)))
}
