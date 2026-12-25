//! What the Logic thread and the converter thread say to each other
//! (`ambre-spec-architecture.md section 2`, the converter thread).

use ambre_bus::Request;
use ambre_convert::{Conversion, ConvertError, Converted};
use ambre_core::{ConverterFamily, ConverterModule, Payload, Seq};

use crate::copy_task::{Copied, CopyTask};

/// What the Logic thread asks of the converter thread.
pub enum ToConverter {
    /// The checked bytes of a family's module (`ARCH-080`). The thread
    /// compiles its own instance: an instance is never shared between threads.
    Load {
        family: ConverterFamily,
        module: Payload<ConverterModule>,
    },
    /// One job. Answered once, by [`FromConverter`] under the same ticket.
    Run { ticket: Seq<Request>, work: Work },
}

/// What one job runs.
pub enum Work {
    /// A conversion, in the module of its family.
    Convert(Conversion),
    /// The read or the write of a copy, in this instance's own code: no module
    /// holds the CRDT engine (`DUP-012`).
    Copy(Box<CopyTask>),
}

impl Work {
    /// The family whose module the job needs, if any.
    pub(crate) fn family(&self) -> Option<ConverterFamily> {
        match self {
            Self::Convert(conversion) => Some(conversion.family()),
            Self::Copy(_) => None,
        }
    }
}

/// The answer of one [`ToConverter::Run`].
pub enum FromConverter {
    /// The answer of a conversion.
    Converted {
        ticket: Seq<Request>,
        answer: Result<Converted, ConvertError>,
    },
    /// The answer of a copy.
    Copied(CopyAnswer),
}

impl FromConverter {
    /// The ticket of the job it answers.
    pub(crate) fn ticket(&self) -> Seq<Request> {
        match self {
            Self::Converted { ticket, .. } => *ticket,
            Self::Copied(answer) => answer.ticket,
        }
    }
}

/// What a copy made, with the task it ran, which the next step reads again.
pub struct CopyAnswer {
    pub(crate) ticket: Seq<Request>,
    pub(crate) task: Box<CopyTask>,
    pub(crate) copied: Option<Copied>,
}
