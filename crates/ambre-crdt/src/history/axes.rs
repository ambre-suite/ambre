//! The index spaces a step counts in: a list slot, a text character and a
//! step of the history.

use super::*;

/// The index space of a list: one slot per element.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Slot {}

impl Axis for Slot {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Slot");
}

/// The index space of a text: one place per Unicode scalar.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Chars {}

impl Axis for Chars {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Chars");
}

/// The index space of the history: one place per step.
#[derive(Debug, PartialEq, Eq)]
pub enum Steps {}

impl Axis for Steps {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Steps");
}
