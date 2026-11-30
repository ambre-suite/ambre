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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_format_a_converter_reads_is_accepted() {
        for mime in [
            "image/svg+xml",
            "image/png",
            "image/jpeg",
            "image/webp",
            "image/gif",
            "application/json",
            PPTX_TYPE,
            ODP_TYPE,
        ] {
            assert!(accepts(&mime.into()), "{mime}");
        }
    }

    #[test]
    fn a_format_no_converter_reads_is_refused() {
        for mime in ["application/pdf", "text/csv", "", "text/plain"] {
            assert!(!accepts(&mime.into()), "{mime}");
        }
    }

    /// The picker's filter and the drop gate must agree. A type the picker offers
    /// and the gate then refuses is a file the user chose and the board dropped.
    #[test]
    fn the_picker_offers_only_what_the_gate_accepts() {
        for entry in IMPORT_ACCEPT.split(',') {
            if !entry.starts_with('.') {
                assert!(accepts(&entry.into()), "{entry} is offered but refused");
            }
        }
    }
}

/// What an import tells the user (`TOILE-IO-022`) is the shared sentence of
/// its report (`INTEROP-007`). The count is the point: a user who dropped a
/// drawing wants to know it arrived. A lossy import says so in the same
/// breath, naming the first few constructs it dropped.
#[cfg(test)]
mod message_tests {
    use crate::message::{ToileConstruct, ToileReport};
    use ambre_bus::interop::{Direction, FileFormat, Occurrences, Outcome};
    use ambre_core::Count;

    fn carried(n: u32) -> ToileReport {
        let mut report = ToileReport::new(Direction::Import, FileFormat::Svg);
        report.record_count(
            ToileConstruct::Element,
            Outcome::Carried,
            Count::<Occurrences>::new(n),
        );
        report
    }

    #[test]
    fn a_clean_import_reports_its_count() {
        assert_eq!(
            ambre_commands::interop::sentence(&carried(1)).as_deref(),
            Some("Imported 1 element")
        );
        assert_eq!(
            ambre_commands::interop::sentence(&carried(12)).as_deref(),
            Some("Imported 12 elements")
        );
    }

    #[test]
    fn a_lossy_import_names_what_it_dropped() {
        let mut report = carried(3);
        report.record(ToileConstruct::NonSolidPaint, Outcome::Dropped);
        report.record(ToileConstruct::NestedSvg, Outcome::Dropped);
        assert_eq!(
            ambre_commands::interop::sentence(&report).as_deref(),
            Some("Imported 3 elements; dropped: gradient or pattern paint, nested SVG")
        );
    }

    /// A long list is counted, not recited: a toast nobody can read is a
    /// construct dropped in silence by another means.
    #[test]
    fn a_long_list_of_dropped_constructs_is_counted() {
        let mut report = carried(1);
        for construct in [
            ToileConstruct::Text,
            ToileConstruct::Group,
            ToileConstruct::Connector,
            ToileConstruct::NestedSvg,
            ToileConstruct::NonSolidPaint,
            ToileConstruct::UndecodedPicture,
            ToileConstruct::Picture,
        ] {
            report.record(construct, Outcome::Dropped);
        }
        assert_eq!(
            ambre_commands::interop::sentence(&report).as_deref(),
            Some("Imported 1 element; dropped: text, group, connector, and 4 more")
        );
    }
}
