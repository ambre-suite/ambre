//! The words a person reads for a chart a workbook conversion loses, whole or
//! in part.

use ambre_chart::{ChartLoss, ForeignKind};
use ambre_commands::TitleWords;

/// The words of a chart of a kind Ambre does not draw.
pub(super) const fn foreign_words(of: ForeignKind) -> TitleWords {
    match of {
        ForeignKind::Bubble => ambre_commands::words!("bubble chart"),
        ForeignKind::Radar => ambre_commands::words!("radar chart"),
        ForeignKind::Stock => ambre_commands::words!("stock chart"),
        ForeignKind::Surface => ambre_commands::words!("surface chart"),
        ForeignKind::Mixed => ambre_commands::words!("chart of mixed kinds"),
        ForeignKind::Later => ambre_commands::words!("chart of a newer kind"),
    }
}

/// The words of a thing of a chart that its Ambre chart lacks.
pub(super) const fn part_words(of: ChartLoss) -> TitleWords {
    match of {
        ChartLoss::TrendLine => ambre_commands::words!("trend line of a chart"),
        ChartLoss::ErrorBars => ambre_commands::words!("error bars of a chart"),
        ChartLoss::DropLines => ambre_commands::words!("drop lines of a chart"),
        ChartLoss::DataTable => ambre_commands::words!("data table of a chart"),
        ChartLoss::LogScale => ambre_commands::words!("logarithmic scale of a chart"),
        ChartLoss::PointColour => ambre_commands::words!("colour of one point of a chart"),
        ChartLoss::StackedLines => ambre_commands::words!("stacked lines of a chart"),
        ChartLoss::CombinedStack => ambre_commands::words!("stack of a combined chart"),
        ChartLoss::SplitPie => ambre_commands::words!("pie split in two"),
        ChartLoss::OuterRings => ambre_commands::words!("outer rings of a doughnut"),
        ChartLoss::ScatterLines => ambre_commands::words!("lines between the points of a scatter"),
        ChartLoss::ReversedAxis => ambre_commands::words!("reversed axis of a chart"),
        ChartLoss::HiddenAxis => ambre_commands::words!("hidden axis of a chart"),
        ChartLoss::LegendPlace => ambre_commands::words!("place of a chart legend"),
        ChartLoss::PartLabels => ambre_commands::words!("labels on a part of a chart"),
        ChartLoss::LabelLevels => ambre_commands::words!("labels of a chart on several levels"),
        ChartLoss::SeriesFill => ambre_commands::words!("pattern or gradient of a chart"),
        ChartLoss::LongSeries => ambre_commands::words!("values past the bound of a chart"),
        ChartLoss::AxisFormat => ambre_commands::words!("number format of a chart axis"),
        ChartLoss::SolidView => ambre_commands::words!("angles of a chart in three dimensions"),
        ChartLoss::Ranges => ambre_commands::words!("ranges of a chart"),
    }
}
