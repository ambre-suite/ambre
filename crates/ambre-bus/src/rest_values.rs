//! The values of the service plane that carry rules of their own. They are
//! the key of a draft row, an avatar picture as served and as decoded, and
//! what the relay did with a push setting.

use ambre_core::id::{Avatar, Id};
use serde::{Deserialize, Serialize};

/// The key of a draft row in the local store, or a bound of a range of
/// such keys. The Murmure shelf spells it; the store and the seal only carry
/// it. It orders as its text, which is the order the store ranges keys in.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DraftKey(String);

/// The key spells a channel and a thread a peer named, so its Debug form is
/// its length alone (audit `W460`).
impl std::fmt::Debug for DraftKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DraftKey({} bytes)", self.0.len())
    }
}

impl DraftKey {
    /// The key spelled as `text`.
    pub fn new(text: String) -> Self {
        Self(text)
    }

    /// The key of the store row a tag names: its hex digits. A draft row is
    /// keyed by the tag of the composer's key (`RESID-036`).
    pub fn of_tag(tag: &ambre_core::FixedBytes<ambre_core::RowTag>) -> Self {
        Self(tag.to_hex())
    }

    /// The two bounds that hold every key of the store.
    pub fn every() -> (Self, Self) {
        (Self(String::new()), Self("\u{10FFFF}".to_owned()))
    }

    /// The key's text, for the store call and the seal's associated data.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for DraftKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// An avatar picture as the relay served it, with the id that names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FetchedAvatar {
    pub avatar: Id<Avatar>,
    pub bytes: ambre_core::Payload<ambre_core::AvatarJpeg>,
}

/// The picture of an avatar decoded for a canvas: a square of RGBA samples
/// masked to a circle (`ambre-spec-profile.md section 3`). The Logic thread
/// decodes it, so the view paints it with no decode of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvatarFace {
    /// The picture the samples come from.
    pub avatar: Id<Avatar>,
    /// The side of the square, in samples.
    pub size: ambre_core::Size<ambre_core::Px<ambre_core::Image>>,
    /// Non-premultiplied RGBA8, row-major, transparent outside the circle.
    pub pixels: ambre_core::Payload<ambre_core::RgbaPixels>,
}

/// What the relay did with a push setting the page handed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PushOutcome {
    /// The relay stored it.
    Stored,
    /// The relay refused it, or the request never reached it.
    Refused,
}
