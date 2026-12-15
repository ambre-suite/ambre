//! The session a device keeps across a page reload (`ambre-spec-session.md`
//! section 3, `SRV-323` to `SRV-331`; `ambre-spec-zero-knowledge.md`,
//! `ZK-051`, `ZK-052`).
//!
//! A provider session keeps one record on the device. The record holds the
//! refresh token, the seed in its 24-word form and the profile of the person.
//! The Sync worker seals it under an AES-GCM key of WebCrypto, which it
//! generates as non-extractable, and stores both in IndexedDB. No page code
//! can read the key out. The access token, the passphrase and every document
//! key stay in worker memory alone.
//!
//! * A sign-in keeps the record under a fresh key, so the record of another
//!   account on the device no longer opens (`SRV-325`).
//! * Every renewal runs under one lock of the origin, which each tab shares.
//!   It sends the refresh token the record holds at that instant, and writes
//!   the next one before the lock is released (`SRV-327`, `SRV-330`).
//! * A sign-out erases the record and its key (`SRV-324`).
//! * At boot the page asks for a resume. The worker renews the kept refresh
//!   token, then reads the account answer (`SRV-329`). A relay that refuses
//!   the token for good erases the record (`SRV-326`). Any other failure
//!   keeps it, and the worker tries again after a delay (`SRV-331`).
//! * A development session keeps nothing (`SRV-328`).

use std::cell::RefCell;
use std::future::Future;
use std::rc::Rc;

use ambre_core::{
    Confidential, Count, Failures, HttpStatus, LocalFailure, Ms, Plaintext, RecoveryWords, TimeSpan,
};

use super::*;
use crate::http::HttpError;

pub(crate) use resume::KeptLink;
#[cfg(test)]
use resume::resumed_session;
#[cfg(test)]
pub(crate) use resume::{Resumed, resume_via};

/// The renewal and the resume of a kept session, and what the worker does with them.
mod resume;
/// The session a device keeps across a reload, and its vault.
mod session;
#[cfg(test)]
pub(super) use session::MemoryShared;
#[cfg(target_arch = "wasm32")]
pub(super) use session::web;
pub(super) use session::{DeviceKey, Keeping, Kept, KeptProfile, KeptSession, Loaded, Vault};
use session::{decode, encode};
/// The unit tests of the kept session and its vault.
#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
