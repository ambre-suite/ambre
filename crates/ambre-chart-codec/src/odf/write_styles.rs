//! The styles of a written document. Each element of the plot takes one of
//! its own, named for it.

use ambre_chart::{
    AxisLook, AxisSide, BarOrder, ChartKind, EmptyCells, FileChart, FileSeries, MarkerDots,
    Smoothing, Solid, SolidAngles, SolidBar, Stacking, ValueLabels,
};
use ambre_core::Rgb;
use ambre_opc::XmlWriter;

use super::write::{class_of, slices};
use crate::kinds::{GroupKind, abreast, wide_of};
use crate::theme::slot_colour;

/// The width of a line, two pixels as the painter draws it.
const STROKE: &str = "0.053cm";

/// The word that takes the number format of the cells.
const LINKED: &str = "chart:link-data-style-to-source";

/// The attributes of one element, owned.
type Words = Vec<(&'static str, String)>;

/// Write the styles of `chart`.
pub(super) fn write_styles(out: &mut XmlWriter, chart: &FileChart) {
    out.open("office:automatic-styles", &[]);
    out.open("number:number-style", &[("style:name", "N0")]);
    out.empty("number:number", &[("number:min-integer-digits", "1")]);
    out.close("number:number-style");
    style(out, "chart", &[], &[("draw:stroke", "none".to_owned())]);
    style(out, "plot", &plot(chart), &[]);
    style(
        out,
        "grid",
        &[],
        &stroke("0.026cm", Rgb::from_bits(0xe6_e3_dc)),
    );
    style(out, "words", &[], &[]);
    style(out, "wall", &[], &[("draw:fill", "none".to_owned())]);
    axis(out, "across", chart, &chart.look.across);
    axis(out, "main", chart, chart.look.axis(AxisSide::Main));
    axis(out, "second", chart, chart.look.axis(AxisSide::Second));
    for (at, series) in chart.series.iter().enumerate() {
        let kind = class_of(chart, at);
        let (words, drawn) = series_style(chart, kind, at, series);
        style(out, &format!("series{at}"), &words, &drawn);
    }
    for at in 0..slices(chart) {
        style(out, &format!("slice{at}"), &[], &filled(slot_colour(at)));
    }
    out.close("office:automatic-styles");
}

fn style(out: &mut XmlWriter, name: &str, chart: &[(&str, String)], drawn: &[(&str, String)]) {
    let mut names = vec![("style:name", name), ("style:family", "chart")];
    // Only an axis and a series have a number format. One on another element
    // makes LibreOffice draw an empty chart.
    if chart.iter().any(|(word, _)| *word == LINKED) {
        names.push(("style:data-style-name", "N0"));
    }
    out.open("style:style", &names);
    for (tag, words) in [
        ("style:chart-properties", chart),
        ("style:graphic-properties", drawn),
    ] {
        if !words.is_empty() {
            let words: Vec<_> = words.iter().map(|(k, v)| (*k, v.as_str())).collect();
            out.empty(tag, &words);
        }
    }
    out.close("style:style");
}

fn flag(is_set: bool) -> String {
    if is_set { "true" } else { "false" }.to_owned()
}

fn plot(chart: &FileChart) -> Words {
    let look = &chart.look;
    let stacking = look.drawn_stacking();
    let mut words = vec![
        ("chart:vertical", flag(look.kind == ChartKind::Bars)),
        ("chart:stacked", flag(stacking == Stacking::Stacked)),
        ("chart:percentage", flag(stacking == Stacking::Full)),
        (
            "chart:treat-empty-cells",
            match look.empty {
                EmptyCells::Gap => "leave-gap",
                EmptyCells::Zero => "use-zero",
                EmptyCells::Joined => "ignore",
            }
            .to_owned(),
        ),
        ("chart:auto-position", flag(true)),
        ("chart:auto-size", flag(true)),
    ];
    // The curve is a setting of the whole plot in LibreOffice.
    let is_smooth = |series: &FileSeries| series.look.smoothing == Smoothing::Smooth;
    if chart.series.iter().any(is_smooth) {
        words.push(("chart:interpolation", "cubic-spline".to_owned()));
    }
    if let Some(solid) = drawn_solid(chart) {
        words.push(("chart:three-dimensional", flag(true)));
        if solid.angles != SolidAngles::Unsaid {
            let right = flag(solid.angles == SolidAngles::Right);
            words.push(("chart:right-angled-axes", right));
        }
    }
    words
}

/// The 3D settings of a kind that has a 3D form in LibreOffice.
pub(super) fn drawn_solid(chart: &FileChart) -> Option<Solid> {
    let has_form = !matches!(chart.look.kind, ChartKind::Scatter | ChartKind::Combined);
    chart.solid.filter(|_| has_form)
}

fn axis(out: &mut XmlWriter, name: &str, chart: &FileChart, look: &AxisLook) {
    let is_across = name == "across";
    let kind = chart.look.kind;
    let from_top = is_across && kind == ChartKind::Bars && chart.look.order == BarOrder::FromTop;
    // LibreOffice turns a pie against the clock unless its values are reversed.
    let is_reversed = from_top || (kind.is_round() && !is_across);
    let mut words = vec![
        ("chart:display-label", flag(true)),
        ("chart:visible", flag(!kind.is_round())),
        ("chart:logarithmic", flag(false)),
        ("chart:reverse-direction", flag(is_reversed)),
        (LINKED, flag(true)),
        // The labels stay at the edge when a value goes under zero.
        ("chart:axis-label-position", "outside-start".to_owned()),
    ];
    for (name, value) in [
        ("chart:minimum", look.lowest),
        ("chart:maximum", look.highest),
        ("chart:interval-major", look.step),
    ] {
        if let Some(value) = value {
            words.push((name, value.get().to_string()));
        }
    }
    if name == "second" {
        words.push(("chart:axis-position", "end".to_owned()));
        words.retain(|(name, _)| *name != "chart:axis-label-position");
    }
    if !is_across {
        let is_bars = |at| matches!(class_of(chart, at), GroupKind::Columns | GroupKind::Bars);
        let bars = (0..chart.series.len()).filter(|at| is_bars(*at)).count();
        let stacking = chart.look.drawn_stacking();
        let wide = wide_of(chart.look.gap, abreast(stacking, bars));
        words.push(("chart:gap-width", format!("{wide:.0}")));
        if stacking != Stacking::Apart {
            words.push(("chart:overlap", "100".to_owned()));
        }
    }
    style(
        out,
        name,
        &words,
        &stroke("0.026cm", Rgb::from_bits(0x9a_94_88)),
    );
}

/// The style of the series at `at`: its settings, then its colours.
fn series_style(
    chart: &FileChart,
    kind: GroupKind,
    at: usize,
    series: &FileSeries,
) -> (Words, Words) {
    let colour = series.look.colour.unwrap_or_else(|| slot_colour(at));
    let labels = match chart.look.drawn_labels() {
        ValueLabels::Hidden => "none",
        ValueLabels::Value => "value",
        ValueLabels::Percentage => "percentage",
    };
    let mut words = vec![
        ("chart:data-label-number", labels.to_owned()),
        ("chart:data-label-text", flag(false)),
        ("chart:data-label-symbol", flag(false)),
        (LINKED, flag(true)),
    ];
    let dots = match kind {
        GroupKind::Scatter => true,
        GroupKind::Lines => series.look.markers == MarkerDots::Shown,
        _ => false,
    };
    let symbol = if dots { "named-symbol" } else { "none" };
    words.push(("chart:symbol-type", symbol.to_owned()));
    if dots {
        words.push(("chart:symbol-name", "circle".to_owned()));
        words.push(("chart:symbol-width", "0.2cm".to_owned()));
        words.push(("chart:symbol-height", "0.2cm".to_owned()));
    }
    if kind == GroupKind::Lines {
        // Ambre bends each line apart, and reads this word back.
        let curve = match series.look.smoothing {
            Smoothing::Smooth => "cubic-spline",
            Smoothing::Straight => "none",
        };
        words.push(("chart:interpolation", curve.to_owned()));
    }
    if let Some(solid) = drawn_solid(chart) {
        let solid = match solid.bars {
            SolidBar::Box => "cuboid",
            SolidBar::Cylinder => "cylinder",
            SolidBar::Cone | SolidBar::ConeToMax => "cone",
            SolidBar::Pyramid | SolidBar::PyramidToMax => "pyramid",
        };
        words.push(("chart:solid-type", solid.to_owned()));
    }
    let mut drawn = match kind {
        GroupKind::Lines => stroke(STROKE, colour),
        _ => vec![("draw:stroke", "none".to_owned())],
    };
    if kind == GroupKind::Scatter {
        drawn.push(("svg:stroke-color", hex(colour)));
    }
    drawn.push(("draw:fill", "solid".to_owned()));
    drawn.push(("draw:fill-color", hex(colour)));
    (words, drawn)
}

fn filled(colour: Rgb) -> Words {
    vec![
        ("draw:stroke", "none".to_owned()),
        ("draw:fill", "solid".to_owned()),
        ("draw:fill-color", hex(colour)),
    ]
}

fn stroke(width: &str, colour: Rgb) -> Words {
    vec![
        ("draw:stroke", "solid".to_owned()),
        ("svg:stroke-width", width.to_owned()),
        ("svg:stroke-color", hex(colour)),
    ]
}

fn hex(colour: Rgb) -> String {
    format!("#{:06x}", colour.bits())
}
