//! The attribute values of a shape: its site, its look, its paragraphs, its
//! picture format, its name, its id and its line.

use ambre_chart::ChartText;
use ambre_core::{Payload, PrintLength, Pt, Validated};

use super::package::length;
use super::style::Palette;
use super::xml::{Element, Ns};
use crate::model::{Line, PictureFormat, Site};
use crate::opc::PartBytes;

/// The edge each connection site of the outline of `props` sits on, in the
/// order ECMA-376 lists the sites of its preset. A site on a corner takes
/// one of its two edges.
pub(super) fn sites_of(props: Option<&Element>) -> &'static [Site] {
    use Site::{Bottom, Left, Right, Top};
    let preset = props
        .and_then(|p| p.child(Ns::A, "prstGeom"))
        .and_then(|p| p.attr("prst"));
    match preset {
        Some("ellipse") => &[Top, Left, Left, Bottom, Bottom, Right, Right, Top],
        Some("triangle") => &[Top, Left, Left, Bottom, Right, Right],
        Some("parallelogram") => &[Top, Top, Right, Bottom, Bottom, Left],
        Some("flowChartInputOutput") => &[Top, Top, Left, Bottom, Bottom, Right],
        Some("hexagon") => &[Right, Bottom, Bottom, Left, Top, Top],
        Some("can" | "flowChartMagneticDisk") => &[Top, Top, Left, Bottom, Right],
        _ => &[Top, Left, Bottom, Right],
    }
}

/// Whether the slide holds `name` inside an alternate content block: a
/// newer PowerPoint wraps its transitions in one.
pub(super) fn alternate_holds(root: &Element, name: &str) -> bool {
    root.elements()
        .filter(|e| e.is(Ns::Mc, "AlternateContent"))
        .any(|e| e.holds(Ns::P, name))
}

/// The text of each paragraph of a text body: its runs, its fields, and a
/// line break as a new line.
pub(super) fn paragraphs(body: &Element) -> Vec<String> {
    body.elements()
        .filter(|p| p.is(Ns::A, "p"))
        .map(|p| {
            p.elements()
                .map(|run| match run.name() {
                    "r" | "fld" => run.child(Ns::A, "t").map(Element::text).unwrap_or_default(),
                    "br" => String::from("\n"),
                    _ => String::new(),
                })
                .collect()
        })
        .collect()
}

/// The encoding a picture's bytes open on.
pub(super) fn picture_format(part: &Payload<PartBytes>) -> Option<PictureFormat> {
    let bytes = part.as_bytes();
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(PictureFormat::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(PictureFormat::Jpeg)
    } else {
        None
    }
}

/// The name the selection pane lists an item under.
pub(super) fn name_of(item: &Element, properties: &str) -> String {
    item.path(Ns::P, &[properties, "cNvPr"])
        .and_then(|c| c.attr("name"))
        .unwrap_or_default()
        .to_owned()
}

/// The text a screen reader hears for an item.
pub(super) fn description_of(item: &Element, properties: &str) -> Validated<ChartText> {
    let properties = item.path(Ns::P, &[properties, "cNvPr"]);
    let words = properties.and_then(|c| c.attr("descr"));
    Validated::new(words.unwrap_or_default().to_owned())
}

/// The id a connector of the slide names an item by.
pub(super) fn shape_id(item: &Element, properties: &str) -> Option<String> {
    item.path(Ns::P, &[properties, "cNvPr"])
        .and_then(|c| c.attr("id"))
        .map(str::to_owned)
}

/// The line `props` names, or the line of the style reference when it
/// names none. `None` draws no outline.
pub(super) fn line_of(
    props: Option<&Element>,
    style: Option<&Element>,
    palette: Palette<'_>,
) -> Option<Line> {
    let ln = props.and_then(|p| p.child(Ns::A, "ln"));
    let reference = style
        .and_then(|s| s.child(Ns::A, "lnRef"))
        .filter(|r| r.attr("idx").is_some_and(|i| i != "0"));
    if ln.is_some_and(|l| l.child(Ns::A, "noFill").is_some()) {
        return None;
    }
    let colour = ln
        .and_then(|l| l.child(Ns::A, "solidFill"))
        .and_then(|f| palette.first(f))
        .or_else(|| reference.and_then(|r| palette.first(r)))?;
    // A style reference names a width of the theme by its rank: the
    // Office theme widths are 0.5, 1 and 1.5 pt.
    let by_rank = reference
        .and_then(|r| r.attr("idx"))
        .and_then(|i| i.parse::<f32>().ok())
        .map_or(0.75, |rank| rank.clamp(1.0, 3.0) * 0.5);
    let width = ln
        .and_then(|l| length(l, "w"))
        .unwrap_or(PrintLength::<Pt>::new(by_rank));
    Some(Line { colour, width })
}
