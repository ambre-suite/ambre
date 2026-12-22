//! The passphrase the Sync worker offers (`ambre-spec-zero-knowledge.md`,
//! `ZK-062`).
//!
//! The setup, the passphrase change and the recovery each offer six words of
//! the BIP39 English list. A drawn phrase owes nothing to the guess order a
//! model learns from leaked passwords, where a chosen one does. Six words
//! carry 66 bits. The draw repeats until the estimator admits the phrase.
//! Six short words can read under the floor, and the setup checks the offer
//! again.

use ambre_core::{Confidential, Passphrase, Secret};

use crate::strength::ChosenPassphrase;

/// A passphrase of six BIP39 English words, drawn from the random source of
/// the device, that the strength floor admits.
#[must_use]
pub fn offer() -> Confidential<Passphrase> {
    offer_from(|| Secret::filled(|bits: &mut [u8; 12]| crate::random::fill(bits)))
}

/// The most phrases one offer draws. A uniform draw of six words passes the
/// floor all but always, so sixteen refusals in a row name a broken random
/// source, not bad luck. The offer then ends rather than spin the worker.
const MAX_DRAWS: usize = 16;

/// The first phrase that a `draw` spells and the floor admits. Each draw
/// lives in a [`Secret`], and a refused phrase drops, so both are wiped.
///
/// Past [`MAX_DRAWS`] it answers the last phrase, which the floor refused.
/// The setup checks the offer again and refuses it, so nothing weak is kept.
fn offer_from(mut draw: impl FnMut() -> Secret<[u8; 12]>) -> Confidential<Passphrase> {
    let mut offered = crate::keys::spell_offer(&draw());
    for _ in 1..MAX_DRAWS {
        // A clone shares the one wiping value, so the check copies nothing.
        if ChosenPassphrase::check(offered.clone()).is_ok() {
            return offered;
        }
        offered = crate::keys::spell_offer(&draw());
    }
    offered
}

// -- Tests ------------------------------------------------------------------
/// The unit tests of this module.
#[cfg(test)]
#[path = "offer_tests.rs"]
mod tests;
