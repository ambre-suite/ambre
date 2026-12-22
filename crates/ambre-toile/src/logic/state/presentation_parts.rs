//! The free helpers of the presentation: the presence sample that ends a
//! broadcast, the seed of the deck's registers, the notes and the slide order.

use ambre_core::char_len;
use ambre_core::id::{Frame, Id};
use loro::{LoroDoc, LoroMovableList, LoroText, LoroValue};

use crate::logic::command::{PresencePayload, TextDelta};

use super::names::{ConfigKey, ElementKey, Fields, config};
use super::presentation::DEFAULT_TRANSITION;

/// A presence sample carrying no slide: what a viewer sends when it stops
/// broadcasting (`TOILE-UI-315`). The peers read the whole live set, so a
/// sample naming no slide is what drops this viewer from the presenters.
pub(super) fn silent_presence_frame() -> Option<ambre_core::Payload<ambre_core::EphemeralBytes>> {
    match postcard::to_allocvec(&PresencePayload::default()) {
        Ok(bytes) => Some(ambre_core::Payload::<ambre_core::EphemeralBytes>::new(
            bytes,
        )),
        Err(e) => {
            tracing::warn!("Toile: the end-of-broadcast frame failed to encode: {e}");
            None
        }
    }
}

/// Write the presentation defaults into the config root map (`TOILE-029`).
///
/// Called from board construction. The map is a root container, so this
/// writes registers into a container every peer already addresses, never a
/// container of its own.
pub(super) fn seed_presentation_config(doc: &LoroDoc) {
    let cfg = config(doc);
    if cfg.get(ConfigKey::TransitionMs).is_none() {
        let _ = cfg.insert(ConfigKey::TransitionMs, DEFAULT_TRANSITION.get());
        let _ = cfg.insert(ConfigKey::Autoplay, false);
        let _ = cfg.insert(ConfigKey::Loop, false);
    }
}

/// `base` with `delta` applied, its offsets clamped to `base` the way the
/// handler clamps them to the stored note.
pub(super) fn splice(base: &str, delta: &TextDelta) -> String {
    let (at, del) = delta.clamped(char_len(base));
    let mut out: String = base.chars().take(at.to_usize()).collect();
    out.push_str(&delta.insert);
    out.extend(base.chars().skip((at + del).to_usize()));
    out
}

/// The frame's `notes` LoroText, seeding an empty one on first use. The
/// `em` map is already known to be a frame (checked by the caller). `None`
/// when the map holds no text and refuses a new one, and the edit is dropped.
pub(super) fn notes_text_or_seed(em: &Fields<ElementKey>) -> Option<LoroText> {
    if let Some(text) = em
        .get(ElementKey::Notes)
        .and_then(|v| v.into_container().ok())
        .and_then(|c| c.into_text().ok())
    {
        return Some(text);
    }
    em.insert_container(ElementKey::Notes, LoroText::new()).ok()
}

/// Read the slide order's frame ids, in order.
pub(super) fn slide_order_of(list: &LoroMovableList) -> Vec<Id<Frame>> {
    let mut out = Vec::new();
    if let LoroValue::List(items) = list.get_deep_value() {
        for v in items.iter() {
            if let LoroValue::String(s) = v {
                out.push(Id::<Frame>::from_text(s.to_string()));
            }
        }
    }
    out
}
