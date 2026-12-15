//! The interop vocabulary every application shares
//! (`1-Foundations/ambre-spec-interop.md`). It lives in `ambre-client-core`,
//! where the UI side reads it to render its words (`ambre_commands::interop`);
//! this module keeps its path.

pub use ambre_client_core::interop::{
    Construct, ConversionProgress, ConversionReport, Direction, ExportedFile, FileFormat,
    InteropAnswer, InteropError, InteropFailure, InteropRequest, Occurrences, Outcome, ReportEntry,
    Steps, sniff,
};
