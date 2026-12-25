//! A failed request keeps the relay's answer whole, its status and its
//! code with it, so a caller matches the value and never the text.

use super::*;

/// Why a request failed, kept as a value so a caller matches the case and
/// never the text. [`fmt::Display`] writes the text a log and a toast read:
/// the method and the URL, then the cause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum HttpError {
    /// The request failed on this device. No token is held, the body did not
    /// serialize, or the answer is not the one the request asked for.
    Local(LocalFailure),
    /// The request got no answer: the transport failed, or the deadline
    /// passed. `reason` is the transport's.
    NoAnswer {
        /// The method.
        method: Method,
        /// Where it went.
        url: ShownTarget,
        /// What the transport said.
        reason: TransportError,
    },
    /// The relay refused the request with `status`. `code` is the relay's
    /// error code, kept only with the status that may carry it. A 403
    /// carries a want of access or a setup still owed (`SYNC-134`). A 409
    /// carries a membership, a key or a log that moved under the request
    /// (`SYNC-143`, `SRV-104`). A 507 carries the storage cap (`SYNC-341`).
    Refused {
        /// The method.
        method: Method,
        /// Where it went.
        url: ShownTarget,
        /// The status the relay answered.
        status: HttpStatus,
        /// The code its body named, on a status that may carry one.
        code: Option<RefusalCode>,
    },
    /// A successful answer whose body did not read, for `cause`. An unknown
    /// word is one only a newer relay writes (`SYNC-152`).
    Unreadable {
        /// The method.
        method: Method,
        /// Where it went.
        url: ShownTarget,
        /// What the parser said.
        reason: String,
        /// Whether the body was malformed, or named a word this build does
        /// not know.
        cause: UnreadableCause,
    },
}

impl HttpError {
    /// The refusal of `method` to `url` with `status`. The relay's `code` is
    /// kept only with the status that may carry it.
    pub(crate) fn refused(
        method: Method,
        url: &Target,
        status: HttpStatus,
        code: Option<RefusalCode>,
    ) -> Self {
        use RefusalCode::{
            Forbidden, KeyChanged, LogMoved, MembersChanged, SessionEnded, SetupRequired,
            StorageFull,
        };
        let code = match (status.get(), code) {
            (401, Some(code @ SessionEnded))
            | (403, Some(code @ (SetupRequired | Forbidden)))
            | (409, Some(code @ (MembersChanged | KeyChanged | LogMoved)))
            | (507, Some(code @ StorageFull)) => Some(code),
            _ => None,
        };
        Self::Refused {
            method,
            url: url.shown(),
            status,
            code,
        }
    }

    /// The relay's refusal code, when the relay answered with one.
    pub(crate) fn code(&self) -> Option<RefusalCode> {
        match self {
            Self::Refused { code, .. } => *code,
            _ => None,
        }
    }

    /// Whether the relay refused the request with `code`.
    pub(crate) fn is(&self, code: RefusalCode) -> bool {
        self.code() == Some(code)
    }

    /// Whether the relay knows nothing at the address the request names.
    pub(crate) fn is_not_found(&self) -> bool {
        matches!(self, Self::Refused { status, .. } if status.get() == 404)
    }

    /// Whether the relay refused the request with a bare 409: the state it
    /// names moved past what the request expects.
    pub(crate) fn is_conflict(&self) -> bool {
        matches!(
            self,
            Self::Refused {
                status,
                code: None,
                ..
            } if status.get() == 409
        )
    }

    /// The failure as the bus carries it to Logic and the UI.
    pub(crate) fn failure(&self) -> ApiFailure {
        match self {
            Self::Local(cause) => ApiFailure::Local(*cause),
            Self::NoAnswer { .. } => ApiFailure::NoAnswer,
            Self::Refused { status, code, .. } => ApiFailure::Relay {
                status: *status,
                code: *code,
            },
            Self::Unreadable { cause, .. } => ApiFailure::Unreadable { cause: *cause },
        }
    }
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Local(cause) => std::fmt::Debug::fmt(cause, f),
            Self::NoAnswer {
                method,
                url,
                reason,
            } => write!(f, "{} {url}: {reason}", method.as_str()),
            Self::Refused {
                method,
                url,
                code: Some(code),
                ..
            } => write!(f, "{} {url}: {code}", method.as_str()),
            Self::Refused {
                method,
                url,
                status,
                code: None,
            } => write!(f, "{} {url}: HTTP {status}", method.as_str()),
            Self::Unreadable {
                method,
                url,
                reason,
                cause,
            } => {
                write!(f, "{} {url}: parse error: {reason}", method.as_str())?;
                // The text closes on the cause when the body names a word of
                // a closed set this build does not know.
                match cause {
                    UnreadableCause::Malformed => Ok(()),
                    UnreadableCause::UnknownWord => f.write_str(": UNKNOWN_WORD"),
                }
            }
        }
    }
}

/// An error a task reports to Logic: an answer of the relay, or a failure
/// on this device, which carries text alone.
pub(crate) trait Reported: std::fmt::Display {
    /// The failure as the bus carries it.
    fn failure(&self) -> ApiFailure;

    /// This error as the failure of `step`. The step's name and the error's
    /// text go to the log here: the bus carries the failure alone (`BUS-046`).
    fn at(&self, step: &str) -> Failed {
        crate::log::warning!("Sync: {step}: {self}");
        Failed {
            failure: self.failure(),
        }
    }
}

impl Reported for HttpError {
    fn failure(&self) -> ApiFailure {
        Self::failure(self)
    }
}

/// Whether the relay refused on the storage cap of the owner of the document
/// (`SRV-384`), a refusal the worker keeps the request for (`SYNC-341`).
pub(crate) fn is_capped(failure: &ApiFailure) -> bool {
    matches!(
        failure,
        ApiFailure::Relay {
            code: Some(ambre_core::RefusalCode::StorageFull),
            ..
        }
    )
}

/// A failure a step met, such as a media leg's upload. The step's text went to
/// the log where the step failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Failed {
    /// The failure as the bus carries it.
    pub failure: ApiFailure,
}

impl Failed {
    /// A failure on this device, for `cause`.
    pub(crate) const fn local(cause: LocalFailure) -> Self {
        Self {
            failure: ApiFailure::Local(cause),
        }
    }
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.failure, f)
    }
}

impl Reported for Failed {
    fn failure(&self) -> ApiFailure {
        self.failure
    }
}
