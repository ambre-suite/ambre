//! The attribute values of a shape: its site, its look, its paragraphs, its
//! picture format, its name, its id and its line.

use ambre_core::{Payload, PrintLength, Pt};

use super::package::length;
use super::style::{Palette, RunStyle};
use super::xml::{Element, Ns};
use crate::model::{Geometry, Line, PictureFormat, Site};
use crate::opc::PartBytes;

/// The edge a connection site of a preset sits on. Its index counts the
/// sites of the preset counterclockwise from the top, as ECMA-376 lists
/// them. A diagonal site takes the nearest edge in that order.
pub(super) fn site_of(geometry: Option<&Geometry>, index: u8) -> Site {
    let edges: &[Site] = match geometry {
        Some(Geometry::Ellipse) => &[
            Site::Top,
            Site::Left,
            Site::Left,
            Site::Bottom,
            Site::Bottom,
            Site::Right,
            Site::Right,
            Site::Top,
        ],
        Some(Geometry::Triangle) => &[
            Site::Top,
            Site::Left,
            Site::Left,
            Site::Bottom,
            Site::Right,
            Site::Right,
        ],
        _ => &[Site::Top, Site::Left, Site::Bottom, Site::Right],
    };
    edges.get(usize::from(index)).copied().unwrap_or(Site::Top)
}

/// Whether the slide holds `name` inside an alternate content block: a
/// newer PowerPoint wraps its transitions in one.
pub(super) fn alternate_holds(root: &Element, name: &str) -> bool {
    root.elements()
        .filter(|e| e.is(Ns::Mc, "AlternateContent"))
        .any(|e| e.holds(Ns::P, name))
}

/// Whether two runs look alike: the properties the deck keeps per text.
pub(super) fn same_look(a: &RunStyle, b: &RunStyle) -> bool {
    a.size == b.size
        && a.weight == b.weight
        && a.slant == b.slant
        && a.underline == b.underline
        && a.strikethrough == b.strikethrough
        && a.colour == b.colour
        && a.typeface == b.typeface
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
