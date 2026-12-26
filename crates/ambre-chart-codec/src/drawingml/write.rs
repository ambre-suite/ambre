//! A chart part, written from the model.
//!
//! The schema of the format fixes the order of the elements, and Excel
//! refuses a part that breaks it. So each function writes its elements in
//! that order, whatever the model holds.

use ambre_chart::{ChartKind, ChartText, EmptyCells, FileChart, LegendPlace, Solid, SolidAngles};
use ambre_core::{Payload, Validated};
use ambre_opc::{PartBytes, RelId, XmlWriter};

use super::write_plot::plot;

const CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const RELATIONS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// The part of `chart`. `workbook` is the relation to the workbook a deck
/// embeds, whose cells its series cite.
#[must_use]
pub fn write(chart: &FileChart, workbook: Option<&RelId>) -> Payload<PartBytes> {
    let mut out = Part {
        xml: XmlWriter::new(),
    };
    let spaces = [
        ("xmlns:c", CHART),
        ("xmlns:a", DRAWING),
        ("xmlns:r", RELATIONS),
    ];
    out.xml.open("c:chartSpace", &spaces);
    out.val("c:date1904", "0");
    out.val("c:roundedCorners", "0");
    out.open("c:chart");
    if let Some(words) = &chart.look.title {
        title(&mut out, words);
    }
    out.flag("c:autoTitleDeleted", chart.look.title.is_none());
    if let Some(solid) = drawn_solid(chart) {
        view(&mut out, &solid);
    }
    plot(&mut out, chart);
    let place = match chart.look.legend {
        LegendPlace::Hidden => None,
        LegendPlace::Below => Some("b"),
        LegendPlace::Right => Some("r"),
    };
    if let Some(place) = place {
        out.open("c:legend");
        out.val("c:legendPos", place);
        out.val("c:overlay", "0");
        out.close("c:legend");
    }
    out.val("c:plotVisOnly", "1");
    out.val(
        "c:dispBlanksAs",
        match chart.look.empty {
            EmptyCells::Gap => "gap",
            EmptyCells::Zero => "zero",
            EmptyCells::Joined => "span",
        },
    );
    out.close("c:chart");
    if let Some(id) = workbook {
        out.xml.open("c:externalData", &[("r:id", id.as_str())]);
        out.val("c:autoUpdate", "0");
        out.close("c:externalData");
    }
    out.close("c:chartSpace");
    out.xml.finish()
}

/// The 3D settings the part takes: those of a kind that has a 3D form.
pub(super) fn drawn_solid(chart: &FileChart) -> Option<Solid> {
    chart.solid.filter(|_| {
        !matches!(
            chart.look.kind,
            ChartKind::Doughnut | ChartKind::Scatter | ChartKind::Combined
        )
    })
}

fn view(out: &mut Part, solid: &Solid) {
    out.open("c:view3D");
    out.number("c:rotX", solid.tilt.map(|v| v.get()));
    out.number("c:hPercent", solid.height.map(|v| v.get()));
    out.number("c:rotY", solid.turn.map(|v| v.get()));
    out.number("c:depthPercent", solid.depth.map(|v| v.get()));
    match solid.angles {
        SolidAngles::Unsaid => {}
        SolidAngles::Right => out.flag("c:rAngAx", true),
        SolidAngles::Free => out.flag("c:rAngAx", false),
    }
    out.number("c:perspective", solid.perspective.map(|v| v.get()));
    out.close("c:view3D");
}

/// The title of the chart or of an axis.
pub(super) fn title(out: &mut Part, words: &Validated<ChartText>) {
    out.open("c:title");
    out.open("c:tx");
    out.open("c:rich");
    out.xml.empty("a:bodyPr", &[]);
    out.open("a:p");
    out.open("a:r");
    out.text("a:t", words.as_str());
    out.close("a:r");
    out.close("a:p");
    out.close("c:rich");
    out.close("c:tx");
    out.val("c:overlay", "0");
    out.close("c:title");
}

/// The part being written.
pub(super) struct Part {
    pub(super) xml: XmlWriter,
}

impl Part {
    pub(super) fn open(&mut self, tag: &str) {
        self.xml.open(tag, &[]);
    }

    pub(super) fn close(&mut self, tag: &str) {
        self.xml.close(tag);
    }

    /// The empty element `tag` with its one value, as nearly every setting of
    /// a chart part is.
    pub(super) fn val(&mut self, tag: &str, value: &str) {
        self.xml.empty(tag, &[("val", value)]);
    }

    pub(super) fn flag(&mut self, tag: &str, is_set: bool) {
        self.val(tag, if is_set { "1" } else { "0" });
    }

    /// The element `tag`, when the model holds a number for it.
    pub(super) fn number(&mut self, tag: &str, value: Option<impl ToString>) {
        if let Some(value) = value {
            self.val(tag, &value.to_string());
        }
    }

    pub(super) fn text(&mut self, tag: &str, text: &str) {
        self.open(tag);
        self.xml.text(text);
        self.close(tag);
    }
}
