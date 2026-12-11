//! The one module of the SFU that reads a secret (`ARCH-045`, `CALL-014`).
//!
//! The SFU holds two kinds of secret:
//!
//!   * the TURN secret, which it shares with the TURN server alone and mints each credential
//!     from. The relay never holds it (`CALL-014`);
//!   * the admission a participant presents, a bearer token of the relay, which it verifies;
//!   * the token a scrape of the metrics presents, which it compares (`CALL-153`).
//!
//! Each sits in an [`ambre_core::Secret`]. The primitive gate admits a read of one here, and
//! nowhere else in the SFU.

/// The TURN secret, the read of an admission and the scrape token.
mod door;

pub use door::{TurnSecret, read_admission, scrape_token};

/// The TURN credential against the HMAC that coturn computes.
#[cfg(test)]
mod tests;
