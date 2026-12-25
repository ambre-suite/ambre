//! The faces a provider account shows before its list, and how the person arrives.

// The keys gate of the home screen (`ambre-spec-launcher.md` section 1.6).
//
// A provider sign-in vouches for who the person is, and opens no key. The home
// screen then shows one of two faces before the list. An account that holds
// its keys sees a passphrase field that opens them (`CHROME-097`). An account
// that owes them sees the setup that creates them (`CHROME-098`). A later
// refusal for a setup still owed brings the setup back over the list. The
// unlock face links to the recovery form, the one way in after a forgotten
// passphrase (`CHROME-133`).
//
// The passphrase lives in the field alone. It is read once, at submission,
// into a `Confidential`, and the field is emptied in the same step. No signal,
// store or log line of this thread holds it afterwards (`CHROME-100`). The words of a
// refusal, the worker's or the field's own, sit in one alert line, which a
// screen reader announces when it changes (`CHROME-131`).
//
// Each face names the account the provider vouched for, so the setup asks for
// no name or address the provider gave (`CHROME-144`). Each face offers a
// sign-out, for a person who signed in with the wrong account (`CHROME-142`).
// ============================================================================

use ambre_bus::KeySetup;

/// The face a provider account shows before its list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum KeysFace {
    /// The account holds its keys: a passphrase opens them (`CHROME-097`).
    Unlock,
    /// The account owes its keys: the setup creates them (`CHROME-098`).
    SetUp,
}

impl KeysFace {
    /// The face a provider sign-in calls for, by whether the relay stores the
    /// account's keys.
    pub(crate) fn after_sign_in(keys: KeySetup) -> Self {
        match keys {
            KeySetup::Stored => Self::Unlock,
            KeySetup::Absent => Self::SetUp,
        }
    }
}

/// Why a page leaves its session.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Exit {
    /// The person signed out on this device.
    SignedOut,
    /// The person ended the session on another device (`CHROME-672`).
    EndedElsewhere,
    /// The account is deleted, and this device erased its copies
    /// (`CHROME-677`).
    AccountDeleted,
}

impl Exit {
    /// The word one tab sends the others, and leaves its own next boot.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::SignedOut => "signed-out",
            Self::EndedElsewhere => "ended-elsewhere",
            Self::AccountDeleted => "account-deleted",
        }
    }

    /// The exit `word` names, `None` for a word no tab of this build sends.
    pub(crate) fn of(word: &str) -> Option<Self> {
        [Self::SignedOut, Self::EndedElsewhere, Self::AccountDeleted]
            .into_iter()
            .find(|exit| exit.word() == word)
    }
}

/// What the page knows of the way the person arrives, before a session holds
/// (`ambre-spec-launcher.md` section 2, the failures of a sign-in).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Arrival {
    /// The boot asked for the kept session or signed a development name in,
    /// and no answer came yet: the placeholder stands (`CHROME-563`).
    Waiting,
    /// The page booted on a provider return, which the Sync worker exchanges
    /// (`CHROME-096`).
    Returning,
    /// No session: the sign-in panel, with no notice.
    SignedOut,
    /// The tab dropped a provider return, or the return carried an error
    /// (`CHROME-560`).
    Unfinished,
    /// The relay refused the kept session at boot (`CHROME-561`).
    Ended,
    /// The person ended the session of this page on another device, and the
    /// page booted again (`CHROME-672`).
    EndedElsewhere,
    /// The account of this page was deleted, and the page booted again
    /// (`CHROME-677`).
    AccountDeleted,
    /// The relay was out of reach at boot (`CHROME-562`).
    Unreachable,
    /// A sign-in from the panel, or the development name of the boot, failed
    /// for `cause` (`CHROME-589`).
    Failed(ambre_bus::AuthFailure),
}

impl Arrival {
    /// The arrival once a sign-in with no face shown is refused for `cause`.
    /// A refused provider return did not finish. Any other refused sign-in
    /// names its failure on the panel, which redraws its control idle
    /// (`CHROME-589`). A relay out of reach keeps its own face.
    pub(crate) const fn refused(self, cause: ambre_bus::AuthFailure) -> Self {
        match self {
            Self::Returning => Self::Unfinished,
            Self::Unreachable => Self::Unreachable,
            Self::Waiting
            | Self::SignedOut
            | Self::Unfinished
            | Self::Ended
            | Self::EndedElsewhere
            | Self::AccountDeleted
            | Self::Failed(_) => Self::Failed(cause),
        }
    }

    /// The arrival of a boot whose last page left its session by `exit`. A
    /// plain sign-out needs no words, and a boot that names its own cause
    /// keeps it.
    pub(crate) const fn after(self, exit: Option<Exit>) -> Self {
        match (self, exit) {
            (Self::SignedOut, Some(Exit::EndedElsewhere)) => Self::EndedElsewhere,
            (Self::SignedOut, Some(Exit::AccountDeleted)) => Self::AccountDeleted,
            (arrived, _) => arrived,
        }
    }
}
