//! The drawing of a sheet and its charts, written from the model.

use ambre_chart_codec::drawingml;
use ambre_core::{Count, Doc, Point, Px, Size};

use super::length::units_of;
use crate::XlsxError;
use crate::floating::{Anchor, Corner, Floating, FloatingKind, Tie, WrittenCharts};
use crate::opc::{PackageWriter, PartName, RelId, RelKind, RelTarget, XmlWriter};
use crate::report::{Outcome, Report, XlsxConstruct};
use crate::write::part;

const XDR_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";
const A_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const C_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const DRAWING_TYPE: &str = "application/vnd.openxmlformats-officedocument.drawing+xml";
const CHART_TYPE: &str = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml";
const DRAWING_REL: RelKind =
    RelKind::new("http://schemas.openxmlformats.org/officeDocument/2006/relationships/drawing");
const CHART_REL: RelKind =
    RelKind::new("http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart");

/// Add the drawing of `floating` and its charts, related to the part `sheet`.
/// Answers the id the worksheet names it by, `None` for a sheet with none.
pub(crate) fn write(
    package: &mut PackageWriter,
    sheet: &PartName,
    floating: &[Floating],
    charts: &mut Count<WrittenCharts>,
    report: &mut Report,
) -> Result<Option<RelId>, XlsxError> {
    if floating.is_empty() {
        return Ok(None);
    }
    // The first chart of a drawing names it, and no two drawings share one.
    let drawing = part(&format!("xl/drawings/drawing{}.xml", charts.get() + 1))?;
    let mut out = XmlWriter::new();
    out.open("xdr:wsDr", &[("xmlns:xdr", XDR_NS), ("xmlns:a", A_NS)]);
    for object in floating {
        let FloatingKind::Chart(chart) = &object.kind;
        *charts = charts.plus(Count::new(1));
        let number = charts.get();
        let name = part(&format!("xl/charts/chart{number}.xml"))?;
        package.part(
            name.clone(),
            Some(CHART_TYPE),
            drawingml::write(chart, None),
        );
        let id = package.relate(&drawing, CHART_REL, RelTarget::Part(name));
        let tag = open_anchor(&mut out, &object.anchor);
        frame(&mut out, &object.description, &number.to_string(), &id);
        out.empty("xdr:clientData", &[]);
        out.close(tag);
        report.record(XlsxConstruct::Chart, Outcome::Carried);
    }
    out.close("xdr:wsDr");
    package.part(drawing.clone(), Some(DRAWING_TYPE), out.finish());
    Ok(Some(package.relate(
        sheet,
        DRAWING_REL,
        RelTarget::Part(drawing),
    )))
}

/// The start of an anchor and its corners. Answers its tag.
fn open_anchor(out: &mut XmlWriter, anchor: &Anchor) -> &'static str {
    match anchor {
        Anchor::Corner { from, size } => {
            out.open("xdr:oneCellAnchor", &[]);
            corner(out, "xdr:from", from);
            extent(out, "xdr:ext", *size);
            "xdr:oneCellAnchor"
        }
        Anchor::Between { from, to, tie } => {
            let tie = match tie {
                Tie::MovesAndSizes => "twoCell",
                Tie::Moves => "oneCell",
                Tie::Stays => "absolute",
            };
            out.open("xdr:twoCellAnchor", &[("editAs", tie)]);
            corner(out, "xdr:from", from);
            corner(out, "xdr:to", to);
            "xdr:twoCellAnchor"
        }
        Anchor::Page { at, size } => {
            out.open("xdr:absoluteAnchor", &[]);
            place(out, "xdr:pos", *at);
            extent(out, "xdr:ext", *size);
            "xdr:absoluteAnchor"
        }
    }
}

fn corner(out: &mut XmlWriter, tag: &str, corner: &Corner) {
    out.open(tag, &[]);
    for (tag, text) in [
        ("xdr:col", corner.cell.col.get().to_string()),
        ("xdr:colOff", units_of(corner.inset.x)),
        ("xdr:row", corner.cell.row.get().to_string()),
        ("xdr:rowOff", units_of(corner.inset.y)),
    ] {
        out.open(tag, &[]);
        out.text(&text);
        out.close(tag);
    }
    out.close(tag);
}

fn place(out: &mut XmlWriter, tag: &str, at: Point<Px<Doc>>) {
    out.empty(tag, &[("x", &units_of(at.x)), ("y", &units_of(at.y))]);
}

fn extent(out: &mut XmlWriter, tag: &str, size: Size<Px<Doc>>) {
    out.empty(
        tag,
        &[
            ("cx", &units_of(size.width)),
            ("cy", &units_of(size.height)),
        ],
    );
}

/// The frame that shows the chart of the relation `id`.
fn frame(out: &mut XmlWriter, description: &str, number: &str, id: &RelId) {
    let zero = Px::new(0.0);
    out.open("xdr:graphicFrame", &[("macro", "")]);
    out.open("xdr:nvGraphicFramePr", &[]);
    let name = format!("Chart {number}");
    let mut properties = vec![("id", number), ("name", &name)];
    if !description.is_empty() {
        properties.push(("descr", description));
    }
    out.empty("xdr:cNvPr", &properties);
    out.empty("xdr:cNvGraphicFramePr", &[]);
    out.close("xdr:nvGraphicFramePr");
    // Excel takes the place from the anchor, and asks for this one all the same.
    out.open("xdr:xfrm", &[]);
    place(out, "a:off", Point::new(zero, zero));
    extent(out, "a:ext", Size::new(zero, zero));
    out.close("xdr:xfrm");
    out.open("a:graphic", &[]);
    out.open("a:graphicData", &[("uri", C_NS)]);
    out.empty(
        "c:chart",
        &[("xmlns:c", C_NS), ("xmlns:r", R_NS), ("r:id", id.as_str())],
    );
    out.close("a:graphicData");
    out.close("a:graphic");
    out.close("xdr:graphicFrame");
}
