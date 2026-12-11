//! The constructs a conversion lost, counted once per outcome for the
//! report the user reads.

use crate::message::{
    ConversionReport, DroppedElement, LiftedBlock, ProseConstruct, UnsupportedFeature,
};
use ambre_bus::interop::{Direction, FileFormat, Outcome};

/// The losses of one conversion, each construct once per outcome with its
/// count, in the order they were first met. A thin writer over the shared
/// report, so each reader and writer names its losses in Prose's terms.
#[derive(Debug)]
pub struct Warnings(ConversionReport);

impl Warnings {
    #[must_use]
    pub const fn new(direction: Direction, format: FileFormat) -> Self {
        Self(ConversionReport::new(direction, format))
    }

    /// Carry on the losses a reader already recorded.
    #[must_use]
    pub const fn from_report(report: ConversionReport) -> Self {
        Self(report)
    }

    /// A construct the format has no syntax for (`PROSE-IO-004`).
    pub fn unsupported(&mut self, feature: UnsupportedFeature) {
        self.0
            .record(ProseConstruct::Feature(feature), Outcome::Dropped);
    }

    /// An element the reader does not recognise (`PROSE-IO-005`).
    pub fn dropped(&mut self, element: DroppedElement) {
        self.0
            .record(ProseConstruct::Element(element), Outcome::Dropped);
    }

    /// A block moved out of a parent that refuses it (`PROSE-IO-052`).
    pub fn lifted(&mut self, block: LiftedBlock) {
        self.0.record(ProseConstruct::Block(block), Outcome::Moved);
    }

    /// A construct a writer emitted as the nearest thing its format holds
    /// (`PROSE-IO-006`).
    pub fn approximated(&mut self, feature: UnsupportedFeature) {
        self.0
            .record(ProseConstruct::Feature(feature), Outcome::Approximated);
    }

    /// What a mapping in a converter module carried, approximated or
    /// dropped, each entry one to one (`INTEROP-003`).
    pub fn form(&mut self, report: &ambre_prose_form::FormReport) {
        for entry in report.entries() {
            let outcome = match entry.outcome {
                ambre_prose_form::FormOutcome::Carried => Outcome::Carried,
                ambre_prose_form::FormOutcome::Approximated => Outcome::Approximated,
                ambre_prose_form::FormOutcome::Dropped => Outcome::Dropped,
            };
            let construct = match entry.construct {
                ambre_prose_form::FormConstruct::Feature(feature) => {
                    ProseConstruct::Feature(feature)
                }
                ambre_prose_form::FormConstruct::Element(element) => {
                    ProseConstruct::Element(element)
                }
                ambre_prose_form::FormConstruct::Word(construct) => ProseConstruct::Word(construct),
            };
            self.0.record_count(
                construct,
                outcome,
                ambre_core::Count::new(entry.count.get()),
            );
        }
    }

    #[must_use]
    pub fn report(self) -> ConversionReport {
        self.0
    }
}
