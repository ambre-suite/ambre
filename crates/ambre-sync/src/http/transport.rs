//! A request leaves through a [`Transport`]. The browser one reads each
//! answer under a ceiling, and stops the read past it (`SYNC-277`,
//! `SYNC-278`).

use super::*;

/// Per-request timeout for every Sync HTTP call (M9). Without it a hung TCP
/// connection or a stalled proxy would block the Sync worker's request future
/// forever (the browser `fetch` has no default timeout).
pub(super) const REQUEST_TIMEOUT: TimeSpan<Ms> = TimeSpan::<Ms>::new(30_000);

/// The ceiling of the body of a relay answer. A members answer with its log
/// is the largest one, and stays far under it (`SYNC-277`, audit `W206`,
/// `ambre-spec-budgets.md` section 1).
const ANSWER_CEILING: ambre_core::Count<ambre_core::Octets> =
    ambre_core::Count::new(16 * 1024 * 1024);

/// The ceiling of an object the store serves: a snapshot or a media blob.
/// It sits above the largest object the relay lets a client upload
/// (`SYNC-277`, `ambre-spec-budgets.md` section 1).
pub(super) const OBJECT_CEILING: ambre_core::Count<ambre_core::Octets> =
    ambre_core::Count::new(128 * 1024 * 1024);

/// The method of one request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    /// `GET`.
    Get,
    /// `POST`.
    Post,
    /// `PUT`.
    Put,
    /// `PATCH`.
    Patch,
    /// `DELETE`.
    Delete,
}

impl Method {
    /// The method's name, as an error message carries it.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }
}

/// The content type of a request body. The client sends JSON to the relay
/// and opaque sealed bytes to object storage, and nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ContentType {
    /// `application/json`.
    Json,
    /// `application/octet-stream`.
    Octets,
}

/// The role of the bytes of a request or an answer body: JSON, or a sealed
/// blob. `Payload<HttpBody>`. `Debug` prints the length and none of the
/// bytes, as the body may carry a token.
pub(crate) enum HttpBody {}

impl ambre_core::PayloadKind for HttpBody {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("HttpBody");
}

/// The answer of a download is a blob some writer sealed, neither verified
/// nor opened yet: the one role an answer body becomes.
impl ambre_core::Becomes<crate::pipeline::FetchedBlob> for HttpBody {}

/// The answer of an avatar link is a picture in the clear (`ZK-018`): the
/// one answer body no seal ever covers.
impl ambre_core::Becomes<ambre_core::AvatarJpeg> for HttpBody {}

/// An avatar picture is the body of its put, as it is: the one request body
/// no seal covers (`ZK-018`).
impl ambre_core::Becomes<HttpBody> for ambre_core::AvatarJpeg {}

/// One request as the transport sends it. The policy below builds it, and
/// the transport only moves it.
#[derive(Clone)]
pub(crate) struct Outgoing {
    /// The method.
    pub method: Method,
    /// Where it goes.
    pub url: Target,
    /// The access token the `Authorization` header presents, on a request to
    /// the relay that needs one. The transport spells the header at send time.
    pub bearer: Option<Credential<AccessToken>>,
    /// The content type and the bytes of the body, if any.
    pub body: Option<(ContentType, Payload<HttpBody>)>,
    /// The SHA-256 digest of the body that an upload link signs. The
    /// transport sends it as `x-amz-checksum-sha256` (`SRV-313`).
    pub checksum: Option<ambre_core::FixedBytes<ambre_core::ObjectChecksum>>,
    /// How long the transport waits before it aborts the request.
    pub timeout: TimeSpan<Ms>,
    /// The most bytes the answer's body may hold. The transport stops
    /// reading past it (`SYNC-277`).
    pub ceiling: ambre_core::Count<ambre_core::Octets>,
}

impl Outgoing {
    /// A request with no body and no credential, under the per-request
    /// timeout and the ceiling of a relay answer.
    pub(super) fn new(method: Method, url: Target) -> Self {
        Self {
            method,
            url,
            bearer: None,
            body: None,
            checksum: None,
            timeout: REQUEST_TIMEOUT,
            ceiling: ANSWER_CEILING,
        }
    }

    /// A request carrying `body` as JSON.
    ///
    /// Only the encode is generic: one copy per body type stays in the worker,
    /// and the rest is [`Outgoing::with_json`] once (`ambre-spec-budgets.md`
    /// section 5).
    pub(super) fn json<T: Serialize>(
        method: Method,
        url: Target,
        body: &T,
    ) -> Result<Self, HttpError> {
        let mut bytes = Vec::new();
        let encoded = body.serialize(&mut serde_json::Serializer::new(&mut bytes));
        Self::with_json(method, url, Payload::new(bytes), encoded)
    }

    /// A request carrying `body` as JSON, or the refusal of a body whose
    /// encode failed.
    fn with_json(
        method: Method,
        url: Target,
        body: Payload<HttpBody>,
        encoded: Result<(), serde_json::Error>,
    ) -> Result<Self, HttpError> {
        encoded.map_err(|e| {
            crate::log::warning!("Sync: {} {url}: serialize error: {e}", method.as_str());
            HttpError::Local(LocalFailure::Encode)
        })?;
        Ok(Self {
            body: Some((ContentType::Json, body)),
            ..Self::new(method, url)
        })
    }
}

/// One answer: its status and its body.
pub(crate) struct Incoming {
    /// The HTTP status.
    pub status: HttpStatus,
    /// The body, empty when there is none.
    pub body: Payload<HttpBody>,
}

/// What moves a request and brings its answer back. The renewal, the replay
/// and the error mapping live above it, so a host test drives them through a
/// scripted transport.
pub(crate) trait Transport {
    /// Sends `request`. An error is a request that got no answer at all.
    async fn send(&self, request: &Outgoing) -> Result<Incoming, TransportError>;

    /// Resolves once `ms` milliseconds have passed.
    async fn elapse(&self, span: TimeSpan<Ms>);
}

/// Why a request got no answer. The browser's own words ride in the variants
/// that carry them, as free text this build never reads back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TransportError {
    /// The body did not go into the request.
    Body(String),
    /// `fetch` failed: the network, the abort signal or a refused origin.
    Fetch(String),
    /// The answer came, and its body did not read whole.
    Truncated(String),
    /// No answer arrived within the request's deadline (`SYNC-071`).
    Deadline(TimeSpan<Ms>),
    /// The body passed the ceiling of its request, which the transport
    /// stopped reading at (`SYNC-277`, audit `W206`).
    Oversized(ambre_core::Count<ambre_core::Octets>),
}

/// Counts the bytes of a body as they arrive. It refuses the bytes past the
/// ceiling of the request before they are kept (`SYNC-277`, audit `W206`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct BodyMeter {
    ceiling: ambre_core::Count<ambre_core::Octets>,
    read: ambre_core::Count<ambre_core::Octets>,
}

impl BodyMeter {
    /// A meter with nothing read, under `ceiling`.
    pub(crate) fn new(ceiling: ambre_core::Count<ambre_core::Octets>) -> Self {
        Self {
            ceiling,
            read: ambre_core::Count::new(0),
        }
    }

    /// Takes `more` bytes of the body.
    ///
    /// # Errors
    ///
    /// [`TransportError::Oversized`] when the body would pass the ceiling.
    pub(crate) fn take(
        &mut self,
        more: ambre_core::Count<ambre_core::Octets>,
    ) -> Result<(), TransportError> {
        let read = self.read.plus(more);
        if read > self.ceiling {
            return Err(TransportError::Oversized(self.ceiling));
        }
        self.read = read;
        Ok(())
    }
}

impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Body(reason) => write!(f, "body error: {reason}"),
            Self::Fetch(reason) => f.write_str(reason),
            Self::Truncated(reason) => write!(f, "binary error: {reason}"),
            Self::Deadline(span) => write!(f, "no answer within {} ms", span.get()),
            Self::Oversized(ceiling) => {
                write!(
                    f,
                    "the answer passes its ceiling of {} bytes",
                    ceiling.get()
                )
            }
        }
    }
}

/// Reads `stream` chunk by chunk under `meter`. A length header can lie or be
/// absent, so the count runs while the body arrives. The read stops at the
/// chunk that passes the ceiling (`SYNC-278`, audit `W206`).
async fn read_metered(
    stream: web_sys::ReadableStream,
    mut meter: BodyMeter,
) -> Result<Vec<u8>, TransportError> {
    use wasm_bindgen::JsCast;

    let truncated = |e: wasm_bindgen::JsValue| TransportError::Truncated(format!("{e:?}"));
    let reader: web_sys::ReadableStreamDefaultReader = stream.get_reader().unchecked_into();
    let mut body = Vec::new();
    loop {
        let chunk = wasm_bindgen_futures::JsFuture::from(reader.read())
            .await
            .map_err(truncated)?;
        let done = js_sys::Reflect::get(&chunk, &wasm_bindgen::JsValue::from_str("done"))
            .map_err(truncated)?
            .as_bool()
            .unwrap_or(true);
        if done {
            return Ok(body);
        }
        let value: js_sys::Uint8Array =
            js_sys::Reflect::get(&chunk, &wasm_bindgen::JsValue::from_str("value"))
                .map_err(truncated)?
                .unchecked_into();
        if let Err(oversized) = meter.take(ambre_core::Count::new(u64::from(value.length()))) {
            // The rest of the body is never read.
            let _ = reader.cancel();
            return Err(oversized);
        }
        body.extend(value.to_vec());
    }
}

/// Reads the body of an answer under `ceiling`. A length `stated` past the
/// ceiling is refused before any byte is read (`SYNC-277`). The bytes are
/// then counted as they arrive, since a length header can lie or be absent
/// (`SYNC-278`).
pub(super) async fn read_body(
    stated: Option<ambre_core::Count<ambre_core::Octets>>,
    stream: Option<web_sys::ReadableStream>,
    ceiling: ambre_core::Count<ambre_core::Octets>,
) -> Result<Vec<u8>, TransportError> {
    if let Some(stated) = stated {
        BodyMeter::new(ceiling).take(stated)?;
    }
    match stream {
        Some(stream) => read_metered(stream, BodyMeter::new(ceiling)).await,
        None => Ok(Vec::new()),
    }
}

/// The count of bytes [`read_body`] keeps of `stream`, or `None` when it stops
/// the read past `ceiling`. The wasm-tier test of `SYNC-278` reads it: the
/// metered read runs only on a browser stream.
#[cfg(target_arch = "wasm32")]
#[doc(hidden)]
pub async fn metered_body_len(
    stated: Option<ambre_core::Count<ambre_core::Octets>>,
    stream: web_sys::ReadableStream,
    ceiling: ambre_core::Count<ambre_core::Octets>,
) -> Option<ambre_core::Count<ambre_core::Octets>> {
    let body = read_body(stated, Some(stream), ceiling).await.ok()?;
    Some(ambre_core::Count::new(u64::try_from(body.len()).ok()?))
}

impl Method {
    /// The same method, as gloo-net names it.
    pub(super) fn gloo(self) -> gloo_net::http::Method {
        match self {
            Self::Get => gloo_net::http::Method::GET,
            Self::Post => gloo_net::http::Method::POST,
            Self::Put => gloo_net::http::Method::PUT,
            Self::Patch => gloo_net::http::Method::PATCH,
            Self::Delete => gloo_net::http::Method::DELETE,
        }
    }
}
