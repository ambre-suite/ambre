//! The inviter pins in the settings document: one entry per document, under a
//! key of its own (`SYNC-432`).

use std::collections::{HashMap, HashSet};

use ambre_client_core::SettingWord;
use ambre_client_core::inviter_pins::{self, AccountInviters};
use ambre_core::id::{Document, Id};
use ambre_core::{Count, FixedBytes, Instant, InviterPin, PageLoad};
use loro::LoroValue;

use super::{Identity, SettingsDoc, SettingsKind, SettingsSession, Step};

/// What the latest listing says of a document the user holds.
#[derive(Clone, Copy, Debug)]
pub struct Listed {
    pub doc_type: ambre_bus::DocType,
    /// When the relay last wrote the document.
    pub updated_at: Option<Instant<ambre_core::Relayed>>,
}

/// What a pin does once the document holds its share of them.
#[derive(Clone, Copy)]
pub enum Room<'a> {
    /// It takes a free place alone.
    Fill,
    /// It waits for a listing, which says what may go.
    Wait,
    /// It takes the place of the document written longest ago.
    Make(&'a HashMap<Id<Document>, Listed>),
}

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

    /// Writes each of `proved` whose document holds no pin, and takes it out
    /// of the map. It waits for the identity and the replay, so no write goes
    /// over a pin still on its way. `room` says what a document with its
    /// share of pins does (`SYNC-434`). Answers whether one was written.
    pub fn keep_inviters(
        &mut self,
        proved: &mut HashMap<Id<Document>, FixedBytes<InviterPin>>,
        room: Room<'_>,
        now: Option<Instant<PageLoad>>,
    ) -> bool {
        if proved.is_empty()
            || self.replay == Step::Awaited
            || !matches!(self.identity, Identity::Known(_))
            || self.doc.kind() != SettingsKind::Settings
        {
            return false;
        }
        let mut held: HashSet<Id<Document>> = self.doc.inviters().into_keys().collect();
        let section = self.doc.doc.get_map(inviter_pins::INVITER_SECTION.word());
        let mut written = false;
        proved.retain(|document_id, pin| {
            if held.contains(document_id) {
                return false;
            }
            if Count::<AccountInviters>::of(held.len()) >= inviter_pins::MAX_ACCOUNT_INVITERS {
                let oldest = match room {
                    Room::Fill => return false,
                    Room::Wait => return true,
                    // One the listing leaves out sorts first.
                    Room::Make(listed) => held
                        .iter()
                        .min_by_key(|id| {
                            (
                                listed.get(id).and_then(|l| l.updated_at).map(Instant::get),
                                *id.as_bytes(),
                            )
                        })
                        .copied(),
                };
                if let Some(oldest) = oldest
                    && section.delete(&inviter_pins::key_of(oldest)).is_ok()
                {
                    held.remove(&oldest);
                    written = true;
                }
            }
            let key = inviter_pins::key_of(*document_id);
            if section
                .insert(&key, inviter_pins::word_of(pin).as_str())
                .is_ok()
            {
                held.insert(*document_id);
                written = true;
            }
            false
        });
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
