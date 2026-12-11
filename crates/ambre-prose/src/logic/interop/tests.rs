use super::*;
use crate::message::{DroppedElement, LiftedBlock, UnsupportedFeature};
use ambre_bus::interop::{Direction, FileFormat};

/// `PROSE-IO-053`: a lossy report reads as one sentence naming each
/// construct, and a clean one says nothing.
#[test]
fn a_report_reads_as_one_sentence() {
    let fresh = || Warnings::new(Direction::Export, FileFormat::Markdown);
    assert_eq!(ambre_commands::interop::sentence(&fresh().report()), None);
    let mut warnings = fresh();
    warnings.unsupported(UnsupportedFeature::Underline);
    warnings.unsupported(UnsupportedFeature::Underline);
    warnings.dropped(DroppedElement::Html);
    warnings.lifted(LiftedBlock::Table);
    assert_eq!(
        ambre_commands::interop::sentence(&warnings.report()).as_deref(),
        Some("Moved: table; dropped: underline (2), HTML")
    );
}
