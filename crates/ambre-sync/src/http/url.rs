//! Each URL names its kind in its type, so a route never stands where a
//! socket or a host is due. A query value is percent-encoded whole
//! (`SYNC-179`).

use super::*;

/// The marker of one kind of relay address. Sealed: every kind lives in
/// this module.
pub trait UrlKind: sealed::Sealed + 'static {
    /// The name `Debug` prints, as the hand-written type printed its own.
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames>;
}

mod sealed {
    /// Closes [`super::UrlKind`].
    pub trait Sealed {}
}

/// One address of the kind `K`: the text a fetch, a socket or a log line
/// reads. Each kind has its own constructor, so no text a user typed becomes
/// a route.
pub struct Url<K: UrlKind> {
    text: String,
    kind: PhantomData<fn() -> K>,
}

impl<K: UrlKind> Url<K> {
    /// The address `text`, for this module alone.
    pub(super) const fn at(text: String) -> Self {
        Self {
            text,
            kind: PhantomData,
        }
    }

    /// The address, as a fetch or the browser's socket constructor takes it.
    pub(crate) fn as_str(&self) -> &str {
        &self.text
    }
}

impl<K: UrlKind> Clone for Url<K> {
    fn clone(&self) -> Self {
        Self::at(self.text.clone())
    }
}

impl<K: UrlKind> PartialEq for Url<K> {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl<K: UrlKind> Eq for Url<K> {}

/// `NAME("...")`, as the derived `Debug` of the hand-written type printed
/// it.
impl<K: UrlKind> std::fmt::Debug for Url<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple(K::NAME.as_str()).field(&self.text).finish()
    }
}

impl<K: UrlKind> std::fmt::Display for Url<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

/// The relay as the page names it: a host and an optional port, such as
/// `relay.example` or `localhost:3000`. Every URL of the relay is built from
/// it, through [`Url<ApiRoot>`] or the socket address.
pub enum RelayHost {}

impl sealed::Sealed for RelayHost {}

impl UrlKind for RelayHost {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("RelayHost");
}

impl Url<RelayHost> {
    /// The host the page configured.
    pub fn new(host: String) -> Self {
        Self::at(host)
    }

    /// Whether the relay runs on this machine, which speaks plain HTTP.
    pub(crate) fn is_local(&self) -> bool {
        self.text.starts_with("localhost") || self.text.starts_with("127.0.0.1")
    }
}

/// The scheme of every relay address: plain HTTP for a relay on this
/// machine, TLS for any other. The socket follows the same choice, so a
/// local dev relay never sees a TLS handshake it cannot answer. The worker
/// takes the scheme of its page first (`SYNC-271`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UrlScheme {
    Http,
    Https,
}

impl UrlScheme {
    /// The scheme `host` speaks: `Http` on this machine, `Https` elsewhere.
    pub(crate) fn of(host: &Url<RelayHost>) -> Self {
        if host.is_local() {
            Self::Http
        } else {
            Self::Https
        }
    }

    /// The scheme of the page that started the worker, when its protocol
    /// names one. The relay sits at the origin of that page, so a page served
    /// over TLS reaches the relay over TLS, even on this machine (`SYNC-271`).
    /// A page with no scheme falls back to the rule of [`UrlScheme::of`].
    #[cfg_attr(
        all(not(test), not(target_arch = "wasm32")),
        expect(dead_code, reason = "only the wasm worker start and the tests read it")
    )]
    pub(crate) fn of_page(page: Option<Self>, host: &Url<RelayHost>) -> Self {
        page.unwrap_or_else(|| Self::of(host))
    }
}

impl std::fmt::Display for UrlScheme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Http => "http",
            Self::Https => "https",
        })
    }
}

/// The root of the relay's REST routes, `{scheme}://{host}/api`. Built in
/// one place, so no route adds or forgets the `/api` itself.
pub(crate) enum ApiRoot {}

impl sealed::Sealed for ApiRoot {}

impl UrlKind for ApiRoot {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ApiRoot");
}

impl Url<ApiRoot> {
    /// The root of `host`'s routes under `scheme`.
    pub(crate) fn of(scheme: UrlScheme, host: &Url<RelayHost>) -> Self {
        Self::at(format!("{scheme}://{host}/api"))
    }

    /// The URL of the route at `path` under this root.
    pub(crate) fn route(&self, path: impl Into<Url<RoutePath>>) -> Url<Route> {
        Url::at(format!("{}{}", self.text, path.into().text))
    }
}

/// The path of a relay route under the API root, starting with a slash, as
/// `/documents` does. A call site writes the path as a literal or a
/// `format!`, and the route reads it from this type alone.
pub(crate) enum RoutePath {}

impl sealed::Sealed for RoutePath {}

impl UrlKind for RoutePath {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("RoutePath");
}

impl From<&str> for Url<RoutePath> {
    fn from(path: &str) -> Self {
        Self::at(path.to_owned())
    }
}

impl From<String> for Url<RoutePath> {
    fn from(path: String) -> Self {
        Self::at(path)
    }
}

/// The address of the relay's socket, `{ws|wss}://{host}/api/ws`. It carries
/// no credential: the token travels in the socket's first frame, so no log
/// line, proxy record or URL holds it (`SYNC-061`, `ambre-spec-session.md`,
/// `SRV-031`).
pub(crate) enum Socket {}

impl sealed::Sealed for Socket {}

impl UrlKind for Socket {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SocketUrl");
}

impl Url<Socket> {
    /// The socket of `host`, under the TLS choice `scheme` makes for its
    /// routes.
    #[cfg_attr(
        not(any(test, target_arch = "wasm32")),
        expect(
            dead_code,
            reason = "only the wasm socket and a test build the socket address"
        )
    )]
    pub(crate) fn of(scheme: UrlScheme, host: &Url<RelayHost>) -> Self {
        let socket = match scheme {
            UrlScheme::Http => "ws",
            UrlScheme::Https => "wss",
        };
        Self::at(format!("{socket}://{host}/api/ws"))
    }
}

/// The address of the call socket of one call on the relay,
/// `{ws|wss}://{host}/api/calls/{call}/socket`, apart from the socket of the document plane
/// (`SRV-049`). It carries no credential: the token travels in its first frame (`SRV-031`).
pub(crate) enum CallSocket {}

impl sealed::Sealed for CallSocket {}

impl UrlKind for CallSocket {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("CallSocketUrl");
}

impl Url<CallSocket> {
    /// The call socket of `call` on `host`, under the TLS choice `scheme` makes for its
    /// routes.
    #[cfg_attr(
        not(any(test, target_arch = "wasm32")),
        expect(
            dead_code,
            reason = "only the wasm socket and a test build the address"
        )
    )]
    pub(crate) fn of(
        scheme: UrlScheme,
        host: &Url<RelayHost>,
        call: ambre_core::id::Id<ambre_core::id::Call>,
    ) -> Self {
        let socket = match scheme {
            UrlScheme::Http => "ws",
            UrlScheme::Https => "wss",
        };
        Self::at(format!("{socket}://{host}/api/calls/{call}/socket"))
    }
}

/// The URL of one of the relay's REST routes. Only [`Url::route`] builds
/// one, and every helper that attaches the access token takes one. A
/// presigned object-storage link is not one, so the token never reaches the
/// storage host.
pub(crate) enum Route {}

impl sealed::Sealed for Route {}

impl UrlKind for Route {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("RelayUrl");
}

impl Url<Route> {
    /// The route at `path` below this one, such as `/media` below a
    /// document's route.
    pub(crate) fn join(&self, path: impl Into<Url<RoutePath>>) -> Self {
        Self::at(format!("{}{}", self.text, path.into().text))
    }

    /// This route with the one query parameter `key` set to `value`. The
    /// value is percent-encoded whole, so no character of it ends the value,
    /// opens another parameter or a fragment, or decodes as another character
    /// (`SYNC-179`).
    pub(crate) fn query(&self, key: QueryKey, value: &str) -> Self {
        let value = percent_encoding::utf8_percent_encode(value, QUERY_VALUE);
        Self::at(format!("{}?{}={value}", self.text, key.as_str()))
    }
}

/// The query parameters a relay route reads. A closed set, so a key never
/// comes from text a user typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QueryKey {
    /// The search text of `/users/search`.
    Query,
}

impl QueryKey {
    fn as_str(self) -> &'static str {
        match self {
            Self::Query => "query",
        }
    }
}

/// Every byte but the unreserved characters of RFC 3986 is encoded in a
/// query value.
const QUERY_VALUE: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');
