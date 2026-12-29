//! The inviter pins in the settings document: one entry per document, under a
//! key of its own (`SYNC-424`).

use std::collections::HashMap;

use ambre_client_core::SettingWord;
use ambre_client_core::inviter_pins::{self, AccountInviters};
use ambre_core::id::{Document, Id};
use ambre_core::{Count, FixedBytes, Instant, InviterPin, PageLoad};
use loro::LoroValue;

use super::{Identity, SettingsDoc, SettingsKind, SettingsSession, Step};

impl SettingsDoc {
    /// Every pin the document holds. A word that is no pin is left out, and
    /// stays stored (`SETTINGS-038`).
    #[must_use]
    pub fn inviters(&self) -> HashMap<Id<Document>, FixedBytes<InviterPin>> {
        let mut pins = HashMap::new();
        if self.kind() != SettingsKind::Settings {
            return pins;
        }
        self.doc
            .get_map(inviter_pins::INVITER_SECTION.word())
            .for_each(|key, value| {
                let (Some(document_id), loro::ValueOrContainer::Value(LoroValue::String(word))) =
                    (inviter_pins::document_of(key), value)
                else {
                    return;
                };
                if let Some(pin) = inviter_pins::pin_of(&SettingWord::new(word.as_str())) {
                    pins.insert(document_id, pin);
                }
            });
        pins
    }
}

impl SettingsSession {
    /// Every pin of the account, once the relay served its whole replay.
    /// `None` before: a pin may still be on its way.
    #[must_use]
    pub fn inviters(&self) -> Option<Vec<(Id<Document>, FixedBytes<InviterPin>)>> {
        (self.replay == Step::Done).then(|| self.doc.inviters().into_iter().collect())
    }

    /// Writes each of `proved` whose document holds no pin, and empties it.
    /// It waits for the identity and the replay, so no write goes over a pin
    /// still on its way. A document with its share of pins takes no other
    /// (`SYNC-426`). Answers whether one was written.
    pub fn keep_inviters(
        &mut self,
        proved: &mut HashMap<Id<Document>, FixedBytes<InviterPin>>,
        now: Option<Instant<PageLoad>>,
    ) -> bool {
        if proved.is_empty()
            || self.replay == Step::Awaited
            || !matches!(self.identity, Identity::Known(_))
            || self.doc.kind() != SettingsKind::Settings
        {
            return false;
        }
        let held = self.doc.inviters();
        let mut count = Count::<AccountInviters>::of(held.len());
        let section = self.doc.doc.get_map(inviter_pins::INVITER_SECTION.word());
        let mut written = false;
        for (document_id, pin) in proved.drain() {
            if held.contains_key(&document_id) || count >= inviter_pins::MAX_ACCOUNT_INVITERS {
                continue;
            }
            let key = inviter_pins::key_of(document_id);
            if section
                .insert(&key, inviter_pins::word_of(&pin).as_str())
                .is_ok()
            {
                count = count.incremented();
                written = true;
            }
        }
        if written {
            self.arm(now);
        }
        written
    }

    /// Takes the pins of `gone` out, once a write may land. Answers whether
    /// one was there.
    pub fn drop_inviters(&mut self, gone: &[Id<Document>], now: Option<Instant<PageLoad>>) -> bool {
        if gone.is_empty() || !matches!(self.identity, Identity::Known(_)) {
            return false;
        }
        let section = self.doc.doc.get_map(inviter_pins::INVITER_SECTION.word());
        let mut dropped = false;
        for document_id in gone {
            let key = inviter_pins::key_of(*document_id);
            dropped |= section.get(&key).is_some() && section.delete(&key).is_ok();
        }
        if dropped {
            self.arm(now);
        }
        dropped
    }
}
