//! The layout of a sheet: its frozen pane, its columns, its rows and the
//! drawings its parts relate.

use ambre_core::index::{Len, Pos};
use ambre_core::{Count, Doc, Px};
use quick_xml::events::BytesStart;

use crate::XlsxError;
use crate::cellref::{CellRef, Col, LAST_COL, LAST_ROW, Row};
use crate::model::{ColumnWidth, FrozenPane, Link, Sheet};
use crate::opc::{Package, PartName, RelTarget, Relationship};
use crate::read::package::{is_kind, tree};
use crate::read::sheet::SheetLink;
use crate::report::{Outcome, Report, XlsxConstruct};
use crate::xml::{self, Element, XmlError};

/// Read a frozen pane: `ySplit` counts the rows frozen at the top and
/// `xSplit` the columns frozen at the left. A count that is no whole number,
/// or that leaves no line of the grid to scroll, freezes nothing on its axis.
/// A pane that freezes nothing is dropped from the report too.
pub(super) fn read_frozen_pane(
    e: &BytesStart<'_>,
    sheet: &mut Sheet,
    report: &mut Report,
) -> Result<(), XmlError> {
    // Excel writes a split as a decimal number, often with a fraction of
    // zero: "2" and "2.0" freeze the same two lines.
    let split = |v: Option<String>| -> Option<u32> {
        let n: f64 = v?.trim().parse().ok()?;
        if n.fract() != 0.0 || n < 1.0 || n > f64::from(u32::MAX) {
            return None;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the guard above holds a whole number inside the range of a u32"
        )]
        let whole = n as u32;
        Some(whole)
    };
    let rows = split(xml::attr(e, "ySplit")?)
        .map(Len::<Row>::new)
        .filter(|rows| *rows < Len::through(LAST_ROW))
        .unwrap_or_default();
    let cols = split(xml::attr(e, "xSplit")?)
        .map(Len::<Col>::new)
        .filter(|cols| *cols < Len::through(LAST_COL))
        .unwrap_or_default();
    sheet.frozen = FrozenPane { rows, cols };
    if !sheet.frozen.is_none() {
        report.record(XlsxConstruct::FrozenPane, Outcome::Carried);
    }
    Ok(())
}

pub(super) fn read_col(
    e: &BytesStart<'_>,
    sheet: &mut Sheet,
    report: &mut Report,
) -> Result<(), XmlError> {
    let bound = |v: Option<String>| -> Option<Pos<Col>> {
        let n: u32 = v?.parse().ok()?;
        let pos = Pos::new(n.checked_sub(1)?);
        (pos <= LAST_COL).then_some(pos)
    };
    let (Some(first), Some(last)) = (bound(xml::attr(e, "min")?), bound(xml::attr(e, "max")?))
    else {
        return Ok(());
    };
    if xml::attr(e, "hidden")?.is_some_and(|h| h == "1" || h == "true") {
        report.record(XlsxConstruct::HiddenLine, Outcome::Dropped);
    }
    let custom = xml::attr(e, "customWidth")?.is_none_or(|c| c == "1" || c == "true");
    let width = xml::attr(e, "width")?.as_deref().and_then(column_width_px);
    if let Some(width) = width.filter(|_| custom && first <= last) {
        sheet.column_widths.push(ColumnWidth { first, last, width });
        report.record(XlsxConstruct::ColumnWidth, Outcome::Carried);
    }
    Ok(())
}

/// Read the notes of a sheet's comments part, and the addresses of its
/// `links`, into `out`. Report what the other related parts hold: drawings,
/// tables and pivot tables, all of which Trame drops.
pub(super) fn read_sheet_parts(
    package: &mut Package<'_>,
    sheet: &PartName,
    links: Vec<SheetLink>,
    out: &mut Sheet,
    report: &mut Report,
) -> Result<(), XlsxError> {
    let rels = package.relationships(sheet).map_err(XlsxError::Package)?;
    resolve_links(&rels, links, out, report);
    let notes = &mut out.notes;
    for rel in rels {
        let RelTarget::Part(part) = &rel.target else {
            continue;
        };
        if is_kind(&rel, "drawing") {
            if let Some(root) = tree(package, part)? {
                count_drawing(&root, report);
            }
        } else if is_kind(&rel, "comments") {
            if let Some(data) = crate::read::package::part(package, part)? {
                let read = crate::notes::read_notes(data.as_bytes())
                    .map_err(|e| crate::read::package::malformed(part, e))?;
                report.record_count(
                    XlsxConstruct::Comment,
                    Outcome::Carried,
                    Count::of(read.len()),
                );
                notes.extend(read);
            }
        } else if is_kind(&rel, "table") {
            report.record(XlsxConstruct::Table, Outcome::Dropped);
        } else if is_kind(&rel, "pivotTable") {
            report.record(XlsxConstruct::PivotTable, Outcome::Dropped);
        }
    }
    Ok(())
}

/// The address of each of `links`, from the relationship it names, into
/// `sheet`. A link to a place inside the workbook names no external target,
/// and is dropped. A link over a range lands on its top-left cell, so it is
/// approximated. The first link of a cell wins.
fn resolve_links(
    rels: &[Relationship],
    links: Vec<SheetLink>,
    sheet: &mut Sheet,
    report: &mut Report,
) {
    let mut linked: std::collections::HashSet<CellRef> =
        sheet.links.iter().map(|link| link.at).collect();
    for link in links {
        let address = link.rel.as_deref().and_then(|id| {
            rels.iter().find_map(|rel| match &rel.target {
                RelTarget::External(address)
                    if rel.id.as_str() == id && is_kind(rel, "hyperlink") =>
                {
                    Some(address.trim())
                }
                _ => None,
            })
        });
        let at = link.range.first();
        match address {
            Some(address) if !address.is_empty() && linked.insert(at) => {
                let outcome = if link.range.is_single() {
                    Outcome::Carried
                } else {
                    Outcome::Approximated
                };
                report.record(XlsxConstruct::Hyperlink, outcome);
                sheet.links.push(Link {
                    at,
                    address: address.to_owned(),
                });
            }
            _ => report.record(XlsxConstruct::Hyperlink, Outcome::Dropped),
        }
    }
    sheet.links.sort_by_key(|link| (link.at.row, link.at.col));
}

/// Count the charts, pictures and shapes a drawing part anchors.
fn count_drawing(root: &Element, report: &mut Report) {
    for anchor in root.all_children() {
        for item in anchor.all_children() {
            let construct = match item.name() {
                "graphicFrame" => Some(XlsxConstruct::Chart),
                "pic" => Some(XlsxConstruct::Picture),
                "sp" | "cxnSp" | "grpSp" => Some(XlsxConstruct::Shape),
                _ => None,
            };
            if let Some(construct) = construct {
                report.record(construct, Outcome::Dropped);
            }
        }
    }
}

/// The screen width of a column whose `width` attribute reads `attr`. The
/// format counts in widths of the digit of the default font, 7 pixels for
/// Calibri 11, with a padding (ECMA-376 part 1, 18.3.1.13).
pub(crate) fn column_width_px(attr: &str) -> Option<Px<Doc>> {
    let digits = attr
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|w| w.is_finite() && *w >= 0.0)?;
    Some(Px::new((((256.0 * digits + 18.0) / 256.0) * 7.0).trunc()))
}

/// The `width` attribute of a column `px` wide, the inverse of
/// [`column_width_px`] on whole pixels.
pub(crate) fn column_width_attr(px: Px<Doc>) -> String {
    ((px.get().max(0.0) / 7.0 * 256.0).round() / 256.0).to_string()
}

/// The screen height of a row whose `ht` attribute reads `attr`, in points,
/// at 96 dots per inch.
pub(crate) fn row_height_px(attr: &str) -> Option<Px<Doc>> {
    let points = attr
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|p| p.is_finite() && *p >= 0.0)?;
    Some(Px::new(points * 4.0 / 3.0))
}

/// The `ht` attribute of a row `px` high.
pub(crate) fn row_height_attr(px: Px<Doc>) -> String {
    (px.get().max(0.0) * 0.75).to_string()
}
