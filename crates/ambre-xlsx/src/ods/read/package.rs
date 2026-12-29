//! The entry of the reader: the package, its named parts and the frozen panes
//! of its settings.

use ambre_client_core::FileBytes;
use ambre_core::index::Len;
use ambre_core::{Count, Payload, Validated};

use crate::cellref::{Col, LAST_COL, LAST_ROW, Row};
use crate::chart_report::kept;
use crate::floating::{Floating, FloatingKind};
use crate::model::{FrozenPane, SheetName, Workbook};
use crate::ods::formula::excel_range;
use crate::ods::pivot::read_pilots;
use crate::ods::read::content::{ContentError, ReadContent, read_content};
use crate::ods::read::drawing::NamedKind;
use crate::ods::{Node, tree};
use crate::opc::odf::{self, OdfPackage, OdfType};
use crate::opc::{OpcError, PartName};
use crate::picture::CitedMedia;
use crate::pivot::OWN_PART;
use crate::report::{Outcome, Report, XlsxConstruct};
use crate::xml::XmlError;
use crate::{Imported, MAX_CELLS, XlsxError};

/// Read the spreadsheet `bytes` hold.
pub(crate) fn read(bytes: &Payload<FileBytes>) -> Result<Imported, XlsxError> {
    let mut package = odf::open(bytes.as_bytes(), OdfType::SPREADSHEET).map_err(|e| match e {
        OpcError::CompoundFile => XlsxError::CompoundFile,
        OpcError::OtherDocument => XlsxError::NotAWorkbook,
        e => XlsxError::Package(e),
    })?;
    let mut report = Report::default();
    let styles_root = match named_part(&mut package, "styles.xml")? {
        Some((name, data)) => Some(tree(data.as_bytes()).map_err(|e| malformed(&name, e))?),
        None => None,
    };
    let panes = match named_part(&mut package, "settings.xml")? {
        Some((name, data)) => {
            let settings = tree(data.as_bytes()).map_err(|e| malformed(&name, e))?;
            frozen_panes(&settings)
        }
        None => Vec::new(),
    };
    let scripted = package
        .part_names()
        .iter()
        .any(|n| n.as_str().starts_with("Basic/") || n.as_str().starts_with("Scripts/"));
    if scripted {
        report.record(XlsxConstruct::Macro, Outcome::Dropped);
    }
    let (name, content) = named_part(&mut package, "content.xml")?.ok_or_else(|| {
        PartName::new("content.xml").map_or(XlsxError::NotAWorkbook, XlsxError::MissingPart)
    })?;
    let sheets = read_content(content.as_bytes(), styles_root.as_ref(), &mut report).map_err(
        |e| match e {
            ContentError::Xml(e) => malformed(&name, e),
            ContentError::TooManyCells => XlsxError::TooManyCells(MAX_CELLS),
            ContentError::TooManySheets => XlsxError::TooManySheets(crate::MAX_SHEETS),
            ContentError::TooMuchText => XlsxError::TooMuchText(crate::MAX_TEXT_BYTES),
        },
    )?;
    let ReadContent {
        mut sheets,
        objects,
        pilots,
        styles,
    } = sheets;
    let mut media = CitedMedia::default();
    for (sheet, mut objects) in sheets.iter_mut().zip(objects) {
        objects.sort_by_key(|object| object.stacked);
        for object in objects {
            let kind = match object.kind {
                NamedKind::Chart(part) => read_chart(&mut package, &part, &mut report)?,
                NamedKind::Picture(part, turn) => {
                    let outcome = match turn {
                        Some(_) => Outcome::Carried,
                        None => Outcome::Approximated,
                    };
                    report.record(XlsxConstruct::Picture, outcome);
                    Some(FloatingKind::Picture(
                        media.slot(part, turn.unwrap_or_default()),
                    ))
                }
            };
            let anchor = sheet.settled(object.anchor);
            sheet.floating.extend(kind.map(|kind| Floating {
                anchor,
                description: object.description,
                kind,
            }));
        }
    }
    if sheets.is_empty() {
        return Err(XlsxError::NoSheet);
    }
    let unfollowed = read_pilots(&pilots, &mut sheets);
    let own = named_part(&mut package, OWN_PART)?;
    let own_bytes = own.as_ref().map(|(_, bytes)| bytes.as_bytes());
    crate::pivot::take_own(own_bytes, &mut sheets, unfollowed, &mut report).map_err(|e| {
        own.as_ref()
            .map_or(XlsxError::NotAWorkbook, |(name, _)| malformed(name, e))
    })?;
    for sheet in &mut sheets {
        if let Some((_, pane)) = panes.iter().find(|(name, _)| *name == sheet.name) {
            sheet.frozen = *pane;
            report.record(XlsxConstruct::FrozenPane, Outcome::Carried);
        }
    }
    report.record_count(
        XlsxConstruct::Sheet,
        Outcome::Carried,
        Count::of(sheets.len()),
    );
    report.record_count(
        XlsxConstruct::Cell,
        Outcome::Carried,
        Count::of(sheets.iter().map(|s| s.cells.len()).sum()),
    );
    report.record_count(
        XlsxConstruct::Style,
        Outcome::Carried,
        Count::of(styles.len().saturating_sub(1)),
    );
    Ok(Imported {
        workbook: Workbook {
            sheets,
            styles,
            media: media.read(|name| package.part(name)),
        },
        report,
    })
}

/// The chart of the document `part`, its ranges in the spelling of Excel, which the
/// whole model takes. One broken chart costs itself, and never the workbook.
fn read_chart(
    package: &mut OdfPackage<'_>,
    part: &PartName,
    report: &mut Report,
) -> Result<Option<FloatingKind>, XlsxError> {
    let reading = package
        .part(part)
        .map_err(XlsxError::Package)?
        .and_then(|bytes| ambre_chart_codec::odf::read(&bytes).ok());
    let Some(mut chart) = kept(reading, report) else {
        return Ok(None);
    };
    for series in &mut chart.series {
        for cells in [&mut series.name, &mut series.across, &mut series.values] {
            let cited = cells.range.take();
            cells.range = cited
                .and_then(|cited| excel_range(cited.as_str()))
                .map(Validated::new);
        }
    }
    Ok(Some(FloatingKind::Chart(chart)))
}

fn malformed(part: &PartName, e: XmlError) -> XlsxError {
    XlsxError::Malformed(part.clone(), e)
}

/// The part `name` and its bytes, or `None` when the package lacks it.
fn named_part(
    package: &mut OdfPackage<'_>,
    name: &str,
) -> Result<Option<(PartName, Payload<crate::opc::PartBytes>)>, XlsxError> {
    let Some(part) = PartName::new(name) else {
        return Ok(None);
    };
    Ok(package
        .part(&part)
        .map_err(XlsxError::Package)?
        .map(|data| (part, data)))
}

/// The frozen pane of each table the view settings name, by table name.
/// A split mode of 2 freezes its axis at the split position: the horizontal
/// split counts columns, the vertical split rows. A pane that freezes
/// nothing is left out.
fn frozen_panes(settings: &Node) -> Vec<(Validated<SheetName>, FrozenPane)> {
    let mut panes = Vec::new();
    for node in settings.walk() {
        if node.name() != "config-item-map-named" || node.attr("name") != Some("Tables") {
            continue;
        }
        for table in node.children() {
            let Some(name) = table
                .attr("name")
                .and_then(|n| Validated::<SheetName>::parse(n.to_owned()).ok())
            else {
                continue;
            };
            let item = |key: &str| {
                table
                    .children()
                    .iter()
                    .find(|item| item.attr("name") == Some(key))
                    .and_then(|item| item.text().trim().parse::<u32>().ok())
            };
            // A split position counts whole lines only in mode 2, the frozen
            // mode. Mode 1 is a split at a pixel offset, which Trame drops.
            let frozen = |mode: &str, position: &str| {
                (item(mode) == Some(2))
                    .then(|| item(position))
                    .flatten()
                    .unwrap_or(0)
            };
            let pane = FrozenPane {
                rows: Len::<Row>::new(frozen("VerticalSplitMode", "VerticalSplitPosition"))
                    .min(Len::through(LAST_ROW).saturating_sub(Len::ONE)),
                cols: Len::<Col>::new(frozen("HorizontalSplitMode", "HorizontalSplitPosition"))
                    .min(Len::through(LAST_COL).saturating_sub(Len::ONE)),
            };
            if !pane.is_none() {
                panes.push((name, pane));
            }
        }
    }
    panes
}
