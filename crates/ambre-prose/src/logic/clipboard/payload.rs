//! The bytes of this application's own clipboard type, and the check each
//! pasted mark value passes before it reaches the document
//! (`features/ambre-spec-prose-clipboard.md`).

use crate::logic::document::mark::{self, FORMATTING_KEYS, MarkRoot};
use crate::message::MarkKey;
use ambre_prose_form::clip::{ClipBlock, ClipValue, safe_family, safe_link};
use loro::LoroValue;
use serde::{Deserialize, Serialize};

/// What opens the bytes, so a payload another Ambre application wrote under
/// the same clipboard type never decodes as this one.
pub(super) const MAGIC: ambre_core::FixedBytes<ambre_core::FormatMagic> =
    ambre_core::FixedBytes::from_array(*b"APR1");

/// What a copy carries in this application's own bytes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Payload {
    pub(super) magic: ambre_core::FixedBytes<ambre_core::FormatMagic>,
    pub(super) blocks: Vec<ClipBlock>,
}

/// The payload this application wrote, when `bytes` decode as one.
pub(super) fn own_payload(
    bytes: Option<&ambre_core::Payload<ambre_core::ClipboardBytes>>,
) -> Option<Payload> {
    own::<Payload>(bytes).filter(|payload| payload.magic == MAGIC)
}

/// The shape `bytes` decode as. The caller checks what opens it.
pub(super) fn own<T: serde::de::DeserializeOwned>(
    bytes: Option<&ambre_core::Payload<ambre_core::ClipboardBytes>>,
) -> Option<T> {
    postcard::from_bytes(bytes?.as_bytes()).ok()
}

/// Whether `bytes` hold a payload this application wrote: a paste of them
/// reads no HTML, so it waits on no converter.
pub(in crate::logic) fn is_own(
    bytes: Option<&ambre_core::Payload<ambre_core::ClipboardBytes>>,
) -> bool {
    own_payload(bytes).is_some() || super::picture::own_picture(bytes).is_some()
}

pub(super) fn clip_value(value: &LoroValue) -> Option<ClipValue> {
    Some(match value {
        LoroValue::Bool(on) => ClipValue::Bool(*on),
        LoroValue::I64(n) => ClipValue::Int(*n),
        LoroValue::Double(x) => ClipValue::Float(*x),
        LoroValue::String(text) => ClipValue::Text(text.to_string()),
        _ => return None,
    })
}

/// The value a paste writes under `key`, or `None` for a mark it drops
/// (`PROSE-UI-234`). Only a key that is a formatting root exactly passes,
/// as a copy writes it. Its value must pass [`pasted`], the check the markup
/// module makes on an HTML paste too. A flag set by a boolean is stored as
/// the one spelling of "present" (`PROSE-008`), and a flag cleared by one is
/// dropped. The bytes a paste reads may come from a crafted page, so the copy
/// or the module that wrote them proves nothing.
pub(super) fn checked(value: &ClipValue, key: &MarkKey) -> Option<LoroValue> {
    let root = MarkRoot::exactly(key).filter(|root| FORMATTING_KEYS.contains(root))?;
    let raw = match value {
        ClipValue::Bool(true) => None,
        ClipValue::Text(raw) => Some(raw.as_str()),
        ClipValue::Bool(false) | ClipValue::Int(_) | ClipValue::Float(_) => return None,
    };
    pasted(root, raw).map(|value| LoroValue::from(value.as_str()))
}

/// The value a paste writes under `root`, from either half of the clipboard
/// (`PROSE-UI-220`, `PROSE-UI-234`). The value passes the grammar of a typed
/// mark first. A paste then adds two limits: a link a reader follows, and a
/// family name of bounded length and plain characters. A size past the cap
/// lands at the cap, as a stored one reads (`CANVAS-088`).
pub(in crate::logic) fn pasted(root: MarkRoot, raw: Option<&str>) -> Option<mark::MarkValue> {
    if matches!(root, MarkRoot::FontSize) {
        let size = mark::read_font_size(raw?)?;
        let points = mark::canonical_number(size);
        return mark::validate_value(&root.key(), Some(&points)).ok();
    }
    let value = mark::validate_value(&root.key(), raw).ok()?;
    let kept = match root {
        MarkRoot::Link => safe_link(value.as_str()),
        MarkRoot::FontFamily => safe_family(value.as_str()),
        _ => true,
    };
    kept.then_some(value)
}
