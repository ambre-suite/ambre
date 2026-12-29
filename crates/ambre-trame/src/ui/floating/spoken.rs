//! What a screen reader says of an object over the cells (`CHART-027`).

use ambre_chart_panel::built;
use ambre_commands::tr;

use crate::message::{FloatingBody, FloatingView};
use crate::render::ChartFigures;

/// The text of `view`: the description of the user, or the one Ambre builds
/// (`CHART-028`).
#[must_use]
pub fn spoken(view: &FloatingView) -> String {
    if !view.description.is_empty() {
        return view.description.clone();
    }
    match &view.body {
        FloatingBody::Chart(chart) => built(&chart.drawing, &ChartFigures::new(&chart.styles)),
        FloatingBody::Picture(_) => tr!("Picture without a description").to_owned(),
        FloatingBody::Later => tr!("A newer version of Ambre draws this object").to_owned(),
    }
}
