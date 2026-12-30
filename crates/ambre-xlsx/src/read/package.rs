//! The entry of the reader: the package, its workbook part, the parts it
//! relates and the styles it dedupes.

use std::collections::BTreeMap;

use ambre_client_core::FileBytes;
use ambre_core::index::Pos;
use ambre_core::{Cells, Count, FracDay, Octets, Payload, TimeSpan, Validated};

use crate::model::{Cell, CellStyle, Sheet, SheetName, StyleId, Visibility, Workbook};
use crate::opc::{self, Package, PartBytes, PartName, RelKind, RelTarget, Relationship};
use crate::picture::CitedMedia;
use crate::read::layout::read_sheet_parts;
use crate::read::sheet::{DateSystem, Room, SheetContext, SheetError, read_sheet};
use crate::read::strings::read_shared_strings;
use crate::report::{Occurrences, Outcome, Report, XlsxConstruct};
use crate::styles::{self, Palette, Theme};
use crate::xml::{self, Element, XmlError};
use crate::{Imported, MAX_CELLS, MAX_SHEETS, MAX_TEXT_BYTES, XlsxError};

/// The first bytes of an OLE compound file: a legacy `.xls`, or an Excel
/// file under a password.
const COMPOUND_FILE: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

/// The days between the two date systems' epochs: a 1904 serial plus this
/// count is the same day's 1900 serial.
pub(super) const DAYS_1904_TO_1900: TimeSpan<FracDay> = TimeSpan::new(1462.0);

/// Read the workbook `bytes` hold.
pub(crate) fn read(bytes: &Payload<FileBytes>) -> Result<Imported, XlsxError> {
    if bytes.as_bytes().starts_with(&COMPOUND_FILE) {
        return Err(XlsxError::CompoundFile);
    }
    let mut package = Package::open(bytes.as_bytes()).map_err(XlsxError::Package)?;
    let main = package
        .related(&opc::root(), RelKind::OFFICE_DOCUMENT)
        .map_err(XlsxError::Package)?
        .ok_or(XlsxError::NotAWorkbook)?;
    let root = tree(&mut package, &main)?.ok_or(XlsxError::NotAWorkbook)?;
    if root.name() != "workbook" {
        return Err(XlsxError::NotAWorkbook);
    }
    let rels = package.relationships(&main).map_err(XlsxError::Package)?;
    let mut report = Report::default();

    let theme = match related(&rels, "theme") {
        Some(name) => tree(&mut package, &name)?
            .map(|t| Theme::read(&t))
            .unwrap_or_default(),
        None => Theme::default(),
    };
    let styles_root = match related(&rels, "styles") {
        Some(name) => tree(&mut package, &name)?,
        None => None,
    };
    let palette = Palette::new(theme, styles_root.as_ref());
    let read_styles = styles::read(styles_root.as_ref(), &palette, &mut report);
    let (by_xf, dxfs) = (read_styles.by_xf, read_styles.dxfs);
    let (styles, xf_to_style) = dedupe_styles(by_xf);

    let strings = match related(&rels, "sharedStrings") {
        Some(name) => match part(&mut package, &name)? {
            Some(data) => read_shared_strings(data.as_bytes(), &mut report)
                .map_err(|e| malformed(&name, e))?,
            None => Vec::new(),
        },
        None => Vec::new(),
    };

    read_workbook_extras(&root, &rels, &mut report);
    let on_1904 = root
        .child("workbookPr")
        .and_then(|p| p.attr("date1904"))
        .is_some_and(|v| v == "1" || v == "true");
    let dates = if on_1904 {
        DateSystem::From1904
    } else {
        DateSystem::From1900
    };

    let context = SheetContext {
        strings: &strings,
        xf_to_style: &xf_to_style,
        styles: &styles,
        dates,
        dxfs: &dxfs,
        palette: &palette,
    };
    let mut media = CitedMedia::default();
    let mut sheets = Vec::new();
    let mut unfollowed: Count<Occurrences> = Count::ZERO;
    let mut cells_read: Count<Cells> = Count::ZERO;
    let mut text_read: Count<Octets> = Count::ZERO;
    let listed = root
        .child("sheets")
        .map(|s| s.children("sheet").collect::<Vec<_>>())
        .unwrap_or_default();
    // A sheet is listed in a few bytes: the count is refused before any
    // sheet is read (`P51`).
    if Count::<crate::WorkbookSheets>::of(listed.len()) > MAX_SHEETS {
        return Err(XlsxError::TooManySheets(MAX_SHEETS));
    }
    // Each relationship by its id, the first of an id kept, so a long list
    // of sheets costs no scan of the relationships per sheet.
    let mut by_id: BTreeMap<&str, &Relationship> = BTreeMap::new();
    for rel in &rels {
        by_id.entry(rel.id.as_str()).or_insert(rel);
    }
    for (n, entry) in listed.into_iter().enumerate() {
        let Some(rel) = entry.attr("id").and_then(|id| by_id.get(id).copied()) else {
            continue;
        };
        let RelTarget::Part(sheet_part) = &rel.target else {
            continue;
        };
        if is_kind(rel, "chartsheet") {
            report.record(XlsxConstruct::Chartsheet, Outcome::Dropped);
            continue;
        }
        if !is_kind(rel, "worksheet") {
            report.record(XlsxConstruct::Macro, Outcome::Dropped);
            continue;
        }
        let name = entry
            .attr("name")
            .and_then(|n| Validated::<SheetName>::parse(n.to_owned()).ok())
            .or_else(|| Validated::<SheetName>::parse(format!("Sheet{}", n + 1)).ok())
            .ok_or(XlsxError::NotAWorkbook)?;
        let Some(data) = part(&mut package, sheet_part)? else {
            return Err(XlsxError::MissingPart(sheet_part.clone()));
        };
        let mut sheet = Sheet::named(name);
        sheet.visibility = match entry.attr("state") {
            Some("hidden") => {
                report.record(XlsxConstruct::HiddenSheet, Outcome::Carried);
                Visibility::Hidden
            }
            Some("veryHidden") => {
                report.record(XlsxConstruct::VeryHiddenSheet, Outcome::Approximated);
                Visibility::Hidden
            }
            _ => Visibility::Visible,
        };
        let room = Room {
            cells: MAX_CELLS.minus(cells_read),
            text: MAX_TEXT_BYTES.minus(text_read),
        };
        let links =
            read_sheet(data.as_bytes(), &context, room, &mut sheet, &mut report).map_err(|e| {
                match e {
                    SheetError::Xml(e) => malformed(sheet_part, e),
                    SheetError::TooManyCells => XlsxError::TooManyCells(MAX_CELLS),
                    SheetError::TooMuchText => XlsxError::TooMuchText(MAX_TEXT_BYTES),
                }
            })?;
        cells_read = cells_read.plus(Count::of(sheet.cells.len()));
        text_read = text_read.plus(sheet.cells.iter().map(Cell::text_bytes).sum());
        unfollowed = unfollowed.plus(read_sheet_parts(
            &mut package,
            sheet_part,
            links,
            &palette,
            &mut media,
            &mut sheet,
            &mut report,
        )?);
        text_read = text_read.plus(
            sheet
                .notes
                .iter()
                .map(|note| Count::of(note.author.len() + note.text.len()))
                .sum(),
        );
        text_read = text_read.plus(
            sheet
                .links
                .iter()
                .map(|link| Count::of(link.address.len()))
                .sum(),
        );
        if text_read > MAX_TEXT_BYTES {
            return Err(XlsxError::TooMuchText(MAX_TEXT_BYTES));
        }
        sheets.push(sheet);
    }
    if sheets.is_empty() {
        return Err(XlsxError::NoSheet);
    }
    let own = match related(&rels, crate::pivot::OWN_KIND) {
        Some(name) => part(&mut package, &name)?.map(|bytes| (name, bytes)),
        None => None,
    };
    let own_bytes = own.as_ref().map(|(_, bytes)| bytes.as_bytes());
    crate::pivot::take_own(own_bytes, &mut sheets, unfollowed, &mut report).map_err(|e| {
        own.as_ref()
            .map_or(XlsxError::NotAWorkbook, |(name, _)| malformed(name, e))
    })?;
    if dates == DateSystem::From1904 {
        report.record(XlsxConstruct::DateSystem, Outcome::Approximated);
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

pub(crate) fn malformed(part: &PartName, e: XmlError) -> XlsxError {
    XlsxError::Malformed(part.clone(), e)
}

/// The bytes of the part `name`, or `None` when the package lacks it.
pub(crate) fn part(
    package: &mut Package<'_>,
    name: &PartName,
) -> Result<Option<ambre_core::Payload<PartBytes>>, XlsxError> {
    package.part(name).map_err(XlsxError::Package)
}

/// The tree of the part `name`, or `None` when the package lacks it.
pub(crate) fn tree(
    package: &mut Package<'_>,
    name: &PartName,
) -> Result<Option<Element>, XlsxError> {
    part(package, name)?
        .map(|data| xml::parse_tree(data.as_bytes()).map_err(|e| malformed(name, e)))
        .transpose()
}

pub(crate) fn is_kind(rel: &Relationship, last_segment: &str) -> bool {
    rel.kind.as_str().rsplit('/').next() == Some(last_segment)
}

/// The part the first relationship of type `last_segment` points to.
fn related(rels: &[Relationship], last_segment: &str) -> Option<PartName> {
    rels.iter().find_map(|r| match &r.target {
        RelTarget::Part(name) if is_kind(r, last_segment) => Some(name.clone()),
        _ => None,
    })
}

/// The distinct styles of `by_xf`, the default first, and the style each
/// cell format index names.
///
/// A style finds its twin by its postcard bytes in a map, not by a scan of
/// the styles before it. So a part of many distinct formats costs no
/// quadratic walk (`W305`). Two styles equal under `PartialEq` write the
/// same bytes, save a zero and a negative zero, which stay two styles.
pub(super) fn dedupe_styles(by_xf: Vec<CellStyle>) -> (Vec<CellStyle>, Vec<StyleId>) {
    let mut styles: Vec<CellStyle> = Vec::with_capacity(by_xf.len());
    let mut seen: std::collections::HashMap<Vec<u8>, usize> = std::collections::HashMap::new();
    let ids = by_xf
        .into_iter()
        .map(|style| {
            let key = postcard::to_allocvec(&style).ok();
            let held = key.as_ref().and_then(|key| seen.get(key).copied());
            let at = held.unwrap_or_else(|| {
                styles.push(style);
                let at = styles.len() - 1;
                if let Some(key) = key {
                    seen.insert(key, at);
                }
                at
            });
            StyleId::at(Pos::from_usize(at))
        })
        .collect();
    if styles.is_empty() {
        styles.push(CellStyle::default());
    }
    (styles, ids)
}

/// Report what the workbook part holds and Trame drops.
fn read_workbook_extras(root: &Element, rels: &[Relationship], report: &mut Report) {
    let names = root
        .child("definedNames")
        .map(|d| {
            d.children("definedName")
                .filter(|n| {
                    !n.attr("name")
                        .is_some_and(|name| name.starts_with("_xlnm."))
                })
                .count()
        })
        .unwrap_or(0);
    report.record_count(
        XlsxConstruct::DefinedName,
        Outcome::Dropped,
        Count::of(names),
    );
    let locked = root.child("workbookProtection").is_some_and(|p| {
        [
            "lockStructure",
            "lockWindows",
            "workbookPassword",
            "workbookHashValue",
        ]
        .iter()
        .any(|a| p.attr(a).is_some_and(|v| v != "0" && v != "false"))
    });
    if locked {
        report.record(XlsxConstruct::Protection, Outcome::Dropped);
    }
    for rel in rels {
        if is_kind(rel, "vbaProject") {
            report.record(XlsxConstruct::Macro, Outcome::Dropped);
        } else if is_kind(rel, "externalLink") {
            report.record(XlsxConstruct::ExternalLink, Outcome::Dropped);
        }
    }
}
