//! The hex text of the VAPID key, as the relay reads it (`PUSH-006`).

use ambre_core::Secret;

use crate::push::vapid::{VapidKey, VapidRefusal};

/// The text of `VAPID_PRIVATE_KEY`: 64 hex characters, the P-256 scalar. It
/// holds the text in a [`Secret`], so the text is wiped when it drops.
/// `Debug` prints no character of it.
#[derive(Debug)]
pub struct VapidText(Secret<String>);

impl VapidText {
    /// Wraps the text, as `std::env::var` returns it.
    pub fn new(text: String) -> Self {
        Self(Secret::new(text))
    }

    /// The key the text names. The text, trimmed, decodes in place into the
    /// wrapper the key is built in. Named in `src/push/vapid.rs` alone
    /// (`ARCH-049`).
    ///
    /// # Errors
    ///
    /// [`VapidRefusal::NotHex`], [`VapidRefusal::Length`] or
    /// [`VapidRefusal::NotScalar`]. None quotes the text.
    pub fn vapid_key(&self) -> Result<VapidKey, VapidRefusal> {
        let text = self.0.expose().trim();
        VapidKey::from_scalar(|scalar| {
            hex::decode_to_slice(text, scalar).map_err(|e| match e {
                hex::FromHexError::InvalidStringLength
                    if text.bytes().all(|b| b.is_ascii_hexdigit()) =>
                {
                    VapidRefusal::Length
                }
                _ => VapidRefusal::NotHex,
            })
        })
    }
}
