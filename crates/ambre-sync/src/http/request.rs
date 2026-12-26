//! Each helper sends one request through a transport, checks the answer
//! and reads its body. A helper under the session renews the pair and
//! replays the request once when the relay refuses the access token.

use super::*;

/// The error a refused answer reads as, or `Ok` for a success. The relay's
/// code is read from the body only on the statuses that may carry one.
pub(super) fn expect_ok(request: &Outgoing, resp: &Incoming) -> Result<(), HttpError> {
    if resp.status.is_success() {
        return Ok(());
    }
    let code = if matches!(resp.status.get(), 401 | 403 | 409 | 423 | 507) {
        crate::json::read_whole::<RefusalBody>(serde_json::Deserializer::from_slice(
            resp.body.as_bytes(),
        ))
        .ok()
        .map(|body| body.error)
    } else {
        None
    };
    Err(HttpError::refused(
        request.method,
        &request.url,
        resp.status,
        code,
    ))
}

/// The JSON body of a successful answer, as `serde_json::from_slice` reads
/// it: one value, then nothing but white space.
///
/// Only `R::deserialize` is generic. The status check, the end of the body
/// and the error mapping link once (`ambre-spec-budgets.md` section 5).
fn read_json<R: serde::de::DeserializeOwned>(
    request: &Outgoing,
    resp: &Incoming,
) -> Result<R, HttpError> {
    expect_ok(request, resp)?;
    let mut json = serde_json::Deserializer::from_slice(resp.body.as_bytes());
    match crate::json::read::<R>(&mut json) {
        Ok(value) => end_json(request, &mut json).map(|()| value),
        Err(e) => Err(unreadable(request, &e)),
    }
}

/// The end of a JSON body: anything but white space after the value refuses
/// the answer, as `serde_json::from_slice` does.
fn end_json(
    request: &Outgoing,
    json: &mut serde_json::Deserializer<serde_json::de::SliceRead<'_>>,
) -> Result<(), HttpError> {
    json.end().map_err(|e| unreadable(request, &e))
}

/// The error of a successful answer whose JSON body did not decode.
fn unreadable(request: &Outgoing, e: &serde_json::Error) -> HttpError {
    HttpError::Unreadable {
        method: request.method,
        url: request.url.shown(),
        // A word of a closed set this build does not know means the relay is
        // newer (`SYNC-152`).
        cause: if e.is_data() && e.to_string().starts_with("unknown variant `") {
            UnreadableCause::UnknownWord
        } else {
            UnreadableCause::Malformed
        },
        reason: e.to_string(),
    }
}

/// Sends `request` once. A request that got no answer reads as its method
/// and its URL, then the transport's reason.
pub(super) async fn exchange(
    transport: &impl Transport,
    request: &Outgoing,
) -> Result<Incoming, HttpError> {
    use futures_util::future::{Either, select};

    // The deadline is raced here, not left to the transport alone, so a
    // request that never answers is abandoned on every transport (`SYNC-071`).
    let send = std::pin::pin!(transport.send(request));
    let deadline = std::pin::pin!(transport.elapse(request.timeout));
    let answer = match select(send, deadline).await {
        Either::Left((answer, _)) => answer,
        Either::Right(((), _)) => Err(TransportError::Deadline(request.timeout)),
    };
    // Every transport answers under the ceiling: a body past it is no
    // answer, whatever transport read it (`SYNC-277`).
    let answer = answer.and_then(|incoming| {
        BodyMeter::new(request.ceiling)
            .take(incoming.body.len())
            .map(|()| incoming)
    });
    answer.map_err(|reason| HttpError::NoAnswer {
        method: request.method,
        url: request.url.shown(),
        reason,
    })
}

/// Sends `request` under the session's access token. A 401 renews the pair
/// and replays the request once, with the new token (`SYNC-062`). The
/// answer to that replay is the caller's, whatever it is.
async fn exchange_auth(
    transport: &impl Transport,
    auth: &AuthContext,
    request: &mut Outgoing,
) -> Result<Incoming, HttpError> {
    let sent = auth.access_token()?;
    request.bearer = Some(sent.clone());
    let resp = exchange(transport, request).await?;
    if resp.status != HttpStatus::new(401) {
        return Ok(resp);
    }
    auth.renew_via(transport, &sent).await?;
    request.bearer = Some(auth.access_token()?);
    exchange(transport, request).await
}

/// An authenticated GET of JSON, reading `404 Not Found` as `Ok(None)`.
pub(crate) async fn get_json_opt_via<T: serde::de::DeserializeOwned>(
    transport: &impl Transport,
    url: &Url<Route>,
    auth: &AuthContext,
) -> Result<Option<T>, HttpError> {
    let answer = answer_auth(transport, Ok(Outgoing::new(Method::Get, url.into())), auth).await?;
    if answer.resp.status == HttpStatus::new(404) {
        return Ok(None);
    }
    answer.json().map(Some)
}

/// An authenticated GET of JSON.
pub(crate) async fn get_json_auth_via<T: serde::de::DeserializeOwned>(
    transport: &impl Transport,
    url: &Url<Route>,
    auth: &AuthContext,
) -> Result<T, HttpError> {
    let request = Ok(Outgoing::new(Method::Get, url.into()));
    answer_auth(transport, request, auth).await?.json()
}

/// An authenticated GET of an answer in the codec of the socket. Only
/// [`WireAnswer::open`] knows its type, so the request is compiled once.
pub(crate) async fn get_wire_auth_via(
    transport: &impl Transport,
    url: &Url<Route>,
    auth: &AuthContext,
) -> Result<WireAnswer, HttpError> {
    let request = Ok(Outgoing::new(Method::Get, url.into()));
    let answer = answer_auth(transport, request, auth).await?;
    expect_ok(&answer.request, &answer.resp)?;
    Ok(answer)
}

/// Sends `request` under the session, and keeps the answer unread. No type of
/// a body is known here, so every route shares one copy of the exchange. A
/// copy per body weighs 500 bytes in the worker.
async fn answer_auth(
    transport: &impl Transport,
    request: Result<Outgoing, HttpError>,
    auth: &AuthContext,
) -> Result<WireAnswer, HttpError> {
    let mut request = request?;
    let resp = exchange_auth(transport, auth, &mut request).await?;
    Ok(WireAnswer { request, resp })
}

/// Sends `request` to a route that answers with no body, one copy for every
/// route as in [`answer_auth`].
async fn done_auth(
    transport: &impl Transport,
    request: Result<Outgoing, HttpError>,
    auth: &AuthContext,
) -> Result<(), HttpError> {
    let answer = answer_auth(transport, request, auth).await?;
    expect_ok(&answer.request, &answer.resp)
}

/// [`done_auth`] on the network, with a session the request owns.
async fn done(request: Result<Outgoing, HttpError>, auth: AuthContext) -> Result<(), HttpError> {
    done_auth(&Fetch, request, &auth).await
}

/// An answer not read yet, with the request a failure names.
pub(crate) struct WireAnswer {
    request: Outgoing,
    resp: Incoming,
}

impl WireAnswer {
    /// Reads the answer as the JSON of a `T`.
    fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T, HttpError> {
        read_json(&self.request, &self.resp)
    }

    /// Reads the answer as a `T` in the codec of the socket.
    pub(crate) fn open<T: serde::de::DeserializeOwned>(&self) -> Result<T, HttpError> {
        postcard::from_bytes(self.resp.body.as_bytes()).map_err(|e| self.unreadable(&e))
    }

    fn unreadable(&self, e: &postcard::Error) -> HttpError {
        HttpError::Unreadable {
            method: self.request.method,
            url: self.request.url.shown(),
            cause: UnreadableCause::Malformed,
            reason: e.to_string(),
        }
    }
}

/// A GET of JSON under the access token `access` alone, with no renewal on a
/// refusal. The caller minted the pair a moment before, and orders its own
/// retries (`SRV-329`).
#[cfg_attr(
    all(not(target_arch = "wasm32"), not(test)),
    expect(dead_code, reason = "only the worker resumes a kept session")
)]
pub(crate) async fn get_json_bearer_via<T: serde::de::DeserializeOwned>(
    transport: &impl Transport,
    url: &Url<Route>,
    access: &Credential<AccessToken>,
) -> Result<T, HttpError> {
    let mut request = Outgoing::new(Method::Get, url.into());
    request.bearer = Some(access.clone());
    let resp = exchange(transport, &request).await?;
    read_json(&request, &resp)
}

/// A POST of JSON that carries no credential, answered with JSON.
pub(crate) async fn post_json_via<T: Serialize, R: serde::de::DeserializeOwned>(
    transport: &impl Transport,
    url: &Url<Route>,
    body: &T,
) -> Result<R, HttpError> {
    let request = Outgoing::json(Method::Post, url.into(), body)?;
    let resp = exchange(transport, &request).await?;
    read_json(&request, &resp)
}

/// An authenticated POST of JSON, answered with JSON.
pub(crate) async fn post_json_auth_via<T: Serialize, R: serde::de::DeserializeOwned>(
    transport: &impl Transport,
    url: &Url<Route>,
    body: &T,
    auth: &AuthContext,
) -> Result<R, HttpError> {
    let request = Outgoing::json(Method::Post, url.into(), body);
    answer_auth(transport, request, auth).await?.json()
}

/// An authenticated request carrying `body` as JSON, to a route that answers
/// with no body.
pub(crate) fn send_json_auth_via<T: Serialize>(
    transport: &impl Transport,
    method: Method,
    url: &Url<Route>,
    body: &T,
    auth: &AuthContext,
) -> impl Future<Output = Result<(), HttpError>> {
    done_auth(transport, Outgoing::json(method, url.into(), body), auth)
}

/// An authenticated request carrying `body` as JSON, answered with JSON.
pub(crate) async fn send_json_auth_read_via<T: Serialize, R: serde::de::DeserializeOwned>(
    transport: &impl Transport,
    method: Method,
    url: &Url<Route>,
    body: &T,
    auth: &AuthContext,
) -> Result<R, HttpError> {
    let request = Outgoing::json(method, url.into(), body);
    answer_auth(transport, request, auth).await?.json()
}

/// HTTP GET to JSON, treating `404 Not Found` as `Ok(None)`.
pub(crate) async fn get_json_opt_auth<T: serde::de::DeserializeOwned>(
    url: &Url<Route>,
    auth: AuthContext,
) -> Result<Option<T>, HttpError> {
    get_json_opt_via(&Fetch, url, &auth).await
}

/// HTTP GET to JSON deserialized response.
pub(crate) async fn get_json<T: serde::de::DeserializeOwned>(
    url: &Url<Route>,
) -> Result<T, HttpError> {
    let request = Outgoing::new(Method::Get, url.into());
    let resp = exchange(&Fetch, &request).await?;
    read_json(&request, &resp)
}

pub(crate) async fn get_json_auth<T: serde::de::DeserializeOwned>(
    url: &Url<Route>,
    auth: AuthContext,
) -> Result<T, HttpError> {
    get_json_auth_via(&Fetch, url, &auth).await
}

pub(crate) async fn post_json<T: Serialize, R: serde::de::DeserializeOwned>(
    url: &Url<Route>,
    body: &T,
) -> Result<R, HttpError> {
    post_json_via(&Fetch, url, body).await
}

pub(crate) async fn post_json_auth<T: Serialize, R: serde::de::DeserializeOwned>(
    url: &Url<Route>,
    body: &T,
    auth: AuthContext,
) -> Result<R, HttpError> {
    post_json_auth_via(&Fetch, url, body, &auth).await
}

/// The sealed blob of one snapshot of `document_id`: a presigned URL from the
/// relay, then the object itself. `None` when either step fails.
pub(crate) async fn download_snapshot(
    url_scheme: crate::http::UrlScheme,
    api_base: &crate::http::Url<crate::http::RelayHost>,
    document_id: Id<Document>,
    snapshot_id: Id<Snapshot>,
    auth: AuthContext,
) -> Option<Payload<crate::pipeline::FetchedBlob>> {
    let url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, api_base)
        .route(format!("/documents/{document_id}/snapshot/download-url"));
    let body = SnapshotDownloadUrlRequest { snapshot_id };
    let resp = post_json_auth::<_, SnapshotDownloadUrlResponse>(&url, &body, auth)
        .await
        .ok()?;
    fetch_bytes(&resp.download_url).await.ok()
}

pub(crate) async fn delete_auth(url: &Url<Route>, auth: AuthContext) -> Result<(), HttpError> {
    delete_auth_via(&Fetch, url, &auth).await
}

/// Sends an authenticated `DELETE` and answers the status the relay gave. Only
/// a request that reached no answer is an error.
pub(crate) async fn delete_status_auth(
    url: &Url<Route>,
    auth: AuthContext,
) -> Result<HttpStatus, HttpError> {
    let mut request = Outgoing::new(Method::Delete, url.into());
    exchange_auth(&Fetch, &auth, &mut request)
        .await
        .map(|resp| resp.status)
}

/// PUTs a sealed blob to a presigned object-storage URL. It takes what the seal
/// built and nothing else, so no plaintext reaches object storage (`SYNC-049`,
/// `ZK-001`).
pub(crate) async fn put_sealed(
    url: &ambre_core::Credential<ambre_core::PresignedUrl>,
    blob: &crate::pipeline::SealedBlob,
) -> Result<(), HttpError> {
    put_sealed_via(&Fetch, url, blob).await
}

/// A sealed blob to a presigned object-storage link, with no credential: the
/// link is its own.
pub(crate) async fn put_sealed_via(
    transport: &impl Transport,
    url: &ambre_core::Credential<ambre_core::PresignedUrl>,
    blob: &crate::pipeline::SealedBlob,
) -> Result<(), HttpError> {
    put_object_via(transport, url, blob.to_body()).await
}

/// An avatar picture to a presigned object-storage link. The relay holds this
/// one object in the clear (`ZK-018`). Its type takes no sealed blob and no
/// document content, so no seal is skipped by mistake.
pub(crate) async fn put_avatar_via(
    transport: &impl Transport,
    url: &ambre_core::Credential<ambre_core::PresignedUrl>,
    picture: Payload<ambre_core::AvatarJpeg>,
) -> Result<(), HttpError> {
    put_object_via(transport, url, picture.into_role()).await
}

/// A body to a presigned object-storage link, with no credential: the link
/// is its own. Each caller types what it puts.
async fn put_object_via(
    transport: &impl Transport,
    url: &ambre_core::Credential<ambre_core::PresignedUrl>,
    body: Payload<HttpBody>,
) -> Result<(), HttpError> {
    let request = Outgoing {
        body: Some((ContentType::Octets, body)),
        ..Outgoing::new(Method::Put, url.into())
    };
    let resp = exchange(transport, &request).await?;
    expect_ok(&request, &resp)
}

/// An avatar picture from a presigned link. The body stops at the cap of a
/// picture (`PROFILE-005`), so a store that serves more is no answer.
pub(crate) async fn fetch_avatar_via(
    transport: &impl Transport,
    url: &ambre_core::Credential<ambre_core::PresignedUrl>,
) -> Result<Payload<ambre_core::AvatarJpeg>, HttpError> {
    get_object_via(transport, url, ambre_protocol::AVATAR_CAP)
        .await
        .map(Payload::into_role)
}

/// An authenticated `DELETE` that answers no body.
pub(crate) async fn delete_auth_via(
    transport: &impl Transport,
    url: &Url<Route>,
    auth: &AuthContext,
) -> Result<(), HttpError> {
    done_auth(
        transport,
        Ok(Outgoing::new(Method::Delete, url.into())),
        auth,
    )
    .await
}

/// A sealed blob to a presigned link that signs its SHA-256 digest: the
/// request carries the digest the link names, as the store requires
/// (`SRV-313`).
pub(crate) async fn put_checked_via(
    transport: &impl Transport,
    url: &ambre_core::Credential<ambre_core::PresignedUrl>,
    blob: &crate::pipeline::SealedBlob,
) -> Result<(), HttpError> {
    let request = Outgoing {
        body: Some((ContentType::Octets, blob.to_body())),
        checksum: Some(blob.checksum()),
        ..Outgoing::new(Method::Put, url.into())
    };
    let resp = exchange(transport, &request).await?;
    expect_ok(&request, &resp)
}

pub(crate) fn patch_json_auth<T: Serialize>(
    url: &Url<Route>,
    body: &T,
    auth: AuthContext,
) -> impl Future<Output = Result<(), HttpError>> {
    done(Outgoing::json(Method::Patch, url.into(), body), auth)
}

/// HTTP DELETE carrying a JSON body: a departure sends the entry it signs
/// (`SYNC-132`).
pub(crate) fn delete_json_auth<T: Serialize>(
    url: &Url<Route>,
    body: &T,
    auth: AuthContext,
) -> impl Future<Output = Result<(), HttpError>> {
    done(Outgoing::json(Method::Delete, url.into(), body), auth)
}

/// HTTP PUT of a JSON body, expecting a success with no body to read.
pub(crate) fn put_json_auth<T: Serialize>(
    url: &Url<Route>,
    body: &T,
    auth: AuthContext,
) -> impl Future<Output = Result<(), HttpError>> {
    done(Outgoing::json(Method::Put, url.into(), body), auth)
}

/// HTTP POST of a JSON body, expecting a success with no body to read.
pub(crate) fn post_json_auth_ok<T: Serialize>(
    url: &Url<Route>,
    body: &T,
    auth: AuthContext,
) -> impl Future<Output = Result<(), HttpError>> {
    done(Outgoing::json(Method::Post, url.into(), body), auth)
}

/// Downloads an object from the store under a presigned link: a snapshot or
/// a media blob. The body stops at the ceiling of an object (`SYNC-277`).
pub(crate) async fn fetch_bytes(
    url: &ambre_core::Credential<ambre_core::PresignedUrl>,
) -> Result<Payload<crate::pipeline::FetchedBlob>, HttpError> {
    fetch_bytes_via(&Fetch, url).await
}

/// The download of [`fetch_bytes`] over `transport`, so a host test holds
/// the ceiling of an object.
pub(super) async fn fetch_bytes_via(
    transport: &impl Transport,
    url: &ambre_core::Credential<ambre_core::PresignedUrl>,
) -> Result<Payload<crate::pipeline::FetchedBlob>, HttpError> {
    get_object_via(transport, url, OBJECT_CEILING)
        .await
        .map(Payload::into_role)
}

/// The body of an object under a presigned link, stopped at `ceiling`. Each
/// caller names the role the body takes.
async fn get_object_via(
    transport: &impl Transport,
    url: &ambre_core::Credential<ambre_core::PresignedUrl>,
    ceiling: ambre_core::Count<ambre_core::Octets>,
) -> Result<Payload<HttpBody>, HttpError> {
    let request = Outgoing {
        ceiling,
        ..Outgoing::new(Method::Get, url.into())
    };
    let resp = exchange(transport, &request).await?;
    expect_ok(&request, &resp)?;
    Ok(resp.body)
}

/// The form a link takes in a request: its postcard bytes, in base64.
pub(crate) fn encode_link(
    link: &ambre_protocol::KeyLink,
) -> Result<
    ambre_core::Encoded<ambre_core::EncodedKeyLink>,
    ambre_protocol::error::SerializationError,
> {
    link.encode()
}

/// The links a response carries. One that does not decode is dropped: the
/// walk then stops before it, and the keys past it stay out of reach.
pub(crate) fn decode_links(resp: KeyLinksResponse) -> Vec<ambre_protocol::KeyLink> {
    resp.links
        .iter()
        .filter_map(|text| ambre_protocol::KeyLink::decode(text).ok())
        .collect()
}

/// The links of `document_id`, with the failure of the request kept. A check
/// that needs the links tells a relay out of reach apart from a link it lacks
/// (`SYNC-200`).
pub(crate) async fn try_fetch_key_links(
    url_scheme: crate::http::UrlScheme,
    api_base: &crate::http::Url<crate::http::RelayHost>,
    document_id: Id<Document>,
    auth: AuthContext,
) -> Result<Vec<ambre_protocol::KeyLink>, HttpError> {
    try_fetch_key_links_via(&Fetch, url_scheme, api_base, document_id, &auth).await
}

/// [`try_fetch_key_links`] over `transport`, which a host test scripts.
pub(crate) async fn try_fetch_key_links_via(
    transport: &impl Transport,
    url_scheme: crate::http::UrlScheme,
    api_base: &crate::http::Url<crate::http::RelayHost>,
    document_id: Id<Document>,
    auth: &AuthContext,
) -> Result<Vec<ambre_protocol::KeyLink>, HttpError> {
    let url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, api_base)
        .route(format!("/documents/{document_id}/key-links"));
    get_json_auth_via::<KeyLinksResponse>(transport, &url, auth)
        .await
        .map(decode_links)
}
