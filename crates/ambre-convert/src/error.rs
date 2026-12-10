//! Why a conversion produced nothing.

use ambre_core::ConverterFamily;

/// Why a conversion produced nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConvertError {
    /// The converter read the request and refused it, for this reason.
    #[error("{0}")]
    Refused(ambre_core::FileRefusal),
    /// The module trapped or could not be called. The words are the
    /// browser's.
    #[error("the converter stopped: {0}")]
    Stopped(String),
    /// The module answered bytes that decode to no answer.
    #[error("the converter answered bytes no request reads")]
    Malformed,
    /// No converter is linked into this build and none was loaded.
    #[error("this build carries no converter")]
    Absent,
    /// The conversion belongs to another family than the module loaded.
    #[error("the {held} module does not serve a {asked} conversion")]
    OtherFamily {
        held: ConverterFamily,
        asked: ConverterFamily,
    },
}

impl ConvertError {
    /// The stop as the bus carries it. The loader's words stay here: the
    /// caller logs them where it meets the error (`BUS-046`).
    #[must_use]
    pub const fn stop_cause(&self) -> ambre_core::StopCause {
        use ambre_core::StopCause;
        match self {
            Self::Refused(refusal) => StopCause::FileRefused(*refusal),
            Self::Stopped(_) => StopCause::ConverterStopped,
            Self::Malformed => StopCause::ConverterAnswered,
            Self::Absent => StopCause::ConverterUnavailable,
            Self::OtherFamily { .. } => StopCause::OtherFamily,
        }
    }
}

/// Why a job of the converter thread produced nothing, as its owner reads it.
/// The Logic thread logs the converter's words where it makes the failure,
/// and the owner's view makes the words a person reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobFailure {
    /// The module could not be loaded, or the thread is gone: asking again
    /// later may succeed.
    Unavailable,
    /// The converter read the file and refused it: asking again cannot help.
    Refused,
}
