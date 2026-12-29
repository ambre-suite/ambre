//! The inviters of the account (`ambre-spec-membership.md` section 3).
//!
//! An open whose log proved an inviter pin writes that pin into the settings
//! document (`SYNC-424`). The other devices of the user read it there, and
//! open the document with no invite link (`SYNC-425`). The relay reads none
//! of it: the settings are sealed (`ZK-054`).

use super::*;
use ambre_core::InviterPin;

/// What this session still owes the settings document, and what it handed
/// over already.
#[derive(Default)]
pub(crate) struct AccountInviters {
    /// The pins proved while no write could land in the settings document.
    proved: HashMap<Id<Document>, FixedBytes<InviterPin>>,
    /// The documents whose pin the Main thread received.
    told: std::collections::HashSet<Id<Document>>,
    handed: Handed,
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
        self.settings
            .as_mut()
            .is_some_and(|session| session.keep_inviters(&mut self.account_inviters.proved, now))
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
