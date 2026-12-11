//! The identity providers a person signs in with (`ambre-spec-session.md`
//! section 3).
//!
//! The relay keys its discovered clients by provider, and its two sign-in
//! routes name one in their path. The client names one in the same path. One
//! closed set serves both, so a name outside it never forms a relay path.

use serde::{Deserialize, Serialize};

/// An identity provider the relay can discover and sign a person in with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OidcProvider {
    /// Google accounts, discovered at `https://accounts.google.com`.
    Google,
    /// The OpenID Connect provider the deployment names by its issuer: a
    /// Keycloak, an Authentik or the directory of the organization. Neither
    /// its issuer nor its authorization host is known before the deployment
    /// names it.
    Oidc,
}

impl OidcProvider {
    /// Every provider, for a check that must read them all.
    pub const ALL: [Self; 2] = [Self::Google, Self::Oidc];

    /// The host the provider's authorization endpoint lives on. The sign-in
    /// follows an address the relay names only on one of these hosts. So a
    /// relay cannot show a page of its choice where the user expects a
    /// password prompt (`CHROME-139`).
    ///
    /// `None` for [`OidcProvider::Oidc`]: the client build names the issuer
    /// of that provider, and the host follows from it.
    pub const fn authorization_host(self) -> Option<&'static str> {
        match self {
            Self::Google => Some("accounts.google.com"),
            Self::Oidc => None,
        }
    }

    /// The provider a path segment or a stored word names, or `None` for a
    /// word that names no provider.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "google" => Some(Self::Google),
            "oidc" => Some(Self::Oidc),
            _ => None,
        }
    }

    /// The word a sign-in path and the `users` table carry, which
    /// [`OidcProvider::parse`] reads.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Oidc => "oidc",
        }
    }
}

impl std::fmt::Display for OidcProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "provider_tests.rs"]
mod tests;
