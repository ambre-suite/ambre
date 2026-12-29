//! The inviters of the account (`ambre-spec-membership.md` section 3).
//!
//! An open whose log proved an inviter pin writes that pin into the settings
//! document (`SYNC-424`). The other devices of the user read it there, and
//! open the document with no invite link (`SYNC-425`). The relay reads none
//! of it: the settings are sealed (`ZK-054`).

use super::*;
use crate::settings::inviter_entries::{Listed, Room};
use ambre_core::InviterPin;
use std::collections::HashSet;

/// What this session still owes the settings document, and what it handed
/// over already.
#[derive(Default)]
pub(crate) struct AccountInviters {
    /// The pins proved while no write could land in the settings document.
    proved: HashMap<Id<Document>, FixedBytes<InviterPin>>,
    /// The kept pins of the listed documents. They take a free place alone.
    /// Otherwise two devices with full stores would each drop what the other
    /// wrote.
    claimed: HashMap<Id<Document>, FixedBytes<InviterPin>>,
    /// The documents whose pin the Main thread received.
    told: HashSet<Id<Document>>,
    handed: Handed,
    /// The pins this device kept before the session, until a listing names
    /// their documents (`SYNC-429`).
    kept: HashMap<Id<Document>, FixedBytes<InviterPin>>,
    /// The latest listing of the documents of the user, `None` before one.
    listed: Option<HashMap<Id<Document>, Listed>>,
    /// The entries the latest listing did not name.
    missing: HashSet<Id<Document>>,
}

/// Whether the Main thread heard of the pins of the account.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Handed {
    /// The replay of the settings document is not in, so an open refused for
    /// want of a pin still waits.
    #[default]
    Not,
    /// It heard once, and hears of each new pin since.
    Once,
}

impl LogicState {
    /// The log of `document_id` proved `inviter` on this device.
    pub(crate) fn inviter_proven(
        &mut self,
        document_id: Id<Document>,
        inviter: FixedBytes<InviterPin>,
    ) {
        // This device kept the pin already: it needs no word of it.
        self.account_inviters.told.insert(document_id);
        self.account_inviters
            .proved
            .entry(document_id)
            .or_insert(inviter);
        self.write_inviters();
    }

    /// The pins this device kept, from opens before this session. A device
    /// that proved them before the account carried any has them here alone
    /// (`SYNC-429`).
    pub(crate) fn device_inviters(&mut self, pins: Vec<(Id<Document>, FixedBytes<InviterPin>)>) {
        self.account_inviters.kept.extend(pins);
        self.claim_kept();
        self.write_inviters();
    }

    /// The relay listed the documents of the user. An entry two listings in a
    /// row leave out is of a document deleted or left, and goes (`SYNC-430`).
    /// One listing is not enough: it may be older than the invite.
    pub(crate) fn inviters_listed(&mut self, documents: &[ambre_bus::DocumentSummary]) {
        let known = &mut self.account_inviters;
        let listed: HashMap<_, _> = documents
            .iter()
            .map(|d| {
                let listed = Listed {
                    doc_type: d.doc_type,
                    updated_at: d.updated_at,
                };
                (d.document_id, listed)
            })
            .collect();
        let now = self.clock.now();
        if let Some(session) = &mut self.settings
            && let Some(pins) = session.inviters()
        {
            let missing: HashSet<_> = pins
                .into_iter()
                .map(|(document_id, _)| document_id)
                .filter(|document_id| !listed.contains_key(document_id))
                .collect();
            let gone: Vec<_> = missing.intersection(&known.missing).copied().collect();
            known.missing = missing;
            if session.drop_inviters(&gone, now) {
                self.release_settings(now);
                self.settings_changed();
            }
        }
        self.account_inviters.listed = Some(listed);
        self.claim_kept();
        self.write_inviters();
    }

    /// Takes the kept pins of the listed documents as proved. The pins of a
    /// Murmure page stay out: it keeps one for each document of a channel. Its
    /// boot opens each space, which proves the space again.
    fn claim_kept(&mut self) {
        let known = &mut self.account_inviters;
        let Some(listed) = &known.listed else {
            return;
        };
        for (document_id, pin) in &known.kept {
            if listed
                .get(document_id)
                .is_some_and(|l| l.doc_type != DocType::Murmure)
            {
                known.told.insert(*document_id);
                known.claimed.insert(*document_id, *pin);
            }
        }
    }

    /// Lands the proved pins, and sends what that wrote.
    fn write_inviters(&mut self) {
        if self.land_inviters() {
            self.release_settings(self.clock.now());
            self.settings_changed();
        }
    }

    /// Writes the proved pins into the settings document, once a write may
    /// land there. A pin the document holds stays (`SYNC-239`). Answers
    /// whether one was written.
    fn land_inviters(&mut self) -> bool {
        let now = self.clock.now();
        let known = &mut self.account_inviters;
        let Some(session) = &mut self.settings else {
            return false;
        };
        let room = known.listed.as_ref().map_or(Room::Wait, Room::Make);
        let proved = session.keep_inviters(&mut known.proved, room, now);
        session.keep_inviters(&mut known.claimed, Room::Fill, now) || proved
    }

    /// Lands what was proved, then hands the Main thread each pin of the
    /// settings document it has not heard of. The first word goes once the
    /// replay is in, with no pin at all included: an open may wait on it.
    pub(crate) fn exchange_inviters(&mut self) {
        self.land_inviters();
        let Some(session) = &self.settings else {
            return;
        };
        let Some(mut pins) = session.inviters() else {
            return;
        };
        let known = &mut self.account_inviters;
        pins.retain(|(document_id, _)| known.told.insert(*document_id));
        if pins.is_empty() && known.handed == Handed::Once {
            return;
        }
        known.handed = Handed::Once;
        let settings = session.document_id();
        self.send_to_persist(settings, PersistWrite::AccountInviters(pins));
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "account_inviters_tests.rs"]
mod tests;
