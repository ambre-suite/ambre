//! What the report says of a chart, whichever format holds it.

use ambre_chart::{ChartLoss, FileChart};
use ambre_chart_codec::Reading;

use crate::report::{Outcome, Report, XlsxConstruct};

/// The chart of `reading`, its losses named in `report`. `None` is a chart
/// that does not come in: broken, or of a kind Ambre does not draw.
pub(crate) fn kept(reading: Option<Reading>, report: &mut Report) -> Option<Box<FileChart>> {
    match reading {
        Some(Reading::Chart { chart, losses }) => {
            report.record(XlsxConstruct::Chart, Outcome::Carried);
            if chart.solid.is_some() {
                report.record(XlsxConstruct::SolidChart, Outcome::Approximated);
            }
            name_losses(&losses, report);
            Some(chart)
        }
        Some(Reading::Foreign(kind)) => {
            report.record(XlsxConstruct::ForeignChart(kind), Outcome::Dropped);
            None
        }
        None => {
            report.record(XlsxConstruct::Chart, Outcome::Dropped);
            None
        }
    }
}

pub(crate) fn name_losses(losses: &[ChartLoss], report: &mut Report) {
    for loss in losses {
        let outcome = if loss.is_approximated() {
            Outcome::Approximated
        } else {
            Outcome::Dropped
        };
        report.record(XlsxConstruct::ChartPart(*loss), outcome);
    }
}
