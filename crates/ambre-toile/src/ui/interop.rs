// ambre-toile/src/ui/interop.rs
// ============================================================================
// What the board accepts from the file system (toile-import-export), pure. The
// shell owns the file dialog and the drop listener, and asks the board what it
// reads instead of holding a list of its own. The answer is host-tested rather
// than discovered at a drop.
// ============================================================================

use ambre_draw::Point;

/// The `accept` attribute of the import picker: the formats a converter reads
/// today (`TOILE-IO-020`). SVG, JSON and the two presentations are named
/// twice on purpose -- browsers match the extension on some platforms and
/// the type on others. A JSON file is a Figma or a Miro export
/// (`TOILE-IO-014`).
pub const IMPORT_ACCEPT: &str = ".svg,image/svg+xml,image/png,image/jpeg,image/webp,image/gif,.json,application/json,.pptx,application/vnd.openxmlformats-officedocument.presentationml.presentation,.odp,application/vnd.oasis.opendocument.presentation";

/// The media type of a PowerPoint presentation (`toile-pptx-import`).
pub const PPTX_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.presentation";

/// The media type of an OpenDocument presentation (`toile-pptx-import`).
pub const ODP_TYPE: &str = "application/vnd.oasis.opendocument.presentation";

/// Whether a converter reads this media type. A drop carries whatever type the
/// browser guessed, so this is the one gate before a file is read into memory.
pub fn accepts(mime: &ambre_core::MediaType) -> bool {
    let mime = mime.as_str();
    mime == "image/svg+xml"
        || mime == "application/json"
        || mime.starts_with("image/")
        || mime == PPTX_TYPE
        || mime == ODP_TYPE
}

/// A file the shell read for the board (`TOILE-IO-020`). `at` is the drop point
/// in logical pixels, or `None` when the picker started the import and there is
/// no point to speak of.
#[derive(Clone, Debug, PartialEq)]
pub struct DroppedFile {
    pub bytes: ambre_core::Payload<ambre_client_core::FileBytes>,
    pub mime: ambre_core::MediaType,
    pub at: Option<Point>,
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "interop_tests.rs"]
mod tests;

/// What an import tells the user (`TOILE-IO-022`) is the shared sentence of
/// its report (`INTEROP-007`). The count is the point: a user who dropped a
/// drawing wants to know it arrived. A lossy import says so in the same
/// breath, naming the first few constructs it dropped.
#[cfg(test)]
#[path = "interop_message_tests.rs"]
mod message_tests;
