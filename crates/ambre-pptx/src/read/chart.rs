//! The charts of a deck, read by the codec of the chart part of each format.

use ambre_chart::{FileChart, ForeignKind};
use ambre_chart_codec::{Reading, ThemeColour};
use ambre_core::Rgb;

use super::style::Palette;
use crate::report::{DeckConstruct, DeckOutcome, DeckReport};

/// What a chart of the file gave.
pub(super) enum Met {
    Drawn(Box<FileChart>),
    /// A chart of a kind Ambre does not draw.
    Foreign(ForeignKind),
    /// A part that is missing or broken.
    Unread,
}

/// The chart of `reading`, its losses named in `report`. A chart that does
/// not land as a chart is left for the caller to name.
pub(super) fn met(reading: Option<Reading>, report: &mut DeckReport) -> Met {
    match reading {
        Some(Reading::Chart { mut chart, losses }) => {
            // The ranges cite the workbook the file embeds, which stays there.
            for series in &mut chart.series {
                for part in [&mut series.name, &mut series.across, &mut series.values] {
                    part.range = None;
                }
            }
            if chart.solid.is_some() {
                report.record(DeckConstruct::SolidChart, DeckOutcome::Approximated);
            }
            for loss in losses {
                let outcome = if loss.is_approximated() {
                    DeckOutcome::Approximated
                } else {
                    DeckOutcome::Dropped
                };
                report.record(DeckConstruct::ChartPart(loss), outcome);
            }
            Met::Drawn(chart)
        }
        Some(Reading::Foreign(kind)) => Met::Foreign(kind),
        None => Met::Unread,
    }
}

impl Palette<'_> {
    /// The colour a chart names by its place in the theme.
    pub(super) fn of_chart(self, colour: ThemeColour) -> Option<Rgb> {
        let name = match colour {
            ThemeColour::Dark => "tx1",
            ThemeColour::Light => "bg1",
            ThemeColour::Accent(1) => "accent1",
            ThemeColour::Accent(2) => "accent2",
            ThemeColour::Accent(3) => "accent3",
            ThemeColour::Accent(4) => "accent4",
            ThemeColour::Accent(5) => "accent5",
            ThemeColour::Accent(6) => "accent6",
            ThemeColour::Accent(_) => return None,
        };
        self.named(name).map(ambre_core::Rgba::rgb)
    }
}
