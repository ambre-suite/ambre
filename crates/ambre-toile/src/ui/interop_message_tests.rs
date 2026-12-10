//! What an import tells the user (`TOILE-IO-022`) is the shared sentence of
//! its report (`INTEROP-007`). The count is the point: a user who dropped a
//! drawing wants to know it arrived. A lossy import says so in the same
//! breath, naming the first few constructs it dropped.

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
