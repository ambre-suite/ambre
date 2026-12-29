//! The commands of a chart, by the place that shows them
//! (`features/ambre-spec-trame-sheet-charts.md` section 4).

use ambre_commands::Reach;
use ambre_core::{Commands, StaticKey};

use super::chart_sections::CHART_KIND;
use super::commands::{
    CHART_BACK, CHART_FRONT, COPY_CHART_PICTURE, DELETE_CHART, DUPLICATE_CHART, INSERT_CHART,
    NEXT_CHART, SAVE_CHART_PICTURE, SWITCH_CHART,
};

/// The commands of the chart under the pointer (`TRAME-UI-335`).
pub const CHART_MENU: &[StaticKey<Commands>] = &[
    DUPLICATE_CHART,
    COPY_CHART_PICTURE,
    SAVE_CHART_PICTURE,
    SWITCH_CHART,
    CHART_FRONT,
    CHART_BACK,
    DELETE_CHART,
];

/// The commands on the whole chart its panel shows as icons. With the kinds and
/// `Switch rows and columns`, they answer each row of the menu (`CHROME-209`).
pub const CHART_ACTS: [StaticKey<Commands>; 6] = [
    DUPLICATE_CHART,
    COPY_CHART_PICTURE,
    SAVE_CHART_PICTURE,
    CHART_FRONT,
    CHART_BACK,
    DELETE_CHART,
];

/// The commands the view runs on the charts it holds.
pub const CHART_COMMANDS: &[StaticKey<Commands>] = &[
    INSERT_CHART,
    NEXT_CHART,
    DUPLICATE_CHART,
    COPY_CHART_PICTURE,
    SAVE_CHART_PICTURE,
    SWITCH_CHART,
    CHART_FRONT,
    CHART_BACK,
    DELETE_CHART,
];

/// Whether the view runs `id` on the charts and the pictures it holds.
#[must_use]
pub fn runs_on_objects(id: StaticKey<Commands>) -> bool {
    CHART_COMMANDS.contains(&id) || super::picture_panel::PICTURE_ACTS.contains(&id)
}

/// The entries of the bar above the selected chart, in order. Each one is a
/// control of the panel over a chart (`CHROME-208`).
pub const CHART_BAR: [Reach; 3] = [
    Reach::Property(CHART_KIND),
    Reach::Command(COPY_CHART_PICTURE),
    Reach::Command(DELETE_CHART),
];
