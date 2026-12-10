//! The seed of a Murmure channel, sent through the application as a person
//! sends it (`ambre-spec-murmure-phone-measures.md section 3.2`).
//!
//! The phone measures need a channel of 5 000 messages on the relay of the
//! phone stack. The seed signs in with the development name the phone signs
//! in with. That name derives the same keys on every device, so the phone
//! opens the space as its owner. A second member watches the channel, and
//! its unread count holds the number of messages the relay delivered.

/// The unit tests of this module.
#[cfg(test)]
#[path = "murmure_seed_tests.rs"]
pub(crate) mod tests;
