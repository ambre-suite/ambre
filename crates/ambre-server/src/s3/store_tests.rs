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

/// `SRV-451`: an avatar key lies under the branch of its owner. No branch of
/// another account or document holds it.
#[test]
fn an_avatar_key_lies_under_the_branch_of_its_owner() {
    let owner = Id::<User>::from_bytes([3u8; 16]);
    let other = Id::<User>::from_bytes([4u8; 16]);
    let avatar = Id::<Avatar>::from_bytes([5u8; 16]);
    let key = format_s3_avatar_key(&env("dev"), &owner, &avatar);
    let branch = format_s3_avatar_prefix(&env("dev"), &owner);
    assert!(key.as_str().starts_with(branch.as_str()));
    assert!(
        branch.as_str().ends_with('/'),
        "a prefix never takes a sibling"
    );
    let rest = key.as_str().strip_prefix(branch.as_str()).unwrap();
    assert_eq!(rest, avatar.to_string());
    let foreign = format_s3_avatar_prefix(&env("dev"), &other);
    assert!(!key.as_str().starts_with(foreign.as_str()));
    let document = format_s3_document_prefix(&env("dev"), &Id::<Document>::from_bytes([3u8; 16]));
    assert!(!key.as_str().starts_with(document.as_str()));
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

/// `SRV-394`, audit `W601`: an upload link signs the content type of sealed
/// bytes, so a put under any other type breaks its signature.
#[tokio::test]
async fn an_upload_link_signs_the_content_type_of_sealed_bytes() {
    let s3 = stack_s3_client();
    let bucket = StoreText::<BucketName>::new("ambre-dev".to_owned());
    let key = ambre_core::ObjectKey::from("k");
    let size = ambre_core::Count::<ambre_core::Octets>::new(1);
    let up = generate_presigned_upload_url(
        &s3,
        &bucket,
        &key,
        TimeSpan::<Sec>::new(900),
        size,
        None,
        None,
    )
    .await
    .expect("presign")
    .secret()
    .expose()
    .to_owned();
    let signed = up
        .split('&')
        .find_map(|pair| pair.split_once("X-Amz-SignedHeaders="))
        .map(|(_, names)| names.to_owned())
        .expect("a list of signed headers");
    let signed = percent_encoding::percent_decode_str(&signed).decode_utf8_lossy();
    assert!(
        signed.split(';').any(|name| name == "content-type"),
        "{signed}"
    );
    assert_eq!(SEALED_CONTENT_TYPE, "application/octet-stream");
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
        serde_json::from_value::<ambre_core::Validated<ambre_core::ContentHash>>(serde_json::json!(
            text
        ))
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
