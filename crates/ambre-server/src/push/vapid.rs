//! The VAPID key of the relay and the header each push carries (RFC 8292).
//!
//! A push service takes a push from the holder of the key a subscription
//! names. The client subscribes under the public half, which the relay
//! answers (`PUSH-006`), and the relay signs a short token per push with
//! the private half. The key signs and does nothing else: the relay links
//! ECDSA alone and derives no shared secret (`ZK-004`).

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use p256::ecdsa::SigningKey;
use p256::ecdsa::signature::Signer;

use ambre_core::{Instant, Sec, Secret, TimeSpan, UnixSec};

/// How long a VAPID token lives. RFC 8292 caps it at a day; a push is sent
/// at once, so an hour leaves room for a slow clock and no more.
pub const TOKEN_LIFETIME: TimeSpan<Sec> = TimeSpan::<Sec>::new(3600);

/// Why a VAPID setting is refused. None quotes the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum VapidRefusal {
    #[error("VAPID_PRIVATE_KEY is not valid hex")]
    NotHex,
    #[error("VAPID_PRIVATE_KEY must be 32 bytes (64 hex chars)")]
    Length,
    #[error("VAPID_PRIVATE_KEY is not a P-256 scalar")]
    NotScalar,
    #[error("VAPID_SUBJECT must start with mailto: or https:")]
    Subject,
}

/// The contact the push services may reach the operator at, from
/// `VAPID_SUBJECT`: a `mailto:` or an `https:` address (RFC 8292 section 2.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VapidSubject(String);

impl VapidSubject {
    /// The subject `text` names.
    ///
    /// # Errors
    ///
    /// [`VapidRefusal::Subject`] when it is neither a mail nor an HTTPS
    /// address.
    pub fn parse(text: &str) -> Result<Self, VapidRefusal> {
        let text = text.trim();
        let rest = text
            .strip_prefix("mailto:")
            .or_else(|| text.strip_prefix("https://"));
        match rest {
            Some(rest) if !rest.is_empty() && !rest.contains(char::is_whitespace) => {
                Ok(Self(text.to_owned()))
            }
            _ => Err(VapidRefusal::Subject),
        }
    }
}

/// The key the relay signs each push under. It holds the signing key, which
/// wipes its scalar on drop, in a `Box`, so a move copies the pointer alone.
/// Its `Debug` form prints the public half only.
pub struct VapidKey {
    key: Box<SigningKey>,
    /// The public point, uncompressed, in unpadded base64url: the
    /// `applicationServerKey` a client subscribes under.
    public: String,
}

impl std::fmt::Debug for VapidKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "VapidKey({})", self.public)
    }
}

impl VapidKey {
    /// The key whose scalar `fill` writes. The scalar sits in a [`Secret`],
    /// wiped once the key is built or `fill` fails.
    ///
    /// # Errors
    ///
    /// What `fill` returns, and [`VapidRefusal::NotScalar`] for zero or a
    /// value past the order of the curve.
    pub fn from_scalar(
        fill: impl FnOnce(&mut [u8; 32]) -> Result<(), VapidRefusal>,
    ) -> Result<Self, VapidRefusal> {
        let mut key = None;
        Secret::try_filled(|scalar: &mut [u8; 32]| {
            fill(scalar)?;
            key = Some(SigningKey::from_slice(scalar).map_err(|_| VapidRefusal::NotScalar)?);
            Ok(())
        })?;
        key.map(Self::of).ok_or(VapidRefusal::NotScalar)
    }

    /// A fresh key, for a development relay. A random draw misses the order
    /// of the curve once in 2^32, so a second draw is all a miss costs.
    ///
    /// # Errors
    ///
    /// The system has no source of randomness.
    pub fn generate() -> Result<Self, getrandom::Error> {
        loop {
            let mut drawn = Ok(());
            let key = Self::from_scalar(|scalar| {
                drawn = getrandom::fill(scalar);
                Ok(())
            });
            drawn?;
            if let Ok(key) = key {
                return Ok(key);
            }
        }
    }

    /// Reads the key from `VAPID_PRIVATE_KEY`. The text goes straight into a
    /// [`crate::secrets::VapidText`], wiped once the key is built. `None` when
    /// the variable is not set: push is then off (`PUSH-006`).
    ///
    /// # Errors
    ///
    /// As [`crate::secrets::VapidText::vapid_key`], and
    /// [`VapidRefusal::NotHex`] for a value that is not Unicode.
    pub fn from_env() -> Result<Option<Self>, VapidRefusal> {
        match std::env::var("VAPID_PRIVATE_KEY") {
            // An empty line of a compose `.env` turns push off, as an unset
            // variable does.
            Ok(text) if text.is_empty() => Ok(None),
            Ok(text) => crate::secrets::VapidText::new(text).vapid_key().map(Some),
            Err(std::env::VarError::NotPresent) => Ok(None),
            Err(std::env::VarError::NotUnicode(_)) => Err(VapidRefusal::NotHex),
        }
    }

    fn of(key: SigningKey) -> Self {
        let point = key.verifying_key().to_sec1_point(false);
        let public = URL_SAFE_NO_PAD.encode(point.as_bytes());
        Self {
            key: Box::new(key),
            public,
        }
    }

    /// The public half, as a client hands it to `pushManager.subscribe`.
    pub fn public_key(&self) -> &str {
        &self.public
    }

    /// The `Authorization` header of a push to `audience`, the origin of the
    /// push service, valid until `expires` (RFC 8292
    /// section 3). The token is an ES256 JWT, whose signature is the
    /// 64 bytes of `r` and `s`.
    pub fn authorization(
        &self,
        audience: &str,
        subject: &VapidSubject,
        expires: Instant<UnixSec>,
    ) -> String {
        let header = URL_SAFE_NO_PAD.encode(br#"{"typ":"JWT","alg":"ES256"}"#);
        let claims = serde_json::json!({
            "aud": audience,
            "exp": expires.get(),
            "sub": subject.0,
        });
        let claims = URL_SAFE_NO_PAD.encode(claims.to_string());
        let signed = format!("{header}.{claims}");
        let signature: p256::ecdsa::Signature = self.key.sign(signed.as_bytes());
        let signature = URL_SAFE_NO_PAD.encode(signature.to_bytes());
        format!("vapid t={signed}.{signature}, k={}", self.public)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "vapid_tests.rs"]
mod tests;
