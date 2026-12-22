use super::*;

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

/// The prefix every avatar picture of one account lives under. The relay
/// builds it from the session alone, so no caller names another account
/// (`SRV-451`).
pub fn format_s3_avatar_prefix(
    env_prefix: &StoreText<EnvPrefix>,
    user_id: &Id<User>,
) -> StoreText<S3Prefix> {
    StoreText::<S3Prefix>::new(format!("{env_prefix}/avatars/{user_id}/"))
}

/// S3 object key of one avatar picture of `user_id`, named by the id the relay
/// minted with its link (`ambre-spec-profile.md section 3`).
pub fn format_s3_avatar_key(
    env_prefix: &StoreText<EnvPrefix>,
    user_id: &Id<User>,
    avatar: &Id<Avatar>,
) -> ambre_core::ObjectKey {
    ambre_core::ObjectKey::new(format!("{env_prefix}/avatars/{user_id}/{avatar}"))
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
    pub(super) fn rebase(&self, signed: &Uri) -> Result<Uri, AppError> {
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
///
/// The content type goes into the signed headers as [`SEALED_CONTENT_TYPE`].
/// A holder of the link then cannot store an object that a browser reads as
/// a page or a script (audit `W601`, `SRV-394`).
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
        .content_type(SEALED_CONTENT_TYPE)
        .set_checksum_sha256(
            checksum.map(|c| base64::engine::general_purpose::STANDARD.encode(c.as_array())),
        )
        .presigned(config)
        .await
        .map_err(|e| AppError::S3(crate::error::FaultText::of("presigned upload URL", e)))?;
    published_link(&request, public)
}

/// The one content type an upload link admits: sealed bytes carry no other
/// (`SRV-394`). The client sends it on each put through a link.
pub const SEALED_CONTENT_TYPE: &str = "application/octet-stream";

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
    delete_prefix_except(s3, bucket, prefix, None).await
}

/// Deletes every object under `prefix` but `keep`, as [`delete_prefix`]
/// does. A confirmed avatar keeps its own object and drops every other one of
/// its branch: the previous picture, and any upload never confirmed
/// (`PROFILE-011`).
pub async fn delete_prefix_except(
    s3: &S3Client,
    bucket: &StoreText<BucketName>,
    prefix: &StoreText<S3Prefix>,
    keep: Option<&ambre_core::ObjectKey>,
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
            .filter(|key| keep.is_none_or(|kept| kept.as_str() != *key))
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
