//! The drawing of a sheet, its charts and its pictures, written from the model.

use ambre_chart_codec::drawingml;
use ambre_core::{Doc, Orientation, Point, Px, Size};

use super::length::units_of;
use super::turn;
use crate::XlsxError;
use crate::floating::{Anchor, Corner, FloatingKind, Tie, WrittenParts};
use crate::model::Sheet;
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
const IMAGE_REL: RelKind =
    RelKind::new("http://schemas.openxmlformats.org/officeDocument/2006/relationships/image");
const CHART_REL: RelKind =
    RelKind::new("http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart");

/// Add the drawing of the objects of `sheet`, related to its part `name`.
/// Answers the id the worksheet names it by, `None` for a sheet with none.
pub(crate) fn write(
    package: &mut PackageWriter,
    (name, sheet): (&PartName, &Sheet),
    parts: &mut WrittenParts,
    report: &mut Report,
) -> Result<Option<RelId>, XlsxError> {
    if sheet.floating.is_empty() {
        return Ok(None);
    }
    // The first object of a drawing names it, and no two drawings share one.
    let number = parts.objects.incremented();
    let drawing = part(&format!("xl/drawings/drawing{}.xml", number.get()))?;
    let mut out = XmlWriter::new();
    out.open("xdr:wsDr", &[("xmlns:xdr", XDR_NS), ("xmlns:a", A_NS)]);
    for object in &sheet.floating {
        parts.objects = parts.objects.incremented();
        let number = parts.objects.get().to_string();
        let described = Described {
            number: &number,
            description: &object.description,
        };
        let (tag, construct) = match &object.kind {
            FloatingKind::Chart(chart) => {
                parts.charts = parts.charts.incremented();
                let name = part(&format!("xl/charts/chart{}.xml", parts.charts.get()))?;
                let drawn = drawingml::write(chart, None);
                package.part(name.clone(), Some(CHART_TYPE), drawn);
                let id = package.relate(&drawing, CHART_REL, RelTarget::Part(name));
                let tag = open_anchor(&mut out, &object.anchor);
                frame(&mut out, described, &id);
                (tag, XlsxConstruct::Chart)
            }
            FloatingKind::Picture(slot) => {
                let Some((name, turn)) = parts.media.part(*slot) else {
                    report.record(XlsxConstruct::Picture, Outcome::Dropped);
                    continue;
                };
                let id = package.relate(&drawing, IMAGE_REL, RelTarget::Part(name.clone()));
                let tag = open_anchor(&mut out, &object.anchor);
                let size = sheet.size_of(&object.anchor);
                picture(&mut out, described, size, *turn, &id);
                (tag, XlsxConstruct::Picture)
            }
        };
        out.empty("xdr:clientData", &[]);
        out.close(tag);
        report.record(construct, Outcome::Carried);
    }
    out.close("xdr:wsDr");
    package.part(drawing.clone(), Some(DRAWING_TYPE), out.finish());
    Ok(Some(package.relate(
        name,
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

/// The number and the words of an object.
#[derive(Clone, Copy)]
struct Described<'a> {
    number: &'a str,
    description: &'a str,
}

/// The properties every object states, named after its `kind`.
fn properties(out: &mut XmlWriter, kind: &str, object: Described<'_>) {
    let name = format!("{kind} {}", object.number);
    let mut properties = vec![("id", object.number), ("name", &name)];
    if !object.description.is_empty() {
        properties.push(("descr", object.description));
    }
    out.empty("xdr:cNvPr", &properties);
}

/// The picture that shows the file of the relation `id` turned by `turn`, in a
/// box of `size`.
fn picture(
    out: &mut XmlWriter,
    object: Described<'_>,
    size: Size<Px<Doc>>,
    turn: Orientation,
    id: &RelId,
) {
    let size = turn.turned(size);
    let zero = Px::new(0.0);
    out.open("xdr:pic", &[]);
    out.open("xdr:nvPicPr", &[]);
    properties(out, "Picture", object);
    out.open("xdr:cNvPicPr", &[]);
    out.empty("a:picLocks", &[("noChangeAspect", "1")]);
    out.close("xdr:cNvPicPr");
    out.close("xdr:nvPicPr");
    out.open("xdr:blipFill", &[]);
    out.empty("a:blip", &[("xmlns:r", R_NS), ("r:embed", id.as_str())]);
    out.open("a:stretch", &[]);
    out.empty("a:fillRect", &[]);
    out.close("a:stretch");
    out.close("xdr:blipFill");
    out.open("xdr:spPr", &[]);
    out.open("a:xfrm", turn::attributes(turn));
    place(out, "a:off", Point::new(zero, zero));
    extent(out, "a:ext", size);
    out.close("a:xfrm");
    out.open("a:prstGeom", &[("prst", "rect")]);
    out.empty("a:avLst", &[]);
    out.close("a:prstGeom");
    out.close("xdr:spPr");
    out.close("xdr:pic");
}

/// The frame that shows the chart of the relation `id`.
fn frame(out: &mut XmlWriter, object: Described<'_>, id: &RelId) {
    let zero = Px::new(0.0);
    out.open("xdr:graphicFrame", &[("macro", "")]);
    out.open("xdr:nvGraphicFramePr", &[]);
    properties(out, "Chart", object);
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
