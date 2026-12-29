//! The charts and the pictures of a drawing, read into the model.

use std::collections::HashSet;

use ambre_chart_codec::drawingml;
use ambre_core::index::Pos;
use ambre_core::{Doc, Orientation, Point, Px, Size};
use ambre_opc::dom::{self, Element, Ns};

use super::length::length_of;
use super::turn;
use crate::XlsxError;
use crate::cellref::CellRef;
use crate::chart_report::kept;
use crate::floating::{Anchor, Corner, Floating, FloatingKind, Tie};
use crate::opc::{Package, PartName, RelTarget, Relationship};
use crate::picture::CitedMedia;
use crate::read::{is_kind, malformed, part};
use crate::report::{Outcome, Report, XlsxConstruct};
use crate::styles::Palette;
use crate::xml::XmlError;

/// Read the charts and the pictures of the drawing `name` into `out`, the one
/// at the back first. A picture cites its file in `media`, which is read
/// later. The shapes are reported, and dropped.
pub(crate) fn read(
    package: &mut Package<'_>,
    name: &PartName,
    palette: &Palette,
    media: &mut CitedMedia,
    out: &mut Vec<Floating>,
    report: &mut Report,
) -> Result<(), XlsxError> {
    let Some(root) = element(package, name)? else {
        return Ok(());
    };
    let rels = package.relationships(name).map_err(XlsxError::Package)?;
    let mut reader = Reader {
        package,
        rels,
        palette,
        media,
        met: HashSet::new(),
        report,
    };
    for anchor in root.elements() {
        for item in anchor.elements().flat_map(chosen) {
            reader.item(anchor, item, out)?;
        }
    }
    Ok(())
}

/// The tree of the part `name`, or `None` when the package lacks it.
fn element(package: &mut Package<'_>, name: &PartName) -> Result<Option<Element>, XlsxError> {
    part(package, name)?
        .map(|bytes| dom::parse(&bytes).map_err(|error| unread(name, error)))
        .transpose()
}

fn unread(name: &PartName, error: dom::XmlError) -> XlsxError {
    let reason = match error {
        dom::XmlError::Malformed => "the part is not well formed",
        dom::XmlError::DocumentType => "the part declares a document type",
        dom::XmlError::TooDeep => "the part nests too deep",
        dom::XmlError::TooLarge => "the part holds too many elements",
    };
    malformed(name, XmlError::new(reason))
}

/// What `item` stands for. A program that adds a thing the format lacks wraps
/// it with a fallback for the older ones, and the new form names it better.
fn chosen(item: &Element) -> Vec<&Element> {
    if !item.is(Ns::Mc, "AlternateContent") {
        return vec![item];
    }
    let form = item
        .child(Ns::Mc, "Choice")
        .or_else(|| item.child(Ns::Mc, "Fallback"));
    form.map_or_else(Vec::new, |form| form.elements().collect())
}

/// A read of one drawing.
struct Reader<'r, 'p, 'b> {
    package: &'r mut Package<'b>,
    rels: Vec<Relationship>,
    palette: &'p Palette,
    media: &'r mut CitedMedia,
    /// The chart parts read so far. A part cited twice is read once, so that
    /// a small drawing cannot ask for one large part many times.
    met: HashSet<PartName>,
    report: &'r mut Report,
}

impl Reader<'_, '_, '_> {
    fn item(
        &mut self,
        anchor: &Element,
        item: &Element,
        out: &mut Vec<Floating>,
    ) -> Result<(), XlsxError> {
        match item.name() {
            "graphicFrame" => {
                if let Some(floating) = self.chart(anchor, item)? {
                    out.push(floating);
                }
            }
            "pic" => match self.picture(anchor, item) {
                Some(floating) => out.push(floating),
                None => self.report.record(XlsxConstruct::Picture, Outcome::Dropped),
            },
            "sp" | "cxnSp" | "grpSp" => {
                self.report.record(XlsxConstruct::Shape, Outcome::Dropped);
            }
            _ => {}
        }
        Ok(())
    }

    /// The picture `item` shows. `None` for one whose file is outside of the
    /// workbook. A crop is not read, nor a turn other than by quarters: the
    /// picture shows whole and upright, and the report says so.
    fn picture(&mut self, anchor: &Element, item: &Element) -> Option<Floating> {
        let fill = item.child(Ns::Xdr, "blipFill")?;
        let id = fill.child(Ns::A, "blip")?.attr_in(Ns::R, "embed")?;
        let rel = self.rels.iter().find(|rel| rel.id.as_str() == id)?;
        let RelTarget::Part(part) = &rel.target else {
            return None;
        };
        let mut anchor = anchor_of(anchor)?;
        let cropped = fill.child(Ns::A, "srcRect").is_some_and(|crop| {
            let mut sides = ["l", "t", "r", "b"].iter();
            sides.any(|side| crop.attr(side).is_some_and(|by| by != "0"))
        });
        let form = item
            .child(Ns::Xdr, "spPr")
            .and_then(|properties| properties.child(Ns::A, "xfrm"));
        let turn = form.map_or(Some(Orientation::Upright), turn::of);
        // Two corners that only move the picture say its size through the lines
        // of the program that wrote them. The form says it outright.
        if let Anchor::Between {
            from,
            tie: Tie::Moves,
            ..
        } = anchor
            && let Some(size) = form.and_then(|form| size_of(form.child(Ns::A, "ext")?))
        {
            let size = turn.unwrap_or_default().turned(size);
            anchor = Anchor::Corner { from, size };
        }
        let outcome = if cropped || turn.is_none() {
            Outcome::Approximated
        } else {
            Outcome::Carried
        };
        self.report.record(XlsxConstruct::Picture, outcome);
        Some(Floating {
            anchor,
            description: description_of(item, "nvPicPr"),
            kind: FloatingKind::Picture(self.media.slot(part.clone(), turn.unwrap_or_default())),
        })
    }

    /// The chart `frame` shows. `None` is a chart that does not come in, and
    /// the report names it.
    fn chart(&mut self, anchor: &Element, frame: &Element) -> Result<Option<Floating>, XlsxError> {
        let cited = frame
            .path(Ns::A, &["graphic", "graphicData"])
            .and_then(|data| data.elements().next())
            .and_then(|chart| chart.attr_in(Ns::R, "id"))
            .and_then(|id| self.rels.iter().find(|rel| rel.id.as_str() == id));
        let (Some(rel), Some(anchor)) = (cited, anchor_of(anchor)) else {
            self.report.record(XlsxConstruct::Chart, Outcome::Dropped);
            return Ok(None);
        };
        // The kinds of Excel 2016 and later live in a part of another type.
        if is_kind(rel, "chartEx") {
            let later = XlsxConstruct::ForeignChart(ambre_chart::ForeignKind::Later);
            self.report.record(later, Outcome::Dropped);
            return Ok(None);
        }
        let name = match &rel.target {
            RelTarget::Part(name) if is_kind(rel, "chart") && !self.met.contains(name) => {
                name.clone()
            }
            _ => {
                self.report.record(XlsxConstruct::Chart, Outcome::Dropped);
                return Ok(None);
            }
        };
        self.met.insert(name.clone());
        let theme = |colour| self.palette.of_chart(colour);
        // One broken chart costs itself, and never the workbook.
        let reading =
            part(self.package, &name)?.and_then(|bytes| drawingml::read(&bytes, &theme).ok());
        let Some(chart) = kept(reading, self.report) else {
            return Ok(None);
        };
        Ok(Some(Floating {
            anchor,
            description: description_of(frame, "nvGraphicFramePr"),
            kind: FloatingKind::Chart(chart),
        }))
    }
}

/// What a reader hears in place of `object`, whose properties are in `under`.
fn description_of(object: &Element, under: &str) -> String {
    let properties = object.path(Ns::Xdr, &[under, "cNvPr"]);
    let text = properties.and_then(|properties| properties.attr("descr"));
    text.unwrap_or_default().to_owned()
}

/// How the object of `anchor` holds to its cells.
fn anchor_of(anchor: &Element) -> Option<Anchor> {
    let corner = |name| anchor.child(Ns::Xdr, name).and_then(corner_of);
    let size = || size_of(anchor.child(Ns::Xdr, "ext")?);
    match anchor.name() {
        "twoCellAnchor" => Some(Anchor::Between {
            from: corner("from")?,
            to: corner("to")?,
            tie: match anchor.attr("editAs") {
                Some("oneCell") => Tie::Moves,
                Some("absolute") => Tie::Stays,
                _ => Tie::MovesAndSizes,
            },
        }),
        "oneCellAnchor" => Some(Anchor::Corner {
            from: corner("from")?,
            size: size()?,
        }),
        "absoluteAnchor" => {
            let at = anchor.child(Ns::Xdr, "pos")?;
            Some(Anchor::Page {
                at: Point::new(length(at, "x")?, length(at, "y")?),
                size: size()?,
            })
        }
        _ => None,
    }
}

fn length(of: &Element, name: &str) -> Option<Px<Doc>> {
    of.attr(name).and_then(length_of)
}

/// A size that shows: a file may write none, or a negative one.
fn size_of(of: &Element) -> Option<Size<Px<Doc>>> {
    let (width, height) = (length(of, "cx")?, length(of, "cy")?);
    (width.get() > 0.0 && height.get() > 0.0).then(|| Size::new(width, height))
}

fn corner_of(of: &Element) -> Option<Corner> {
    let text = |name| of.child(Ns::Xdr, name).map(Element::text);
    let line = |name| text(name)?.trim().parse::<u32>().ok();
    let inset = |name| text(name).as_deref().and_then(length_of);
    let zero = Px::new(0.0);
    Some(Corner {
        cell: CellRef::new(Pos::new(line("row")?), Pos::new(line("col")?))?,
        inset: Point::new(
            inset("colOff").unwrap_or(zero),
            inset("rowOff").unwrap_or(zero),
        ),
    })
}
