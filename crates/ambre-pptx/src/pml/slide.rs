//! The part of one slide: its shape tree, each shape, picture and connector
//! with its frame, its geometry, its fill, its line and its text.

use ambre_core::index::Pos;
use ambre_core::{Payload, PrintLength, Pt, Radians, Rgba};

use crate::PptxError;
use crate::model::{
    Cap, Connector, ConnectorEnd, DeckChart, Geometry, Item, Line, PathSegment, Picture, Placement,
    Route, Shape, Site, Slide, SlideItems, SlidePoint,
};
use crate::opc::{PackageWriter, PartBytes, PartName, RelId, RelKind, RelTarget};
use crate::pml::chart::add_chart;
use crate::pml::names::rel;
use crate::pml::text::write_text;
use crate::pml::{Media, NS_A, NS_P, NS_R, ONE_EMU, emu};
use crate::xml::Xml;

/// One slide part. A picture adds its media part and the relationship to it.
pub(super) fn slide_xml(
    slide: &Slide,
    w: &mut PackageWriter,
    source: &PartName,
    media: &mut Media,
) -> Result<Payload<PartBytes>, PptxError> {
    let mut x = Xml::part();
    x.open(
        "p:sld",
        &[("xmlns:a", NS_A), ("xmlns:r", NS_R), ("xmlns:p", NS_P)],
    );
    if slide.name.is_empty() {
        x.open("p:cSld", &[]);
    } else {
        x.open("p:cSld", &[("name", &slide.name)]);
    }
    if let Some(colour) = slide.background {
        x.open("p:bg", &[]);
        x.open("p:bgPr", &[]);
        write_solid_fill(&mut x, colour);
        x.leaf("a:effectLst", &[]);
        x.close("p:bgPr");
        x.close("p:bg");
    }
    open_tree(&mut x);
    for (index, item) in slide.items.iter().enumerate() {
        let at = Pos::<SlideItems>::from_usize(index);
        match item {
            Item::Shape(shape) => write_shape(&mut x, at, shape),
            Item::Picture(picture) => {
                let target = media.part_of(w, picture)?;
                let rid = w.relate(source, rel!("image"), RelTarget::Part(target.clone()));
                write_picture(&mut x, at, picture, &rid);
            }
            Item::Chart(chart) => {
                let rid = add_chart(w, source, &mut media.charts, &chart.chart)?;
                write_chart(&mut x, at, chart, &rid);
            }
            Item::Connector(connector) => write_connector(&mut x, at, connector, &slide.items),
        }
    }
    x.close("p:spTree");
    x.close("p:cSld");
    x.open("p:clrMapOvr", &[]);
    x.leaf("a:masterClrMapping", &[]);
    x.close("p:clrMapOvr");
    x.close("p:sld");
    x.finish()
        .map(Payload::new)
        .map_err(|e| PptxError::Xml(e.to_string()))
}

/// The id of the item at `at` of a slide, as a part spells it. The tree
/// itself is 1, so the first item is 2.
fn shape_id(at: Pos<SlideItems>) -> String {
    (at.to_usize() + 2).to_string()
}

/// Open the shape tree of a slide or a notes page, with the empty group
/// properties every tree opens on.
pub(super) fn open_tree(x: &mut Xml) {
    x.open("p:spTree", &[]);
    x.open("p:nvGrpSpPr", &[]);
    x.leaf("p:cNvPr", &[("id", "1"), ("name", "")]);
    x.leaf("p:cNvGrpSpPr", &[]);
    x.leaf("p:nvPr", &[]);
    x.close("p:nvGrpSpPr");
    x.open("p:grpSpPr", &[]);
    x.open("a:xfrm", &[]);
    for (name, a, b) in [
        ("a:off", "x", "y"),
        ("a:ext", "cx", "cy"),
        ("a:chOff", "x", "y"),
        ("a:chExt", "cx", "cy"),
    ] {
        x.leaf(name, &[(a, "0"), (b, "0")]);
    }
    x.close("a:xfrm");
    x.close("p:grpSpPr");
}

/// One shape: its outline, its paint and its text.
fn write_shape(x: &mut Xml, at: Pos<SlideItems>, shape: &Shape) {
    let text_box = shape.fill.is_none() && shape.line.is_none() && shape.text.is_some();
    x.open("p:sp", &[]);
    x.open("p:nvSpPr", &[]);
    x.leaf("p:cNvPr", &[("id", &shape_id(at)), ("name", &shape.name)]);
    if text_box {
        x.leaf("p:cNvSpPr", &[("txBox", "1")]);
    } else {
        x.leaf("p:cNvSpPr", &[]);
    }
    x.leaf("p:nvPr", &[]);
    x.close("p:nvSpPr");
    x.open("p:spPr", &[]);
    write_xfrm(x, &shape.at, Flip::None);
    write_geometry(x, &shape.geometry, &shape.at);
    match shape.fill {
        Some(colour) => write_solid_fill(x, colour),
        None => x.leaf("a:noFill", &[]),
    }
    write_line(x, shape.line.as_ref(), Ends::None);
    x.close("p:spPr");
    if let Some(text) = &shape.text {
        write_text(x, text);
    }
    x.close("p:sp");
}

/// Which way a connection shape mirrors its box, so that its line runs from
/// its start to its end.
#[derive(Clone, Copy)]
enum Flip {
    None,
    Horizontal,
    Vertical,
    Both,
}

/// The transform of an item: its box, and its rotation when it has one.
fn write_xfrm(x: &mut Xml, at: &Placement, flip: Flip) {
    write_box(x, "a:xfrm", at, flip);
}

/// The transform of an item, under `tag`: a graphic frame has its own.
fn write_box(x: &mut Xml, tag: &str, at: &Placement, flip: Flip) {
    let mut attrs: Vec<(&str, String)> = Vec::new();
    if let Some(rot) = rotation(at.rotation) {
        attrs.push(("rot", rot));
    }
    if matches!(flip, Flip::Horizontal | Flip::Both) {
        attrs.push(("flipH", "1".to_owned()));
    }
    if matches!(flip, Flip::Vertical | Flip::Both) {
        attrs.push(("flipV", "1".to_owned()));
    }
    let attrs: Vec<(&str, &str)> = attrs.iter().map(|(k, v)| (*k, v.as_str())).collect();
    x.open(tag, &attrs);
    x.leaf(
        "a:off",
        &[("x", &emu(at.origin.x)), ("y", &emu(at.origin.y))],
    );
    x.leaf(
        "a:ext",
        &[("cx", &emu(at.width.abs())), ("cy", &emu(at.height.abs()))],
    );
    x.close(tag);
}

/// The rotation attribute of an angle: 60 000ths of a degree, clockwise,
/// within one turn. `None` for an upright item or an angle that is no number.
fn rotation(angle: Radians) -> Option<String> {
    if !angle.is_finite() || angle == Radians::ZERO {
        return None;
    }
    let turn = 21_600_000.0;
    let units = (angle.to_degrees() * 60_000.0).round().rem_euclid(turn);
    // A float cast saturates, and the value lies in one turn.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the value lies in one turn"
    )]
    let units = units as i64;
    (units != 0).then(|| units.to_string())
}

/// The outline of a shape: a preset, or a custom path in the box of the
/// placement.
fn write_geometry(x: &mut Xml, geometry: &Geometry, at: &Placement) {
    let preset = |x: &mut Xml, name: &str| {
        x.open("a:prstGeom", &[("prst", name)]);
        x.leaf("a:avLst", &[]);
        x.close("a:prstGeom");
    };
    // The adjust value of a preset is a length as a share of the shorter
    // edge, in 100 000ths.
    let shorter = at.width.abs().min(at.height.abs());
    let adjusted = |x: &mut Xml, name: &str, length: PrintLength<Pt>, most: PrintLength<Pt>| {
        let share = if shorter.get() > 0.0 {
            let held = length.get().clamp(0.0, most.get().max(0.0));
            f64::from(held) / f64::from(shorter.get()) * 100_000.0
        } else {
            0.0
        };
        x.open("a:prstGeom", &[("prst", name)]);
        x.open("a:avLst", &[]);
        x.leaf(
            "a:gd",
            &[("name", "adj"), ("fmla", &format!("val {}", share.round()))],
        );
        x.close("a:avLst");
        x.close("a:prstGeom");
    };
    match geometry {
        Geometry::Rect => preset(x, "rect"),
        Geometry::Ellipse => preset(x, "ellipse"),
        Geometry::Triangle => preset(x, "triangle"),
        Geometry::Line => preset(x, "line"),
        Geometry::Diamond => preset(x, "diamond"),
        // A radius past half the shorter edge rounds no more.
        Geometry::RoundRect { radius } => {
            adjusted(x, "roundRect", *radius, shorter * 0.5);
        }
        Geometry::Parallelogram { lean } => adjusted(x, "parallelogram", *lean, at.width.abs()),
        Geometry::Hexagon { lean } => adjusted(x, "hexagon", *lean, at.width.abs() * 0.5),
        // The value of this preset is the whole height of the lid.
        Geometry::Cylinder { lid } => adjusted(x, "can", *lid * 2.0, at.height.abs() * 0.5),
        Geometry::Freeform(path) => write_custom(x, path, at),
    }
}

/// A custom geometry: the path, drawn in the box of the placement.
fn write_custom(x: &mut Xml, path: &[PathSegment], at: &Placement) {
    // A path of no width or no height still draws: a box of one unit keeps
    // the scale of its points finite.
    let w = emu(at.width.abs().max(ONE_EMU));
    let h = emu(at.height.abs().max(ONE_EMU));
    x.open("a:custGeom", &[]);
    for list in ["a:avLst", "a:gdLst", "a:ahLst", "a:cxnLst"] {
        x.leaf(list, &[]);
    }
    x.leaf("a:rect", &[("l", "0"), ("t", "0"), ("r", "r"), ("b", "b")]);
    x.open("a:pathLst", &[]);
    x.open("a:path", &[("w", &w), ("h", &h)]);
    let point = |x: &mut Xml, p: SlidePoint| {
        let px = emu(p.x - at.origin.x);
        let py = emu(p.y - at.origin.y);
        x.leaf("a:pt", &[("x", &px), ("y", &py)]);
    };
    for segment in path {
        match *segment {
            PathSegment::MoveTo(p) => {
                x.open("a:moveTo", &[]);
                point(x, p);
                x.close("a:moveTo");
            }
            PathSegment::LineTo(p) => {
                x.open("a:lnTo", &[]);
                point(x, p);
                x.close("a:lnTo");
            }
            PathSegment::QuadTo { control, end } => {
                x.open("a:quadBezTo", &[]);
                point(x, control);
                point(x, end);
                x.close("a:quadBezTo");
            }
            PathSegment::CubicTo { first, second, end } => {
                x.open("a:cubicBezTo", &[]);
                point(x, first);
                point(x, second);
                point(x, end);
                x.close("a:cubicBezTo");
            }
            PathSegment::Close => x.leaf("a:close", &[]),
        }
    }
    x.close("a:path");
    x.close("a:pathLst");
    x.close("a:custGeom");
}

/// A solid fill of `colour`, its alpha written when it is not opaque.
pub(super) fn write_solid_fill(x: &mut Xml, colour: Rgba) {
    x.open("a:solidFill", &[]);
    write_colour(x, colour);
    x.close("a:solidFill");
}

/// One colour, as six hexadecimal digits and its alpha.
fn write_colour(x: &mut Xml, colour: Rgba) {
    let [r, g, b, a] = colour.channels();
    let hex = format!("{r:02X}{g:02X}{b:02X}");
    if a == u8::MAX {
        x.leaf("a:srgbClr", &[("val", &hex)]);
    } else {
        let alpha = (u32::from(a) * 100_000 / 255).to_string();
        x.open("a:srgbClr", &[("val", &hex)]);
        x.leaf("a:alpha", &[("val", &alpha)]);
        x.close("a:srgbClr");
    }
}

/// The arrowheads a line draws, start then end.
#[derive(Clone, Copy)]
struct EndsDrawn {
    start: Cap,
    end: Cap,
}

/// The arrowheads of a line: none for a shape outline, the caps of a
/// connector otherwise.
#[derive(Clone, Copy)]
enum Ends {
    None,
    Caps(EndsDrawn),
}

/// The outline of an item, or no outline at all.
fn write_line(x: &mut Xml, line: Option<&Line>, ends: Ends) {
    let Some(line) = line else {
        x.open("a:ln", &[]);
        x.leaf("a:noFill", &[]);
        x.close("a:ln");
        return;
    };
    x.open("a:ln", &[("w", &emu(line.width.abs()))]);
    write_solid_fill(x, line.colour);
    if let Ends::Caps(caps) = ends {
        // DrawingML calls the start of a line its head.
        for (name, cap) in [("a:headEnd", caps.start), ("a:tailEnd", caps.end)] {
            if cap == Cap::Arrow {
                x.leaf(name, &[("type", "triangle")]);
            }
        }
    }
    x.close("a:ln");
}

/// One picture, stretched to its box.
fn write_picture(x: &mut Xml, at: Pos<SlideItems>, picture: &Picture, rid: &RelId) {
    x.open("p:pic", &[]);
    x.open("p:nvPicPr", &[]);
    x.leaf("p:cNvPr", &[("id", &shape_id(at)), ("name", &picture.name)]);
    x.open("p:cNvPicPr", &[]);
    x.leaf("a:picLocks", &[("noChangeAspect", "1")]);
    x.close("p:cNvPicPr");
    x.leaf("p:nvPr", &[]);
    x.close("p:nvPicPr");
    x.open("p:blipFill", &[]);
    x.leaf("a:blip", &[("r:embed", rid.as_str())]);
    x.open("a:stretch", &[]);
    x.leaf("a:fillRect", &[]);
    x.close("a:stretch");
    x.close("p:blipFill");
    x.open("p:spPr", &[]);
    write_xfrm(x, &picture.at, Flip::None);
    write_geometry(x, &Geometry::Rect, &picture.at);
    x.close("p:spPr");
    x.close("p:pic");
}

/// One chart: a graphic frame that names the chart part `rid`.
fn write_chart(x: &mut Xml, at: Pos<SlideItems>, chart: &DeckChart, rid: &RelId) {
    const CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
    x.open("p:graphicFrame", &[]);
    x.open("p:nvGraphicFramePr", &[]);
    let id = shape_id(at);
    let mut properties = vec![("id", id.as_str()), ("name", chart.name.as_str())];
    if !chart.description.as_str().is_empty() {
        properties.push(("descr", chart.description.as_str()));
    }
    x.leaf("p:cNvPr", &properties);
    x.leaf("p:cNvGraphicFramePr", &[]);
    x.leaf("p:nvPr", &[]);
    x.close("p:nvGraphicFramePr");
    write_box(x, "p:xfrm", &chart.at, Flip::None);
    x.open("a:graphic", &[]);
    x.open("a:graphicData", &[("uri", CHART)]);
    x.leaf("c:chart", &[("xmlns:c", CHART), ("r:id", rid.as_str())]);
    x.close("a:graphicData");
    x.close("a:graphic");
    x.close("p:graphicFrame");
}

/// One connector: a connection shape over the box of its two ends. The shape
/// mirrors so that its line runs from its start to its end, and it binds to
/// the shapes it holds on to.
fn write_connector(x: &mut Xml, at: Pos<SlideItems>, connector: &Connector, items: &[Item]) {
    let (a, b) = (connector.start.at, connector.end.at);
    let flip = match (b.x < a.x, b.y < a.y) {
        (false, false) => Flip::None,
        (true, false) => Flip::Horizontal,
        (false, true) => Flip::Vertical,
        (true, true) => Flip::Both,
    };
    let box_of = Placement {
        origin: SlidePoint {
            x: a.x.min(b.x),
            y: a.y.min(b.y),
        },
        width: (b.x - a.x).abs(),
        height: (b.y - a.y).abs(),
        rotation: Radians::ZERO,
    };
    let preset = match connector.route {
        Route::Straight => "straightConnector1",
        Route::Elbow => "bentConnector3",
        Route::Curved => "curvedConnector3",
    };
    x.open("p:cxnSp", &[]);
    x.open("p:nvCxnSpPr", &[]);
    x.leaf(
        "p:cNvPr",
        &[("id", &shape_id(at)), ("name", &connector.name)],
    );
    x.open("p:cNvCxnSpPr", &[]);
    write_connection(x, ConnectionEnd::Start, &connector.start, items);
    write_connection(x, ConnectionEnd::End, &connector.end, items);
    x.close("p:cNvCxnSpPr");
    x.leaf("p:nvPr", &[]);
    x.close("p:nvCxnSpPr");
    x.open("p:spPr", &[]);
    write_xfrm(x, &box_of, flip);
    x.open("a:prstGeom", &[("prst", preset)]);
    x.leaf("a:avLst", &[]);
    x.close("a:prstGeom");
    write_line(
        x,
        Some(&connector.line),
        Ends::Caps(EndsDrawn {
            start: connector.start_cap,
            end: connector.end_cap,
        }),
    );
    x.close("p:spPr");
    x.close("p:cxnSp");
}

/// Which end of a connection shape a binding names.
#[derive(Clone, Copy)]
enum ConnectionEnd {
    Start,
    End,
}

/// The binding of one end to the shape and the site it holds on to. A free
/// end writes nothing. An end is free when it names no item, an item that is
/// no shape, or a shape whose outline has no such site.
fn write_connection(x: &mut Xml, which: ConnectionEnd, end: &ConnectorEnd, items: &[Item]) {
    let Some(attachment) = end.attached else {
        return;
    };
    let Some(Item::Shape(shape)) = attachment.item.to_index().and_then(|i| items.get(i)) else {
        return;
    };
    // The site order of each preset, ECMA-376 Part 1, the preset shape
    // definitions.
    let site = match (&shape.geometry, attachment.site) {
        (Geometry::Rect | Geometry::RoundRect { .. } | Geometry::Diamond, site) => match site {
            Site::Top => 0,
            Site::Left => 1,
            Site::Bottom => 2,
            Site::Right => 3,
        },
        (Geometry::Ellipse, site) => match site {
            Site::Top => 0,
            Site::Left => 2,
            Site::Bottom => 4,
            Site::Right => 6,
        },
        (Geometry::Triangle, site) => match site {
            Site::Top => 0,
            Site::Left => 1,
            Site::Bottom => 3,
            Site::Right => 5,
        },
        (Geometry::Parallelogram { .. }, site) => match site {
            Site::Top => 0,
            Site::Right => 2,
            Site::Bottom => 4,
            Site::Left => 5,
        },
        // This preset has no site at the middle of its top nor of its
        // bottom. The end holds on to the right corner of that side.
        (Geometry::Hexagon { .. }, site) => match site {
            Site::Right => 0,
            Site::Bottom => 1,
            Site::Left => 3,
            Site::Top => 5,
        },
        // Site 0 is the front edge of the lid.
        (Geometry::Cylinder { .. }, site) => match site {
            Site::Top => 1,
            Site::Left => 2,
            Site::Bottom => 3,
            Site::Right => 4,
        },
        (Geometry::Line | Geometry::Freeform(_), _) => return,
    };
    let name = match which {
        ConnectionEnd::Start => "a:stCxn",
        ConnectionEnd::End => "a:endCxn",
    };
    x.leaf(
        name,
        &[
            ("id", &shape_id(attachment.item)),
            ("idx", &site.to_string()),
        ],
    );
}
