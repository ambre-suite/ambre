use super::*;

// layout-exception: the wire rule of the primitive driver reads the relay's
// rows in this file alone (`SRV-179`, `SRV-180`, `SRV-182`). The two sinks of
// a session token are named here alone too (`ARCH-049`). So the rows, the
// bearer and the link stay whole here.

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
pub(super) struct RefreshRequest {
    pub(super) refresh_token: Credential<RefreshToken>,
}

/// The browser's `fetch`, the transport of the running worker.
pub(crate) struct Fetch;

/// The host of the page the worker serves, port included: the host the relay
/// answers on (`worker.rs`). Empty outside a worker.
fn page_host() -> String {
    use wasm_bindgen::JsCast;
    js_sys::global()
        .dyn_into::<web_sys::WorkerGlobalScope>()
        .map(|scope| scope.location().host())
        .unwrap_or_default()
}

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
        if let Target::Object(link) = &request.url {
            // A link names `https` and a public host, or the host of the page
            // (`SYNC-360`, audit `W629`). The store answers with no redirect,
            // and the request carries no cookie and no referrer.
            let page = page_host();
            link.present_link(|text| super::object_link::vet_object_link(text, &page))
                .map_err(|refusal| TransportError::Fetch(refusal.to_string()))?;
            builder = builder
                .redirect(web_sys::RequestRedirect::Error)
                .credentials(web_sys::RequestCredentials::Omit)
                .referrer_policy(web_sys::ReferrerPolicy::NoReferrer);
        }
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
pub(super) struct RefusalBody {
    pub(super) error: RefusalCode,
}

#[cfg(feature = "dev-login")]
#[derive(Serialize)]
pub(crate) struct DevLoginRequest {
    pub username: ambre_core::Validated<ambre_core::DisplayName>,
    pub signing_pub_key: ambre_core::FixedBytes<ambre_core::PublicKey>,
    pub exchange_pub_key: ambre_core::FixedBytes<ambre_core::ExchangePublicKey>,
    /// The post-quantum keys the name derives (`SRV-421`).
    pub xwing_pub_key: ambre_core::FixedBytes<ambre_core::XWingPublicKey>,
    pub mldsa_pub_key: ambre_core::FixedBytes<ambre_core::MlDsaPublicKey>,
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
    /// The post-quantum keys the relay holds for the account. Each is `None`
    /// for an account set up before it held any. An unlock then registers
    /// the keys its seed derives (`SYNC-370`).
    #[serde(default)]
    pub xwing_pubkey: Option<ambre_core::FixedBytes<ambre_core::XWingPublicKey>>,
    #[serde(default)]
    pub mldsa_pubkey: Option<ambre_core::FixedBytes<ambre_core::MlDsaPublicKey>>,
}

/// The post-quantum keys of an account set up before it held any
/// (`PUT /api/keys/post-quantum`). The proof of its signing key over the
/// account and the four keys rides along (`SYNC-370`, `SRV-428`).
#[derive(Serialize)]
pub(crate) struct StorePostQuantumKeysRequest {
    pub xwing_pubkey: ambre_core::FixedBytes<ambre_core::XWingPublicKey>,
    pub mldsa_pubkey: ambre_core::FixedBytes<ambre_core::MlDsaPublicKey>,
    pub signature: ambre_core::FixedBytes<ambre_core::Signature>,
}

/// The relay's answer to a post-quantum key store.
#[derive(Deserialize)]
pub(crate) struct PostQuantumStoredResponse {
    #[serde(rename = "status")]
    pub _status: ambre_core::WriteStatus,
}

/// The first key store of a signed-in account (`PUT /api/keys/master`). It
/// holds the sealed seed, its salt, the four public keys the seed derives and
/// the proof of the signing key. No seed, word or passphrase is representable
/// here (`SYNC-256`).
#[derive(Serialize)]
pub(crate) struct StoreMasterKeysRequest {
    pub master_key_enc: ambre_core::Encoded<ambre_core::WrappedMasterKey>,
    pub master_key_salt: ambre_core::FixedBytes<ambre_core::MasterKeySalt>,
    pub signing_pubkey: ambre_core::FixedBytes<ambre_core::PublicKey>,
    pub exchange_pubkey: ambre_core::FixedBytes<ambre_core::ExchangePublicKey>,
    /// The X-Wing key of the account (`SYNC-344`).
    pub xwing_pubkey: ambre_core::FixedBytes<ambre_core::XWingPublicKey>,
    /// The ML-DSA-65 key of the account (`SYNC-344`).
    pub mldsa_pubkey: ambre_core::FixedBytes<ambre_core::MlDsaPublicKey>,
    /// The signature of the signing key over the account and the four keys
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

/// `GET /api/spaces/{id}/channels`: the live channels the relay holds as
/// public in a space.
#[derive(Deserialize)]
pub(crate) struct SpaceChannelsResponse {
    #[serde(with = "ambre_core::serde_id::text::vec")]
    pub channels: Vec<Id<Channel>>,
    /// Those that wait in the trash (`SRV-502`).
    #[serde(with = "ambre_core::serde_id::text::vec")]
    pub trashed: Vec<Id<Channel>>,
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
            .filter(|entry| entry.space_id.is_none())
            .filter_map(|entry| {
                let direct = if entry.peers.is_empty() {
                    ambre_bus::DirectPeers {
                        channel_id: entry.channel_id,
                        names: entry.left.iter().map(|m| m.display_name.clone()).collect(),
                        left: entry.left.iter().map(|m| m.user_id).collect(),
                    }
                } else {
                    ambre_bus::DirectPeers {
                        channel_id: entry.channel_id,
                        names: entry.peers.clone(),
                        left: Vec::new(),
                    }
                };
                (!direct.names.is_empty()).then_some(direct)
            })
            .collect();
        (channels, self.spaces.clone(), peers)
    }
}

/// A user who was in a direct message and left it (`SRV-504`).
#[derive(Deserialize)]
pub(crate) struct FormerMember {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<ambre_core::id::User>,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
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
    /// The signing key of whoever wrapped `doc_key_enc`, which the wrap
    /// binds (`SRV-420`, `SYNC-345`). `null` for a self-wrapped row.
    #[serde(default)]
    pub wrapper_signing_pub_key: Option<ambre_core::FixedBytes<ambre_core::PublicKey>>,
    /// The display names of a direct message's other members (`SRV-220`).
    #[serde(default)]
    pub peers: Vec<ambre_core::Validated<ambre_core::DisplayName>>,
    /// Those who were in a direct message that holds the caller alone
    /// (`SRV-504`).
    #[serde(default)]
    pub left: Vec<FormerMember>,
    /// The last number the relay gave in the meta (`SRV-223`), none from a
    /// relay that lists none.
    #[serde(default)]
    pub meta_last: Option<ambre_core::Seq<ambre_core::Relay>>,
    /// The live call of the channel, none for none (`CALL-162`).
    #[serde(default, with = "ambre_core::serde_id::text::option")]
    pub call: Option<Id<ambre_core::id::Call>>,
    /// The members of the channel (`SRV-452`), none from a relay that
    /// counts none.
    #[serde(default)]
    pub member_count: Option<ambre_core::Count<ambre_core::Members>>,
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
            members: self.member_count,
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
    /// The caller's wrapped copy of the DocumentKey (base64). Opened with the
    /// X-Wing key to decrypt `name_enc` for the launcher list.
    #[serde(default)]
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// The signing key of whoever wrapped `doc_key_enc`, which the wrap
    /// binds (`SRV-420`, `SYNC-345`). `null` for a self-wrapped owner row.
    #[serde(default)]
    pub wrapper_signing_pub_key: Option<ambre_core::FixedBytes<ambre_core::PublicKey>>,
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
    /// When an owner deleted it. Absent outside the trash (`SRV-456`).
    #[serde(default)]
    pub trashed_at: Option<ambre_core::Instant<ambre_core::Relayed>>,
    /// The bytes it counts against the cap from the trash (`SRV-460`).
    #[serde(default)]
    pub stored_bytes: Option<ambre_core::Count<ambre_core::Octets>>,
    /// The channel a `meta` in the trash stands for (`SRV-501`).
    #[serde(default)]
    pub channel: Option<TrashedChannel>,
}

/// The channel of a `meta` in the trash.
#[derive(Deserialize)]
pub(crate) struct TrashedChannel {
    #[serde(default, with = "ambre_core::serde_id::text::option")]
    pub space_id: Option<Id<Space>>,
    #[serde(rename = "public", with = "ambre_core::serde_enums::visibility_flag")]
    pub visibility: ambre_core::Visibility,
}

impl TrashedChannel {
    /// The space whose key the row carries: that of a public channel. A
    /// private one carries its own key.
    pub(crate) fn space_of_public(&self) -> Option<Id<Space>> {
        self.space_id
            .filter(|_| self.visibility == ambre_core::Visibility::Public)
    }
}

/// `DELETE /api/channels/{id}`: the name of a public channel, sealed for the
/// trash of the owners of its space (`SYNC-436`).
#[derive(Serialize)]
pub(crate) struct DeleteChannelRequest {
    pub name_enc: ambre_core::Encoded<ambre_core::SealedName>,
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
    /// The seal, the second entry, which commits to the digest of
    /// `doc_key_enc` (`SYNC-376`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seal: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    /// Whether the document is a Murmure space, which its members list. The
    /// JSON flag `space` is written for a space alone.
    #[serde(
        skip_serializing_if = "ambre_core::serde_enums::space_flag::is_personal",
        serialize_with = "ambre_core::serde_enums::space_flag::serialize"
    )]
    pub space: ambre_core::DocumentScope,
    /// Whether the document is a copy this client still writes (`SRV-462`).
    pub draft: ambre_core::Draft,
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
    /// Whether the segment is final already. An older relay names nothing.
    #[serde(default)]
    pub finality: ambre_core::Finality,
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

impl JoinHeadResponse {
    /// The place after the last entry, where the next one is signed.
    ///
    /// # Errors
    ///
    /// [`SyncError::Malformed`] when the answer names no last entry, or one
    /// that does not read.
    pub(crate) fn next(&self) -> Result<ambre_protocol::LogHead, crate::error::SyncError> {
        let previous = self
            .last
            .as_ref()
            .and_then(crate::channels::digest_of)
            .ok_or(crate::error::SyncError::Malformed(
                crate::error::Part::JoinHead,
            ))?;
        Ok(ambre_protocol::LogHead {
            position: self.length,
            previous: Some(previous),
        })
    }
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
    /// The signing key of whoever wrapped `doc_key_enc`, which a wrap of
    /// version 2 binds (`SRV-420`, `SYNC-345`).
    #[serde(default)]
    pub wrapper_signing_pub_key: ServedKey<ambre_core::PublicKey>,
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
    /// The post-quantum keys of the account, absent before it registered
    /// them (`SRV-420`). An invitation's entry signs their digest (`SYNC-369`).
    #[serde(default)]
    pub xwing_pubkey: Option<ambre_core::FixedBytes<ambre_core::XWingPublicKey>>,
    #[serde(default)]
    pub mldsa_pubkey: Option<ambre_core::FixedBytes<ambre_core::MlDsaPublicKey>>,
}

#[derive(Deserialize)]
pub(crate) struct PubkeysResponse {
    pub signing_pubkey: ambre_core::FixedBytes<ambre_core::PublicKey>,
    pub exchange_pubkey: ambre_core::FixedBytes<ambre_core::ExchangePublicKey>,
    /// The post-quantum keys of the account, absent before it registered
    /// them (`SRV-420`). An invitation's entry signs their digest (`SYNC-369`).
    #[serde(default)]
    pub xwing_pubkey: Option<ambre_core::FixedBytes<ambre_core::XWingPublicKey>>,
    #[serde(default)]
    pub mldsa_pubkey: Option<ambre_core::FixedBytes<ambre_core::MlDsaPublicKey>>,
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
    /// The entries of the channels of a space (`SYNC-403`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub channels: Vec<ChannelRemovalRequest>,
}

/// The entries of one channel, in a removal from its space (`SYNC-403`).
#[derive(Serialize)]
pub(crate) struct ChannelRemovalRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub meta_id: Id<Meta>,
    pub entry: ambre_core::Encoded<ambre_core::EncodedLogEntry>,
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
    /// The entries of the channels of a space (`SYNC-403`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub channels: Vec<ChannelRemovalRequest>,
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
    /// The snapshots of one member that stand, when the request asks for
    /// them (`SRV-490`). Each row is read on its own: one that does not read
    /// costs its own name, never the removal that asked (`SYNC-402`).
    #[serde(default)]
    pub standing: Vec<Box<serde_json::value::RawValue>>,
    /// The channels of the space the reader may sign the removal of that
    /// member from (`SRV-492`). Absent for a document that is no space.
    #[serde(default)]
    pub channels: Option<DepartureChannels>,
}

/// The channels a removal from a space signs for (`SRV-492`).
#[derive(Deserialize)]
pub(crate) struct DepartureChannels {
    /// At most [`ambre_protocol::SPACE_REMOVALS_MAX`] of them.
    pub listed: Vec<DepartureChannel>,
    /// How many there are.
    pub total: ambre_core::Count<ambre_core::SpaceRemovals>,
}

/// One channel a removal from its space signs for.
#[derive(Deserialize)]
pub(crate) struct DepartureChannel {
    /// The end of its log, and the role of the member in it.
    pub head: JoinHeadResponse,
    /// The snapshots of the member that stand in it, each read on its own.
    #[serde(default)]
    pub standing: Vec<Box<serde_json::value::RawValue>>,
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

/// No key: the relay served none, as for an account that registered no
/// post-quantum key yet.
impl<R: FixedRole> Default for ServedKey<R> {
    fn default() -> Self {
        Self(None)
    }
}

/// The digest of the three keys a member row serves beside its signing key
/// (`SYNC-369`), or `None` when one of them is absent or malformed.
pub(crate) fn served_member_keys(
    exchange: &ServedKey<ambre_core::ExchangePublicKey>,
    xwing: &ServedKey<ambre_core::XWingPublicKey>,
    mldsa: &ServedKey<ambre_core::MlDsaPublicKey>,
) -> Option<ambre_core::FixedBytes<ambre_core::MemberKeysDigest>> {
    Some(ambre_protocol::member_keys_digest(
        exchange.key()?,
        xwing.key()?,
        mldsa.key()?,
    ))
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
    /// The id of the member's avatar picture, absent for the initials or a
    /// relay that predates it (`ambre-spec-profile.md section 3`).
    #[serde(default, with = "ambre_core::serde_id::text::option")]
    pub avatar: Option<Id<ambre_core::id::Avatar>>,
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
    /// The signing key of whoever wrapped `doc_key_enc`, which a wrap of
    /// version 2 binds (`SRV-420`, `SYNC-345`).
    #[serde(default)]
    pub wrapper_signing_pub_key: ServedKey<ambre_core::PublicKey>,
    /// The post-quantum keys of the member, absent before it registered
    /// them (`SRV-420`). An entry about the member signs their digest
    /// (`SYNC-369`).
    #[serde(default)]
    pub xwing_pub_key: ServedKey<ambre_core::XWingPublicKey>,
    #[serde(default)]
    pub mldsa_pub_key: ServedKey<ambre_core::MlDsaPublicKey>,
    /// Whether the member still has to answer the request of a direct
    /// message (`SRV-445`). An older relay writes none: accepted.
    #[serde(default)]
    pub consent: ambre_bus::Consent,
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
