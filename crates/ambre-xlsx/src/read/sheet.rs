//! The walk of one worksheet part: its rows, its cells, their values and their
//! formulas, under the bounds of the workbook.

use std::collections::BTreeMap;

use ambre_core::index::{Delta, Pos};
use ambre_core::{Cells, Count, Instant, Octets, SheetDateTime};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::cellref::{CellRange, CellRef, Col, LAST_COL, LAST_ROW, Row};
use crate::conditional::Highlight;
use crate::formula::{self, Formula};
use crate::model::{Cell, CellStyle, Content, ErrorValue, RowHeight, Sheet, StyleId, Value};
use crate::read::conditional::PendingCondition;
use crate::read::layout::{read_col, read_frozen_pane};
use crate::read::package::DAYS_1904_TO_1900;
use crate::read::row_height_px;
use crate::read::strings::TextState;
use crate::read::validation::{PendingValidation, RuleText};
use crate::report::{Outcome, Report, XlsxConstruct};
use crate::styles::{self};
use crate::xml::{self, XmlError};

/// What every sheet of one workbook reads against.
pub(super) struct SheetContext<'a> {
    pub(super) strings: &'a [String],
    pub(super) xf_to_style: &'a [StyleId],
    pub(super) styles: &'a [CellStyle],
    pub(super) dates: DateSystem,
    /// The styles of the conditional formats, by `dxfId`, each with how
    /// faithfully it read.
    pub(super) dxfs: &'a [(Highlight, Outcome)],
}

/// The epoch a workbook counts its date serials from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DateSystem {
    From1900,
    /// Macintosh Excel's epoch, four years and a day later.
    From1904,
}

/// The cell being read: its attributes, then its children.
#[derive(Debug, Default)]
struct PendingCell {
    at: Option<CellRef>,
    style: StyleId,
    kind: CellKind,
    value: String,
    formula: Option<PendingFormula>,
    inline: String,
}

/// The `t` attribute of a cell: how its value text reads.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum CellKind {
    #[default]
    Number,
    SharedString,
    FormulaString,
    InlineString,
    Boolean,
    Error,
    Date,
}

impl CellKind {
    fn of(t: Option<&str>) -> Self {
        match t {
            Some("s") => Self::SharedString,
            Some("str") => Self::FormulaString,
            Some("inlineStr") => Self::InlineString,
            Some("b") => Self::Boolean,
            Some("e") => Self::Error,
            Some("d") => Self::Date,
            _ => Self::Number,
        }
    }
}

/// The `f` element of a cell.
#[derive(Debug, Default)]
struct PendingFormula {
    kind: FormulaKind,
    text: String,
    range: Option<CellRange>,
    shared_index: Option<u32>,
}

/// The `t` attribute of a formula.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum FormulaKind {
    #[default]
    Normal,
    Shared,
    Array,
    DataTable,
}

/// Which text of a cell the reader stands in.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Place {
    #[default]
    Elsewhere,
    /// The `v` element: the cached value.
    Value,
    /// The `f` element: the formula text.
    Formula,
    /// The `is` element: an inline string.
    Inline,
}

/// Where the streaming reader of a sheet stands.
#[derive(Debug, Default)]
struct SheetCursor {
    row: Option<Pos<Row>>,
    next_col: Pos<Col>,
    place: Place,
    inline: TextState,
}

/// A cell whose shared formula names a master the reader has not met yet.
struct Deferred {
    cell: usize,
    index: u32,
}

/// Why a worksheet part did not read.
pub(super) enum SheetError {
    Xml(XmlError),
    /// The sheet holds more cells than the room the workbook left it.
    TooManyCells,
    /// The cells of the sheet hold more text than the room left.
    TooMuchText,
}

/// What the workbook leaves a sheet still to read: cells, and bytes of
/// text in its values and formulas.
#[derive(Clone, Copy)]
pub(super) struct Room {
    pub(super) cells: Count<Cells>,
    pub(super) text: Count<Octets>,
}

/// The text the cells of `sheet` past `counted` hold, added to `text`, and
/// `counted` moved to the end. Each cell is counted once, as it lands.
fn count_text(sheet: &Sheet, counted: &mut Count<Cells>, text: &mut Count<Octets>) {
    let from = usize::try_from(counted.get()).unwrap_or(usize::MAX);
    for cell in sheet.cells.iter().skip(from) {
        *text = text.plus(cell.text_bytes());
    }
    *counted = Count::of(sheet.cells.len());
}

impl From<XmlError> for SheetError {
    fn from(e: XmlError) -> Self {
        Self::Xml(e)
    }
}

impl From<quick_xml::Error> for SheetError {
    fn from(e: quick_xml::Error) -> Self {
        Self::Xml(e.into())
    }
}

/// A hyperlink of a worksheet part, before the relationship it names is
/// read: the cells it covers, and the id of its relationship. A link to a
/// place inside the workbook names none.
pub(super) struct SheetLink {
    pub(super) range: CellRange,
    pub(super) rel: Option<String>,
}

/// Read the worksheet part `data` into `sheet`, refusing it past the cells
/// or the text of `room` before the next cell is read. Answers the
/// hyperlinks of the part, which its relationships resolve.
pub(super) fn read_sheet(
    data: &[u8],
    context: &SheetContext<'_>,
    room: Room,
    sheet: &mut Sheet,
    report: &mut Report,
) -> Result<Vec<SheetLink>, SheetError> {
    let mut links: Vec<SheetLink> = Vec::new();
    let mut reader = Reader::from_str(xml::utf8(data)?);
    let mut cursor = SheetCursor::default();
    let mut cell = PendingCell::default();
    let mut masters: BTreeMap<u32, (String, CellRef)> = BTreeMap::new();
    let mut deferred: Vec<Deferred> = Vec::new();
    let mut counted: Count<Cells> = Count::ZERO;
    let mut text: Count<Octets> = Count::ZERO;
    let mut validation: Option<PendingValidation> = None;
    // The `sqref` of the `conditionalFormatting` the reader stands in, and
    // the rule it reads.
    let mut sqref: Option<String> = None;
    let mut condition: Option<PendingCondition> = None;
    loop {
        if Count::<Cells>::of(sheet.cells.len()) > room.cells {
            return Err(SheetError::TooManyCells);
        }
        count_text(sheet, &mut counted, &mut text);
        if text > room.text {
            return Err(SheetError::TooMuchText);
        }
        let event = reader.read_event()?;
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(event, Event::Empty(_));
                match e.local_name().as_ref() {
                    "row" => start_row(e, &mut cursor, sheet, report)?,
                    "c" => {
                        cell = start_cell(e, &mut cursor, context)?;
                        if empty {
                            finish_cell(
                                &mut cell,
                                context,
                                sheet,
                                &mut masters,
                                &mut deferred,
                                report,
                            );
                        }
                    }
                    "v" if !empty => cursor.place = Place::Value,
                    "f" => {
                        cell.formula = Some(start_formula(e)?);
                        if !empty {
                            cursor.place = Place::Formula;
                        }
                    }
                    "is" if !empty => cursor.place = Place::Inline,
                    "col" => read_col(e, sheet, report)?,
                    "mergeCell" => {
                        let range = xml::attr(e, "ref")?.as_deref().and_then(CellRange::parse);
                        if let Some(range) = range.filter(|r| !r.is_single()) {
                            sheet.merges.push(range);
                            report.record(XlsxConstruct::Merge, Outcome::Carried);
                        }
                    }
                    "pane" if xml::attr(e, "state")?.is_some_and(|s| s.starts_with("frozen")) => {
                        read_frozen_pane(e, sheet, report)?;
                    }
                    // An extension's block states its ranges in a child the
                    // reader skips: its rules have no range and are dropped.
                    "conditionalFormatting" if !empty => {
                        sqref = Some(xml::attr(e, "sqref")?.unwrap_or_default());
                    }
                    "cfRule" => {
                        let pending = PendingCondition::start(e)?;
                        if empty {
                            finish_condition(pending, sqref.as_deref(), context, sheet, report);
                        } else {
                            condition = Some(pending);
                        }
                    }
                    "formula" if !empty => {
                        if let Some(pending) = condition.as_mut() {
                            pending.open_formula();
                        }
                    }
                    "dataValidation" => {
                        let pending = PendingValidation::start(e)?;
                        if empty {
                            finish_validation(pending, sheet, report);
                        } else {
                            validation = Some(pending);
                        }
                    }
                    "formula1" if !empty => {
                        if let Some(pending) = validation.as_mut() {
                            pending.place = RuleText::First;
                        }
                    }
                    "formula2" if !empty => {
                        if let Some(pending) = validation.as_mut() {
                            pending.place = RuleText::Second;
                        }
                    }
                    "hyperlink" => {
                        match xml::attr(e, "ref")?.as_deref().and_then(CellRange::parse) {
                            Some(range) => links.push(SheetLink {
                                range,
                                rel: xml::attr(e, "id")?,
                            }),
                            None => report.record(XlsxConstruct::Hyperlink, Outcome::Dropped),
                        }
                    }
                    "sheetProtection"
                        if xml::attr(e, "sheet")?.is_some_and(|v| v == "1" || v == "true") =>
                    {
                        report.record(XlsxConstruct::Protection, Outcome::Dropped);
                    }
                    "autoFilter" => report.record(XlsxConstruct::AutoFilter, Outcome::Dropped),
                    "picture" => report.record(XlsxConstruct::Picture, Outcome::Dropped),
                    name if cursor.place == Place::Inline => {
                        if name == "rPr" {
                            report.record(XlsxConstruct::RichText, Outcome::Dropped);
                        }
                        if !empty {
                            cursor.inline.open(name);
                        }
                    }
                    _ => {}
                }
            }
            Event::End(ref e) => match e.local_name().as_ref() {
                "c" => finish_cell(
                    &mut cell,
                    context,
                    sheet,
                    &mut masters,
                    &mut deferred,
                    report,
                ),
                "v" | "f" | "is" => cursor.place = Place::Elsewhere,
                "formula" => {
                    if let Some(pending) = condition.as_mut() {
                        pending.in_formula = false;
                    }
                }
                "cfRule" => {
                    if let Some(pending) = condition.take() {
                        finish_condition(pending, sqref.as_deref(), context, sheet, report);
                    }
                }
                "conditionalFormatting" => sqref = None,
                "formula1" | "formula2" => {
                    if let Some(pending) = validation.as_mut() {
                        pending.place = RuleText::Outside;
                    }
                }
                "dataValidation" => {
                    if let Some(pending) = validation.take() {
                        finish_validation(pending, sheet, report);
                    }
                }
                name if cursor.place == Place::Inline => cursor.inline.close(name),
                _ => {}
            },
            Event::Text(ref t) => {
                let text = t.xml10_content();
                push_cell_text(&cursor, &mut cell, &text);
                if let Some(pending) = validation.as_mut() {
                    pending.push(&text);
                }
                if let Some(pending) = condition.as_mut() {
                    pending.push(&text);
                }
            }
            Event::CData(ref t) => {
                let text = t.xml10_content();
                push_cell_text(&cursor, &mut cell, &text);
            }
            Event::GeneralRef(ref r) => {
                let mut text = String::new();
                xml::push_reference(&mut text, r)?;
                push_cell_text(&cursor, &mut cell, &text);
                if let Some(pending) = validation.as_mut() {
                    pending.push(&text);
                }
                if let Some(pending) = condition.as_mut() {
                    pending.push(&text);
                }
            }
            Event::DocType(_) => return Err(xml::document_type().into()),
            Event::Eof => break,
            _ => {}
        }
    }
    count_text(sheet, &mut counted, &mut text);
    if text > room.text {
        return Err(SheetError::TooMuchText);
    }
    for d in deferred {
        let Some((master, origin)) = masters.get(&d.index) else {
            continue;
        };
        if let Some(target) = sheet.cells.get_mut(d.cell) {
            let before = target.text_bytes();
            let formula = shifted(master, *origin, target.at);
            set_formula(target, &formula, None, report);
            report.record(XlsxConstruct::SharedFormula, Outcome::Carried);
            text = text.plus(target.text_bytes()).minus(before);
            if text > room.text {
                return Err(SheetError::TooMuchText);
            }
        }
    }
    sheet.cells.sort_by_key(|c| c.at);
    sheet.cells.dedup_by_key(|c| c.at);
    sheet.merges.sort();
    sheet.column_widths.sort_by_key(|c| c.first);
    sheet.row_heights.sort_by_key(|r| r.row);
    Ok(links)
}

/// Keep the conditional format `pending` closed over `sqref`, or count it
/// dropped when its kind is one Trame does not draw. A style that lost a
/// part is counted approximated.
fn finish_condition(
    pending: PendingCondition,
    sqref: Option<&str>,
    context: &SheetContext<'_>,
    sheet: &mut Sheet,
    report: &mut Report,
) {
    match pending.finish(sqref.unwrap_or_default(), context.dxfs) {
        Some((rule, outcome)) => {
            sheet.conditional_formats.push(rule);
            report.record(XlsxConstruct::ConditionalFormat, outcome);
        }
        None => report.record(XlsxConstruct::ConditionalFormat, Outcome::Dropped),
    }
}

/// Keep the validation `pending` closed, or count it dropped when its kind
/// is one Trame does not store.
fn finish_validation(pending: PendingValidation, sheet: &mut Sheet, report: &mut Report) {
    match pending.finish() {
        Some(rule) => {
            sheet.validations.push(rule);
            report.record(XlsxConstruct::DataValidation, Outcome::Carried);
        }
        None => report.record(XlsxConstruct::DataValidation, Outcome::Dropped),
    }
}

fn push_cell_text(cursor: &SheetCursor, cell: &mut PendingCell, text: &str) {
    match cursor.place {
        Place::Value => cell.value.push_str(text),
        Place::Formula => {
            if let Some(f) = cell.formula.as_mut() {
                f.text.push_str(text);
            }
        }
        Place::Inline if cursor.inline.is_text() => cell.inline.push_str(text),
        Place::Inline | Place::Elsewhere => {}
    }
}

fn start_row(
    e: &BytesStart<'_>,
    cursor: &mut SheetCursor,
    sheet: &mut Sheet,
    report: &mut Report,
) -> Result<(), XmlError> {
    let row = match xml::attr(e, "r")?
        .as_deref()
        .and_then(crate::cellref::row_from_number)
    {
        Some(row) => Some(row),
        None => match cursor.row {
            Some(prev) if prev < LAST_ROW => Some(prev.next()),
            Some(_) => None,
            None => Some(Pos::new(0)),
        },
    };
    cursor.row = row;
    cursor.next_col = Pos::new(0);
    let Some(row) = row else {
        return Ok(());
    };
    if xml::attr(e, "hidden")?.is_some_and(|h| h == "1" || h == "true") {
        report.record(XlsxConstruct::HiddenLine, Outcome::Dropped);
    }
    let custom = xml::attr(e, "customHeight")?.is_some_and(|h| h == "1" || h == "true");
    let height = xml::attr(e, "ht")?.as_deref().and_then(row_height_px);
    if let Some(height) = height.filter(|_| custom) {
        sheet.row_heights.push(RowHeight { row, height });
        report.record(XlsxConstruct::RowHeight, Outcome::Carried);
    }
    Ok(())
}

fn start_cell(
    e: &BytesStart<'_>,
    cursor: &mut SheetCursor,
    context: &SheetContext<'_>,
) -> Result<PendingCell, XmlError> {
    let at = match xml::attr(e, "r")?.as_deref().and_then(CellRef::parse) {
        Some(at) => Some(at),
        None => cursor
            .row
            .and_then(|row| CellRef::new(row, cursor.next_col)),
    };
    if let Some(at) = at {
        cursor.row = Some(at.row);
        cursor.next_col = if at.col < LAST_COL {
            at.col.next()
        } else {
            at.col
        };
    }
    let style = xml::attr(e, "s")?
        .and_then(|s| s.parse::<usize>().ok())
        .and_then(|s| context.xf_to_style.get(s).copied())
        .unwrap_or_default();
    Ok(PendingCell {
        at,
        style,
        kind: CellKind::of(xml::attr(e, "t")?.as_deref()),
        ..PendingCell::default()
    })
}

fn start_formula(e: &BytesStart<'_>) -> Result<PendingFormula, XmlError> {
    Ok(PendingFormula {
        kind: match xml::attr(e, "t")?.as_deref() {
            Some("shared") => FormulaKind::Shared,
            Some("array") => FormulaKind::Array,
            Some("dataTable") => FormulaKind::DataTable,
            _ => FormulaKind::Normal,
        },
        text: String::new(),
        range: xml::attr(e, "ref")?.as_deref().and_then(CellRange::parse),
        shared_index: xml::attr(e, "si")?.and_then(|s| s.parse().ok()),
    })
}

/// The cached value of a pending cell.
fn value_of(cell: &PendingCell, context: &SheetContext<'_>) -> Value {
    let text = cell.value.as_str();
    match cell.kind {
        CellKind::SharedString => text
            .trim()
            .parse::<usize>()
            .ok()
            .and_then(|i| context.strings.get(i))
            .map_or(Value::Empty, |s| Value::Text(s.clone())),
        CellKind::FormulaString => Value::Text(xml::decode_ooxml_escapes(text).into_owned()),
        CellKind::InlineString => {
            let source = if cell.inline.is_empty() {
                text
            } else {
                cell.inline.as_str()
            };
            Value::Text(xml::decode_ooxml_escapes(source).into_owned())
        }
        CellKind::Boolean => match text.trim() {
            "1" | "true" | "TRUE" => Value::Boolean(true),
            "0" | "false" | "FALSE" => Value::Boolean(false),
            _ => Value::Empty,
        },
        CellKind::Error => ErrorValue::from_code(text.trim()).map_or(Value::Empty, Value::Error),
        CellKind::Date => {
            iso_to_serial(text.trim()).map_or(Value::Empty, |at| Value::Number(at.get()))
        }
        CellKind::Number => match text.trim() {
            "" => Value::Empty,
            t => t
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .map_or(Value::Empty, Value::Number),
        },
    }
}

fn finish_cell(
    pending: &mut PendingCell,
    context: &SheetContext<'_>,
    sheet: &mut Sheet,
    masters: &mut BTreeMap<u32, (String, CellRef)>,
    deferred: &mut Vec<Deferred>,
    report: &mut Report,
) {
    let cell = std::mem::take(pending);
    let Some(at) = cell.at else {
        return;
    };
    let mut cached = value_of(&cell, context);
    if let (DateSystem::From1904, Value::Number(n)) = (context.dates, &cached) {
        let format = context
            .styles
            .get(cell.style.slot().to_usize())
            .map(|s| &s.format);
        if format.is_some_and(styles::is_calendar_date) {
            cached = Value::Number(n + DAYS_1904_TO_1900.get());
        }
    }
    let mut out = Cell {
        at,
        content: Content::Value(cached.clone()),
        style: cell.style,
    };
    let mut defer = None;
    if let Some(f) = cell.formula {
        match f.kind {
            FormulaKind::DataTable => {
                report.record(XlsxConstruct::ForeignFormula, Outcome::Dropped);
            }
            FormulaKind::Array if !f.text.is_empty() => {
                set_formula(&mut out, &f.text, f.range, report);
            }
            FormulaKind::Shared => match (f.shared_index, f.text.is_empty()) {
                (Some(index), false) => {
                    set_formula(&mut out, &f.text, None, report);
                    // A master past the formula cap reads as no formula.
                    // It is never stored, so no cell that names it lexes
                    // the whole text again (`W305`).
                    if matches!(out.content, Content::Formula { .. }) {
                        masters.insert(index, (f.text, at));
                    }
                }
                (Some(index), true) => match masters.get(&index) {
                    Some((master, origin)) => {
                        let text = shifted(master, *origin, at);
                        set_formula(&mut out, &text, None, report);
                        report.record(XlsxConstruct::SharedFormula, Outcome::Carried);
                    }
                    None => defer = Some(index),
                },
                _ => {}
            },
            _ if !f.text.is_empty() => set_formula(&mut out, &f.text, None, report),
            _ => {}
        }
    }
    let keep = !matches!(out.content, Content::Value(Value::Empty))
        || out.style != StyleId::DEFAULT
        || defer.is_some();
    if keep {
        if let Some(index) = defer {
            deferred.push(Deferred {
                cell: sheet.cells.len(),
                index,
            });
        }
        sheet.cells.push(out);
    }
}

/// The text of `master`, stored at `origin`, as the cell `at` computes it.
fn shifted(master: &str, origin: CellRef, at: CellRef) -> String {
    let rows = Delta::new(i64::from(at.row.get()) - i64::from(origin.row.get()));
    let cols = Delta::new(i64::from(at.col.get()) - i64::from(origin.col.get()));
    formula::shift(master, rows, cols)
}

/// Give `cell` the formula `excel`, its cached value kept.
fn set_formula(cell: &mut Cell, excel: &str, array: Option<CellRange>, report: &mut Report) {
    let cached = match &cell.content {
        Content::Value(v) => v.clone(),
        Content::Formula { cached, .. } | Content::TrameFormula { cached, .. } => cached.clone(),
    };
    if let Ok(formula) = Formula::from_excel(excel, array, report) {
        cell.content = Content::Formula { formula, cached };
    }
}

/// The 1900 serial of an ISO 8601 date and time, such as
/// `2024-03-01T12:00:00`, as a `t="d"` cell stores it.
pub(crate) fn iso_to_serial(text: &str) -> Option<Instant<SheetDateTime>> {
    let (date, time) = text.split_once('T').unwrap_or((text, ""));
    let mut parts = date.splitn(3, '-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days from 1970-01-01, by the civil-from-days inverse. A year the file
    // spells near the top of the width overflows: it reads as no date, never
    // as a wrapped one (`W306`).
    let y = if month <= 2 {
        year.checked_sub(1)?
    } else {
        year
    };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let unix_days = era
        .checked_mul(146_097)?
        .checked_add(doe)?
        .checked_sub(719_468)?;
    // 1970-01-01 is serial 25569; Excel counts the phantom 1900-02-29.
    let mut serial = unix_days as f64 + 25_569.0;
    if serial < 61.0 {
        serial -= 1.0;
    }
    let mut seconds = 0.0;
    let time = time.trim_end_matches('Z');
    if !time.is_empty() {
        let mut hms = time.splitn(3, ':');
        let h: f64 = hms.next()?.parse().ok()?;
        let m: f64 = hms.next().unwrap_or("0").parse().ok()?;
        let s: f64 = hms.next().unwrap_or("0").parse().ok()?;
        seconds = h * 3600.0 + m * 60.0 + s;
    }
    Some(Instant::new(serial + seconds / 86_400.0))
}
