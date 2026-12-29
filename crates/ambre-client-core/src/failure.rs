//! Why a step the user asked for failed, as typed values (`BUS-046`). The UI
//! side writes the words a person reads, in the interface language
//! (`ambre_commands::failure`). The `Debug` form is technical text for the
//! logs.

use ambre_core::ApiFailure;
use serde::{Deserialize, Serialize};

/// Why a sign-in, an unlock or a key setup failed (`BUS-046`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum AuthFailure {
    /// The passphrase does not open the account data, or the data is
    /// corrupted: the two read the same.
    BadPassphrase,
    /// The account data is corrupted.
    CorruptAccount,
    /// The session ended before the unlock finished.
    SessionEnded,
    /// The master seed did not wrap for storage.
    SeedNotWrapped,
    /// A request of the step failed.
    Api(ApiFailure),
    /// The new passphrase falls under the strength floor of an offline
    /// guess, for the reason it names (`ZK-036`). No request left the worker.
    WeakPassphrase(ambre_core::PassphraseWeakness),
    /// The recovery words do not spell a seed, for the reason it names
    /// (`ZK-043`). No key was derived and no request left the worker.
    BadRecoveryWords(ambre_core::RecoveryWordsRefusal),
    /// The recovery words spell a seed, but not the seed of this account: its
    /// signing key is not the one the relay holds. Nothing was written
    /// (`SYNC-249`).
    ForeignRecoveryWords,
    /// This build holds no development sign-in, so a sign-in by a bare name
    /// derived no key and sent nothing (`ZK-045`).
    NoDevSignIn,
    /// The relay no longer holds the sealed seed a recovery or a passphrase
    /// change read: another device re-sealed it in between. Nothing was
    /// written, and a new try reads the seal again (`SYNC-295`).
    StaleReseal,
}

ambre_core::define_flag! {
    /// Whether a failure refuses the passphrase the person typed.
    pub enum PassphraseVerdict {
        /// Another step failed.
        Other,
        /// A wrong passphrase, or one under the strength floor.
        Refused,
    }
}

impl AuthFailure {
    /// Whether the failure refuses the passphrase the person typed: a wrong
    /// one, or one under the strength floor. The view raises a visual toast for
    /// it beside the line of the face that asked (`CHROME-136`).
    pub fn passphrase_verdict(self) -> PassphraseVerdict {
        match self {
            Self::BadPassphrase | Self::WeakPassphrase(_) => PassphraseVerdict::Refused,
            Self::CorruptAccount
            | Self::SessionEnded
            | Self::SeedNotWrapped
            | Self::Api(_)
            | Self::BadRecoveryWords(_)
            | Self::ForeignRecoveryWords
            | Self::NoDevSignIn
            | Self::StaleReseal => PassphraseVerdict::Other,
        }
    }
}

/// Why a document could not open (`SYNC-173`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum OpenFailure {
    /// The key of the document has not reached this device. The wrap for
    /// this user does not open, or the chain does not reach the named key.
    KeyNotReceived,
    /// The relay could not be reached, the session was not ready, or the
    /// replay stopped. A later open may succeed.
    Transient,
    /// The relay answered the open with a refusal of the request itself, a
    /// `4xx`. `code` is the refusal code its body named, if any. Asking again
    /// meets the same answer.
    Refused {
        code: Option<ambre_core::RefusalCode>,
    },
    /// The key the relay served for this device is one no member of the
    /// document's log signed. The relay chose the key, or the log it served,
    /// so a later open meets the same key. This is a fault of the relay,
    /// never a wait (`SYNC-212`).
    KeyUnsigned,
    /// The log of the channel this document belongs to starts at no writer
    /// of the space whose catalogue lists it (audit `N16`). No member of the
    /// space vouches for its key or its deltas, so the channel ends.
    RootOutsideSpace,
    /// No device of the account ever proved who invited this user, so
    /// nothing tells the log from one the relay made. The invite link opens
    /// the document (`SYNC-210`).
    NeedsLink,
}

/// Why a worker thread cannot continue. The thread logs the detail; the view
/// makes the words of its terminal screen from the variant (`BUS-046`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FatalCause {
    /// The doorbell of the Logic thread is bound to another thread, so the
    /// thread cannot wait for work (`ARCH-009`).
    DoorbellTaken,
}
