//! S3 utilities -- presigned URLs, object keys, delta flusher.
//!
//! ## S3 Lifecycle Policies
//!
//! Recommended lifecycle rules for messaging segments (> 12 months):
//!
//! ```json
//! {
//!   "Rules": [
//!     {
//!       "Id": "expire-old-messaging-segments",
//!       "Filter": { "Prefix": "<s3_env_prefix>/documents/*/deltas/" },
//!       "Status": "Enabled",
//!       "Expiration": { "Days": 365 }
//!     },
//!     {
//!       "Id": "expire-old-snapshots",
//!       "Filter": { "Prefix": "<s3_env_prefix>/documents/*/snapshots/" },
//!       "Status": "Enabled",
//!       "Expiration": { "Days": 365 }
//!     }
//!   ]
//! }
//! ```
//!
//! These are applied at the S3 bucket level (AWS Console / Terraform / Pulumi).
//! They complement the server-side snapshot compaction which keeps at most
//! 10 snapshots per document in PostgreSQL.
//!
//! ## S3 CORS
//!
//! The browser puts and fetches media through the presigned links itself.
//! So the bucket must allow `PUT` and `GET` from the application's origin.
//! Without that rule, every picture upload fails in the browser. Neither
//! Garage nor AWS S3 allows an origin by default; the local stack sets the
//! rule in `scripts/garage_init.py`.
//!
//! ## The public endpoint
//!
//! A client may reach object storage at another address than the relay does,
//! through a reverse proxy under the origin of the page. `S3_PUBLIC_ENDPOINT`
//! names that address. The relay still signs for the address of `S3_ENDPOINT`,
//! then moves the link under the public one (`SRV-265`). The proxy forwards
//! each request with the path after its base, and the host of `S3_ENDPOINT`,
//! which the signature covers. The dev container stack serves the store so,
//! under `/s3/` of its HTTPS origin (`Trunk.toml`).

use ambre_core::Count;
use aws_sdk_s3::Client as S3Client;
use aws_sdk_s3::presigning::{PresignedRequest, PresigningConfig};
use axum::http::Uri;
use axum::http::uri::PathAndQuery;
use rustis::commands::ScanOptions;
use rustis::commands::{GenericCommands, ListCommands};
use std::marker::PhantomData;
use std::time::Duration;

use ambre_core::id::{Document, Id, Snapshot};

use crate::error::AppError;
use crate::payload::StoredPayload;
use crate::redis_keys::{DocKey, FlushLock, PendingKey};
use ambre_core::{Instant, Sec, TimeSpan, UnixSec};

mod sealed {
    /// Closes [`super::StoreTextKind`]: every kind lives in this module.
    pub trait Sealed {}
}

/// The marker of one kind of text the object store names a place with.
/// Sealed: the three kinds below are the whole set.
pub trait StoreTextKind: sealed::Sealed + 'static {
    /// The name `Debug` prints, as the hand-written type printed its own.
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames>;
}

/// A text the object store names a place with, of the kind `K`. Each kind is
/// its own type, so a bucket never takes the place of a key prefix in one
/// signature. The constructor checks nothing: no kind carries a rule.
pub struct StoreText<K: StoreTextKind> {
    text: String,
    kind: PhantomData<fn() -> K>,
}

impl<K: StoreTextKind> StoreText<K> {
    /// Wraps the text.
    pub fn new(text: String) -> Self {
        Self {
            text,
            kind: PhantomData,
        }
    }

    /// The text, as the object store's client takes it.
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

// By hand, every impl below: a derive would bound the marker, which has no
// value to clone or compare.

impl<K: StoreTextKind> Clone for StoreText<K> {
    fn clone(&self) -> Self {
        Self::new(self.text.clone())
    }
}

impl<K: StoreTextKind> PartialEq for StoreText<K> {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl<K: StoreTextKind> Eq for StoreText<K> {}

/// `NAME("...")`, as the derived `Debug` of the hand-written type printed
/// it.
impl<K: StoreTextKind> std::fmt::Debug for StoreText<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple(K::NAME.as_str()).field(&self.text).finish()
    }
}

impl<K: StoreTextKind> std::fmt::Display for StoreText<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The prefix every object key of one deployment starts with, read from
/// `S3_ENV_PREFIX` (for example `dev-ambre`). Two deployments can share one
/// bucket without sharing a key.
pub enum EnvPrefix {}

impl sealed::Sealed for EnvPrefix {}
impl StoreTextKind for EnvPrefix {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("EnvPrefix");
}

/// The bucket the relay keeps every object in, read from `S3_BUCKET`.
pub enum BucketName {}

impl sealed::Sealed for BucketName {}
impl StoreTextKind for BucketName {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("BucketName");
}

/// A key prefix inside the bucket: every key under it starts with it.
/// [`format_s3_document_prefix`] builds the one prefix a delete sweeps.
pub enum S3Prefix {}

impl sealed::Sealed for S3Prefix {}
impl StoreTextKind for S3Prefix {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("S3Prefix");
}

/// S3 object key for a snapshot blob.
pub fn format_s3_snapshot_key(
    env_prefix: &StoreText<EnvPrefix>,
    document_id: &Id<Document>,
    snapshot_id: &Id<Snapshot>,
) -> ambre_core::ObjectKey {
    ambre_core::ObjectKey::new(format!(
        "{env_prefix}/documents/{document_id}/snapshots/{snapshot_id}"
    ))
}

/// S3 object key for a delta blob (zero-padded seq).
pub fn format_s3_delta_key(
    env_prefix: &StoreText<EnvPrefix>,
    document_id: &Id<Document>,
    seq: ambre_core::Seq<ambre_core::Relay>,
) -> ambre_core::ObjectKey {
    let seq = seq.get();
    ambre_core::ObjectKey::new(format!(
        "{env_prefix}/documents/{document_id}/deltas/{seq:010}"
    ))
}

/// S3 object key a recorded snapshot is copied to, on a store that does not
/// verify the digest a link signs. No link ever names a key of this branch,
/// so a later put through the upload link leaves the copy whole (`SRV-315`).
/// It stays under the document prefix, so a delete of the document removes it.
pub fn format_s3_kept_snapshot_key(
    env_prefix: &StoreText<EnvPrefix>,
    document_id: &Id<Document>,
    snapshot_id: &Id<Snapshot>,
) -> ambre_core::ObjectKey {
    ambre_core::ObjectKey::new(format!(
        "{env_prefix}/documents/{document_id}/kept/{snapshot_id}"
    ))
}

/// Validates that a client-supplied snapshot `s3_key` actually belongs to the
/// document the caller is authorized on. The check runs before the key is
/// persisted and later handed back as a presigned download URL.
///
/// Without this, a writer could register a snapshot row whose `s3_key` points at
/// another document's object (`.../documents/{other}/snapshots/...`). Any member
/// of THIS document could then obtain a presigned URL for that foreign blob
/// (cross-document IDOR). We require the exact per-document snapshot prefix and a
/// single object id in its canonical form (which also rejects `../`
/// traversal).
///
/// The key names the id the relay minted for the upload link, which the blob
/// seals (`SRV-247`). The id comes back only from the key's canonical form,
/// so one id has one key.
pub fn snapshot_id_of_key(
    env_prefix: &StoreText<EnvPrefix>,
    document_id: &Id<Document>,
    s3_key: &ambre_core::ObjectKey,
) -> Option<Id<Snapshot>> {
    let expected_prefix = format!("{env_prefix}/documents/{document_id}/snapshots/");
    let id = Id::<Snapshot>::parse_str(s3_key.as_str().strip_prefix(&expected_prefix)?).ok()?;
    (format_s3_snapshot_key(env_prefix, document_id, &id) == *s3_key).then_some(id)
}

/// S3 object key for an encrypted media blob (content-addressed by hash).
pub fn format_s3_media_key(
    env_prefix: &StoreText<EnvPrefix>,
    document_id: &Id<Document>,
    content_hash: &ambre_core::Validated<ambre_core::ContentHash>,
) -> ambre_core::ObjectKey {
    let content_hash = content_hash.as_str();
    ambre_core::ObjectKey::new(format!(
        "{env_prefix}/documents/{document_id}/media/{content_hash}"
    ))
}

/// The base a client reaches object storage through, read from
/// `S3_PUBLIC_ENDPOINT`: a scheme, a host, and an optional path prefix.
///
/// A presigned link keeps its path and its query under this base. The proxy
/// there forwards the request with the host of `S3_ENDPOINT`, so the
/// signature still holds (`SRV-265`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicEndpoint {
    base: Uri,
}

/// Why an address is refused as a [`PublicEndpoint`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublicEndpointRefusal {
    /// The scheme is neither `http` nor `https`, or the address has none.
    Scheme,
    /// The address names no host.
    Host,
    /// The address carries a query, which a link replaces with its own.
    Query,
}

impl std::fmt::Display for PublicEndpointRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Scheme => "a public endpoint starts with http:// or https://",
            Self::Host => "a public endpoint names a host",
            Self::Query => "a public endpoint carries no query",
        })
    }
}

impl std::error::Error for PublicEndpointRefusal {}

impl PublicEndpoint {
    /// The base `base`, once it names an HTTP scheme and a host, and no query.
    ///
    /// # Errors
    ///
    /// [`PublicEndpointRefusal`] names the part of `base` that breaks the rule.
    pub fn new(base: Uri) -> Result<Self, PublicEndpointRefusal> {
        let scheme = base.scheme_str();
        if scheme != Some("http") && scheme != Some("https") {
            return Err(PublicEndpointRefusal::Scheme);
        }
        if base.authority().is_none() {
            return Err(PublicEndpointRefusal::Host);
        }
        if base.query().is_some() {
            return Err(PublicEndpointRefusal::Query);
        }
        Ok(Self { base })
    }

    /// The link `signed`, moved under this base. It takes the scheme, the
    /// host and the path prefix of the base, then the path and the query of
    /// `signed`.
    ///
    /// # Errors
    ///
    /// [`AppError::S3`] when the parts do not join into an address, which a
    /// base [`PublicEndpoint::new`] admitted and a signed path never cause.
    fn rebase(&self, signed: &Uri) -> Result<Uri, AppError> {
        let prefix = self.base.path().trim_end_matches('/');
        let path = signed.path();
        let joined = match signed.query() {
            Some(query) => format!("{prefix}{path}?{query}"),
            None => format!("{prefix}{path}"),
        };
        let path_and_query = PathAndQuery::try_from(joined)
            .map_err(|e| AppError::S3(crate::error::FaultText::of("public link path", e)))?;
        let mut parts = self.base.clone().into_parts();
        parts.path_and_query = Some(path_and_query);
        Uri::from_parts(parts)
            .map_err(|e| AppError::S3(crate::error::FaultText::of("public link", e)))
    }
}

/// The link a client receives for the presigned `request`: under
/// `public` when the deployment names one, as signed otherwise.
fn published_link(
    request: &PresignedRequest,
    public: Option<&PublicEndpoint>,
) -> Result<ambre_core::Credential<ambre_core::PresignedUrl>, AppError> {
    let Some(public) = public else {
        return Ok(ambre_core::Credential::new(request.uri().to_owned()));
    };
    let signed = request
        .uri()
        .parse::<Uri>()
        .map_err(|e| AppError::S3(crate::error::FaultText::of("presigned link", e)))?;
    Ok(ambre_core::Credential::new(
        public.rebase(&signed)?.to_string(),
    ))
}

/// The longest a presigned URL may live: 15 minutes (`ZK-014`, `SRV-052`).
pub const PRESIGNED_URL_MAX_TTL: TimeSpan<Sec> = TimeSpan::<Sec>::new(15 * 60);

/// The lifetime a presigned URL is signed for: the configured one, held under
/// the ceiling. A misconfigured day comes out as 15 minutes.
fn presign_lifetime(ttl: TimeSpan<Sec>) -> Duration {
    ttl.min(PRESIGNED_URL_MAX_TTL).to_duration()
}

/// Generates a presigned S3 PUT URL valid for `ttl`, bound to exactly
/// `content_length` bytes. A `checksum` binds it to one body too.
///
/// The client uploads the encrypted blob directly to S3; the server never sees
/// the plaintext body. Setting `content_length` puts `Content-Length` into the
/// SigV4 signed headers. S3 then rejects any upload whose body length differs
/// from the size the caller declared (and the caller validated against its cap).
/// This stops a member from writing an arbitrarily large object to the bucket
/// through an otherwise key-only presigned URL.
///
/// The checksum goes into the signed headers as `x-amz-checksum-sha256`. A
/// store that verifies it refuses any other body through the link. That
/// holds for a second put of the link holder too (audit `P40`, `SRV-313`).
/// Garage 2.3 verifies it.
pub async fn generate_presigned_upload_url(
    s3: &S3Client,
    bucket: &StoreText<BucketName>,
    key: &ambre_core::ObjectKey,
    ttl: TimeSpan<Sec>,
    content_length: ambre_core::Count<ambre_core::Octets>,
    checksum: Option<&ambre_core::FixedBytes<ambre_core::ObjectChecksum>>,
    public: Option<&PublicEndpoint>,
) -> Result<ambre_core::Credential<ambre_core::PresignedUrl>, AppError> {
    use base64::Engine as _;
    let config = PresigningConfig::expires_in(presign_lifetime(ttl))
        .map_err(|e| AppError::S3(crate::error::FaultText::of("presigning config", e)))?;

    let request = s3
        .put_object()
        .bucket(bucket.as_str())
        .key(key.as_str())
        .content_length(i64::try_from(content_length.get()).unwrap_or(i64::MAX))
        .set_checksum_sha256(
            checksum.map(|c| base64::engine::general_purpose::STANDARD.encode(c.as_array())),
        )
        .presigned(config)
        .await
        .map_err(|e| AppError::S3(crate::error::FaultText::of("presigned upload URL", e)))?;
    published_link(&request, public)
}

/// Generates a presigned S3 GET URL valid for `ttl`, under `public` when the
/// deployment names one.
pub async fn generate_presigned_download_url(
    s3: &S3Client,
    bucket: &StoreText<BucketName>,
    key: &ambre_core::ObjectKey,
    ttl: TimeSpan<Sec>,
    public: Option<&PublicEndpoint>,
) -> Result<ambre_core::Credential<ambre_core::PresignedUrl>, AppError> {
    let config = PresigningConfig::expires_in(presign_lifetime(ttl))
        .map_err(|e| AppError::S3(crate::error::FaultText::of("presigning config", e)))?;

    let request = s3
        .get_object()
        .bucket(bucket.as_str())
        .key(key.as_str())
        .presigned(config)
        .await
        .map_err(|e| AppError::S3(crate::error::FaultText::of("presigned download URL", e)))?;
    published_link(&request, public)
}

/// Who keeps the bytes of a snapshot fixed once the snapshot is recorded
/// (`SRV-315`). The relay reads it from the store at start, never from a
/// setting: an operator who names it wrongly would reopen audit `P40`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SnapshotCustody {
    /// The store refuses a body whose digest differs from the one a link
    /// signs, so the object under the link is the object recorded (`SRV-313`).
    StoreVerifies,
    /// The store takes any body of the signed size through a link. The record
    /// copies the object to a key that no link names.
    RelayCopies,
}

/// The digest a probe put names: that of its own body, or that of other bytes.
#[derive(Clone, Copy)]
enum ProbeDigest {
    OtherBytes,
    OwnBody,
}

/// Reads from the store whether it verifies `x-amz-checksum-sha256`.
///
/// The probe puts one small object twice under a key outside every document:
/// once under the digest of other bytes, once under its own. A store that
/// refuses the first and takes the second verifies the digest. Any other
/// answer reads as [`SnapshotCustody::RelayCopies`], an unreachable store
/// included. The copy costs one request per record, and a wrong guess the
/// other way reopens audit `P40` (`SRV-334`).
pub async fn read_snapshot_custody(
    s3: &S3Client,
    bucket: &StoreText<BucketName>,
    env_prefix: &StoreText<EnvPrefix>,
) -> SnapshotCustody {
    let key = ambre_core::ObjectKey::new(format!("{env_prefix}/probe/checksum"));
    let forged = probe_put(s3, bucket, &key, ProbeDigest::OtherBytes).await;
    let honest = probe_put(s3, bucket, &key, ProbeDigest::OwnBody).await;
    if let Err(e) = s3
        .delete_object()
        .bucket(bucket.as_str())
        .key(key.as_str())
        .send()
        .await
    {
        tracing::warn!(error = %e, "checksum probe: delete failed");
    }
    match (forged, honest) {
        (Err(_), Ok(_)) => SnapshotCustody::StoreVerifies,
        (forged, honest) => {
            tracing::warn!(
                forged_taken = forged.is_ok(),
                honest_taken = honest.is_ok(),
                "the object store does not verify a signed digest: each snapshot record copies its object"
            );
            SnapshotCustody::RelayCopies
        }
    }
}

/// Puts the probe body under the SHA-256 digest `digest` names.
async fn probe_put(
    s3: &S3Client,
    bucket: &StoreText<BucketName>,
    key: &ambre_core::ObjectKey,
    digest: ProbeDigest,
) -> Result<(), AppError> {
    use base64::Engine as _;
    use sha2::Digest as _;
    let body = b"ambre checksum probe";
    let digest = match digest {
        ProbeDigest::OtherBytes => sha2::Sha256::digest(b"ambre checksum forge"),
        ProbeDigest::OwnBody => sha2::Sha256::digest(body),
    };
    s3.put_object()
        .bucket(bucket.as_str())
        .key(key.as_str())
        .checksum_sha256(base64::engine::general_purpose::STANDARD.encode(digest))
        .body(aws_sdk_s3::primitives::ByteStream::from_static(body))
        .send()
        .await
        .map(|_| ())
        .map_err(|e| AppError::S3(crate::error::FaultText::of("checksum probe", e)))
}

/// The characters a copy source keeps as they are: the unreserved set of
/// RFC 3986 and the separator of a key.
const COPY_SOURCE: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~')
    .remove(b'/');

/// Copies the object under `from` to `to`, then deletes `from` (`SRV-315`).
///
/// The copy runs inside the store, so the relay never reads the bytes
/// (`ZK-001`). A missing object refuses the record. A failed delete of
/// `from` is logged alone: no row names that object, and a delete of the
/// document removes it.
pub async fn keep_snapshot(
    s3: &S3Client,
    bucket: &StoreText<BucketName>,
    from: &ambre_core::ObjectKey,
    to: &ambre_core::ObjectKey,
) -> Result<(), AppError> {
    use aws_sdk_s3::error::ProvideErrorMetadata as _;
    let source =
        percent_encoding::utf8_percent_encode(&format!("{bucket}/{from}"), COPY_SOURCE).to_string();
    if let Err(e) = s3
        .copy_object()
        .bucket(bucket.as_str())
        .key(to.as_str())
        .copy_source(source)
        .send()
        .await
    {
        // `as_service_error` and never `into_service_error`, as in `fetch_object`.
        if e.as_service_error().and_then(|se| se.code()) == Some("NoSuchKey") {
            return Err(AppError::BadRequest("no object under s3_key".into()));
        }
        return Err(AppError::S3(crate::error::FaultText::of(
            "copy a snapshot",
            e,
        )));
    }
    if let Err(e) = s3
        .delete_object()
        .bucket(bucket.as_str())
        .key(from.as_str())
        .send()
        .await
    {
        tracing::warn!(error = %e, "kept snapshot: delete of the uploaded object failed");
    }
    Ok(())
}

/// The prefix every object of one document lives under: its snapshots, its
/// deltas and its media.
pub fn format_s3_document_prefix(
    env_prefix: &StoreText<EnvPrefix>,
    document_id: &Id<Document>,
) -> StoreText<S3Prefix> {
    StoreText::<S3Prefix>::new(format!("{env_prefix}/documents/{document_id}/"))
}

/// Deletes every object under `prefix`, a page of at most a thousand keys at a
/// time. Returns how many it deleted. An object that fails to delete fails the
/// call, so the caller can refuse to forget the document (`SRV-057`).
pub async fn delete_prefix(
    s3: &S3Client,
    bucket: &StoreText<BucketName>,
    prefix: &StoreText<S3Prefix>,
) -> Result<ambre_core::Count<DeletedObjects>, AppError> {
    use aws_sdk_s3::types::{Delete, ObjectIdentifier};
    let mut deleted = ambre_core::Count::<DeletedObjects>::ZERO;
    let mut token: Option<String> = None;
    loop {
        let page = s3
            .list_objects_v2()
            .bucket(bucket.as_str())
            .prefix(prefix.as_str())
            .set_continuation_token(token.take())
            .send()
            .await
            .map_err(|e| AppError::S3(crate::error::FaultText::of("list a document prefix", e)))?;
        let objects = page
            .contents()
            .iter()
            .filter_map(|o| o.key())
            .map(|key| ObjectIdentifier::builder().key(key).build())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError::S3(crate::error::FaultText::of("object identifier", e)))?;
        if !objects.is_empty() {
            let count = objects.len();
            let delete = Delete::builder()
                .set_objects(Some(objects))
                .quiet(true)
                .build()
                .map_err(|e| AppError::S3(crate::error::FaultText::of("delete request", e)))?;
            let out = s3
                .delete_objects()
                .bucket(bucket.as_str())
                .delete(delete)
                .send()
                .await
                .map_err(|e| {
                    AppError::S3(crate::error::FaultText::of(
                        "delete under a document prefix",
                        e,
                    ))
                })?;
            if let Some(failed) = out.errors().first() {
                // The key names the document: the error is logged, so it
                // carries the store's refusal alone (`ZK-030`, `SRV-298`).
                return Err(AppError::S3(crate::error::FaultText::of(
                    "delete under a document prefix",
                    failed.message().unwrap_or("refused"),
                )));
            }
            // A sum of object counts across the pages of one prefix. No bucket
            // holds `usize::MAX` objects, and saturating states the bound.
            deleted = deleted.plus(ambre_core::Count::of(count));
        }
        match page.next_continuation_token() {
            Some(next) if page.is_truncated() == Some(true) => token = Some(next.to_string()),
            _ => return Ok(deleted),
        }
    }
}

/// The length of the object at `key`, or `None` when no object holds it,
/// read by its head alone. A store that answers no length reads zero bytes.
///
/// A media confirmation records an address only once an upload put its
/// object, so a writer cannot hold an address it never filled (`SRV-292`).
/// The storage cap counts the length the store holds, never one a caller
/// declares (`SRV-383`). The error text names no key: a store failure is
/// logged (`ZK-030`).
///
/// # Errors
///
/// [`AppError::S3`] when the store fails.
pub async fn object_size(
    s3: &S3Client,
    bucket: &StoreText<BucketName>,
    key: &ambre_core::ObjectKey,
) -> Result<Option<ambre_core::Count<ambre_core::Octets>>, AppError> {
    match s3
        .head_object()
        .bucket(bucket.as_str())
        .key(key.as_str())
        .send()
        .await
    {
        Ok(head) => Ok(Some(ambre_core::Count::<ambre_core::Octets>::new(
            head.content_length()
                .and_then(|n| u64::try_from(n).ok())
                .unwrap_or(0),
        ))),
        // `as_service_error` and never `into_service_error`, which panics on a
        // dispatch failure, as in `fetch_object`.
        Err(e) if e.as_service_error().is_some_and(|se| se.is_not_found()) => Ok(None),
        Err(e) => Err(AppError::S3(crate::error::FaultText::of("head object", e))),
    }
}

/// Fetches an object's raw bytes from S3 (used to replay a persisted delta).
///
/// Returns `Ok(None)` when the key does not exist yet, for example a freshly written
/// delta still pending in Redis, not yet flushed. The caller can then fall back to
/// the pending list, rather than treating it as a hard error.
pub async fn fetch_object(
    s3: &S3Client,
    bucket: &StoreText<BucketName>,
    key: &ambre_core::ObjectKey,
) -> Result<Option<StoredPayload>, AppError> {
    match s3
        .get_object()
        .bucket(bucket.as_str())
        .key(key.as_str())
        .send()
        .await
    {
        Ok(out) => StoredPayload::read_body(out.body)
            .await
            .map(Some)
            .map_err(|e| AppError::S3(crate::error::FaultText::of("read object body", e))),
        Err(e) => {
            // A missing key is an expected miss (not-yet-flushed), not an error.
            // Use `as_service_error` (non-consuming, returns Option) rather than
            // `into_service_error`, which PANICS on a non-service error such as a
            // network/dispatch failure.
            if e.as_service_error()
                .map(|se| se.is_no_such_key())
                .unwrap_or(false)
            {
                Ok(None)
            } else {
                Err(AppError::S3(crate::error::FaultText::of("get object", e)))
            }
        }
    }
}

/// How long the write path waits for the object of one delta: the wait of the
/// delta object row of `ambre-spec-budgets.md section 3`. A store that hangs
/// would hold the connection of the writer, so past this wait the index row
/// takes the frame instead (`SRV-034`, `SRV-336`).
pub(crate) const DELTA_PUT_TIMEOUT: Duration = Duration::from_secs(2);

/// Writes the object of delta `key` before the relay acknowledges it, so a
/// loss of the ephemeral store loses no acknowledged delta (`SRV-307`).
///
/// # Errors
///
/// The store refused the write, or did not answer within the wait. The error
/// text names no key: a store failure is logged (`ZK-030`).
pub async fn put_delta_object(
    state: &crate::state::AppState,
    key: &ambre_core::ObjectKey,
    wire: &StoredPayload,
) -> Result<(), AppError> {
    let put = state
        .s3
        .put_object()
        .bucket(state.s3_bucket.as_str())
        .key(key.as_str())
        .body(wire.clone().into_body())
        .send();
    match tokio::time::timeout(DELTA_PUT_TIMEOUT, put).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(e)) => Err(AppError::S3(crate::error::FaultText::of("delta put", e))),
        Err(_) => Err(AppError::S3(crate::error::FaultText::bare(
            "delta put timed out",
        ))),
    }
}

/// Background task that periodically flushes pending deltas from Redis to S3.
///
/// Runs once per Axum instance, every 15 seconds. The work list is the
/// `flush:dirty` SET, the documents that actually have unflushed deltas,
/// which a relay marked as it queued a delta. The common path is therefore O(dirty
/// docs), instead of an O(keyspace) `SCAN doc:{*}:pending` every cycle. A full
/// SCAN reconciliation runs only occasionally, and on the first cycle, seeding
/// the set on upgrade. It re-marks any pending key missing from the set, so no
/// acknowledged delta can be stranded by a lost marker.
///
/// A cycle that panics is lost alone, and the next cycle runs (`SRV-101`). A
/// document's flush already runs on a task of its own, so its panic ends that
/// document's flush and nothing else.
pub async fn global_s3_flusher(state: crate::state::AppState) -> ! {
    // One full-keyspace reconciliation every RECONCILE_EVERY cycles (~5 min at a
    // 15 s cycle). Cycle 0 reconciles first, seeding the dirty set from any
    // pre-existing pending lists on a fresh deploy/upgrade.
    const RECONCILE_EVERY: ambre_core::Count<FlushCycles> = ambre_core::Count::new(20);
    let mut cycle = ambre_core::Count::<FlushCycles>::ZERO;

    loop {
        let kind = if cycle.is_zero() {
            Cycle::Reconciling
        } else {
            Cycle::Plain
        };
        cycle = Some(cycle.incremented())
            .filter(|next| *next < RECONCILE_EVERY)
            .unwrap_or_default();
        crate::supervise::contained("flusher cycle", flush_cycle(&state, kind)).await;
    }
}

/// Whether a flusher cycle starts with the reconciliation of the dirty set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cycle {
    /// The reconciliation is due: the cycle runs it first.
    Reconciling,
    /// The cycle only flushes.
    Plain,
}

/// One flusher cycle: the reconciliation when it is due, the wait, then every
/// dirty document's flush and the pass over unfinished deletes.
async fn flush_cycle(state: &crate::state::AppState, kind: Cycle) {
    if kind == Cycle::Reconciling {
        reconcile_dirty_set(state).await;
    }

    tokio::time::sleep(Duration::from_secs(15)).await;

    let keys = match crate::redis_ops::dirty_pending_keys(&state.redis).await {
        Ok(keys) => keys,
        Err(e) => {
            tracing::error!("flusher dirty-set read failed: {e}");
            return;
        }
    };

    let tasks: Vec<_> = keys
        .into_iter()
        .map(|key| {
            let state = state.clone();
            tokio::spawn(async move { flush_doc_pending(&state, &key).await })
        })
        .collect();
    futures_util::future::join_all(tasks).await;

    crate::deletion::finish_deletions(state).await;
    crate::retention::delete_expired(state).await;
}

/// How long the per-document flush lock lives. It comfortably exceeds one
/// flush; if the holder dies mid-flush the lock expires and the next cycle
/// retries.
const FLUSH_LOCK_TTL: TimeSpan<Sec> = TimeSpan::<Sec>::new(60);

/// How long a write that began before a delete may still land after it
/// (`SRV-057`). A presigned upload link stays valid for its lifetime. A flush
/// holds its lock at most `FLUSH_LOCK_TTL`, and a minute of margin covers
/// the requests in flight. The tombstone lives this long, and the
/// second sweep of the objects runs once it has passed.
pub fn late_write_window(presigned_url_ttl: TimeSpan<Sec>) -> TimeSpan<Sec> {
    // `presign_lifetime` caps the configured TTL, so the sum stays far below
    // the bound. Saturating keeps a window that never ends if it did not.
    TimeSpan::<Sec>::new(
        presign_lifetime(presigned_url_ttl)
            .as_secs()
            .saturating_add(FLUSH_LOCK_TTL.get())
            .saturating_add(60),
    )
}

/// The current instant: the clock of a token's `iat` and of a delete's sweep.
pub fn unix_now() -> Instant<UnixSec> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(Instant::EPOCH, |d| {
            Instant::after_epoch(TimeSpan::from_duration(d))
        })
}

/// Re-marks every existing pending list in the dirty set via a keyspace SCAN.
/// Bounds the SCAN to a low frequency. A pending list which somehow missed its
/// `SADD` is still eventually flushed, rather than stranded. That covers an
/// upgrade from before the dirty-set existed, or a crash between RPUSH and
/// SADD.
///
/// A SCAN reads the one node it runs on. On a cluster each primary holds a
/// part of the keyspace, so the sweep runs one SCAN per primary (`SRV-255`).
pub(crate) async fn reconcile_dirty_set(state: &crate::state::AppState) {
    let nodes = match crate::redis_ops::primaries(&state.redis).await {
        Ok(nodes) => nodes,
        Err(e) => {
            tracing::error!("flusher reconcile: primaries unknown: {e}");
            return;
        }
    };
    for node in &nodes {
        reconcile_node(state, node).await;
    }
}

/// The sweep of one node: it marks every pending list the node holds. The
/// mark goes through the client of the relay, which routes it to its slot.
async fn reconcile_node(state: &crate::state::AppState, node: &rustis::client::Client) {
    let mut cursor = 0u64;
    loop {
        // The braces are literal in a SCAN pattern: they match the hash tag.
        let opts = ScanOptions::default()
            .match_pattern("doc:{*}:pending")
            .count(100);
        let result: Result<(u64, Vec<String>), _> = node.scan(cursor, opts).await;
        let (next_cursor, keys) = match result {
            Ok((c, keys)) => (c, keys),
            Err(e) => {
                tracing::error!("flusher reconcile SCAN failed: {e}");
                return;
            }
        };
        for key in keys.iter().filter_map(|text| PendingKey::parse(text)) {
            // The list keeps its entries: the next sweep tries the mark
            // again, and an operator sees the delay (`SRV-262`).
            if let Err(e) = crate::redis_ops::mark_pending_dirty(&state.redis, &key).await {
                tracing::error!(error = %e, "flusher reconcile: mark dirty failed");
                crate::metrics::failed(crate::metrics::Failure::DirtyMark);
            }
        }
        cursor = next_cursor;
        if cursor == 0 {
            return;
        }
    }
}

/// Drains the pending list of a single document and uploads entries to S3.
///
/// The whole drain is serialized per document by a Redis lock. The flusher runs
/// once per server instance. Without the lock two instances could `LRANGE` the
/// same list, both upload, then both `LTRIM` the front by their own count. That
/// trims away deltas a client `RPUSH`ed during the window, a durable loss of an
/// already-sequenced, acknowledged delta. A losing instance simply skips this
/// document; the next 15 s cycle picks it up. The client write path never takes
/// this lock, so collaboration latency is unaffected.
async fn flush_doc_pending(state: &crate::state::AppState, pending_key: &PendingKey) {
    let lock_key = DocKey::<FlushLock>::of(&pending_key.document());
    let token = crate::redis_ops::LockToken::fresh();
    match crate::redis_ops::try_acquire_flush_lock(&state.redis, &lock_key, &token, FLUSH_LOCK_TTL)
        .await
    {
        Ok(true) => {}
        Ok(false) => return,
        Err(e) => {
            tracing::error!(error = %e, "flush: lock acquire failed");
            return;
        }
    }

    flush_doc_pending_locked(state, pending_key).await;

    // Drop the dirty marker iff the list fully drained (atomic LLEN-then-SREM).
    // A transient S3 failure leaves entries, so LLEN > 0 keeps the marker and the
    // document is revisited next cycle. Done under the lock so a losing instance
    // never clears a marker for a list it did not drain.
    if let Err(e) = crate::redis_ops::clear_pending_dirty_if_empty(&state.redis, pending_key).await
    {
        tracing::warn!(error = %e, "flush: clear dirty marker failed");
    }

    if let Err(e) = crate::redis_ops::release_flush_lock(&state.redis, &lock_key, &token).await {
        tracing::warn!(error = %e, "flush: lock release failed");
    }
}

/// Drain body, run under the per-document flush lock held by [`flush_doc_pending`].
async fn flush_doc_pending_locked(state: &crate::state::AppState, pending_key: &PendingKey) {
    let entries = match crate::redis_ops::pending_entries(&state.redis, pending_key).await {
        Ok(entries) => entries,
        Err(e) => {
            tracing::error!(error = %e, "flush: lrange failed");
            return;
        }
    };

    if entries.is_empty() {
        return;
    }

    // The document whose dead-letter list takes the permanently-bad entries
    // (malformed JSON / base64).
    let mut sink = S3Sink {
        state,
        document: pending_key.document(),
    };
    let processed = drain_front(pending_key, &entries, &mut sink).await;

    if processed > Count::<DrainedEntries>::ZERO {
        let start = isize::try_from(processed.get()).unwrap_or(isize::MAX);
        let _: Result<(), _> = state.redis.ltrim(pending_key.as_str(), start, -1).await;
    }
}

/// The objects one delete of a prefix removed.
pub enum DeletedObjects {}

impl ambre_core::NarrowCount for DeletedObjects {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("DeletedObjects");
}

/// The flush cycles since the last full reconciliation of the keyspace.
pub enum FlushCycles {}

impl ambre_core::NarrowCount for FlushCycles {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("FlushCycles");
}

/// The pending entries one drain stored or dead-lettered, from the front
/// of the list: the start index of its trim.
pub enum DrainedEntries {}

impl ambre_core::NarrowCount for DrainedEntries {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ProcessedCount");
}

/// Where a drain sends each pending entry: the store, or the dead letters.
trait DrainSink {
    /// Stores one delta under its object key. An error is retryable.
    fn store(
        &mut self,
        s3_key: &ambre_core::ObjectKey,
        wire: StoredPayload,
    ) -> impl Future<Output = Result<(), String>> + Send;
    /// Keeps an entry that will never parse where an operator can read it.
    fn dead_letter(&mut self, entry: &StoredPayload) -> impl Future<Output = ()> + Send;
}

/// The production sink: the object store, and the document's dead letters.
struct S3Sink<'a> {
    state: &'a crate::state::AppState,
    document: Id<Document>,
}

impl DrainSink for S3Sink<'_> {
    async fn store(
        &mut self,
        s3_key: &ambre_core::ObjectKey,
        wire: StoredPayload,
    ) -> Result<(), String> {
        self.state
            .s3
            .put_object()
            .bucket(self.state.s3_bucket.as_str())
            .key(s3_key)
            .body(wire.into_body())
            .send()
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    async fn dead_letter(&mut self, entry: &StoredPayload) {
        let _ = crate::redis_ops::push_poison_entry(&self.state.redis, &self.document, entry).await;
    }
}

/// Walks the pending entries from the front and returns how many it finished
/// with: stored, or dead-lettered as permanently unreadable (`SRV-035`).
///
/// The count is the exact `ltrim` start index, so it tracks both outcomes. It
/// stops at the first failed store, which the next cycle retries. The trim
/// therefore never removes an entry that was neither stored nor dead-lettered.
async fn drain_front(
    pending_key: &PendingKey,
    entries: &[StoredPayload],
    sink: &mut impl DrainSink,
) -> Count<DrainedEntries> {
    let mut processed = Count::<DrainedEntries>::ZERO;
    for entry in entries {
        // An entry carries `update_b64`, the E2EE ciphertext, and a
        // `StoredPayload` cannot be logged. Only routing metadata (redis key,
        // byte length, and once parsed the s3_key / seq) is surfaced (C1).
        //
        // Resolve the routing fields. Any structural defect is a permanent
        // poison entry that will never parse, so dead-letter it and advance
        // past it rather than blocking the queue forever.
        let Some((seq, s3_key, update_wire)) = entry.read_pending() else {
            tracing::debug!(key = %pending_key, "flush: a poison entry");
            tracing::error!(
                seq = entry.pending_seq().map_or(0, |s| s.get()),
                entry_len = entry.len(),
                reason = "malformed json / missing fields / bad base64",
                "flush: dead-lettering poison entry"
            );
            sink.dead_letter(entry).await;
            processed = processed.incremented();
            continue;
        };

        match sink.store(&s3_key, update_wire).await {
            Ok(()) => {
                tracing::debug!(s3_key = %s3_key, seq = seq.get(), "flushed delta to S3");
                processed = processed.incremented();
            }
            Err(e) => {
                // Transient (retryable) failure: stop here so the front trim
                // keeps this entry and everything after it for the next cycle.
                tracing::error!(seq = seq.get(), error = %e, "flush: S3 upload failed, will retry");
                break;
            }
        }
    }
    processed
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambre_core::{Sec, TimeSpan};

    /// `SRV-255`: the reconciling sweep finds a pending list that missed its
    /// mark on every primary. Twenty documents spread their lists over every
    /// node of a cluster, and none is marked before the sweep.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn the_sweep_finds_an_unmarked_list_on_every_primary(pool: sqlx::PgPool) {
        use rustis::commands::SetCommands;
        let state = crate::test_helpers::test_app_state(pool).await;
        let keys: Vec<PendingKey> = (0..20)
            .map(|_| PendingKey::of(&Id::<Document>::mint()))
            .collect();
        for key in &keys {
            let _: usize = state
                .redis
                .rpush(key.as_str(), "entry")
                .await
                .expect("rpush");
            let _: usize = state
                .redis
                .srem(crate::redis_keys::FlushDirtySet.as_str(), [key.as_str()])
                .await
                .expect("srem");
        }

        reconcile_dirty_set(&state).await;

        let marked = crate::redis_ops::dirty_pending_keys(&state.redis)
            .await
            .expect("the dirty set");
        let missed: Vec<_> = keys.iter().filter(|key| !marked.contains(key)).collect();
        for key in &keys {
            let _: usize = state.redis.del([key.as_str()]).await.expect("del");
            let _: usize = state
                .redis
                .srem(crate::redis_keys::FlushDirtySet.as_str(), [key.as_str()])
                .await
                .expect("srem");
        }
        assert!(
            missed.is_empty(),
            "the sweep missed {} of 20 lists",
            missed.len()
        );
    }

    /// `SRV-262`: a sweep whose dirty mark the store refuses keeps the pending
    /// list whole, and counts the miss. The connection reaches the keys of a
    /// document alone, so the dirty set refuses every mark.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_refused_mark_in_a_sweep_keeps_the_list_and_is_counted(pool: sqlx::PgPool) {
        use crate::metrics::{Failure, RELAY};
        let base = crate::test_helpers::test_app_state(pool).await;
        let redis = crate::test_helpers::connect_document_keys_redis()
            .await
            .expect("db-tier tests require a reachable Redis");
        let state = crate::test_helpers::with_redis(&base, redis);
        let key = PendingKey::of(&Id::<Document>::mint());
        let _: usize = base
            .redis
            .rpush(key.as_str(), "entry")
            .await
            .expect("rpush");
        let before = RELAY.failures.read(Failure::DirtyMark);

        reconcile_dirty_set(&state).await;

        let after = RELAY.failures.read(Failure::DirtyMark);
        let held: usize = base.redis.llen(key.as_str()).await.expect("llen");
        let _: usize = base.redis.del([key.as_str()]).await.expect("del");
        assert!(after > before, "the refused mark is counted");
        assert_eq!(held, 1, "the list keeps its entry");
    }

    /// The deployment prefix `text`.
    fn env(text: &str) -> StoreText<EnvPrefix> {
        StoreText::<EnvPrefix>::new(text.to_owned())
    }

    /// The prefix a delete sweeps keeps the text the hand-written type held,
    /// and each store text prints the name of its kind through `Debug`.
    #[test]
    fn a_store_text_keeps_its_bytes_and_its_debug_name() {
        let document = Id::<Document>::from_bytes([3u8; 16]);
        let prefix = format_s3_document_prefix(&env("dev-ambre"), &document);
        assert_eq!(
            prefix.as_str(),
            "dev-ambre/documents/03030303-0303-0303-0303-030303030303/"
        );
        assert_eq!(prefix.to_string(), prefix.as_str());
        assert_eq!(
            format!("{prefix:?}"),
            "S3Prefix(\"dev-ambre/documents/03030303-0303-0303-0303-030303030303/\")"
        );
        assert_eq!(
            format!("{:?}", env("dev-ambre")),
            "EnvPrefix(\"dev-ambre\")"
        );
        assert_eq!(
            format!("{:?}", StoreText::<BucketName>::new("b".to_owned())),
            "BucketName(\"b\")"
        );
    }

    /// A pending entry as `append_pending_delta` stores it.
    fn entry(s3_key: &ambre_core::ObjectKey, seq: u64) -> String {
        use base64::Engine;
        serde_json::json!({
            "seq": seq,
            "s3_key": s3_key,
            "update_b64": base64::engine::general_purpose::URL_SAFE.encode([seq as u8; 4]),
        })
        .to_string()
    }

    /// Holds `SRV-035`: a store that fails mid-batch stops the walk there, so
    /// the trim keeps the failed entry and every one after it.
    #[tokio::test]
    async fn a_partial_flush_trims_only_what_it_stored() {
        let entries: Vec<StoredPayload> = [
            entry(&ambre_core::ObjectKey::from("d/1"), 1),
            "not json".to_owned(),
            entry(&ambre_core::ObjectKey::from("d/3"), 3),
            entry(&ambre_core::ObjectKey::from("d/4"), 4),
            entry(&ambre_core::ObjectKey::from("d/5"), 5),
        ]
        .into_iter()
        .map(|b| StoredPayload::new(b.into_bytes()))
        .collect();
        /// Refuses one key, and records what it stored and dead-lettered.
        #[derive(Default)]
        struct Flaky {
            stored: Vec<String>,
            dead: Vec<Vec<u8>>,
        }
        impl DrainSink for Flaky {
            async fn store(
                &mut self,
                s3_key: &ambre_core::ObjectKey,
                _wire: StoredPayload,
            ) -> Result<(), String> {
                if s3_key.as_str() == "d/4" {
                    return Err("unavailable".to_owned());
                }
                self.stored.push(s3_key.as_str().to_owned());
                Ok(())
            }
            async fn dead_letter(&mut self, entry: &StoredPayload) {
                self.dead.push(entry.expose_bytes().to_vec());
            }
        }
        let mut sink = Flaky::default();
        let processed = drain_front(
            &PendingKey::of(&Id::<Document>::from_bytes([9u8; 16])),
            &entries,
            &mut sink,
        )
        .await;

        // Stored, dead-lettered, stored: the failure at the fourth stops it.
        assert_eq!(processed, Count::<DrainedEntries>::new(3));
        assert_eq!(sink.stored, ["d/1", "d/3"]);
        assert_eq!(sink.dead, [b"not json".to_vec()]);
        // The fifth entry was never tried, and the trim keeps it with the fourth.
        let kept: Vec<&[u8]> = entries[processed.get() as usize..]
            .iter()
            .map(StoredPayload::expose_bytes)
            .collect();
        assert_eq!(
            kept,
            [
                entry(&ambre_core::ObjectKey::from("d/4"), 4).as_bytes(),
                entry(&ambre_core::ObjectKey::from("d/5"), 5).as_bytes()
            ]
        );
    }

    #[test]
    fn snapshot_key_format() {
        let doc_id = Id::<Document>::from_bytes([0u8; 16]);
        let snap_id = Id::<Snapshot>::from_bytes([1u8; 16]);
        let key = format_s3_snapshot_key(&env("dev"), &doc_id, &snap_id);
        assert!(key.as_str().starts_with("dev/documents/"));
        assert!(key.as_str().contains("/snapshots/"));
        assert_eq!(
            key.as_str(),
            format!("dev/documents/{doc_id}/snapshots/{snap_id}")
        );
    }

    #[test]
    fn snapshot_key_differs_per_env() {
        let doc_id = Id::<Document>::from_bytes([0u8; 16]);
        let snap_id = Id::<Snapshot>::from_bytes([1u8; 16]);
        let dev_key = format_s3_snapshot_key(&env("dev"), &doc_id, &snap_id);
        let prod_key = format_s3_snapshot_key(&env("prod"), &doc_id, &snap_id);
        assert_ne!(dev_key, prod_key);
        assert!(prod_key.as_str().starts_with("prod/"));
    }

    #[test]
    fn delta_key_zero_pads_seq() {
        let doc_id = Id::<Document>::from_bytes([2u8; 16]);
        let key = format_s3_delta_key(
            &env("dev"),
            &doc_id,
            ambre_core::Seq::<ambre_core::Relay>::new(42),
        );
        assert!(key.as_str().ends_with("deltas/0000000042"));
    }

    #[test]
    fn delta_key_pads_small_seq() {
        let doc_id = Id::<Document>::from_bytes([2u8; 16]);
        let key = format_s3_delta_key(
            &env("dev"),
            &doc_id,
            ambre_core::Seq::<ambre_core::Relay>::new(7),
        );
        assert!(key.as_str().ends_with("deltas/0000000007"));
    }

    #[test]
    fn delta_key_handles_large_seq() {
        let doc_id = Id::<Document>::from_bytes([2u8; 16]);
        let key = format_s3_delta_key(
            &env("dev"),
            &doc_id,
            ambre_core::Seq::<ambre_core::Relay>::new(9999999999u64),
        );
        assert!(key.as_str().ends_with("deltas/9999999999"));
    }

    #[test]
    fn media_key_content_addressed() {
        let doc_id = Id::<Document>::from_bytes([3u8; 16]);
        let hash = "abc123def456".repeat(5) + "abcd";
        let content_hash =
            ambre_core::Validated::<ambre_core::ContentHash>::parse(&hash).expect("a hash");
        let key = format_s3_media_key(&env("dev"), &doc_id, &content_hash);
        assert!(key.as_str().ends_with(&format!("media/{hash}")));
        assert!(key.as_str().contains("/documents/"));
    }

    #[test]
    fn snapshot_key_validation_scopes_to_document() {
        let doc = Id::<Document>::from_bytes([9u8; 16]);
        let other = Id::<Document>::from_bytes([8u8; 16]);
        let minted = Id::<Snapshot>::from_bytes([1u8; 16]);
        let valid = format_s3_snapshot_key(&env("dev"), &doc, &minted);
        assert_eq!(snapshot_id_of_key(&env("dev"), &doc, &valid), Some(minted));

        // Another document's snapshot prefix is rejected (cross-document IDOR).
        let foreign =
            format_s3_snapshot_key(&env("dev"), &other, &Id::<Snapshot>::from_bytes([1u8; 16]));
        assert!(snapshot_id_of_key(&env("dev"), &doc, &foreign).is_none());

        // Wrong env prefix, path traversal, empty id, and nested paths are rejected.
        assert!(snapshot_id_of_key(&env("prod"), &doc, &valid).is_none());
        assert!(
            snapshot_id_of_key(
                &env("dev"),
                &doc,
                &ambre_core::ObjectKey::new(format!(
                    "dev/documents/{doc}/snapshots/../../{other}/snapshots/x"
                ))
            )
            .is_none()
        );
        assert!(
            snapshot_id_of_key(
                &env("dev"),
                &doc,
                &ambre_core::ObjectKey::new(format!("dev/documents/{doc}/snapshots/"))
            )
            .is_none()
        );
        assert!(
            snapshot_id_of_key(
                &env("dev"),
                &doc,
                &ambre_core::ObjectKey::new(format!("dev/documents/{doc}/snapshots/a/b"))
            )
            .is_none()
        );
        // A non-canonical spelling of the minted id is refused: one id, one key.
        assert!(
            snapshot_id_of_key(
                &env("dev"),
                &doc,
                &ambre_core::ObjectKey::new(format!(
                    "dev/documents/{doc}/snapshots/{}",
                    minted.to_simple()
                ))
            )
            .is_none()
        );
    }

    /// Builds an offline S3 client (static credentials, no network) for
    /// presigning, which is a purely local SigV4 computation.
    fn test_s3_client() -> S3Client {
        let conf = aws_sdk_s3::Config::builder()
            .region(aws_sdk_s3::config::Region::new("us-east-1"))
            .credentials_provider(aws_sdk_s3::config::Credentials::new(
                "test-access",
                "test-secret",
                None,
                None,
                "test",
            ))
            .build();
        aws_sdk_s3::Client::from_conf(conf)
    }

    /// The presigned upload URL must bind `Content-Length`. S3 then rejects any
    /// body whose length differs from the declared (and cap-validated) size.
    /// The key-scoped URL cannot be used to write an arbitrarily large object.
    #[tokio::test]
    async fn presigned_upload_url_signs_content_length() {
        let s3 = test_s3_client();
        let url = generate_presigned_upload_url(
            &s3,
            &StoreText::<BucketName>::new("bucket".to_owned()),
            &ambre_core::ObjectKey::from("dev/documents/x/media/y"),
            TimeSpan::<Sec>::new(900),
            ambre_core::Count::<ambre_core::Octets>::new(4096),
            None,
            None,
        )
        .await
        .expect("presign")
        .secret()
        .expose()
        .to_owned();
        let lower = url.to_lowercase();
        // SigV4 lists signed headers in `X-Amz-SignedHeaders`; content-length
        // must be among them for S3 to enforce it.
        let signed = lower
            .split("x-amz-signedheaders=")
            .nth(1)
            .expect("signed headers present");
        assert!(
            signed.contains("content-length"),
            "content-length must be a signed header, got: {url}"
        );
    }

    /// `SRV-313`, audit `P40`: an upload link that names a checksum signs it
    /// as `x-amz-checksum-sha256`, and a link with none signs no checksum.
    #[tokio::test]
    async fn an_upload_link_signs_the_checksum_of_its_bytes() {
        let s3 = test_s3_client();
        let checksum = ambre_core::FixedBytes::<ambre_core::ObjectChecksum>::from_array([7; 32]);
        for (named, signed) in [(Some(&checksum), true), (None, false)] {
            let url = generate_presigned_upload_url(
                &s3,
                &StoreText::<BucketName>::new("bucket".to_owned()),
                &ambre_core::ObjectKey::from("dev/documents/x/snapshots/y"),
                TimeSpan::<Sec>::new(900),
                ambre_core::Count::<ambre_core::Octets>::new(16),
                named,
                None,
            )
            .await
            .expect("presign")
            .secret()
            .expose()
            .to_owned();
            let headers = url
                .to_lowercase()
                .split(['?', '&'])
                .find_map(|kv| kv.strip_prefix("x-amz-signedheaders=").map(str::to_owned))
                .expect("signed headers present");
            assert_eq!(headers.contains("x-amz-checksum-sha256"), signed, "{url}");
        }
    }

    /// `ZK-014`, `SRV-052`: a configured lifetime above 15 minutes is signed
    /// as 15 minutes, on both the upload and the download URL.
    #[tokio::test]
    async fn a_presigned_url_never_outlives_fifteen_minutes() {
        let s3 = test_s3_client();
        let day = 24 * 3600;
        let up = generate_presigned_upload_url(
            &s3,
            &StoreText::<BucketName>::new("bucket".to_owned()),
            &ambre_core::ObjectKey::from("k"),
            TimeSpan::<Sec>::new(day),
            ambre_core::Count::<ambre_core::Octets>::new(1),
            None,
            None,
        )
        .await
        .expect("presign")
        .secret()
        .expose()
        .to_owned();
        let down = generate_presigned_download_url(
            &s3,
            &StoreText::<BucketName>::new("bucket".to_owned()),
            &ambre_core::ObjectKey::from("k"),
            TimeSpan::<Sec>::new(day),
            None,
        )
        .await
        .expect("presign")
        .secret()
        .expose()
        .to_owned();
        for url in [up, down] {
            assert!(url.contains("X-Amz-Expires=900"), "{url}");
        }
        let short = generate_presigned_download_url(
            &s3,
            &StoreText::<BucketName>::new("bucket".to_owned()),
            &ambre_core::ObjectKey::from("k"),
            TimeSpan::<Sec>::new(60),
            None,
        )
        .await
        .expect("presign")
        .secret()
        .expose()
        .to_owned();
        assert!(short.contains("X-Amz-Expires=60"), "{short}");
    }

    /// An offline client that signs for `http://garage:3900`, path style, as
    /// the relay of the dev container stack does.
    fn stack_s3_client() -> S3Client {
        let conf = aws_sdk_s3::Config::builder()
            .region(aws_sdk_s3::config::Region::new("us-east-1"))
            .credentials_provider(aws_sdk_s3::config::Credentials::new(
                "test-access",
                "test-secret",
                None,
                None,
                "test",
            ))
            .endpoint_url("http://garage:3900")
            .force_path_style(true)
            .build();
        aws_sdk_s3::Client::from_conf(conf)
    }

    fn public(base: &str) -> PublicEndpoint {
        PublicEndpoint::new(base.parse::<Uri>().expect("an address")).expect("a public endpoint")
    }

    /// `SRV-265`: under a public endpoint, a link keeps the path and the query
    /// it was signed with, signature included, behind the base and its prefix.
    #[tokio::test]
    async fn a_public_endpoint_moves_a_link_and_keeps_its_signature() {
        let s3 = stack_s3_client();
        let signed = generate_presigned_upload_url(
            &s3,
            &StoreText::<BucketName>::new("ambre-dev".to_owned()),
            &ambre_core::ObjectKey::from("dev/documents/x/media/y"),
            TimeSpan::<Sec>::new(900),
            ambre_core::Count::<ambre_core::Octets>::new(16),
            None,
            None,
        )
        .await
        .expect("presign")
        .secret()
        .expose()
        .parse::<Uri>()
        .expect("a signed address");
        assert_eq!(signed.authority().map(|a| a.as_str()), Some("garage:3900"));
        let query = signed.query().expect("a signed query");
        assert!(query.contains("X-Amz-Signature="), "{signed}");

        for (base, prefix) in [
            ("https://192.168.1.20:8443/s3", "/s3"),
            ("https://192.168.1.20:8443/s3/", "/s3"),
            ("https://store.example.eu", ""),
        ] {
            let moved = public(base).rebase(&signed).expect("a public link");
            let base = base.parse::<Uri>().expect("a base");
            assert_eq!(moved.scheme(), base.scheme());
            assert_eq!(moved.authority(), base.authority());
            assert_eq!(
                moved.path(),
                format!("{prefix}/ambre-dev/dev/documents/x/media/y")
            );
            assert_eq!(moved.query(), Some(query));
        }
    }

    /// `SRV-265`: both links take the public endpoint the deployment names,
    /// and none does when it names none.
    #[tokio::test]
    async fn both_links_lead_through_the_public_endpoint() {
        let s3 = stack_s3_client();
        let bucket = StoreText::<BucketName>::new("ambre-dev".to_owned());
        let key = ambre_core::ObjectKey::from("k");
        let ttl = TimeSpan::<Sec>::new(900);
        let base = public("https://localhost:8443/s3");
        let size = ambre_core::Count::<ambre_core::Octets>::new(1);
        for endpoint in [Some(&base), None] {
            let up = generate_presigned_upload_url(&s3, &bucket, &key, ttl, size, None, endpoint)
                .await
                .expect("presign")
                .secret()
                .expose()
                .to_owned();
            let down = generate_presigned_download_url(&s3, &bucket, &key, ttl, endpoint)
                .await
                .expect("presign")
                .secret()
                .expose()
                .to_owned();
            let wanted = match endpoint {
                Some(_) => "https://localhost:8443/s3/ambre-dev/k?",
                None => "http://garage:3900/ambre-dev/k?",
            };
            for url in [up, down] {
                assert!(url.starts_with(wanted), "{url}");
            }
        }
    }

    /// `SRV-265`: a base with no HTTP scheme, no host or a query is refused,
    /// so the relay never starts with links that lead nowhere.
    #[test]
    fn a_public_endpoint_names_an_http_scheme_a_host_and_no_query() {
        let refusal = |base: &str| PublicEndpoint::new(base.parse::<Uri>().expect("an address"));
        assert_eq!(
            refusal("ftp://store.example.eu"),
            Err(PublicEndpointRefusal::Scheme)
        );
        assert_eq!(refusal("/s3"), Err(PublicEndpointRefusal::Scheme));
        assert_eq!(
            refusal("https://store.example.eu/s3?x=1"),
            Err(PublicEndpointRefusal::Query)
        );
        assert!(refusal("http://localhost:8443").is_ok());
    }

    /// A client names a blob by a `ContentHash`, which the request body and
    /// the route path read through its check. Nothing but sixty-four
    /// lowercase hex characters reaches an object key, so a traversal never
    /// leaves the document's media prefix (`SRV-054`).
    #[test]
    fn content_hash_validation() {
        let read = |text: &str| {
            serde_json::from_value::<ambre_core::Validated<ambre_core::ContentHash>>(
                serde_json::json!(text),
            )
            .is_ok()
        };
        assert!(read(&"a".repeat(64)));
        assert!(read(&"0123456789abcdef".repeat(4)));
        for refused in [
            "../../snapshots/x".to_owned(),
            format!("../{}", "a".repeat(60)),
            "A".repeat(64),
            "g".repeat(64),
            "a".repeat(63),
            "a".repeat(65),
            String::new(),
        ] {
            assert!(!read(&refused), "{refused}");
            assert_eq!(
                ambre_core::Validated::<ambre_core::ContentHash>::parse(&refused).ok(),
                None,
                "{refused}"
            );
        }
    }
}
