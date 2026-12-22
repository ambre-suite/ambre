//! The endpoint of a push subscription, admitted against the push services
//! the relay lists (`PUSH-005`).
//!
//! The relay sends a request to the address a client hands it. Without a
//! list, a member could aim the relay at any host its network reaches: an
//! internal service, a metadata address, another tenant. So the relay posts to
//! the hosts of the browser vendors' push services alone, over HTTPS, on the
//! default port.

/// The longest endpoint the relay stores. The services answer addresses of a
/// few hundred characters; the cap bounds the row a client writes.
pub const ENDPOINT_MAX_LEN: usize = 1024;

/// The push services of the browsers the client runs in: Chrome and Edge on
/// FCM, Firefox on Autopush, Safari on Apple's, and Edge on Windows. An entry
/// that starts with a dot admits every host under it.
const STANDARD_SERVICES: [&str; 4] = [
    "fcm.googleapis.com",
    "updates.push.services.mozilla.com",
    ".push.apple.com",
    ".notify.windows.com",
];

/// Why the relay refuses an endpoint (`PUSH-005`). None quotes the
/// address, which names the device of a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EndpointRefusal {
    #[error("a push endpoint is not a URL")]
    NotUrl,
    #[error("a push endpoint is longer than the relay stores")]
    TooLong,
    #[error("a push endpoint must be https on the default port, with no credential")]
    NotHttps,
    #[error("a push endpoint names no push service the relay lists")]
    Unlisted,
}

/// The hosts the relay posts a push to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushServices(Vec<String>);

impl PushServices {
    /// The services of the four browser vendors.
    pub fn standard() -> Self {
        Self(STANDARD_SERVICES.iter().map(|s| (*s).to_owned()).collect())
    }

    /// The list `PUSH_SERVICES` names, comma-separated, or the standard one
    /// when the variable is unset or empty.
    pub fn from_setting(setting: Option<&str>) -> Self {
        let named: Vec<String> = setting
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        if named.is_empty() {
            Self::standard()
        } else {
            Self(named)
        }
    }

    /// Whether `host` is a listed service, or under a listed `.suffix`.
    fn lists(&self, host: &str) -> bool {
        self.0.iter().any(|entry| match entry.strip_prefix('.') {
            Some(_) => host.ends_with(entry.as_str()),
            None => host == entry,
        })
    }

    /// The endpoint `text` names, when it is an HTTPS address of a listed
    /// service on the default port (`PUSH-005`).
    ///
    /// # Errors
    ///
    /// An [`EndpointRefusal`] naming the first check the text fails.
    pub fn admit(&self, text: &str) -> Result<PushEndpoint, EndpointRefusal> {
        if text.len() > ENDPOINT_MAX_LEN {
            return Err(EndpointRefusal::TooLong);
        }
        let url = url::Url::parse(text).map_err(|_| EndpointRefusal::NotUrl)?;
        if url.scheme() != "https"
            || url.port().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(EndpointRefusal::NotHttps);
        }
        let Some(url::Host::Domain(host)) = url.host() else {
            return Err(EndpointRefusal::Unlisted);
        };
        if !self.lists(&host.to_ascii_lowercase()) {
            return Err(EndpointRefusal::Unlisted);
        }
        Ok(PushEndpoint(url))
    }
}

/// An endpoint the relay admitted: HTTPS, on a listed push service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushEndpoint(url::Url);

impl PushEndpoint {
    /// The address, as the relay stores and posts to it.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The origin of the service, the audience of the VAPID token.
    pub fn audience(&self) -> String {
        self.0.origin().ascii_serialization()
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "endpoint_tests.rs"]
mod tests;
