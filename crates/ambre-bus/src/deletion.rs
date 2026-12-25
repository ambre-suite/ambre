//! The deletion of an account, as the settings run it
//! (`ambre-spec-session.md` section 3).

pub use ambre_protocol::account_deletion::{DeletionPlan, Holding};
use serde::{Deserialize, Serialize};

/// What the page asks of the deletion of its account.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DeletionAsk {
    /// Read what the account holds, and change nothing.
    Plan,
    /// Delete a private channel the user alone owns, whose `meta` is
    /// `document_id`. A channel goes whole, by a route of its own (`SRV-142`).
    /// Answered by [`crate::RestEvent::DocumentDeleted`].
    Channel {
        channel_id: ambre_core::id::Id<ambre_core::id::Channel>,
        document_id: ambre_core::id::Id<ambre_core::id::Document>,
    },
    /// Leave what stays with others, then delete the account. The passphrase
    /// proves that its owner asks (`SRV-476`).
    Run(ambre_core::Confidential<ambre_core::Passphrase>),
}

/// How far a deletion went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeletionStep {
    /// What the account holds. It answers a run too, when something is left
    /// to settle: that run left nothing.
    Plan(DeletionPlan),
    /// The user left `left` documents of `total`.
    Leaving {
        left: ambre_core::Count<Departures>,
        total: ambre_core::Count<Departures>,
    },
    /// The deletion stopped. What the user left stays left, and nothing of
    /// their own is erased.
    Stopped(crate::AuthFailure),
}

/// The documents a deletion leaves.
pub enum Departures {}

impl ambre_core::NarrowCount for Departures {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Departures");
}
