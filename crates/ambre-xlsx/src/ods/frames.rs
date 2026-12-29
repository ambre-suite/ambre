//! The frames of the charts and the pictures of a sheet, and the document of
//! each chart.

use std::borrow::Cow;
use std::collections::BTreeMap;

use ambre_chart::FileChart;
use ambre_chart_codec::odf;
use ambre_core::{Doc, Orientation, Payload, Point, Px, Size, Validated};

use super::formula::cited_range;
use super::turn;
use super::write::part;
use super::{escaped, length_pt};
use crate::XlsxError;
use crate::cellref::CellRef;
use crate::chart_report::name_losses;
use crate::floating::{Anchor, Corner, Floating, FloatingKind, Tie, WrittenParts};
use crate::model::{Cell, Content, Sheet, StyleId, Value};
use crate::opc::odf::{OdfType, OdfWriter};
use crate::report::{Outcome, Report, XlsxConstruct};

/// The frames of one sheet: those that hold to a cell, by that cell, and
/// those of the sheet itself.
#[derive(Default)]
pub(super) struct Frames {
    by_cell: BTreeMap<CellRef, String>,
    of_sheet: String,
}

impl Frames {
    /// The frames of `sheet`, each chart document added to `package`. The files
    /// of the pictures are there already.
    pub(super) fn of(
        sheet: &Sheet,
        package: &mut OdfWriter,
        parts: &mut WrittenParts,
        report: &mut Report,
    ) -> Result<Self, XlsxError> {
        let mut frames = Self::default();
        for (order, object) in sheet.floating.iter().enumerate() {
            let size = sheet.size_of(&object.anchor);
            let (inner, construct, turn) = match &object.kind {
                FloatingKind::Chart(chart) => {
                    parts.charts = parts.charts.incremented();
                    let folder = format!("Object {}", parts.charts.get());
                    add_chart(package, chart, &folder, size, report)?;
                    let inner = format!(
                        "<draw:object xlink:href=\"./{folder}\" xlink:type=\"simple\" \
                         xlink:show=\"embed\" xlink:actuate=\"onLoad\"/>"
                    );
                    (inner, XlsxConstruct::Chart, Orientation::Upright)
                }
                FloatingKind::Picture(slot) => {
                    let Some((name, turn)) = parts.media.part(*slot) else {
                        report.record(XlsxConstruct::Picture, Outcome::Dropped);
                        continue;
                    };
                    let inner = format!(
                        "<draw:image xlink:href=\"{}\" xlink:type=\"simple\" \
                         xlink:show=\"embed\" xlink:actuate=\"onLoad\"/>",
                        name.as_str()
                    );
                    (inner, XlsxConstruct::Picture, *turn)
                }
            };
            let (cell, mut place) = place_of(sheet, object);
            let (stands, mut whole) = turn::placed(place.at, size, turn);
            // LibreOffice flattens a turned frame that names its end.
            if turn != Orientation::Upright && place.end.take().is_some() {
                whole = Outcome::Approximated;
            }
            let frame = frame(object, &inner, order, &place, &stands);
            match cell {
                Some(cell) => frames.by_cell.entry(cell).or_default().push_str(&frame),
                None => frames.of_sheet.push_str(&frame),
            }
            report.record(construct, whole);
        }
        if !frames.of_sheet.is_empty() {
            frames.of_sheet = format!("<table:shapes>{}</table:shapes>", frames.of_sheet);
        }
        Ok(frames)
    }

    pub(super) fn of_sheet(&self) -> &str {
        &self.of_sheet
    }

    /// The frames of the cell `at`.
    pub(super) fn at(&self, at: CellRef) -> Option<&str> {
        self.by_cell.get(&at).map(String::as_str)
    }

    pub(super) fn cells(&self) -> impl Iterator<Item = CellRef> {
        self.by_cell.keys().copied()
    }

    /// `cells` with an empty cell where a frame holds to one the sheet lacks.
    pub(super) fn with_cells<'c>(&self, cells: &'c [Cell]) -> Cow<'c, [Cell]> {
        let lacks = |at: &CellRef| cells.binary_search_by_key(at, |cell| cell.at).is_err();
        let missing: Vec<CellRef> = self.cells().filter(lacks).collect();
        if missing.is_empty() {
            return Cow::Borrowed(cells);
        }
        let mut all = cells.to_vec();
        all.extend(missing.into_iter().map(|at| Cell {
            at,
            content: Content::Value(Value::Empty),
            style: StyleId::DEFAULT,
        }));
        all.sort_by_key(|cell| cell.at);
        Cow::Owned(all)
    }
}

/// Add the document of `chart` to `package`, under `folder`.
fn add_chart(
    package: &mut OdfWriter,
    chart: &FileChart,
    folder: &str,
    size: Size<Px<Doc>>,
    report: &mut Report,
) -> Result<(), XlsxError> {
    let written = odf::write(&cited(chart), size);
    name_losses(&written.losses, report);
    package.part(
        part(&format!("{folder}/content.xml"))?,
        OdfType::XML,
        written.part,
    );
    package.part(
        part(&format!("{folder}/styles.xml"))?,
        OdfType::XML,
        Payload::new(STYLES.as_bytes().to_vec()),
    );
    package.object(part(folder)?, OdfType::CHART);
    Ok(())
}

/// The styles part of a chart document. LibreOffice opens none without it.
const STYLES: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
    <office:document-styles \
    xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
    office:version=\"1.3\"><office:styles/></office:document-styles>";

/// `chart` with its ranges as OpenDocument spells them. A range it cannot
/// spell goes, and the chart keeps the values it had.
fn cited(chart: &FileChart) -> FileChart {
    let mut chart = chart.clone();
    for series in &mut chart.series {
        for cells in [&mut series.name, &mut series.across, &mut series.values] {
            let excel = cells.range.take();
            cells.range = excel
                .and_then(|excel| cited_range(excel.as_str()))
                .map(Validated::new);
        }
    }
    chart
}

/// The attributes that place a frame.
struct Place {
    at: Point<Px<Doc>>,
    /// The corner of its end, for a frame that resizes with its cells.
    end: Option<(String, Point<Px<Doc>>)>,
}

/// Where the frame of `object` stands: the cell it holds to, and its place
/// there. An object that holds to no cell stands on the sheet.
fn place_of(sheet: &Sheet, object: &Floating) -> (Option<CellRef>, Place) {
    let alone = |from: Corner| Place {
        at: from.inset,
        end: None,
    };
    match object.anchor {
        Anchor::Corner { from, .. } => (Some(from.cell), alone(from)),
        Anchor::Between { from, to, tie } => match tie {
            Tie::Moves => (Some(from.cell), alone(from)),
            Tie::MovesAndSizes => {
                let name = sheet.name.as_str().replace('\'', "''");
                let end = (format!("'{name}'.{}", to.cell), to.inset);
                let end = Some(end);
                (Some(from.cell), Place { end, ..alone(from) })
            }
            Tie::Stays => {
                let at = sheet.place_of(from);
                (None, Place { at, end: None })
            }
        },
        Anchor::Page { at, .. } => (None, Place { at, end: None }),
    }
}

/// The frame around `inner`, a chart or a picture. It declares its own
/// namespaces, so a workbook with no object keeps its bytes.
fn frame(object: &Floating, inner: &str, order: usize, place: &Place, stands: &str) -> String {
    let end = place.end.as_ref().map(|(cell, inset)| {
        format!(
            " table:end-cell-address=\"{}\" table:end-x=\"{}\" table:end-y=\"{}\"",
            escaped(cell),
            length_pt(inset.x),
            length_pt(inset.y)
        )
    });
    let description = if object.description.is_empty() {
        String::new()
    } else {
        format!("<svg:desc>{}</svg:desc>", escaped(&object.description))
    };
    format!(
        "<draw:frame xmlns:draw=\"urn:oasis:names:tc:opendocument:xmlns:drawing:1.0\" \
         xmlns:xlink=\"http://www.w3.org/1999/xlink\" draw:z-index=\"{order}\" \
         {stands}{}>\
         {inner}{description}</draw:frame>",
        end.unwrap_or_default(),
    )
}
