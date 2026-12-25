use super::*;

/// Retrieves a refresh-token record from Redis.
///
/// Refresh keys follow the pattern `refresh:{SHA-256 of the token}` with fields `user_id` and
/// `signing_pubkey_hex`. Returns `None` when the token is unknown, expired, or
/// was revoked (logout / rotation).
pub async fn refresh_get(
    redis: &Client,
    token: &Credential<RefreshToken>,
) -> Result<Option<RefreshData>, AppError> {
    // `hgetall` returns field/value pairs; rustis deserializes them as a map.
    // (Reading into `Vec<String>` fails with "invalid type: sequence, expected a
    // string" because each pair is itself a sequence.)
    let fields: std::collections::HashMap<String, String> =
        crate::secrets::token::refresh_key(token, |key| redis.hgetall(key))
            .await
            .map_err(|e| AppError::Redis(crate::error::FaultText::of("refresh get failed", e)))?;

    if fields.is_empty() {
        return Ok(None);
    }

    let user_id = fields.get("user_id").cloned().unwrap_or_default();

    let user_id = ambre_core::Uuid::parse_str(&user_id)
        .map(Id::<User>::from_uuid)
        .map_err(|e| {
            AppError::Redis(crate::error::FaultText::of("invalid user_id in refresh", e))
        })?;

    // An absent field is a session without keys; a present one must parse.
    let signing_pubkey = fields
        .get("signing_pubkey_hex")
        .map(|hex| FixedBytes::<PublicKey>::from_hex(hex))
        .transpose()
        .map_err(|e| {
            AppError::Redis(crate::error::FaultText::of("invalid pubkey in refresh", e))
        })?;

    // Absent on a record written before the relay kept sessions (`SRV-471`).
    let session = fields
        .get("session_id")
        .map(|id| ambre_core::Uuid::parse_str(id).map(Id::<Session>::from_uuid))
        .transpose()
        .map_err(|e| {
            AppError::Redis(crate::error::FaultText::of("invalid session in refresh", e))
        })?;

    Ok(Some(RefreshData {
        user_id,
        signing_pubkey,
        session,
    }))
}

/// Writes the fields of a hash and its lifetime in one script, so no record
/// ever exists without its lifetime (`SRV-291`). Two commands left a window: a
/// relay that died between them kept the record for good.
///
/// - `KEYS[1]` = the record
/// - `ARGV[1]` = the lifetime, in seconds
/// - `ARGV[2..]` = field, value pairs
const HASH_WITH_TTL_LUA: &str = r#"
redis.call('HSET', KEYS[1], unpack(ARGV, 2))
redis.call('EXPIRE', KEYS[1], ARGV[1])
return 1
"#;

/// Creates a refresh-token record in Redis with the configured TTL.
pub async fn refresh_create(
    redis: &Client,
    token: &Credential<RefreshToken>,
    data: &RefreshData,
    ttl: TimeSpan<Sec>,
) -> Result<(), AppError> {
    let ttl_secs = ttl.get().to_string();
    let user_id = data.user_id.to_string();
    let signing_pubkey_hex = data.signing_pubkey.as_ref().map(FixedBytes::to_hex);
    let mut args = vec![ttl_secs.as_str(), "user_id", user_id.as_str()];
    if let Some(hex) = &signing_pubkey_hex {
        args.extend(["signing_pubkey_hex", hex.as_str()]);
    }
    let session = data.session.map(|id| id.to_string());
    if let Some(id) = &session {
        args.extend(["session_id", id.as_str()]);
    }
    crate::secrets::token::refresh_key(token, |key| {
        redis.eval::<i64>(HASH_WITH_TTL_LUA, [key], args)
    })
    .await
    .map_err(|e| AppError::Redis(crate::error::FaultText::of("refresh create", e)))?;
    Ok(())
}

/// Deletes a refresh-token record (logout, or the old token during rotation).
pub async fn refresh_delete(
    redis: &Client,
    token: &Credential<RefreshToken>,
) -> Result<(), AppError> {
    crate::secrets::token::refresh_key(token, |key| redis.del([key]))
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("refresh delete failed", e)))?;
    Ok(())
}

/// Claims a refresh-token record, returning `true` only for the caller that
/// actually removed the key.
///
/// `DEL` is atomic and reports how many keys it removed, so when several callers
/// race on the same token exactly one observes `1`. That caller owns the claim;
/// every other one observes `0` and must be rejected as a replay. A read then
/// an unchecked delete would let two callers of one token both renew.
pub async fn refresh_claim(
    redis: &Client,
    token: &Credential<RefreshToken>,
) -> Result<bool, AppError> {
    let removed: usize = crate::secrets::token::refresh_key(token, |key| redis.del([key]))
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("refresh claim del", e)))?;
    Ok(removed == 1)
}

/// Identity bound to a refresh token in Redis.
///
/// Kept as a simple struct so callers do not need to manually parse the flat
/// HGETALL response. Mirrors what a minted access JWT carries in its claims.
#[derive(Debug, Clone)]
pub struct RefreshData {
    pub user_id: Id<User>,
    /// `None` for an account that has not registered its keys (`SRV-027`).
    pub signing_pubkey: Option<FixedBytes<PublicKey>>,
    /// The session the token renews, `None` on a record written before the
    /// relay kept sessions (`SRV-471`).
    pub session: Option<Id<Session>>,
}

/// The key that refuses every refresh record of `user` with no session.
fn unnamed_ended_key(user: &Id<User>) -> String {
    format!("user:{{{user}}}:unnamed-ended")
}

/// Refuses from now on each refresh record of `user` that names no session
/// (`SRV-471`). The user ended every other device, and no list shows such a
/// record. The mark outlives the last of those records, then goes.
pub async fn end_unnamed_sessions(
    redis: &Client,
    user: &Id<User>,
    ttl: TimeSpan<Sec>,
) -> Result<(), AppError> {
    redis
        .set_with_options(
            unnamed_ended_key(user),
            "1",
            None,
            SetExpiration::Ex(ttl.get().max(1)),
        )
        .await
        .map(|_| ())
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("unnamed sessions end", e)))
}

/// Whether [`end_unnamed_sessions`] ran for `user`.
pub async fn unnamed_sessions_ended(redis: &Client, user: &Id<User>) -> Result<bool, AppError> {
    let found: usize = redis
        .exists([unnamed_ended_key(user)])
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("unnamed sessions read", e)))?;
    Ok(found > 0)
}

/// Stores OIDC authorization state in Redis with a 10-minute TTL.
///
/// The state is keyed by the CSRF token secret so it can be retrieved
/// during the callback to validate the PKCE verifier and nonce.
pub async fn oidc_state_set(
    redis: &Client,
    csrf_state: &ambre_core::Credential<ambre_core::OidcState>,
    provider: ambre_core::OidcProvider,
    auth_state: &OidcAuthState,
) -> Result<(), AppError> {
    // The script takes its copy of the key and of the verifier before it is
    // sent. The record and its lifetime are one script, as for a refresh
    // record (`SRV-291`).
    crate::secrets::token::oidc_state_key(csrf_state, |key| {
        auth_state.pkce_verifier_secret.present_stored(|verifier| {
            redis.eval::<i64>(
                HASH_WITH_TTL_LUA,
                [key],
                [
                    "600",
                    "pkce_verifier",
                    verifier,
                    "nonce",
                    auth_state.nonce.secret().as_str(),
                    // The provider the state was opened with: the callback of
                    // another one refuses it (`SRV-407`).
                    "provider",
                    provider.as_str(),
                ],
            )
        })
    })
    .await
    .map_err(|e| AppError::Redis(crate::error::FaultText::of("oidc state set", e)))?;
    Ok(())
}

/// Reads a hash and deletes it in one step: two callers never both read it.
/// Inside a script, `HGETALL` gives the flat list of fields and values.
const HASH_TAKE_LUA: &str = r#"
local fields = redis.call('HGETALL', KEYS[1])
redis.call('DEL', KEYS[1])
return fields
"#;

/// Retrieves and deletes OIDC authorization state from Redis, in one script.
///
/// Returns the PKCE verifier and the nonce on success. It refuses a state
/// that expired, that another caller took, or that another provider opened
/// (`SRV-407`, audit `W614`). The code and its verifier then never reach the
/// token endpoint of a provider that did not issue them.
pub async fn oidc_state_take(
    redis: &Client,
    csrf_state: &ambre_core::Credential<ambre_core::OidcState>,
    provider: ambre_core::OidcProvider,
) -> Result<OidcAuthState, AppError> {
    // The script takes its copy of the key before it is sent.
    let flat: Vec<String> = crate::secrets::token::oidc_state_key(csrf_state, |key| {
        redis.eval::<Vec<String>>(HASH_TAKE_LUA, [key], Vec::<String>::new())
    })
    .await
    .map_err(|e| AppError::Redis(crate::error::FaultText::of("oidc state take", e)))?;
    let fields: std::collections::HashMap<&str, &str> = flat
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[name, value]| (name.as_str(), value.as_str()))
        .collect();

    if fields.is_empty() || fields.get("provider").copied() != Some(provider.as_str()) {
        return Err(AppError::SessionExpired);
    }

    let verifier = fields
        .get("pkce_verifier")
        .copied()
        .unwrap_or_default()
        .to_owned();
    let nonce = fields.get("nonce").copied().unwrap_or_default().to_owned();

    Ok(OidcAuthState {
        pkce_verifier_secret: ambre_core::Confidential::<OidcSecret>::new(verifier),
        nonce: openidconnect::Nonce::new(nonce),
    })
}
