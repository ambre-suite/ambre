use ambre_core::RefusalCode;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

/// Typed error covering all server failure modes.
///
/// Infrastructure errors (`Database`, `Redis`, `S3`) log the real cause
/// but return a generic "Internal server error" to the caller.
/// Application errors map to proper HTTP status codes and are forwarded.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Unauthorized")]
    Unauthorized,

    #[error("Bad request: {0}")]
    BadRequest(String),

    #[error("Payload too large: {0}")]
    PayloadTooLarge(String),

    /// The document waits in the trash of its owner, so no member reads or
    /// writes it (`SRV-454`). Only a member meets this answer: a stranger
    /// reads the document as absent (`SRV-005`).
    #[error("The document is in the trash")]
    InTrash,

    /// The write takes the owner of the document past the storage cap of the
    /// instance (`SRV-384`). The text names no figure: the caller may not be
    /// the owner whose bytes the cap counts.
    #[error("Storage full")]
    StorageFull,

    #[error("Session expired")]
    SessionExpired,

    /// The user ended this session from another one (`SRV-466`).
    #[error("Session ended")]
    SessionEnded,

    /// The account of this session is deleted (`SRV-479`).
    #[error("Account deleted")]
    AccountDeleted,

    #[error("Forbidden: insufficient role")]
    Forbidden,

    /// The session belongs to an account that has not registered its keys
    /// yet. Only the key setup routes accept it (`SRV-027`).
    #[error("Key setup required")]
    SetupRequired,

    #[error("Not found: {resource}")]
    NotFound { resource: Resource },

    #[error("Conflict: {detail}")]
    Conflict { detail: String },

    /// The caller reached a quota of a rolling window. It frees on its own,
    /// so the answer is a 429 that names the wait (`SRV-441`).
    #[error("Too many requests: {detail}")]
    TooManyRequests {
        detail: String,
        /// The wait until the quota frees one place, for `Retry-After`.
        retry_after: ambre_core::TimeSpan<ambre_core::Sec>,
    },

    #[error("Clock mismatch: expected {expected}, got {got}")]
    ClockMismatch {
        expected: ambre_protocol::messages::Seq<ambre_protocol::messages::DeltaAuthor>,
        got: ambre_protocol::messages::Seq<ambre_protocol::messages::DeltaAuthor>,
    },

    /// The document owes a rotation, so a frame under any key it held is
    /// refused (`SRV-123`).
    #[error("Rotation owed")]
    RotationOwed,

    /// A finalize lease locked the segment against deltas for good
    /// (`SRV-115`).
    #[error("Segment locked")]
    SegmentLocked,

    /// A member joined after the rotation read the members, so it would hold
    /// no copy of the new key (`SRV-167`). The client reads them again.
    #[error("The members changed since the rotation read them")]
    MembersChanged,

    /// The key an invitation wraps is no longer the document's current one
    /// (`SRV-168`).
    #[error("The document key changed since the invitation wrapped it")]
    KeyChanged,

    /// Another membership entry took the place this one was signed for
    /// (`SRV-104`). The client reads the log again and signs after it.
    #[error("The membership log moved since the entry was signed")]
    LogMoved,

    #[error("Invalid signature")]
    InvalidSignature,

    #[error("Unknown OIDC provider: {0}")]
    UnknownProvider(String),

    #[error("Database error: {0}")]
    Database(sqlx::Error),

    #[error("Redis error: {0}")]
    Redis(FaultText),

    #[error("S3 error: {0}")]
    S3(FaultText),

    #[error("Internal error: {0}")]
    Internal(String),

    #[error("Postcard decode error: {0}")]
    Decode(#[from] postcard::Error),

    #[error("OIDC error: {0}")]
    Oidc(String),
}

/// A write that names a deleted account finds no such user (`SRV-480`). The
/// register refuses it by a constraint, whichever table it reaches, so the one
/// conversion reads it for every query.
impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        let refused = e.as_database_error().and_then(|db| db.constraint());
        if let Some("account_is_deleted" | "users_deleted_holds_nothing") = refused {
            return Self::NotFound {
                resource: Resource::User,
            };
        }
        Self::Database(e)
    }
}

impl AppError {
    /// Whether the error comes from a store or a dependency rather than from
    /// the caller's request.
    pub(crate) fn is_infrastructure(&self) -> bool {
        matches!(
            self,
            AppError::Database(_)
                | AppError::Redis(_)
                | AppError::S3(_)
                | AppError::Decode(_)
                | AppError::Oidc(_)
                | AppError::Internal(_)
        )
    }

    /// The code a refusal of this error names, on the request path and on the
    /// socket alike (`SRV-182`, `SRV-183`). Every variant chooses one.
    pub(crate) fn code(&self) -> RefusalCode {
        match self {
            AppError::Unauthorized | AppError::SessionExpired => RefusalCode::Unauthorized,
            AppError::SessionEnded => RefusalCode::SessionEnded,
            AppError::AccountDeleted => RefusalCode::AccountDeleted,
            AppError::Forbidden => RefusalCode::Forbidden,
            AppError::SetupRequired => RefusalCode::SetupRequired,
            AppError::NotFound { .. } => RefusalCode::NotFound,
            AppError::Conflict { .. } => RefusalCode::Conflict,
            AppError::TooManyRequests { .. } => RefusalCode::RateLimited,
            AppError::ClockMismatch { .. } => RefusalCode::ClockMismatch,
            AppError::RotationOwed => RefusalCode::RotationOwed,
            AppError::SegmentLocked => RefusalCode::SegmentLocked,
            AppError::MembersChanged => RefusalCode::MembersChanged,
            AppError::KeyChanged => RefusalCode::KeyChanged,
            AppError::LogMoved => RefusalCode::LogMoved,
            AppError::InvalidSignature => RefusalCode::InvalidSignature,
            AppError::UnknownProvider(_) => RefusalCode::UnknownProvider,
            AppError::BadRequest(_) => RefusalCode::BadRequest,
            AppError::PayloadTooLarge(_) => RefusalCode::PayloadTooLarge,
            AppError::StorageFull => RefusalCode::StorageFull,
            AppError::InTrash => RefusalCode::InTrash,
            AppError::Database(_)
            | AppError::Redis(_)
            | AppError::S3(_)
            | AppError::Internal(_)
            | AppError::Decode(_)
            | AppError::Oidc(_) => RefusalCode::InternalError,
        }
    }

    /// The text a caller reads, on the request path and on the socket alike.
    /// An infrastructure error says only that the server failed, and its cause
    /// stays in the log (`SRV-096`).
    pub(crate) fn caller_message(&self) -> String {
        if self.is_infrastructure() {
            "Internal server error".to_string()
        } else {
            self.to_string()
        }
    }
}

/// What a 404 says is missing. Its word ends the refusal text the caller
/// reads, so a new kind of resource is a new variant, never a new spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Resource {
    Document,
    Snapshot,
    User,
    Organization,
    OrganizationMember,
    OrgMasterKey,
    Session,
    Channel,
    Space,
    Segment,
    Media,
    /// Push notifications, on a relay that sends none (`PUSH-006`).
    Push,
}

impl Resource {
    /// The words the refusal text names it by.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Snapshot => "snapshot",
            Self::User => "user",
            Self::Organization => "organization",
            Self::OrganizationMember => "organization member",
            Self::OrgMasterKey => "org master key",
            Self::Session => "session",
            Self::Channel => "channel",
            Self::Space => "space",
            Self::Segment => "segment",
            Self::Media => "media",
            Self::Push => "push",
        }
    }
}

impl std::fmt::Display for Resource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let code = self.code();
        let status =
            StatusCode::from_u16(code.status().get()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);

        // Log by severity. A 5xx is a genuine server fault (Redis/DB/S3/...) and
        // must be loud. A 4xx is client-caused (bad auth, not found, conflict)
        // and is routine, so it stays at debug to keep `error` meaningful.
        // A full storage answers 507 and is no fault of the relay.
        if status.is_server_error() && !matches!(self, AppError::StorageFull) {
            tracing::error!(error = %self, code = %code);
        } else {
            tracing::debug!(error = %self, code = %code);
        }

        let message = self.caller_message();
        // A quota that frees on its own names its wait (`SRV-441`).
        if let AppError::TooManyRequests { retry_after, .. } = &self {
            let wait = retry_after.get().max(1).to_string();
            return (
                status,
                [("Retry-After", wait)],
                ErrorBody::json(code, message),
            )
                .into_response();
        }

        (status, ErrorBody::json(code, message)).into_response()
    }
}

/// The body of every refusal: the code a client matches, and a message for
/// a person (`SRV-181`). The code is a word of one closed set (`SRV-182`).
#[derive(serde::Serialize)]
pub(crate) struct ErrorBody {
    pub error: RefusalCode,
    pub message: String,
}

impl ErrorBody {
    /// The refusal under `code`.
    pub(crate) fn json(code: RefusalCode, message: impl Into<String>) -> axum::Json<Self> {
        axum::Json(Self {
            error: code,
            message: message.into(),
        })
    }
}

/// The text of a store failure, with every identifier taken out (`ZK-030`).
///
/// A foreign error may echo the key it failed on: a store key or an object
/// key names a document, a user or a call. The gate of `ZK-030` reads the
/// type of a logged value, and a text hides the key from it. So the one
/// constructor replaces each run that spells an identifier with `<id>`. Such
/// a run is a UUID in any case, with or without its hyphens. It is also a run
/// of 32 hex digits or more, such as a content hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaultText(String);

impl FaultText {
    /// The failure of `what`, under the text of its `cause`, identifiers out.
    pub fn of(what: &str, cause: impl std::fmt::Display) -> Self {
        Self::redacted(&format!("{what}: {cause}"))
    }

    /// A failure the relay states alone, identifiers out.
    pub fn bare(what: &str) -> Self {
        Self::redacted(what)
    }

    /// `text`, each identifier replaced with `<id>`. A run of hex digits and
    /// hyphens is an identifier when it holds 32 hex digits or more.
    fn redacted(text: &str) -> Self {
        let mut out = String::with_capacity(text.len());
        let mut run = String::new();
        let flush = |run: &mut String, out: &mut String| {
            if run.chars().filter(char::is_ascii_hexdigit).count() >= 32 {
                out.push_str("<id>");
            } else {
                out.push_str(run);
            }
            run.clear();
        };
        for c in text.chars() {
            if c.is_ascii_hexdigit() || c == '-' {
                run.push(c);
            } else {
                flush(&mut run, &mut out);
                out.push(c);
            }
        }
        flush(&mut run, &mut out);
        Self(out)
    }
}

impl std::fmt::Display for FaultText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    /// `SRV-316`: a store failure keeps no identifier of the text
    /// its cause echoes: a UUID, hyphenated or not, or a content hash.
    #[test]
    fn a_fault_text_takes_every_identifier_out() {
        let doc = "0192f3a4-5b6c-7d8e-9fab-0123456789ab";
        let hash = "ab".repeat(32);
        let cause = format!(
            "NOPERM no access to doc:{{{doc}}}:dirty, dev/documents/{}/media/{hash}",
            doc.replace('-', "").to_uppercase()
        );
        let text = FaultText::of("dirty mark", cause).to_string();
        assert_eq!(
            text,
            "dirty mark: NOPERM no access to doc:{<id>}:dirty, dev/documents/<id>/media/<id>"
        );
        let plain = FaultText::bare("seq 42 at 2026-11-20, code ab-cd").to_string();
        assert_eq!(plain, "seq 42 at 2026-11-20, code ab-cd");
    }

    async fn extract_body(resp: Response) -> serde_json::Value {
        let body = resp.into_body();
        let bytes = to_bytes(body, usize::MAX).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn unauthorized_returns_401() {
        let r = AppError::Unauthorized.into_response();
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        let b = extract_body(r).await;
        assert_eq!(b["error"], "UNAUTHORIZED");
    }

    #[tokio::test]
    async fn session_expired_returns_401() {
        let r = AppError::SessionExpired.into_response();
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        let b = extract_body(r).await;
        assert_eq!(b["error"], "UNAUTHORIZED");
    }

    #[tokio::test]
    async fn forbidden_returns_403() {
        let r = AppError::Forbidden.into_response();
        assert_eq!(r.status(), StatusCode::FORBIDDEN);
        let b = extract_body(r).await;
        assert_eq!(b["error"], "FORBIDDEN");
    }

    #[tokio::test]
    async fn not_found_returns_404() {
        let r = AppError::NotFound {
            resource: Resource::Document,
        }
        .into_response();
        assert_eq!(r.status(), StatusCode::NOT_FOUND);
        let b = extract_body(r).await;
        assert_eq!(b["error"], "NOT_FOUND");
    }

    /// A resource reads by its words, so the refusal text is as it was.
    #[test]
    fn a_missing_resource_names_it_in_words() {
        let missing = |resource| AppError::NotFound { resource }.to_string();
        assert_eq!(missing(Resource::Document), "Not found: document");
        assert_eq!(
            missing(Resource::OrganizationMember),
            "Not found: organization member"
        );
        assert_eq!(missing(Resource::OrgMasterKey), "Not found: org master key");
    }

    #[tokio::test]
    async fn conflict_returns_409() {
        let r = AppError::Conflict {
            detail: "already exists".into(),
        }
        .into_response();
        assert_eq!(r.status(), StatusCode::CONFLICT);
        let b = extract_body(r).await;
        assert_eq!(b["error"], "CONFLICT");
    }

    #[tokio::test]
    async fn clock_mismatch_returns_409() {
        let r = AppError::ClockMismatch {
            expected: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(
                5,
            ),
            got: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(7),
        }
        .into_response();
        assert_eq!(r.status(), StatusCode::CONFLICT);
        let b = extract_body(r).await;
        assert_eq!(b["error"], "CLOCK_MISMATCH");
    }

    #[tokio::test]
    async fn invalid_signature_returns_422() {
        let r = AppError::InvalidSignature.into_response();
        assert_eq!(r.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let b = extract_body(r).await;
        assert_eq!(b["error"], "INVALID_SIGNATURE");
    }

    #[test]
    fn unknown_provider_returns_400() {
        let r = AppError::UnknownProvider("gitlab".into()).into_response();
        assert_eq!(r.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn payload_too_large_returns_413() {
        let r = AppError::PayloadTooLarge("blob exceeds 100 MiB".into()).into_response();
        assert_eq!(r.status(), StatusCode::PAYLOAD_TOO_LARGE);
        let b = extract_body(r).await;
        assert_eq!(b["error"], "PAYLOAD_TOO_LARGE");
    }

    #[tokio::test]
    async fn infrastructure_errors_return_internal_server_error_message() {
        for err in [
            AppError::Database(sqlx::Error::PoolTimedOut),
            AppError::Redis(crate::error::FaultText::bare("connection refused")),
            AppError::S3(crate::error::FaultText::bare("access denied")),
            AppError::Decode(postcard::Error::SerdeDeCustom),
        ] {
            let r = err.into_response();
            assert_eq!(r.status(), StatusCode::INTERNAL_SERVER_ERROR);
            let b = extract_body(r).await;
            assert_eq!(b["error"], "INTERNAL_ERROR");
            assert_eq!(b["message"], "Internal server error");
        }
    }

    #[tokio::test]
    async fn application_errors_return_their_message() {
        let r = AppError::NotFound {
            resource: Resource::User,
        }
        .into_response();
        let b = extract_body(r).await;
        assert_eq!(b["message"], "Not found: user");
    }

    #[tokio::test]
    async fn oidc_error_is_infrastructure_level() {
        let r = AppError::Oidc("provider timeout".into()).into_response();
        assert_eq!(r.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let b = extract_body(r).await;
        assert_eq!(b["error"], "INTERNAL_ERROR");
        assert_eq!(b["message"], "Internal server error");
    }

    #[test]
    fn database_from_sqlx_error() {
        use sqlx::Error as SqlxError;
        let e: AppError = SqlxError::PoolTimedOut.into();
        assert!(matches!(e, AppError::Database(_)));
    }

    #[test]
    fn decode_from_postcard_error() {
        let e: AppError = postcard::Error::SerdeDeCustom.into();
        assert!(matches!(e, AppError::Decode(_)));
    }
}
