// layout-exception: the wire rule of the primitive driver reads the relay's
// rows in this file alone (`SRV-179`, `SRV-180`, `SRV-182`). The two sinks of
// a session token are named here alone too (`ARCH-049`). So the rows, the
// bearer and the link stay whole here.

use std::cell::RefCell;
use std::marker::PhantomData;
use std::rc::Rc;

use ambre_core::id::{Channel, Document, Id, Lease, Message, Meta, Segment, Snapshot, Space, User};
use ambre_core::{
    ApiFailure, FixedRole, HttpStatus, LocalFailure, Payload, RefusalCode, Relay, Seq,
    UnreadableCause,
};
use serde::{Deserialize, Serialize};

/// The two session tokens, each wiped on drop and redacted in `Debug`
/// (`SYNC-100`, `SYNC-061`). Their roles keep them apart: only the access
/// token presents itself as a bearer.
pub(crate) use ambre_core::{AccessToken, Credential, RefreshToken};
use ambre_core::{Ms, Sec, TimeSpan};

/// Why a request failed: the relay's refusal, or a cause on this device.
mod failure;
/// The request helpers: one exchange with the relay per call, read as JSON or as bytes.
mod request;
/// The context an authenticated request carries: the tokens, their renewal and their revoke.
mod session;
/// The transport of a request: its method, its body, its answer and the metered read of that answer.
mod transport;
/// The typed URLs of the worker: the relay host, its API root, its routes and its sockets.
mod url;
pub(crate) use failure::{Failed, HttpError, Reported, is_capped};
#[cfg(test)]
use request::fetch_bytes_via;
#[cfg(test)]
pub(crate) use request::{decode_links, put_sealed_via};
pub(crate) use request::{
    delete_auth, delete_json_auth, delete_status_auth, download_snapshot, encode_link, fetch_bytes,
    get_json, get_json_auth, get_json_auth_via, get_json_bearer_via, get_json_opt_auth,
    get_json_opt_via, patch_json_auth, post_json, post_json_auth, post_json_auth_ok,
    post_json_auth_via, post_json_via, put_checked_via, put_json_auth, put_sealed,
    send_json_auth_read_via, send_json_auth_via, try_fetch_key_links, try_fetch_key_links_via,
};
use request::{exchange, expect_ok};
pub(crate) use session::{AuthContext, redeem_via};
#[cfg(test)]
use transport::REQUEST_TIMEOUT;
#[cfg(target_arch = "wasm32")]
pub use transport::metered_body_len;
pub(crate) use transport::{
    BodyMeter, ContentType, HttpBody, Incoming, Method, Outgoing, Transport, TransportError,
};
use transport::{OBJECT_CEILING, read_body};
pub(crate) use url::{ApiRoot, QueryKey, Route, UrlScheme};
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) use url::{CallSocket, Socket};
pub use url::{RelayHost, Url, UrlKind};

/// The session's two tokens, with the lifetime the relay announced for the
/// access token. The worker renews the pair ahead of that lifetime
/// (`SYNC-183`).
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct TokenPair {
    access_token: Credential<AccessToken>,
    refresh_token: Credential<RefreshToken>,
    access_expires_in: TimeSpan<Sec>,
}

impl TokenPair {
    /// The pair of `access_token` and `refresh_token`, the access token
    /// living `lifetime` from the instant the worker stores it. The relay's
    /// answer builds every pair the worker holds, so a test alone builds one
    /// by hand.
    #[cfg(test)]
    pub(crate) fn new(
        access_token: Credential<AccessToken>,
        refresh_token: Credential<RefreshToken>,
        lifetime: TimeSpan<Sec>,
    ) -> Self {
        Self {
            access_token,
            refresh_token,
            access_expires_in: lifetime,
        }
    }

    /// The token a request presents as its bearer.
    pub(crate) fn access_token(&self) -> &Credential<AccessToken> {
        &self.access_token
    }

    /// The token a renewal and a sign-out send.
    pub(crate) fn refresh_token(&self) -> &Credential<RefreshToken> {
        &self.refresh_token
    }

    /// How long the access token lives, as the relay announced it.
    pub(crate) fn lifetime(&self) -> TimeSpan<Sec> {
        self.access_expires_in
    }
}

pub(crate) type TokenStore = Rc<RefCell<Option<TokenPair>>>;

// By hand, every impl below: a derive would bound the marker, which has no
// value to clone or compare.

/// Where a request goes: one of the relay's routes, or an object a presigned
/// link names. Only a relay route ever carries the access token. A presigned
/// link is a credential of its own, so its text never reaches a log: the
/// target reads as the link without its query.
///
/// It derives no `PartialEq`: a link compares in constant time only, and a
/// test compares the [`ShownTarget`] or the text it opens.
#[derive(Debug, Clone)]
pub(crate) enum Target {
    /// A route of the relay.
    Relay(Url<Route>),
    /// An object in storage, through its presigned link.
    Object(ambre_core::Credential<ambre_core::PresignedUrl>),
}

impl Target {
    /// Lends the full address to `send`, the one call that sends the
    /// request. A presigned link is lent from its wrapper, and no copy of it
    /// is kept here.
    fn open<R>(&self, send: impl FnOnce(&str) -> R) -> R {
        match self {
            Self::Relay(url) => send(url.as_str()),
            Self::Object(link) => link.present_link(send),
        }
    }

    /// The target as a log and an error show it, with no credential in it.
    pub(crate) fn shown(&self) -> ShownTarget {
        ShownTarget(self.to_string())
    }
}

#[cfg(test)]
impl Target {
    /// A relay route spelled out, for a test that builds an error by hand.
    pub(crate) fn relay(text: &str) -> Self {
        Self::Relay(Url::at(text.to_owned()))
    }

    /// The full address, for a test that reads where a request went.
    pub(crate) fn reveal(&self) -> &str {
        match self {
            Self::Relay(url) => url.as_str(),
            Self::Object(link) => link.secret().expose(),
        }
    }
}

impl From<&Url<Route>> for Target {
    fn from(url: &Url<Route>) -> Self {
        Self::Relay(url.clone())
    }
}

impl From<&ambre_core::Credential<ambre_core::PresignedUrl>> for Target {
    fn from(link: &ambre_core::Credential<ambre_core::PresignedUrl>) -> Self {
        Self::Object(link.clone())
    }
}

/// A target shows its address without its query. A relay query carries what a
/// user typed, a searched address among it, and a log line keeps none of it
/// (`SYNC-292`). An object link's query is its credential.
impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Relay(url) => {
                let text = url.as_str();
                f.write_str(text.split_once('?').map_or(text, |(path, _)| path))
            }
            Self::Object(link) => f.write_str(link.object_address()),
        }
    }
}

/// A [`Target`] as a log and an error show it: a relay route or an object
/// link, each without its query. It holds no credential, so an error that
/// keeps it compares and clones freely.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShownTarget(String);

impl std::fmt::Display for ShownTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Serialize)]
struct RefreshRequest {
    refresh_token: Credential<RefreshToken>,
}

/// The browser's `fetch`, the transport of the running worker.
pub(crate) struct Fetch;

impl Transport for Fetch {
    async fn send(&self, request: &Outgoing) -> Result<Incoming, TransportError> {
        // A new signal per request, because a timeout signal starts counting
        // down the moment it is created. gloo-net copies it into the request,
        // so it may be dropped here while `fetch` still holds it.
        let signal = web_sys::AbortSignal::timeout_with_u32(
            u32::try_from(request.timeout.get()).unwrap_or(u32::MAX),
        );
        let mut builder = request
            .url
            .open(gloo_net::http::RequestBuilder::new)
            .method(request.method.gloo())
            .abort_signal(Some(&signal));
        if let Some(token) = &request.bearer {
            // The value is wiped once the request holds its copy.
            builder = token.present_bearer(|value| builder.header("Authorization", value));
        }
        if let Some(checksum) = &request.checksum {
            // The link signs this header, so the store checks the body
            // against it and refuses any other (`SRV-313`).
            builder = builder.header("x-amz-checksum-sha256", &checksum.to_base64());
        }
        let sent = match &request.body {
            Some((content_type, bytes)) => {
                let content_type = match content_type {
                    ContentType::Json => "application/json",
                    ContentType::Octets => "application/octet-stream",
                };
                builder
                    .header("Content-Type", content_type)
                    .body(bytes.as_bytes().to_vec())
                    .map_err(|e| TransportError::Body(e.to_string()))?
                    .send()
                    .await
            }
            None => builder.send().await,
        };
        let resp = sent.map_err(|e| TransportError::Fetch(e.to_string()))?;
        let stated = resp
            .headers()
            .get("content-length")
            .and_then(|text| text.trim().parse::<u64>().ok())
            .map(ambre_core::Count::new);
        let body = read_body(stated, resp.body(), request.ceiling).await?;
        Ok(Incoming {
            status: HttpStatus::new(resp.status()),
            body: Payload::<HttpBody>::new(body),
        })
    }

    async fn elapse(&self, span: TimeSpan<Ms>) {
        use wasm_bindgen::JsCast;

        let Ok(scope) = js_sys::global().dyn_into::<web_sys::DedicatedWorkerGlobalScope>() else {
            // No timer to wait on: never resolve, and leave the abort signal
            // to end the request.
            return std::future::pending().await;
        };
        let timer = js_sys::Promise::new(&mut |resolve, _reject| {
            let _ = scope.set_timeout_with_callback_and_timeout_and_arguments_0(
                &resolve,
                i32::try_from(span.get()).unwrap_or(i32::MAX),
            );
        });
        let _ = wasm_bindgen_futures::JsFuture::from(timer).await;
    }
}

/// The body the relay sends with a refusal. Only its code is read, a word of
/// one closed set (`SRV-182`). A code this build does not hold fails the read,
/// so the refusal reads as its status alone.
#[derive(Deserialize)]
struct RefusalBody {
    error: RefusalCode,
}

#[cfg(feature = "dev-login")]
#[derive(Serialize)]
pub(crate) struct DevLoginRequest {
    pub username: ambre_core::Validated<ambre_core::DisplayName>,
    pub signing_pub_key: ambre_core::FixedBytes<ambre_core::PublicKey>,
    pub exchange_pub_key: ambre_core::FixedBytes<ambre_core::ExchangePublicKey>,
}

#[cfg(feature = "dev-login")]
#[derive(Deserialize)]
pub(crate) struct DevLoginResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
    /// The pair, with the lifetime of its access token.
    #[serde(flatten)]
    pub tokens: TokenPair,
}

/// The relay's answer to `GET /api/auth/{provider}/login`.
#[derive(Deserialize)]
pub(crate) struct ProviderLoginResponse {
    pub url: ambre_core::Opaque<ambre_core::ProviderUrls>,
    pub state: ambre_core::Credential<ambre_core::OidcState>,
}

/// The provider's return, posted to `/api/auth/{provider}/callback`.
#[derive(Serialize)]
pub(crate) struct ProviderCallbackRequest {
    pub code: ambre_core::Credential<ambre_core::OidcCode>,
    pub state: ambre_core::Credential<ambre_core::OidcState>,
}

/// The relay's answer to a provider return: who signed in, and their tokens.
///
/// The worker reads [`ProviderCallbackWire`], whose fields lie flat as the
/// relay sends them. A `#[serde(flatten)]` on `tokens` buffered the whole
/// object first, and linked a second decoder of every JSON value
/// (`ambre-spec-budgets.md` section 5).
pub(crate) struct ProviderCallbackResponse {
    pub user_id: Id<User>,
    pub email: ambre_core::Email,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
    /// The pair, with the lifetime of its access token.
    pub tokens: TokenPair,
}

/// The fields of [`ProviderCallbackResponse`], as the relay sends them.
#[derive(Deserialize)]
pub(crate) struct ProviderCallbackWire {
    #[serde(with = "ambre_core::serde_id::text")]
    user_id: Id<User>,
    email: ambre_core::Email,
    display_name: ambre_core::Validated<ambre_core::DisplayName>,
    access_token: Credential<AccessToken>,
    refresh_token: Credential<RefreshToken>,
    access_expires_in: TimeSpan<Sec>,
}

impl From<ProviderCallbackWire> for ProviderCallbackResponse {
    fn from(wire: ProviderCallbackWire) -> Self {
        Self {
            user_id: wire.user_id,
            email: wire.email,
            display_name: wire.display_name,
            tokens: TokenPair {
                access_token: wire.access_token,
                refresh_token: wire.refresh_token,
                access_expires_in: wire.access_expires_in,
            },
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct MasterKeyResponse {
    pub master_key_enc: Option<ambre_core::Encoded<ambre_core::WrappedMasterKey>>,
    pub master_key_salt: Option<ambre_core::FixedBytes<ambre_core::MasterKeySalt>>,
    /// The signing key the relay holds for the account. A recovery compares
    /// it with the key its words derive (`SYNC-249`).
    #[serde(default)]
    pub signing_pubkey: Option<ambre_core::FixedBytes<ambre_core::PublicKey>>,
}

/// The first key store of a signed-in account (`PUT /api/keys/master`). It
/// holds the sealed seed, its salt, the two public keys the seed derives and
/// the proof of the signing key. No seed, word or passphrase is representable
/// here (`SYNC-256`).
#[derive(Serialize)]
pub(crate) struct StoreMasterKeysRequest {
    pub master_key_enc: ambre_core::Encoded<ambre_core::WrappedMasterKey>,
    pub master_key_salt: ambre_core::FixedBytes<ambre_core::MasterKeySalt>,
    pub signing_pubkey: ambre_core::FixedBytes<ambre_core::PublicKey>,
    pub exchange_pubkey: ambre_core::FixedBytes<ambre_core::ExchangePublicKey>,
    /// The signature of the signing key over the account and the two keys
    /// (`ambre_protocol::key_registration`, `SRV-294`).
    pub signature: ambre_core::FixedBytes<ambre_core::Signature>,
}

/// The relay's answer to a first key store: a fresh pair, bound to the new
/// signing key. The pair the store presented is stale from then on.
///
/// The answer is the pair's object itself, so the decode is transparent: a
/// `#[serde(flatten)]` buffered the object first, for the same fields
/// (`ambre-spec-budgets.md` section 5).
#[derive(Deserialize)]
#[serde(transparent)]
pub(crate) struct KeysStoredResponse {
    /// The pair, with the lifetime of its access token.
    pub tokens: TokenPair,
}

impl MasterKeyResponse {
    /// Whether the account still owes its key setup: the relay holds no master
    /// material for it, and sends the fields `null`.
    pub fn setup_owed(&self) -> bool {
        self.master_key_enc.is_none()
    }
}

#[derive(Deserialize)]
pub(crate) struct AuthMeResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
    pub email: ambre_core::Email,
    /// Whether a provider sign-in reclaimed the address (`SRV-321`). A relay
    /// that predates the field answers none, which reads as held.
    #[serde(default)]
    pub address_reclaimed: ambre_core::AddressStanding,
}

/// `GET /api/documents/{id}`, read for the type alone: a census opens a
/// document under the type the relay holds for it, as any open does
/// (`SYNC-314`).
#[derive(Deserialize)]
pub(crate) struct DocumentTypeResponse {
    #[serde(with = "ambre_core::serde_enums::doc_type")]
    pub doc_type: ambre_core::DocType,
}

/// `GET /api/channels/{id}/documents`: the documents a channel groups.
#[derive(Deserialize)]
pub(crate) struct ChannelDocumentsResponse {
    pub documents: Vec<ChannelDocumentEntry>,
}

#[derive(Deserialize)]
pub(crate) struct ChannelDocumentEntry {
    #[serde(with = "ambre_core::serde_id::text")]
    pub document_id: Id<Document>,
    /// `meta`, `segment`, `amendments` or `thread`.
    #[serde(with = "ambre_core::serde_enums::channel_document_kind")]
    pub kind: ambre_core::ChannelDocumentKind,
}

/// `GET /api/spaces/{id}/channels`: the channels the relay holds as public
/// in a space.
#[derive(Deserialize)]
pub(crate) struct SpaceChannelsResponse {
    #[serde(with = "ambre_core::serde_id::text::vec")]
    pub channels: Vec<Id<Channel>>,
}

/// `GET /api/channels`: every channel the caller is a member of, and every
/// space.
#[derive(Deserialize)]
pub(crate) struct MemberChannelsResponse {
    pub channels: Vec<MemberChannelEntry>,
    #[serde(with = "ambre_core::serde_id::text::vec")]
    pub spaces: Vec<Id<Space>>,
}

impl MemberChannelsResponse {
    /// The answer as the bus carries it: the channels, the spaces, and the
    /// other members of each direct message that lists some. The names stay
    /// sealed; the caller opens them.
    pub(crate) fn listing(
        &self,
    ) -> (
        Vec<ambre_bus::MemberChannel>,
        Vec<Id<Space>>,
        Vec<ambre_bus::DirectPeers>,
    ) {
        let channels = self
            .channels
            .iter()
            .map(MemberChannelEntry::member_channel)
            .collect();
        let peers = self
            .channels
            .iter()
            .filter(|entry| entry.space_id.is_none() && !entry.peers.is_empty())
            .map(|entry| ambre_bus::DirectPeers {
                channel_id: entry.channel_id,
                names: entry.peers.clone(),
            })
            .collect();
        (channels, self.spaces.clone(), peers)
    }
}

/// One channel of [`MemberChannelsResponse`]: its space, none for a direct
/// message, and whether the space lists it. It also carries the name sealed
/// beside its meta, with the caller's wrapped key of that meta (`SRV-219`).
#[derive(Deserialize)]
pub(crate) struct MemberChannelEntry {
    #[serde(with = "ambre_core::serde_id::text")]
    pub channel_id: Id<Channel>,
    #[serde(with = "ambre_core::serde_id::text::option")]
    pub space_id: Option<Id<Space>>,
    #[serde(rename = "public", with = "ambre_core::serde_enums::visibility_flag")]
    pub visibility: ambre_core::Visibility,
    #[serde(with = "ambre_core::serde_id::text")]
    pub meta_id: Id<Meta>,
    /// Base64 of the sealed name, none for a meta never named.
    #[serde(default)]
    pub name_enc: Option<ambre_core::Encoded<ambre_core::SealedName>>,
    /// Base64 of `nonce || ciphertext`.
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// Hex, `null` for a self-wrapped row.
    pub wrapper_exchange_pub_key: Option<ambre_core::FixedBytes<ambre_core::ExchangePublicKey>>,
    /// The display names of a direct message's other members (`SRV-220`).
    #[serde(default)]
    pub peers: Vec<ambre_core::Validated<ambre_core::DisplayName>>,
    /// The last number the relay gave in the meta (`SRV-223`), none from a
    /// relay that lists none.
    #[serde(default)]
    pub meta_last: Option<ambre_core::Seq<ambre_core::Relay>>,
    /// The live call of the channel, none for none (`CALL-162`).
    #[serde(default, with = "ambre_core::serde_id::text::option")]
    pub call: Option<Id<ambre_core::id::Call>>,
}

impl MemberChannelEntry {
    /// The entry as the bus carries it. A channel in no space is a direct
    /// message, whatever its flag says.
    pub(crate) fn member_channel(&self) -> ambre_bus::MemberChannel {
        let place = match (self.space_id, self.visibility) {
            (Some(space), ambre_core::Visibility::Public) => ambre_bus::ChannelPlace::Public(space),
            (Some(space), ambre_core::Visibility::Private) => {
                ambre_bus::ChannelPlace::Private(space)
            }
            (None, _) => ambre_bus::ChannelPlace::Direct,
        };
        ambre_bus::MemberChannel {
            channel_id: self.channel_id,
            place,
        }
    }
}

/// `GET /api/activity`: per segment and thread of every channel of the
/// caller, whether it holds something past the caller's cursor.
#[derive(Deserialize)]
pub(crate) struct ActivityResponse {
    pub documents: Vec<ActivityEntry>,
}

#[derive(Deserialize)]
pub(crate) struct ActivityEntry {
    #[serde(with = "ambre_core::serde_id::text")]
    pub channel_id: Id<Channel>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub document_id: Id<Document>,
    #[serde(with = "ambre_core::serde_enums::channel_document_kind")]
    pub kind: ambre_core::ChannelDocumentKind,
    pub active: ambre_core::activity::Activity,
    /// The caller's own cursor. A relay that predates it answers none, which
    /// reads as nothing read.
    #[serde(default)]
    pub read: ambre_core::Seq<ambre_core::Relay>,
    /// The document's last number. A relay that predates it answers none,
    /// and a watch then starts from the head.
    #[serde(default)]
    pub last: Option<ambre_core::Seq<ambre_core::Relay>>,
}

/// `PUT /api/documents/{id}/read-cursor`.
#[derive(Serialize)]
pub(crate) struct ReadCursorRequest {
    pub seq: ambre_core::Seq<ambre_core::Relay>,
}

/// `POST /api/read-cursors/mark-read`: the documents to move to their last
/// number, or every one when absent.
#[derive(Serialize)]
pub(crate) struct MarkReadRequest {
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "ambre_core::serde_id::text::option_vec"
    )]
    pub documents: Option<Vec<Id<Document>>>,
}

/// `GET /api/documents`. Each entry stays raw until [`Self::read`] reads it
/// alone, so one entry that does not read fails no other (`SYNC-342`).
#[derive(Deserialize)]
pub(crate) struct DocumentListResponse {
    documents: Vec<Box<serde_json::value::RawValue>>,
}

/// A listing once each entry was read. It holds the entries that read, and
/// the document of each entry that did not, which the console names. That
/// document is `None` when its id did not read either.
pub(crate) struct ReadListing {
    pub read: Vec<DocumentEntry>,
    pub unreadable: Vec<Option<Id<Document>>>,
}

/// The id of an entry that does not read whole. Every other field is left
/// unread.
#[derive(Deserialize)]
struct EntryId {
    #[serde(default, with = "ambre_core::serde_id::text::option")]
    id: Option<Id<Document>>,
}

impl DocumentListResponse {
    /// Reads each entry alone. An entry that does not read is dropped and
    /// named. Its refusal stands: a wrapped key of a refused layout is never
    /// read as a key (`ZK-047`).
    pub(crate) fn read(self) -> ReadListing {
        let mut listing = ReadListing {
            read: Vec::with_capacity(self.documents.len()),
            unreadable: Vec::new(),
        };
        for raw in self.documents {
            // The read every answer takes, so the entry links no decoder
            // of its own.
            let entry = || serde_json::Deserializer::from_slice(raw.get().as_bytes());
            match crate::json::read_whole::<DocumentEntry>(entry()) {
                Ok(entry) => listing.read.push(entry),
                Err(error) => {
                    let id = crate::json::read_whole::<EntryId>(entry())
                        .ok()
                        .and_then(|named| named.id);
                    crate::log::warning!("Sync: listed document {id:?} dropped: {error}");
                    listing.unreadable.push(id);
                }
            }
        }
        listing
    }
}

#[derive(Deserialize)]
pub(crate) struct DocumentEntry {
    #[serde(with = "ambre_core::serde_id::text")]
    pub id: Id<Document>,
    /// The owner of the document. A relay that predates the field answers
    /// none, and the launcher then names no owner.
    #[serde(default, with = "ambre_core::serde_id::text::option")]
    pub owner_id: Option<Id<User>>,
    #[serde(with = "ambre_core::serde_enums::doc_type")]
    pub doc_type: ambre_core::DocType,
    #[serde(default)]
    pub name_enc: Option<ambre_core::Encoded<ambre_core::SealedName>>,
    #[serde(with = "ambre_core::serde_enums::role")]
    pub role: ambre_core::Role,
    /// The caller's wrapped copy of the DocumentKey (base64). Unwrapped via ECDH
    /// to decrypt `name_enc` for the launcher list.
    #[serde(default)]
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// Exchange pubkey (hex) of whoever wrapped `doc_key_enc`. `null` => fall
    /// back to our own key (self-wrapped owner row).
    #[serde(default)]
    pub wrapper_exchange_pub_key: Option<ambre_core::FixedBytes<ambre_core::ExchangePublicKey>>,
    /// Total member count; `> 1` => shared.
    #[serde(default)]
    pub member_count: ambre_core::Count<ambre_core::Members>,
    /// The relay's clock when it last wrote the document, in Unix
    /// milliseconds (`SYNC-181`).
    pub updated_at: ambre_core::Instant<ambre_core::Relayed>,
    /// When the relay deletes the document under a retention, on the same
    /// clock. Absent with no retention (`SRV-379`).
    #[serde(default)]
    pub expires_at: Option<ambre_core::Instant<ambre_core::Relayed>>,
}

/// The cap the relay answers with the bytes it counts for the caller
/// (`SRV-377`).
#[derive(Deserialize)]
pub(crate) struct CapEntry {
    #[serde(rename = "cap_bytes")]
    pub cap: ambre_core::Count<ambre_core::Octets>,
    #[serde(rename = "stored_bytes")]
    pub stored: ambre_core::Count<ambre_core::Octets>,
}

/// The answer of `GET /limits`. A limit the instance does not set is absent
/// (`SRV-378`).
#[derive(Deserialize)]
pub(crate) struct LimitsResponse {
    #[serde(default)]
    pub cap: Option<CapEntry>,
    #[serde(default)]
    pub retention_secs: Option<ambre_core::TimeSpan<ambre_core::Sec>>,
}

impl LimitsResponse {
    /// The limits as the threads of the client read them.
    pub(crate) fn limits(self) -> ambre_bus::InstanceLimits {
        ambre_bus::InstanceLimits {
            cap: self.cap.map(|c| ambre_bus::StorageUse {
                cap: c.cap,
                stored: c.stored,
            }),
            retention: self.retention_secs,
        }
    }
}

#[derive(Serialize)]
pub(crate) struct CreateDocumentRequest {
    #[serde(with = "ambre_core::serde_enums::doc_type")]
    pub doc_type: ambre_core::DocType,
    pub name_enc: Option<ambre_core::Encoded<ambre_core::SealedName>>,
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "ambre_core::serde_id::text::option"
    )]
    pub document_id: Option<Id<Document>>,
    /// The first entry of the membership log, as `membership_log::encode`
    /// writes it (`SYNC-132`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    /// Whether the document is a Murmure space, which its members list. The
    /// JSON flag `space` is written for a space alone.
    #[serde(
        skip_serializing_if = "ambre_core::serde_enums::space_flag::is_personal",
        serialize_with = "ambre_core::serde_enums::space_flag::serialize"
    )]
    pub space: ambre_core::DocumentScope,
}

/// `POST /api/channels`: a channel of a space, with its first two documents.
#[derive(Serialize)]
pub(crate) struct CreateChannelRequest {
    /// A public channel, which its catalogue lists, or a private one.
    #[serde(rename = "public", with = "ambre_core::serde_enums::visibility_flag")]
    pub visibility: ambre_core::Visibility,
    #[serde(with = "ambre_core::serde_id::text")]
    pub channel_id: Id<Channel>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub space_id: Id<Space>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub meta_id: Id<Meta>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub segment_id: Id<Segment>,
}

/// `POST /api/channels/{id}/segments`: close the active segment `closing`
/// into `successor`, a document this user created for it.
#[derive(Serialize)]
pub(crate) struct CloseSegmentRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub closing: Id<Segment>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub successor: Id<Segment>,
}

/// The active segment after a close. `created` is false when an earlier
/// close registered another successor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub(crate) struct ClosedSegmentResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub active: Id<Segment>,
    pub created: ambre_core::Creation,
}

/// `POST /api/channels/{id}/segments/{segment}/amendments`: the caller's new
/// document, to register as the amendments of the locked segment.
#[derive(Serialize)]
pub(crate) struct RegisterAmendmentsRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub amendments: Id<Document>,
}

/// The amendments document of a segment after a registration. `created` is
/// false when an earlier registration linked another.
#[derive(Deserialize)]
pub(crate) struct AmendmentsResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub amendments: Id<Document>,
    pub created: ambre_core::Creation,
}

/// `POST /api/channels/{id}/threads`: the caller's new document, to register
/// as the thread of a root message.
#[derive(Serialize)]
pub(crate) struct RegisterThreadRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub root: Id<Message>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub thread: Id<Document>,
}

/// The thread document of a root after a registration. `created` is false
/// when an earlier registration linked another. `receipt` is the relay's
/// signature over the link (`SRV-363`), absent from an older relay.
#[derive(Deserialize)]
pub(crate) struct ThreadResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub thread: Id<Document>,
    pub created: ambre_core::Creation,
    #[serde(default)]
    pub receipt: Option<ambre_core::FixedBytes<ambre_core::Signature>>,
}

/// `POST /api/channels/{id}/segments/{segment}/lease`: the lease, or none
/// and when to ask again.
#[derive(Deserialize)]
pub(crate) struct FinalizeLeaseResponse {
    pub lease: Option<GrantedLeaseResponse>,
    /// Milliseconds before asking again, `0` with a lease.
    pub retry_in: TimeSpan<Ms>,
}

/// A granted finalize lease.
#[derive(Deserialize)]
pub(crate) struct GrantedLeaseResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub lease_id: Id<Lease>,
    /// The last delta the final snapshot covers.
    pub horizon: Seq<Relay>,
    /// Milliseconds before the lease expires.
    pub expires_in: TimeSpan<Ms>,
}

/// `POST /api/channels/{id}/segments/{segment}/finalize`: commit the final
/// snapshot under the lease.
#[derive(Serialize)]
pub(crate) struct FinalizeSegmentRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub lease_id: Id<Lease>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
}

/// `POST /api/channels/{id}/segments/{segment}/fold-lease`: the fold lease,
/// or none and when to ask again.
#[derive(Deserialize)]
pub(crate) struct FoldLeaseResponse {
    pub lease: Option<GrantedFoldResponse>,
    /// Milliseconds before asking again, `0` with a lease.
    pub retry_in: TimeSpan<Ms>,
}

/// A granted fold lease.
#[derive(Deserialize)]
pub(crate) struct GrantedFoldResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub lease_id: Id<Lease>,
    /// The last delta of the segment the fold snapshot covers.
    pub horizon: Seq<Relay>,
    /// The amendments document to fold.
    #[serde(with = "ambre_core::serde_id::text")]
    pub amendments: Id<Document>,
    /// The last delta of the amendments the fold holds at least.
    pub amendments_seq: Seq<Relay>,
    /// Milliseconds before the lease expires.
    pub expires_in: TimeSpan<Ms>,
}

/// `POST /api/channels/{id}/segments/{segment}/fold`: commit the fold
/// snapshot under the lease.
#[derive(Serialize)]
pub(crate) struct FoldSegmentRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub lease_id: Id<Lease>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
    /// The last delta of the amendments the fold holds.
    pub amendments_seq: Seq<Relay>,
}

/// `POST /api/documents/{id}/snapshots/{snapshot}/confirm`: the amendments
/// document the confirmation erased, when the snapshot folds one in.
#[derive(Deserialize)]
pub(crate) struct ConfirmSnapshotResponse {
    #[serde(with = "ambre_core::serde_id::text::option")]
    pub folded: Option<Id<Document>>,
}

/// One member of a direct message, other than the caller, and the channel
/// key wrapped for them.
#[derive(Serialize)]
pub(crate) struct DirectMemberJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
}

/// `POST /api/channels/direct`: a direct message of the caller and
/// `members`, which the relay creates or finds.
#[derive(Serialize)]
pub(crate) struct CreateDirectMessageRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub channel_id: Id<Channel>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub meta_id: Id<Meta>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub segment_id: Id<Segment>,
    pub members: Vec<DirectMemberJson>,
    /// The channel key wrapped for the caller.
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// The identifier of the channel key, in hex.
    #[serde(with = "ambre_core::serde_id::text")]
    pub key_id: ambre_core::FixedBytes<ambre_core::KeyId>,
    /// The log of `meta`: its `Create`, one editor `Invite` per member in
    /// the order of `members`, then the caller's own `ChangeRole` to editor.
    pub entries: Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

/// The direct message a request reached: the one it created, or the one that
/// already held its members.
#[derive(Deserialize)]
pub(crate) struct DirectMessageResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub channel_id: Id<Channel>,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "only a test reads whether the relay created the direct message"
        )
    )]
    pub created: ambre_core::Creation,
}

/// `POST /api/channels/{id}/join`: the channel key, wrapped for the caller.
#[derive(Serialize)]
pub(crate) struct JoinChannelRequest {
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// The signed `SelfJoin` entry that extends meta's log, absent when the
    /// log is empty (`SYNC-132`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

/// `GET /api/channels/{id}/join`: the end of the log a self-join extends.
#[derive(Deserialize)]
pub(crate) struct JoinHeadResponse {
    /// The document whose log the self-join extends: the channel's meta.
    #[serde(with = "ambre_core::serde_id::text")]
    pub meta_id: Id<Meta>,
    /// The role the relay grants the self-join, which the entry must name.
    pub role: ambre_bus::Role,
    /// The number of entries, the position the self-join takes.
    pub length: ambre_core::Seq<ambre_protocol::LogPlaces>,
    /// The last entry (base64), absent on an empty log.
    #[serde(default)]
    pub last: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

#[derive(Deserialize)]
pub(crate) struct CreateDocumentResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub document_id: Id<Document>,
}

#[derive(Serialize)]
pub(crate) struct RenameDocumentRequest {
    pub name_enc: ambre_core::Encoded<ambre_core::SealedName>,
}

#[derive(Deserialize)]
pub(crate) struct MembersResponse {
    pub members: Vec<MemberEntry>,
    /// The document owes a rotation: a member left and nobody re-keyed since
    /// (`SRV-122`, `SYNC-128`).
    #[serde(default)]
    pub rotation_owed: ambre_core::RotationDebt,
    /// The membership log, oldest entry first (`SRV-104`).
    #[serde(default)]
    pub log: Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

#[derive(Deserialize)]
pub(crate) struct MemberEntry {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    /// A key the relay served malformed costs its own row one use, never the
    /// whole answer (`ServedKey`).
    pub signing_pub_key: ServedKey<ambre_core::PublicKey>,
    pub exchange_pub_key: ServedKey<ambre_core::ExchangePublicKey>,
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    #[serde(with = "ambre_core::serde_enums::role")]
    pub role: ambre_core::Role,
    /// Exchange public key of whoever wrapped `doc_key_enc`. The ECDH unwrap must
    /// use this peer key, not our own `exchange_pub_key`.
    pub wrapper_exchange_pub_key: ServedKey<ambre_core::ExchangePublicKey>,
}

/// Response of `GET /api/documents/{id}/snapshot`: the latest snapshot's id and
/// its S3 key (mirrors the server's `SnapshotResponse`).
#[derive(Deserialize)]
pub(crate) struct SnapshotMetadataResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
    /// Highest delta `seq` folded into the snapshot: the open path gates its
    /// `RequestMissing` on this to skip the already-replayed history.
    pub covered_seq: Seq<Relay>,
    /// The author's signing key, hex. A `self` snapshot of this very user opens
    /// as it is.
    pub author_pubkey: ambre_core::FixedBytes<ambre_core::PublicKey>,
    /// For a `self` snapshot, the latest one another member confirmed, which
    /// the open starts from (`SRV-131`, `AUTHOR-022`).
    #[serde(default)]
    pub reference: Option<ReferenceSnapshot>,
    /// The confirmation another member signed. An open trusts the snapshot
    /// whole only once it verifies (`AUTHOR-030`).
    #[serde(default)]
    pub confirmation: Option<SignedConfirmation>,
}

/// The reference snapshot named beside a `self` one (`SRV-131`), with its
/// author and the confirmation another member signed (`AUTHOR-030`).
#[derive(Deserialize)]
pub(crate) struct ReferenceSnapshot {
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
    pub covered_seq: Seq<Relay>,
    pub author_pubkey: ambre_core::FixedBytes<ambre_core::PublicKey>,
    #[serde(default)]
    pub confirmation: Option<SignedConfirmation>,
}

pub(crate) use ambre_protocol::snapshot_confirm::SignedConfirmation;

/// Body of `POST /api/documents/{id}/snapshots/{snapshot_id}/confirm`: the
/// confirmer's signature over the confirmation transcript, and the digest of
/// the blob the transcript names, hex (`AUTHOR-031`).
#[derive(Serialize)]
pub(crate) struct ConfirmSnapshotRequest {
    pub signature: ambre_core::FixedBytes<ambre_core::Signature>,
    pub blob: ambre_core::FixedBytes<ambre_core::SnapshotDigest>,
    /// The log head the transcript names, if any (`AUTHOR-038`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head: Option<ambre_protocol::LogHead>,
}

/// Body of `POST /api/documents/{id}/snapshots/{snapshot_id}/report`: the
/// reporter's signature over the report transcript, hex (`AUTHOR-023`).
#[derive(Serialize)]
pub(crate) struct ReportSnapshotRequest {
    pub signature: ambre_core::FixedBytes<ambre_core::Signature>,
}

/// Response of `POST /api/documents/{id}/snapshot/upload-id`: the id the
/// relay mints for a snapshot, which the blob seals before its digest is
/// known (`SYNC-258`, `SRV-313`).
#[derive(Deserialize)]
pub(crate) struct SnapshotUploadIdResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
}

/// Body of `POST /api/documents/{id}/snapshot/upload-id`: the size of the
/// sealed blob the relay mints an identifier for.
///
/// A typed body replaces a `serde_json::Value`. No body of the worker builds
/// a JSON tree, so the code of the tree leaves the wasm
/// (`ambre-spec-budgets.md` section 5).
#[derive(Serialize)]
pub(crate) struct SnapshotUploadIdRequest {
    #[serde(rename = "size_bytes")]
    pub size: ambre_core::Count<ambre_core::Octets>,
}

/// The body of a request that carries no field: it encodes as `{}`.
#[derive(Serialize)]
pub(crate) struct EmptyBody {}

/// Body of `POST /api/documents/{id}/snapshot/upload-url`: the size of the
/// sealed blob, the id it seals, and its SHA-256 digest, which the link signs
/// (`SRV-313`).
#[derive(Serialize)]
pub(crate) struct SnapshotUploadUrlRequest {
    #[serde(rename = "size_bytes")]
    pub size: ambre_core::Count<ambre_core::Octets>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
    #[serde(rename = "sha256")]
    pub checksum: ambre_core::FixedBytes<ambre_core::ObjectChecksum>,
}

/// Response of `POST /api/documents/{id}/snapshot/upload-url`. It holds a
/// presigned PUT URL and the S3 key the confirmation names. The id the blob
/// seals came from `upload-id` already (`SYNC-258`).
#[derive(Deserialize)]
pub(crate) struct SnapshotUploadUrlResponse {
    pub upload_url: ambre_core::Credential<ambre_core::PresignedUrl>,
    pub s3_key: ambre_core::ObjectKey,
}

/// Body of `POST /api/documents/{id}/snapshot` (confirm upload + insert metadata).
/// Mirrors the server's `CreateSnapshotRequest`. It names no snapshot id: the
/// client learns the one the relay mints from the response (`SYNC-182`).
#[derive(Serialize)]
pub(crate) struct CreateSnapshotRequest {
    pub author_pubkey: ambre_core::FixedBytes<ambre_core::PublicKey>,
    pub s3_key: ambre_core::ObjectKey,
    /// Highest delta `seq` this client had applied when it took the snapshot.
    pub covered_seq: Seq<Relay>,
}

#[derive(Deserialize)]
pub(crate) struct CreateSnapshotResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
}

/// Body of `POST /api/documents/{id}/snapshot/download-url`.
#[derive(Serialize)]
pub(crate) struct SnapshotDownloadUrlRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
}

#[derive(Deserialize)]
pub(crate) struct SnapshotDownloadUrlResponse {
    pub download_url: ambre_core::Credential<ambre_core::PresignedUrl>,
}

#[derive(Deserialize)]
pub(crate) struct UserSearchResult {
    pub users: Vec<UserInfoEntry>,
}

#[derive(Deserialize)]
pub(crate) struct UserInfoEntry {
    #[serde(with = "ambre_core::serde_id::text")]
    pub id: Id<User>,
    pub email: ambre_core::Email,
    /// Whether a provider proved the address. A relay that sends no flag
    /// reads as an unproven address, the safer side (`CHROME-138`).
    #[serde(rename = "email_verified", default)]
    pub email_proof: ambre_core::EmailProof,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
    /// The key an invitation's entry names for the invitee (`SYNC-132`).
    pub signing_pubkey: ambre_core::FixedBytes<ambre_core::PublicKey>,
    pub exchange_pubkey: ambre_core::FixedBytes<ambre_core::ExchangePublicKey>,
}

#[derive(Deserialize)]
pub(crate) struct PubkeysResponse {
    pub signing_pubkey: ambre_core::FixedBytes<ambre_core::PublicKey>,
    pub exchange_pubkey: ambre_core::FixedBytes<ambre_core::ExchangePublicKey>,
}

#[derive(Serialize)]
pub(crate) struct InviteRequest {
    /// One of the two names the invitee (`SRV-224`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invitee_email: Option<ambre_core::Email>,
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "ambre_core::serde_id::text::option"
    )]
    pub invitee_id: Option<Id<User>>,
    #[serde(with = "ambre_core::serde_enums::role")]
    pub role: ambre_core::Role,
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// The key `doc_key_enc` wraps, in hex (`SYNC-143`).
    #[serde(with = "ambre_core::serde_id::text")]
    pub key_id: ambre_core::FixedBytes<ambre_core::KeyId>,
    /// The entry the inviter signs for this invitation (`SYNC-132`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

/// The body of a departure: the entry the leaver signs (`SYNC-132`).
#[derive(Serialize)]
pub(crate) struct LeaveRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    /// The continuations after `entry`, which carry the caps it cannot
    /// (`SYNC-319`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub continued: Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

/// The body of a role change: the role and the entry the owner signs for it
/// (`SYNC-132`).
#[derive(Serialize)]
pub(crate) struct RoleChangeRequest {
    #[serde(with = "ambre_core::serde_enums::role")]
    pub role: ambre_core::Role,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

#[derive(Deserialize)]
pub(crate) struct InviteResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
}

#[derive(Serialize)]
pub(crate) struct RotateKeyRequest {
    pub keys: Vec<RotateKeyEntry>,
    /// Every member the rotation read, wrapped for or not (`SYNC-143`).
    #[serde(with = "ambre_core::serde_id::text::vec")]
    pub members: Vec<Id<User>>,
    /// The link to the key this rotation replaces, as [`encode_link`] writes
    /// it (`SYNC-118`).
    pub link: ambre_core::Encoded<ambre_core::EncodedKeyLink>,
}

/// One revoke: the member removed and the new key wrapped for everyone who
/// stays, applied by the relay in one transaction (`SYNC-126`).
#[derive(Serialize)]
pub(crate) struct RevokeRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    pub keys: Vec<RotateKeyEntry>,
    /// Every member the revoke read and keeps, wrapped for or not (`SYNC-143`).
    #[serde(with = "ambre_core::serde_id::text::vec")]
    pub members: Vec<Id<User>>,
    /// The link to the key this revoke replaces (`SYNC-118`).
    pub link: ambre_core::Encoded<ambre_core::EncodedKeyLink>,
    /// The entry the owner signs for this revoke (`SYNC-132`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    /// The continuations after `entry`, which carry the caps it cannot
    /// (`SYNC-319`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub continued: Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

/// The links of one document's chain, oldest first (`SYNC-117`).
#[derive(Deserialize)]
pub(crate) struct KeyLinksResponse {
    pub links: Vec<ambre_core::Encoded<ambre_core::EncodedKeyLink>>,
}

#[derive(Serialize)]
pub(crate) struct RotateKeyEntry {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
}

#[derive(Deserialize)]
pub(crate) struct RotateKeyResponse {
    pub status: ambre_core::RotationStatus,
}

/// The answer of a relay write that returns its outcome (`SRV-181`). A field
/// beside the status, such as a confirmed media's hash, is not read.
#[derive(Debug, Deserialize)]
pub(crate) struct WriteAnswer {
    pub status: ambre_core::WriteStatus,
}

impl WriteAnswer {
    /// Whether the relay answered the outcome of the write it was asked.
    /// Another word of the set answers some other write.
    pub(crate) fn expect(self, asked: ambre_core::WriteStatus) -> Result<(), HttpError> {
        if self.status == asked {
            Ok(())
        } else {
            crate::log::warning!("Sync: answered {:?}, not {asked:?}", self.status);
            Err(HttpError::Local(LocalFailure::UnexpectedAnswer))
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct DocumentMembersResponse {
    /// Every row the relay serves. An unknown role or a malformed id refuses
    /// the whole answer (`SRV-180`, `SYNC-038`). A malformed key refuses
    /// nothing here: each reader of the key meets it (`ServedKey`).
    pub members: Vec<DocumentMemberEntry>,
    /// The document owes a rotation (`SRV-122`, `SYNC-128`).
    #[serde(default)]
    pub rotation_owed: ambre_core::RotationDebt,
    /// The membership log, oldest entry first (`SRV-104`).
    #[serde(default)]
    pub log: Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

/// A key as the relay serves it on one member row, read without refusing the
/// row. `None` when the text is not the hexadecimal of the key's width.
///
/// A member row carries three keys, and each has its own reader. The presence
/// directory skips a row whose signing key does not parse (`SYNC-015`). A
/// rotation reports a member whose exchange key does not parse by name
/// (`SYNC-043`). A malformed key thus costs its own row one use, never the
/// whole answer.
pub(crate) struct ServedKey<R: FixedRole>(Option<ambre_core::FixedBytes<R>>);

impl<R: FixedRole> ServedKey<R> {
    /// A key that parsed, as a test row holds it.
    #[cfg(test)]
    pub(crate) fn of(key: ambre_core::FixedBytes<R>) -> Self {
        Self(Some(key))
    }

    /// The key, or `None` when the relay served text that spells none.
    pub(crate) fn key(&self) -> Option<&ambre_core::FixedBytes<R>> {
        self.0.as_ref()
    }
}

impl<'de, R: FixedRole> Deserialize<'de> for ServedKey<R> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(Self(ambre_core::FixedBytes::from_hex(&text).ok()))
    }
}

#[derive(Deserialize)]
pub(crate) struct DocumentMemberEntry {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
    pub email: ambre_core::Email,
    /// Ed25519 verifying key: feeds the presence directory (`presence_directory`).
    pub signing_pub_key: ServedKey<ambre_core::PublicKey>,
    pub exchange_pub_key: ServedKey<ambre_core::ExchangePublicKey>,
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// The relay's column, which the signed log overrides (`SYNC-110`). An
    /// unknown word refuses the whole answer when it is read (`SRV-180`).
    #[serde(with = "ambre_core::serde_enums::role")]
    pub role: ambre_core::Role,
    /// Exchange key of whoever wrapped `doc_key_enc`. Our own row unwraps
    /// against it, which yields the log anchor (`SYNC-104`).
    pub wrapper_exchange_pub_key: ServedKey<ambre_core::ExchangePublicKey>,
}

/// Asks for a link to put one sealed blob. It names the keyed address and the
/// sealed size, and nothing else of the blob (`SYNC-053`).
#[derive(Serialize)]
pub(crate) struct UploadUrlRequest {
    pub content_hash: ambre_core::Validated<ambre_core::ContentHash>,
    #[serde(rename = "size_bytes")]
    pub size: ambre_core::Count<ambre_core::Octets>,
}

#[derive(Deserialize)]
pub(crate) struct UploadUrlResponse {
    pub upload_url: ambre_core::Credential<ambre_core::PresignedUrl>,
}

#[derive(Serialize)]
pub(crate) struct DownloadUrlRequest {
    pub content_hash: ambre_core::Validated<ambre_core::ContentHash>,
}

#[derive(Deserialize)]
pub(crate) struct DownloadUrlResponse {
    pub download_url: ambre_core::Credential<ambre_core::PresignedUrl>,
}

/// Confirms one put. The same two fields as [`UploadUrlRequest`] (`SYNC-053`).
#[derive(Serialize)]
pub(crate) struct ConfirmUploadRequest {
    pub content_hash: ambre_core::Validated<ambre_core::ContentHash>,
    #[serde(rename = "size_bytes")]
    pub size: ambre_core::Count<ambre_core::Octets>,
}

/// A transport that answers from a script and keeps every request it was
/// handed, for the host tests of the request policy.
#[cfg(test)]
pub(crate) mod scripted {
    use super::*;
    use ambre_core::{Ms, TimeSpan};
    use std::cell::Cell;
    use std::collections::VecDeque;

    /// Answers each request with the next scripted answer. A request past the
    /// script fails at once, or never answers once `silent` is set.
    #[derive(Default)]
    pub(crate) struct Scripted {
        answers: RefCell<VecDeque<Result<Incoming, String>>>,
        /// Every request handed over, in order.
        pub sent: RefCell<Vec<Outgoing>>,
        /// Whether a request past the script hangs instead of failing.
        pub silent: Cell<bool>,
        /// Every deadline a silent transport waited out, in milliseconds.
        pub waited: RefCell<Vec<TimeSpan<Ms>>>,
    }

    impl Scripted {
        /// A transport answering with `answers`, as a status and a JSON body,
        /// or as no answer at all.
        pub(crate) fn new(
            answers: impl IntoIterator<Item = Result<(u16, serde_json::Value), String>>,
        ) -> Self {
            let answers = answers
                .into_iter()
                .map(|answer| {
                    answer.map(|(status, body)| Incoming {
                        status: HttpStatus::new(status),
                        body: Payload::<HttpBody>::new(serde_json::to_vec(&body).unwrap()),
                    })
                })
                .collect();
            Self {
                answers: RefCell::new(answers),
                ..Self::default()
            }
        }

        /// The method and the URL of each request handed over.
        pub(crate) fn calls(&self) -> Vec<(Method, String)> {
            self.sent
                .borrow()
                .iter()
                .map(|r| (r.method, r.url.reveal().to_owned()))
                .collect()
        }
    }

    impl Transport for Scripted {
        async fn send(&self, request: &Outgoing) -> Result<Incoming, TransportError> {
            self.sent.borrow_mut().push(request.clone());
            let answer = self.answers.borrow_mut().pop_front();
            match answer {
                Some(answer) => answer.map_err(TransportError::Fetch),
                None if self.silent.get() => std::future::pending().await,
                None => Err(TransportError::Fetch("no answer scripted".to_owned())),
            }
        }

        /// A silent transport's clock jumps straight to the deadline. Any
        /// other never reaches it, so a scripted answer always wins.
        async fn elapse(&self, span: TimeSpan<Ms>) {
            if !self.silent.get() {
                return std::future::pending().await;
            }
            self.waited.borrow_mut().push(span);
        }
    }

    /// A session holding the access token `access` and the refresh token
    /// `refresh`, against `https://relay.test`.
    pub(crate) fn session(access: &str, refresh: &str) -> AuthContext {
        AuthContext {
            api_base: crate::http::Url::<crate::http::RelayHost>::new("relay.test".to_owned()),
            url_scheme: UrlScheme::Https,
            tokens: Rc::new(RefCell::new(Some(TokenPair::new(
                Credential::new(access.to_owned()),
                Credential::new(refresh.to_owned()),
                TimeSpan::<ambre_core::Sec>::new(900),
            )))),
            renewing: Rc::new(futures_util::lock::Mutex::new(())),
            renewed: None,
            kept: None,
        }
    }

    /// A fresh token pair as the relay's refresh route answers it.
    pub(crate) fn renewed(access: &str) -> serde_json::Value {
        serde_json::json!({
            "access_token": access,
            "refresh_token": "refresh-2",
            "access_expires_in": 900,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::scripted::{Scripted, renewed, session};
    use super::*;

    /// A URL prints its kind and its text, and a failure its variant: the log
    /// reads technical text, and the view makes the words.
    #[test]
    fn a_url_and_a_failure_print_what_a_log_reads() {
        let url = Url::<RelayHost>::new("https://relay.test".to_owned());
        assert_eq!(format!("{url:?}"), r#"RelayHost("https://relay.test")"#);
        assert_eq!(
            Failed::local(ambre_core::LocalFailure::NoRelay).to_string(),
            "Local(NoRelay)"
        );
    }

    /// `SYNC-277`, audit `W206`: a meter takes bytes up to its ceiling, and
    /// refuses the chunk that passes it, before the chunk is kept.
    #[test]
    fn a_body_meter_refuses_the_chunk_past_its_ceiling() {
        let ceiling = ambre_core::Count::<ambre_core::Octets>::new(10);
        let mut meter = BodyMeter::new(ceiling);
        assert!(meter.take(ambre_core::Count::new(6)).is_ok());
        assert!(
            meter.take(ambre_core::Count::new(4)).is_ok(),
            "the ceiling itself"
        );
        assert!(matches!(
            meter.take(ambre_core::Count::new(1)),
            Err(TransportError::Oversized(c)) if c == ceiling
        ));
    }

    /// `SYNC-277`, audit `W206`: an answer whose body passes the ceiling of
    /// its request is no answer, whatever transport read it. An object
    /// request holds a larger ceiling than a relay answer.
    #[tokio::test]
    async fn an_answer_past_its_ceiling_is_no_answer() {
        let large = "a".repeat(17 * 1024 * 1024);
        let transport = Scripted::new([
            Ok((200, serde_json::json!(large.clone()))),
            Ok((200, serde_json::json!(large))),
        ]);
        let answer = Outgoing::new(Method::Get, Target::relay("https://relay.test/api/x"));
        assert!(matches!(
            exchange(&transport, &answer).await,
            Err(HttpError::NoAnswer {
                reason: TransportError::Oversized(_),
                ..
            })
        ));
        let object = Outgoing {
            ceiling: OBJECT_CEILING,
            ..answer
        };
        assert!(exchange(&transport, &object).await.is_ok());
    }

    /// `SYNC-277`: a download from the store reads under the ceiling of an
    /// object. A snapshot past the ceiling of a relay answer still opens.
    #[tokio::test]
    async fn a_download_from_the_store_holds_the_ceiling_of_an_object() {
        let large = "a".repeat(17 * 1024 * 1024);
        let transport = Scripted::new([Ok((200, serde_json::json!(large)))]);
        let link = ambre_core::Credential::<ambre_core::PresignedUrl>::new(
            "https://store.test/bucket/object".to_owned(),
        );
        let body = fetch_bytes_via(&transport, &link).await.expect("an object");
        assert_eq!(
            body.as_bytes().len(),
            17 * 1024 * 1024 + 2,
            "the JSON quotes"
        );
        assert_eq!(
            transport.sent.borrow().first().map(|sent| sent.ceiling),
            Some(OBJECT_CEILING)
        );
    }

    /// The refusal of a `GET` or a `POST`, as the relay's answer builds it.
    fn refusal(method: &str, url: &str, status: u16, code: Option<RefusalCode>) -> HttpError {
        let method = if method == "GET" {
            Method::Get
        } else {
            Method::Post
        };
        HttpError::refused(method, &Target::relay(url), HttpStatus::new(status), code)
    }

    /// A relay on this machine speaks plain HTTP, and any other relay TLS, so
    /// a remote relay never sees a request in the clear. Two addresses are
    /// one address only when their text is.
    #[test]
    fn only_a_relay_on_this_machine_speaks_plain_http() {
        let scheme = |host: &str| UrlScheme::of(&Url::<RelayHost>::new(host.to_owned()));
        assert_eq!(scheme("localhost:3000"), UrlScheme::Http);
        assert_eq!(scheme("127.0.0.1:3000"), UrlScheme::Http);
        assert_eq!(scheme("relay.example"), UrlScheme::Https);
        let host = Url::<RelayHost>::new("relay.example".to_owned());
        assert!(host == host.clone());
        assert!(host != Url::<RelayHost>::new("other.example".to_owned()));
    }

    /// `SYNC-271`: the protocol of the page picks the scheme. A stack served
    /// over TLS on this machine is reached over TLS. A page served in the
    /// clear on another host is reached in the clear.
    #[test]
    fn the_scheme_of_the_page_wins_over_the_host() {
        let page = |scheme: Option<UrlScheme>, host: &str| {
            UrlScheme::of_page(scheme, &Url::<RelayHost>::new(host.to_owned()))
        };
        assert_eq!(
            page(Some(UrlScheme::Https), "localhost:8443"),
            UrlScheme::Https
        );
        assert_eq!(
            page(Some(UrlScheme::Https), "127.0.0.1:8443"),
            UrlScheme::Https
        );
        assert_eq!(
            page(Some(UrlScheme::Http), "192.168.1.20:8080"),
            UrlScheme::Http
        );
        assert_eq!(page(None, "localhost:3000"), UrlScheme::Http);
        assert_eq!(page(None, "relay.example"), UrlScheme::Https);
    }

    /// An answer body becomes a fetched blob with every byte kept, and each
    /// prints its role and its length alone.
    #[test]
    fn an_answer_body_becomes_a_fetched_blob() {
        let body = Payload::<HttpBody>::new(b"token".to_vec());
        assert_eq!(format!("{body:?}"), "HttpBody(5 bytes)");
        let blob: Payload<crate::pipeline::FetchedBlob> = body.into_role();
        assert_eq!(blob, b"token");
        assert_eq!(format!("{blob:?}"), "FetchedBlob(5 bytes)");
    }

    /// The relay's JSON `bool` reads as a [`ambre_core::Creation`] and an
    /// `SYNC-181`: the client reads the number the relay sends, on the
    /// relay's clock. The relay half is `ambre_server::routes::tests::
    /// handler_tests::a_listed_document_sends_its_update_time_as_relay_milliseconds`,
    /// which pins the same number.
    #[test]
    fn a_listed_document_reads_its_update_time_unchanged() {
        let document = Id::<Document>::mint();
        let listed: DocumentListResponse = serde_json::from_value(serde_json::json!({
            "documents": [{
                "id": document.to_string(), "doc_type": "prose", "role": "owner",
                "updated_at": 1_767_312_245_123_u64,
            }],
        }))
        .expect("a listing");
        let listing = listed.read();
        let entry = listing.read.first().expect("one entry");
        assert_eq!(
            entry.updated_at,
            ambre_core::Instant::<ambre_core::Relayed>::new(1_767_312_245_123)
        );
        let text: DocumentListResponse = serde_json::from_value(serde_json::json!({
            "documents": [{
                "id": document.to_string(), "doc_type": "prose", "role": "owner",
                "updated_at": "2026-01-02T00:04:05.123+00:00",
            }],
        }))
        .expect("a listing");
        let text = text.read();
        assert!(
            text.read.is_empty() && text.unreadable == [Some(document)],
            "a text time is refused, never read as the epoch"
        );
    }

    /// `SYNC-342`, `CHROME-588`: one entry that does not read drops alone,
    /// and its document is read for the console. A key wrapped before the
    /// version byte keeps its refusal, so the entry never reads with a key of
    /// that layout. An entry whose id does not read either drops with no
    /// name.
    #[test]
    fn an_unreadable_listed_entry_is_dropped_and_the_others_read() {
        let kept = Id::<Document>::mint();
        let old = Id::<Document>::mint();
        let unversioned =
            ambre_core::Encoded::<ambre_core::WrappedDocKey>::new(vec![7; 104]).to_base64();
        let listed: DocumentListResponse = serde_json::from_value(serde_json::json!({
            "documents": [
                {
                    "id": old.to_string(), "doc_type": "prose", "role": "owner",
                    "updated_at": 1_u64, "doc_key_enc": unversioned,
                },
                {
                    "id": kept.to_string(), "doc_type": "trame", "role": "owner",
                    "updated_at": 2_u64,
                },
                { "id": "not an id", "doc_type": "prose" },
            ],
        }))
        .expect("the listing reads, whatever one entry holds");
        let listing = listed.read();
        let read: Vec<Id<Document>> = listing.read.iter().map(|entry| entry.id).collect();
        assert_eq!(read, [kept], "the other entry reads");
        assert_eq!(listing.unreadable, [Some(old), None]);
    }

    /// [`ambre_core::activity::Activity`]: the answers keep the shape the relay writes.
    #[test]
    fn a_relay_bool_reads_as_its_flag() {
        use ambre_core::{Creation, activity::Activity};
        let segment = Id::<Segment>::mint();
        let document = Id::<Document>::mint();
        let channel = Id::<Channel>::mint();
        let closed: ClosedSegmentResponse = serde_json::from_value(serde_json::json!({
            "active": segment.to_string(), "created": true,
        }))
        .expect("a close answer");
        assert_eq!(closed.created, Creation::Created);
        let amended: AmendmentsResponse = serde_json::from_value(serde_json::json!({
            "amendments": document.to_string(), "created": false,
        }))
        .expect("an amendments answer");
        assert_eq!(amended.created, Creation::Existing);
        let thread: ThreadResponse = serde_json::from_value(serde_json::json!({
            "thread": document.to_string(), "created": true,
        }))
        .expect("a thread answer");
        assert_eq!(thread.created, Creation::Created);
        let direct: DirectMessageResponse = serde_json::from_value(serde_json::json!({
            "channel_id": channel.to_string(), "created": false,
        }))
        .expect("a direct message answer");
        assert_eq!(direct.created, Creation::Existing);
        let entry: ActivityEntry = serde_json::from_value(serde_json::json!({
            "channel_id": channel.to_string(), "document_id": document.to_string(),
            "kind": "segment", "active": true,
        }))
        .expect("an activity entry");
        assert_eq!(entry.active, Activity::Active);
    }

    /// `SYNC-179`: a query value reaches the relay as the text it was, each
    /// reserved character, the percent sign, a space and a non-ASCII letter
    /// encoded.
    #[test]
    fn a_query_value_is_percent_encoded_whole() {
        let url = Url::<ApiRoot>::of(
            UrlScheme::Https,
            &Url::<RelayHost>::new("relay.test".to_owned()),
        )
        .route("/users/search")
        .query(QueryKey::Query, "a&b=c#d+e%f g@h-\u{e9}~");
        assert_eq!(
            url.as_str(),
            "https://relay.test/api/users/search?query=a%26b%3Dc%23d%2Be%25f%20g%40h-%C3%A9~"
        );
    }

    /// `SYNC-292`: an error on a search shows the route, never the address
    /// the query searched, encoded or not.
    #[test]
    fn an_error_on_a_search_shows_no_searched_address() {
        let url = Url::<ApiRoot>::of(
            UrlScheme::Https,
            &Url::<RelayHost>::new("relay.test".to_owned()),
        )
        .route("/users/search")
        .query(QueryKey::Query, "ada@example.org");
        let target = Target::from(&url);
        let refused = HttpError::refused(Method::Get, &target, HttpStatus::new(500), None);
        for shown in [refused.to_string(), target.shown().to_string()] {
            assert!(shown.contains("/api/users/search"), "{shown}");
            for leak in ["ada", "example.org", "%40", "query="] {
                assert!(!shown.contains(leak), "{shown} shows {leak}");
            }
        }
    }

    fn is_setup_refusal(error: &HttpError) -> bool {
        error.is(RefusalCode::SetupRequired)
    }

    fn is_forbidden(error: &HttpError) -> bool {
        error.is(RefusalCode::Forbidden)
    }

    fn is_members_changed(error: &HttpError) -> bool {
        error.is(RefusalCode::MembersChanged)
    }

    fn is_key_changed(error: &HttpError) -> bool {
        error.is(RefusalCode::KeyChanged)
    }

    fn is_log_moved(error: &HttpError) -> bool {
        error.is(RefusalCode::LogMoved)
    }

    fn is_conflict(error: &HttpError) -> bool {
        error.is_conflict()
    }

    fn is_unknown_word(error: &HttpError) -> bool {
        error.failure()
            == ApiFailure::Unreadable {
                cause: UnreadableCause::UnknownWord,
            }
    }

    /// The `Authorization` value a request carried, if any.
    fn bearer_of(request: &Outgoing) -> Option<String> {
        request
            .bearer
            .as_ref()
            .map(|token| token.present_bearer(str::to_owned))
    }

    /// A route the token travels to is built from the session's own API
    /// root, so it names the relay and nothing else. A presigned storage link
    /// is a `&str`, and no `*_auth` helper takes one.
    /// A refusal keeps the relay's status and code as values, and reads as the
    /// text it read before. A code the status does not carry is dropped.
    #[test]
    fn a_refusal_carries_its_status_and_code() {
        let url = "https://relay.example/api/documents/d/share";
        let changed = HttpError::refused(
            Method::Post,
            &Target::relay(url),
            HttpStatus::new(409),
            Some(RefusalCode::KeyChanged),
        );
        assert_eq!(
            changed.failure(),
            ApiFailure::Relay {
                status: HttpStatus::new(409),
                code: Some(RefusalCode::KeyChanged),
            }
        );
        assert_eq!(changed.to_string(), format!("POST {url}: KEY_CHANGED"));
        let plain = HttpError::refused(
            Method::Post,
            &Target::relay(url),
            HttpStatus::new(500),
            Some(RefusalCode::KeyChanged),
        );
        assert_eq!(plain.code(), None);
        assert_eq!(plain.failure().status(), Some(HttpStatus::new(500)));
        assert_eq!(plain.to_string(), format!("POST {url}: HTTP 500"));
        assert_eq!(
            HttpError::Local(ambre_core::LocalFailure::NoRelay).failure(),
            ApiFailure::Local(ambre_core::LocalFailure::NoRelay)
        );
    }

    #[tokio::test]
    async fn a_relay_url_is_built_from_the_api_root() {
        let auth = session("access-1", "refresh-1");
        let url = auth.api_root().route("/documents/d").join("/members");
        assert_eq!(url.as_str(), "https://relay.test/api/documents/d/members");
        assert_eq!(url.to_string(), url.as_str());

        let transport = Scripted::new([Ok((200, serde_json::json!({ "ok": 1 })))]);
        let _: serde_json::Value = get_json_auth_via(&transport, &url, &auth).await.unwrap();
        let sent = transport.sent.borrow();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].url.reveal(), url.as_str());
        assert_eq!(bearer_of(&sent[0]).as_deref(), Some("Bearer access-1"));
    }

    /// `SYNC-062`: a request refused for an expired token renews the pair
    /// once, with the refresh token alone. It then replays the same request
    /// under the new token. Every request carries the per-request timeout.
    #[tokio::test]
    async fn a_refused_token_is_renewed_and_the_request_replayed_once() {
        let transport = Scripted::new([
            Ok((401, serde_json::json!({}))),
            Ok((200, renewed("access-2"))),
            Ok((200, serde_json::json!({ "ok": 1 }))),
        ]);
        let auth = session("access-1", "refresh-1");
        let url = &Url::<ApiRoot>::of(
            UrlScheme::Https,
            &Url::<RelayHost>::new("relay.test".to_owned()),
        )
        .route("/documents");

        let answer: serde_json::Value =
            post_json_auth_via(&transport, url, &serde_json::json!({ "n": 7 }), &auth)
                .await
                .unwrap();

        assert_eq!(answer, serde_json::json!({ "ok": 1 }));
        let sent = transport.sent.borrow();
        let [first, renewal, replay] = sent.as_slice() else {
            panic!("expected three requests, got {}", sent.len());
        };
        assert_eq!(bearer_of(first).as_deref(), Some("Bearer access-1"));
        assert_eq!(renewal.url.reveal(), "https://relay.test/api/auth/refresh");
        assert_eq!(
            bearer_of(renewal),
            None,
            "the renewal carries no access token"
        );
        let asked: serde_json::Value =
            serde_json::from_slice(renewal.body.as_ref().unwrap().1.as_bytes()).unwrap();
        assert_eq!(asked, serde_json::json!({ "refresh_token": "refresh-1" }));
        assert_eq!(bearer_of(replay).as_deref(), Some("Bearer access-2"));
        assert_eq!(
            (replay.method, replay.url.reveal(), &replay.body),
            (first.method, first.url.reveal(), &first.body)
        );
        assert!(sent.iter().all(|r| r.timeout == REQUEST_TIMEOUT));
    }

    /// `SYNC-177`: a sign-out revokes the refresh token at the relay, under
    /// the access token. After a renewal it revokes the token the renewal
    /// handed out, not the one it replaced.
    #[tokio::test]
    async fn a_sign_out_revokes_the_refresh_token_it_holds() {
        let body_of = |request: &Outgoing| -> serde_json::Value {
            serde_json::from_slice(request.body.as_ref().unwrap().1.as_bytes()).unwrap()
        };
        let logout = "https://relay.test/api/auth/logout";

        let transport = Scripted::new([Ok((200, serde_json::json!({})))]);
        session("access-1", "refresh-1")
            .revoke_via(&transport)
            .await
            .unwrap();
        let sent = transport.sent.take();
        let [only] = sent.as_slice() else {
            panic!("expected one request, got {}", sent.len());
        };
        assert_eq!((only.method, only.url.reveal()), (Method::Post, logout));
        assert_eq!(bearer_of(only).as_deref(), Some("Bearer access-1"));
        assert_eq!(
            body_of(only),
            serde_json::json!({ "refresh_token": "refresh-1" })
        );

        let transport = Scripted::new([
            Ok((401, serde_json::json!({}))),
            Ok((200, renewed("access-2"))),
            Ok((200, serde_json::json!({}))),
        ]);
        session("access-1", "refresh-1")
            .revoke_via(&transport)
            .await
            .unwrap();
        let sent = transport.sent.take();
        let [_, _, replay] = sent.as_slice() else {
            panic!("expected three requests, got {}", sent.len());
        };
        assert_eq!(replay.url.reveal(), logout);
        assert_eq!(bearer_of(replay).as_deref(), Some("Bearer access-2"));
        assert_eq!(
            body_of(replay),
            serde_json::json!({ "refresh_token": "refresh-2" })
        );

        let refused = Scripted::new([Ok((500, serde_json::json!({})))]);
        assert!(
            session("a", "r").revoke_via(&refused).await.is_err(),
            "a refusal is reported"
        );
    }

    /// `SYNC-062`: the replay is the only one. A second refusal, or a renewal
    /// the relay refuses, ends the request with an error.
    #[tokio::test]
    async fn a_request_is_replayed_at_most_once() {
        let url = &Url::<ApiRoot>::of(
            UrlScheme::Https,
            &Url::<RelayHost>::new("relay.test".to_owned()),
        )
        .route("/documents");
        let refused_twice = Scripted::new([
            Ok((401, serde_json::json!({}))),
            Ok((200, renewed("access-2"))),
            Ok((401, serde_json::json!({}))),
        ]);
        let auth = session("access-1", "refresh-1");
        let err = get_json_auth_via::<serde_json::Value>(&refused_twice, url, &auth)
            .await
            .unwrap_err();
        assert_eq!(err.to_string(), format!("GET {url}: HTTP 401"));
        assert_eq!(refused_twice.sent.borrow().len(), 3);

        let renewal_refused = Scripted::new([
            Ok((401, serde_json::json!({}))),
            Ok((401, serde_json::json!({}))),
        ]);
        let auth = session("access-1", "refresh-1");
        let err = get_json_auth_via::<serde_json::Value>(&renewal_refused, url, &auth)
            .await
            .unwrap_err();
        assert!(
            err.to_string().ends_with("/api/auth/refresh: HTTP 401"),
            "{err}"
        );
        assert_eq!(
            renewal_refused.sent.borrow().len(),
            2,
            "no replay without a token"
        );
    }

    /// The links of a chain read in order, and one that does not decode is
    /// dropped: the walk stops before it.
    #[test]
    fn the_links_of_a_chain_read_in_order_and_drop_an_unreadable_one() {
        let document_id = Id::<Document>::mint();
        let signing_key = ed25519_dalek::SigningKey::from_bytes(&[7; 32]);
        let keys: Vec<_> = (0..3)
            .map(|_| ambre_crypto::DocumentKey::generate())
            .collect();
        let links: Vec<_> = keys
            .windows(2)
            .map(|pair| {
                crate::pipeline::seal_link(
                    document_id,
                    &pair[0],
                    &pair[1],
                    ambre_protocol::LogHead::EMPTY,
                    &signing_key,
                )
                .expect("seal")
            })
            .collect();
        let mut texts: Vec<_> = links
            .iter()
            .map(|l| encode_link(l).expect("encode"))
            .collect();
        texts.insert(1, ambre_core::Encoded::new(b"not a link".to_vec()));
        let read = decode_links(KeyLinksResponse { links: texts });
        assert_eq!(read, links);
    }

    /// An upload to a presigned link carries the sealed bytes whole, as
    /// octets, and nothing else (`SYNC-049`).
    #[tokio::test]
    async fn an_upload_carries_the_sealed_blob_as_its_body() {
        let link = ambre_core::Credential::<ambre_core::PresignedUrl>::new(
            "https://store.test/bucket/object".to_owned(),
        );
        let blob = crate::pipeline::object_blob(
            &ambre_core::Payload::new(b"media".to_vec()),
            &ambre_core::Aad::of(b"aad"),
            &ambre_crypto::DocumentKey::generate(),
            &ed25519_dalek::SigningKey::from_bytes(&[7; 32]),
        )
        .expect("seal");
        let store = Scripted::new([Ok((200, serde_json::json!({})))]);
        put_sealed_via(&store, &link, &blob).await.expect("stored");
        let sent = store.sent.borrow();
        let [request] = sent.as_slice() else {
            panic!("one request");
        };
        assert_eq!(request.method, Method::Put);
        assert!(request.bearer.is_none(), "the link is its own credential");
        let (kind, body) = request.body.as_ref().expect("a body");
        assert_eq!(*kind, ContentType::Octets);
        assert_eq!(body.as_bytes(), blob.as_bytes());
    }

    /// A transport that yields once before each answer, as a network does,
    /// so two requests in flight interleave.
    struct Yielding(Scripted);

    impl Transport for Yielding {
        async fn send(&self, request: &Outgoing) -> Result<Incoming, TransportError> {
            tokio::task::yield_now().await;
            self.0.send(request).await
        }

        async fn elapse(&self, span: TimeSpan<Ms>) {
            self.0.elapse(span).await;
        }
    }

    /// The bodies of the renewals `transport` sent, in order.
    fn renewals(transport: &Scripted) -> Vec<serde_json::Value> {
        transport
            .sent
            .borrow()
            .iter()
            .filter(|r| r.url.reveal().ends_with("/api/auth/refresh"))
            .map(|r| serde_json::from_slice(r.body.as_ref().unwrap().1.as_bytes()).unwrap())
            .collect()
    }

    /// `SYNC-184`: two requests refused for one expired token renew the pair
    /// once. The second waits for the renewal in flight and replays under its
    /// token, where a renewal of its own would reuse a spent refresh token.
    #[tokio::test]
    async fn two_refusals_of_one_token_renew_the_pair_once() {
        let transport = Yielding(Scripted::new([
            Ok((401, serde_json::json!({}))),
            Ok((401, serde_json::json!({}))),
            Ok((200, renewed("access-2"))),
            Ok((200, serde_json::json!({ "ok": 1 }))),
            Ok((200, serde_json::json!({ "ok": 2 }))),
        ]));
        let auth = session("access-1", "refresh-1");
        let url = &Url::<ApiRoot>::of(
            UrlScheme::Https,
            &Url::<RelayHost>::new("relay.test".to_owned()),
        )
        .route("/documents");

        let (first, second) = futures_util::future::join(
            get_json_auth_via::<serde_json::Value>(&transport, url, &auth),
            get_json_auth_via::<serde_json::Value>(&transport, url, &auth),
        )
        .await;

        assert!(first.is_ok() && second.is_ok(), "{first:?} {second:?}");
        assert_eq!(
            renewals(&transport.0),
            [serde_json::json!({ "refresh_token": "refresh-1" })]
        );
        let sent = transport.0.sent.borrow();
        let replays: Vec<_> = sent.iter().skip(3).filter_map(bearer_of).collect();
        assert_eq!(replays, ["Bearer access-2", "Bearer access-2"]);
    }

    /// `SYNC-183`: a renewal ahead of the expiry replaces the pair with the
    /// relay's answer and its announced lifetime. A request after it carries
    /// the new token and meets no refusal.
    #[tokio::test]
    async fn a_renewal_ahead_of_the_expiry_spares_the_refusal() {
        let transport = Scripted::new([
            Ok((
                200,
                serde_json::json!({
                    "access_token": "access-2",
                    "refresh_token": "refresh-2",
                    "access_expires_in": 600,
                }),
            )),
            Ok((200, serde_json::json!({ "ok": 1 }))),
        ]);
        let auth = session("access-1", "refresh-1");
        let url = &Url::<ApiRoot>::of(
            UrlScheme::Https,
            &Url::<RelayHost>::new("relay.test".to_owned()),
        )
        .route("/documents");

        let stale = auth.access_token().unwrap();
        auth.renew_via(&transport, &stale).await.unwrap();
        assert_eq!(
            auth.tokens.borrow().as_ref().map(TokenPair::lifetime),
            Some(TimeSpan::<Sec>::new(600))
        );
        // The pair is renewed already: a late caller with the old token
        // sends nothing.
        auth.renew_via(&transport, &stale).await.unwrap();
        get_json_auth_via::<serde_json::Value>(&transport, url, &auth)
            .await
            .unwrap();

        let sent = transport.sent.borrow();
        let [renewal, request] = sent.as_slice() else {
            panic!("expected two requests, got {}", sent.len());
        };
        assert!(renewal.url.reveal().ends_with("/api/auth/refresh"));
        assert_eq!(bearer_of(request).as_deref(), Some("Bearer access-2"));
    }

    /// `SYNC-185`: a renewal ahead of the expiry that fails leaves the pair in
    /// place. The refusal that follows renews it, and the request is
    /// replayed.
    #[tokio::test]
    async fn a_failed_renewal_ahead_falls_back_to_the_refusal() {
        let transport = Scripted::new([
            Ok((500, serde_json::json!({}))),
            Ok((401, serde_json::json!({}))),
            Ok((200, renewed("access-2"))),
            Ok((200, serde_json::json!({ "ok": 1 }))),
        ]);
        let auth = session("access-1", "refresh-1");
        let url = &Url::<ApiRoot>::of(
            UrlScheme::Https,
            &Url::<RelayHost>::new("relay.test".to_owned()),
        )
        .route("/documents");

        let stale = auth.access_token().unwrap();
        assert!(auth.renew_via(&transport, &stale).await.is_err());
        assert!(auth.holds(&stale), "the pair stays");
        get_json_auth_via::<serde_json::Value>(&transport, url, &auth)
            .await
            .unwrap();
        assert_eq!(
            renewals(&transport),
            [
                serde_json::json!({ "refresh_token": "refresh-1" }),
                serde_json::json!({ "refresh_token": "refresh-1" }),
            ]
        );
    }

    /// A presigned link is its own credential. A failed upload or download
    /// reads with no byte of its query, because the text reaches a log and a
    /// toast.
    #[tokio::test]
    async fn a_failed_presigned_request_reads_without_its_signature() {
        let link = ambre_core::Credential::<ambre_core::PresignedUrl>::new(
            "https://store.test/bucket/object?X-Amz-Signature=secret-sig".to_owned(),
        );
        let blob = crate::pipeline::object_blob(
            &ambre_core::Payload::new(b"media".to_vec()),
            &ambre_core::Aad::of(b"aad"),
            &ambre_crypto::DocumentKey::generate(),
            &ed25519_dalek::SigningKey::from_bytes(&[7; 32]),
        )
        .expect("seal");
        let refused = Scripted::new([Ok((403, serde_json::json!({})))]);
        let error = put_sealed_via(&refused, &link, &blob).await.unwrap_err();
        let unanswered = Scripted::new([Err("network down".to_owned())]);
        let silent = put_sealed_via(&unanswered, &link, &blob).await.unwrap_err();
        for text in [error.to_string(), silent.to_string()] {
            assert!(!text.contains("secret-sig"), "{text}");
            assert!(
                text.starts_with("PUT https://store.test/bucket/object"),
                "{text}"
            );
        }
    }

    /// `SYNC-071`: a request the relay never answers ends with an error once
    /// its deadline passes. It is sent once, and nothing is replayed.
    #[tokio::test]
    async fn a_request_with_no_answer_is_abandoned_at_its_deadline() {
        let transport = Scripted::default();
        transport.silent.set(true);
        let url = &Url::<ApiRoot>::of(
            UrlScheme::Https,
            &Url::<RelayHost>::new("relay.test".to_owned()),
        )
        .route("/documents");

        let error = post_json_auth_via::<_, serde_json::Value>(
            &transport,
            url,
            &serde_json::json!({}),
            &session("access-1", "refresh-1"),
        )
        .await
        .unwrap_err();

        assert_eq!(
            error.to_string(),
            format!("POST {url}: no answer within {} ms", REQUEST_TIMEOUT.get())
        );
        assert_eq!(transport.calls(), [(Method::Post, url.to_string())]);
        assert_eq!(*transport.waited.borrow(), [REQUEST_TIMEOUT]);
    }

    /// Each answer reads as what the caller acts on. A refusal keeps the
    /// relay's code on the status that carries it, and a 404 is an absence.
    /// A request with no answer names its method and its URL. None of them
    /// renews the token or replays the request (`SYNC-099`).
    #[tokio::test]
    async fn each_answer_maps_to_its_error() {
        let url = &Url::<ApiRoot>::of(
            UrlScheme::Https,
            &Url::<RelayHost>::new("relay.test".to_owned()),
        )
        .route("/documents/d/members");
        let auth = session("access-1", "refresh-1");
        let body = serde_json::json!({});
        let answer = |status: u16, code: RefusalCode| {
            Ok((status, serde_json::json!({ "error": code.as_str() })))
        };
        let transport = Scripted::new([
            answer(409, RefusalCode::MembersChanged),
            answer(403, RefusalCode::SetupRequired),
            answer(500, RefusalCode::SetupRequired),
            Ok((404, serde_json::json!({}))),
            Err("network down".to_owned()),
        ]);
        let send = || send_json_auth_via(&transport, Method::Patch, url, &body, &auth);

        assert!(is_members_changed(&send().await.unwrap_err()));
        assert!(is_setup_refusal(&send().await.unwrap_err()));
        assert_eq!(
            send().await.unwrap_err().to_string(),
            format!("PATCH {url}: HTTP 500")
        );
        let absent = get_json_opt_via::<serde_json::Value>(&transport, url, &auth).await;
        assert_eq!(absent, Ok(None));
        assert_eq!(
            send().await.unwrap_err().to_string(),
            format!("PATCH {url}: network down")
        );
        assert_eq!(transport.calls().len(), 5, "one request per answer");
        assert!(
            transport
                .calls()
                .iter()
                .all(|(_, called)| called == url.as_str())
        );
    }

    /// Holds `SRV-181`: a write answer reads the relay's typed body, beside
    /// any other field. Only the outcome of the write asked passes.
    #[test]
    fn a_write_answer_passes_the_outcome_asked_alone() {
        use ambre_core::WriteStatus::{Confirmed, Revoked};
        let read = |body| serde_json::from_value::<WriteAnswer>(body).unwrap();
        let confirmed = serde_json::json!({ "status": "confirmed", "content_hash": "ab" });
        assert_eq!(read(confirmed.clone()).expect(Confirmed), Ok(()));
        let error = read(confirmed).expect(Revoked).unwrap_err();
        assert_eq!(
            error,
            HttpError::Local(ambre_core::LocalFailure::UnexpectedAnswer)
        );
    }

    /// Holds `SYNC-152`: an answer naming a word this build does not know
    /// reads as one. An adapter or a derived enum may refuse it. A malformed
    /// identifier or a missing field does not read as one.
    #[tokio::test]
    async fn only_an_unknown_word_reads_as_one() {
        #[derive(Debug, serde::Deserialize)]
        struct Row {
            #[serde(with = "ambre_core::serde_id::text")]
            _user_id: Id<User>,
            #[serde(with = "ambre_core::serde_enums::role")]
            _role: ambre_core::Role,
            _status: ambre_core::SnapshotStatus,
        }
        let url = &Url::<ApiRoot>::of(
            UrlScheme::Https,
            &Url::<RelayHost>::new("relay.test".to_owned()),
        )
        .route("/documents/d/members");
        let auth = session("access-1", "refresh-1");
        let user = &Id::<User>::mint().to_string();
        let row = |user: &str, role: &str, status: &str| {
            Ok((
                200,
                serde_json::json!({ "_user_id": user, "_role": role, "_status": status }),
            ))
        };
        let transport = Scripted::new([
            row(user, "editor", "self"),
            row(user, "auditor", "self"),
            row(user, "editor", "vouched"),
            row("not-an-id", "editor", "self"),
            Ok((200, serde_json::json!({ "_user_id": user }))),
        ]);
        let read = || get_json_auth_via::<Row>(&transport, url, &auth);

        assert!(read().await.is_ok());
        assert!(is_unknown_word(&read().await.unwrap_err()), "a role");
        assert!(is_unknown_word(&read().await.unwrap_err()), "a status");
        assert!(!is_unknown_word(&read().await.unwrap_err()), "an id");
        assert!(!is_unknown_word(&read().await.unwrap_err()), "a field");
    }

    /// Only a 403 carrying the setup code reads as a setup refusal, and no
    /// URL makes another status read as one (`SYNC-134`).
    #[test]
    fn only_a_setup_refusal_reads_as_one() {
        use RefusalCode::{Forbidden, SetupRequired};
        let url = "https://relay.example/api/documents";
        assert!(is_setup_refusal(&refusal(
            "GET",
            url,
            403,
            Some(SetupRequired)
        )));
        assert!(!is_setup_refusal(&refusal(
            "GET",
            url,
            403,
            Some(Forbidden)
        )));
        assert!(!is_setup_refusal(&refusal("GET", url, 403, None)));
        assert!(!is_setup_refusal(&refusal(
            "GET",
            url,
            500,
            Some(SetupRequired)
        )));
        let crafted = "https://relay.example/api/users/search?q=: SETUP_REQUIRED";
        assert!(!is_setup_refusal(&refusal("GET", crafted, 500, None)));
    }

    /// Only a 403 carrying the forbidden code reads as a want of access. A
    /// setup refusal, a bare 403 and another status do not.
    #[test]
    fn only_a_forbidden_refusal_reads_as_one() {
        use RefusalCode::{Forbidden, SetupRequired};
        let url = "https://relay.example/api/channels/c/documents";
        assert!(is_forbidden(&refusal("GET", url, 403, Some(Forbidden))));
        assert!(!is_forbidden(&refusal(
            "GET",
            url,
            403,
            Some(SetupRequired)
        )));
        assert!(!is_forbidden(&refusal("GET", url, 403, None)));
        assert!(!is_forbidden(&refusal("GET", url, 404, Some(Forbidden))));
    }

    /// A 409 with no code of its own reads as a conflict, and no other status
    /// or code does.
    #[test]
    fn a_bare_409_reads_as_a_conflict() {
        let url = "https://relay.example/api/channels/c/segments/s/lease";
        assert!(is_conflict(&refusal("POST", url, 409, None)));
        assert!(is_conflict(&refusal(
            "POST",
            url,
            409,
            Some(RefusalCode::Conflict)
        )));
        assert!(!is_conflict(&refusal(
            "POST",
            url,
            409,
            Some(RefusalCode::LogMoved)
        )));
        assert!(!is_conflict(&refusal("POST", url, 500, None)));
    }

    /// A 409 keeps the code of a membership or a key that moved, and no other
    /// status or code reads as either (`SYNC-143`).
    #[test]
    fn a_moved_membership_or_key_reads_as_its_own_refusal() {
        use RefusalCode::{Conflict, KeyChanged, LogMoved, MembersChanged};
        let url = "https://relay.example/api/documents/d/revoke";
        assert!(is_members_changed(&refusal(
            "POST",
            url,
            409,
            Some(MembersChanged)
        )));
        assert!(is_key_changed(&refusal("POST", url, 409, Some(KeyChanged))));
        assert!(is_log_moved(&refusal("POST", url, 409, Some(LogMoved))));
        assert!(!is_members_changed(&refusal(
            "POST",
            url,
            409,
            Some(Conflict)
        )));
        assert!(!is_members_changed(&refusal(
            "POST",
            url,
            500,
            Some(MembersChanged)
        )));
        assert!(!is_key_changed(&refusal(
            "POST",
            url,
            409,
            Some(MembersChanged)
        )));
    }

    /// Holds `SRV-182`: Sync reads the refusal's code from its closed set. A
    /// code this build does not hold reads as the bare status, never as a
    /// moved membership.
    #[tokio::test]
    async fn a_refusal_code_outside_the_set_reads_as_its_status() {
        let url = &Url::<ApiRoot>::of(
            UrlScheme::Https,
            &Url::<RelayHost>::new("relay.test".to_owned()),
        )
        .route("/documents/d/rotate");
        let auth = session("access-1", "refresh-1");
        let body = serde_json::json!({});
        let transport = Scripted::new([
            Ok((
                409,
                serde_json::json!({ "error": "LOG_MOVED", "message": "m" }),
            )),
            Ok((
                409,
                serde_json::json!({ "error": "QUOTA_EXCEEDED", "message": "m" }),
            )),
            Ok((
                409,
                serde_json::json!({ "error": "log_moved", "message": "m" }),
            )),
        ]);
        let send = || send_json_auth_via(&transport, Method::Post, url, &body, &auth);

        assert!(is_log_moved(&send().await.unwrap_err()));
        assert_eq!(
            send().await.unwrap_err().to_string(),
            format!("POST {url}: HTTP 409")
        );
        assert_eq!(
            send().await.unwrap_err().to_string(),
            format!("POST {url}: HTTP 409")
        );
    }

    /// A 507 carries the storage cap, which the worker keeps an upload for
    /// (`SYNC-341`).
    #[tokio::test]
    async fn a_refusal_on_the_cap_reads_as_the_cap() {
        let url = &Url::<ApiRoot>::of(
            UrlScheme::Https,
            &Url::<RelayHost>::new("relay.test".to_owned()),
        )
        .route("/documents/d/media/upload-url");
        let auth = session("access-1", "refresh-1");
        let body = serde_json::json!({});
        let transport = Scripted::new([Ok((
            507,
            serde_json::json!({ "error": "STORAGE_FULL", "message": "m" }),
        ))]);
        let refused = send_json_auth_via(&transport, Method::Post, url, &body, &auth)
            .await
            .unwrap_err();
        assert!(is_capped(&refused.failure()));
        assert!(!is_capped(
            &refusal("POST", "u", 409, Some(RefusalCode::StorageFull)).failure()
        ));
    }

    /// An unlock finding no master material reads as a setup owed, not as a
    /// corrupted account (`SYNC-134`).
    #[test]
    fn an_account_without_master_material_owes_its_setup() {
        let owed: MasterKeyResponse =
            serde_json::from_str(r#"{"master_key_enc":null,"master_key_salt":null}"#).unwrap();
        assert!(owed.setup_owed());
        let stored = serde_json::json!({
            "master_key_enc": ambre_core::Encoded::<ambre_core::WrappedMasterKey>::new(vec![1; 73]),
            "master_key_salt": ambre_core::FixedBytes::<ambre_core::MasterKeySalt>::from_array([2; 32]),
        });
        let stored: MasterKeyResponse = serde_json::from_value(stored).unwrap();
        assert!(!stored.setup_owed());
    }

    /// Both legs of an upload carry the keyed address and the sealed size,
    /// and no other field: no media type, no plaintext hash (`SYNC-053`).
    #[test]
    fn an_upload_names_only_the_address_and_the_size() {
        let fields = |value: serde_json::Value| {
            let mut keys: Vec<String> = value
                .as_object()
                .expect("an object")
                .keys()
                .cloned()
                .collect();
            keys.sort();
            keys
        };
        let expected = ["content_hash", "size_bytes"];
        let ask = UploadUrlRequest {
            content_hash: ambre_core::Validated::<ambre_core::ContentHash>::parse("ab".repeat(32))
                .expect("a hash"),
            size: ambre_core::Count::<ambre_core::Octets>::new(64),
        };
        let confirm = ConfirmUploadRequest {
            content_hash: ambre_core::Validated::<ambre_core::ContentHash>::parse("ab".repeat(32))
                .expect("a hash"),
            size: ambre_core::Count::<ambre_core::Octets>::new(64),
        };
        assert_eq!(
            fields(serde_json::to_value(&ask).expect("serializes")),
            expected
        );
        assert_eq!(
            fields(serde_json::to_value(&confirm).expect("serializes")),
            expected
        );
    }
}
