//! The walk of the content part: its tables, columns, rows and cells.

use std::collections::{HashMap, HashSet};

use ambre_core::index::Pos;
use ambre_core::{Count, Doc, Octets, Px, Validated};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::MAX_CELLS;
use crate::cellref::{CellRange, CellRef, LAST_COL, LAST_ROW};
use crate::formula::Formula;
use crate::model::{
    Cell, ColumnWidth, Content, RowHeight, Sheet, SheetName, StyleId, Value, Visibility,
};
use crate::ods::read::cell::{PendingCell, attributes, count_of, get};
use crate::ods::read::drawing::{NamedObject, SHAPES, read_frame};
use crate::ods::styles::{DEFAULT, Styles};
use crate::ods::{Node, formula, length_px, subtree};
use crate::report::{Outcome, Report, XlsxConstruct};
use crate::xml::{self, XmlError};

/// The width LibreOffice gives a column it was never asked to size, 0.889
/// inch. Its xlsx export writes no width for such a column, so neither does
/// this reader.
const LIBREOFFICE_COLUMN: Px<Doc> = Px::new(0.8889 * 96.0);

/// The most cells one run of repeated, styled, empty cells may cover. A
/// longer run styles a whole row or column, which Trame holds no style for.
const MAX_STYLED_RUN: u64 = 1024;

/// Why the content part did not read.
pub(super) enum ContentError {
    Xml(XmlError),
    TooManyCells,
    /// The part holds more tables than a read keeps (`P51`).
    TooManySheets,
    /// The cells hold more text than a read keeps, copies of a repeated
    /// row or cell included (`P53`).
    TooMuchText,
}

impl From<XmlError> for ContentError {
    fn from(e: XmlError) -> Self {
        Self::Xml(e)
    }
}

impl From<quick_xml::Error> for ContentError {
    fn from(e: quick_xml::Error) -> Self {
        Self::Xml(e.into())
    }
}

/// The layout the automatic styles give the tables: each column width, each
/// row height the user set, and each table style that hides its sheet.
#[derive(Default)]
struct Layout {
    column_px: HashMap<String, Px<Doc>>,
    row_px: HashMap<String, Px<Doc>>,
    hidden: HashSet<String>,
}

impl Layout {
    fn declare(&mut self, node: &Node) {
        let (Some(name), Some(family)) = (node.attr("name"), node.attr("family")) else {
            return;
        };
        match family {
            "table-column" => {
                let width = node
                    .child("table-column-properties")
                    .and_then(|p| p.attr("column-width"))
                    .and_then(length_px);
                if let Some(px) = width {
                    self.column_px.insert(name.to_owned(), px);
                }
            }
            "table-row" => {
                let props = node.child("table-row-properties");
                let custom = props.and_then(|p| p.attr("use-optimal-row-height")) == Some("false");
                let height = props.and_then(|p| p.attr("row-height")).and_then(length_px);
                if let Some(px) = height.filter(|_| custom) {
                    self.row_px.insert(name.to_owned(), px);
                }
            }
            "table" => {
                let hidden = node
                    .child("table-properties")
                    .and_then(|p| p.attr("display"))
                    == Some("false");
                if hidden {
                    self.hidden.insert(name.to_owned());
                }
            }
            _ => {}
        }
    }
}

/// One run of columns and the style their cells take.
struct ColumnRun {
    first: u64,
    last: u64,
    style: Option<String>,
}

/// One table being read.
struct Table {
    sheet: Sheet,
    columns: Vec<ColumnRun>,
    next_col: u64,
    row: u64,
    row_repeat: u64,
    row_style: Option<String>,
    row_cells: Vec<Cell>,
    col: u64,
    objects: Vec<NamedObject>,
}

/// What the content part holds.
pub(super) struct ReadContent {
    pub(super) sheets: Vec<Sheet>,
    /// The charts of each sheet, in the order of `sheets`.
    pub(super) objects: Vec<Vec<NamedObject>>,
    /// The pivot tables of the whole spreadsheet, as the part holds them.
    pub(super) pilots: Vec<Node>,
    pub(super) styles: Vec<crate::model::CellStyle>,
}

/// Read the content part: every table, and the styles their cells name.
pub(super) fn read_content(
    data: &[u8],
    styles_root: Option<&Node>,
    report: &mut Report,
) -> Result<ReadContent, ContentError> {
    let mut reader = Reader::from_str(xml::utf8(data)?);
    let mut declared: Vec<Node> = Vec::new();
    // One budget for every subtree of the part, so many style blocks meet
    // one bound (`W72`).
    let mut budget = ambre_opc::TreeBudget::default();
    let mut layout = Layout::default();
    let mut styles: Option<Styles> = None;
    let mut sheets: Vec<Sheet> = Vec::new();
    let mut objects: Vec<Vec<NamedObject>> = Vec::new();
    let mut pilots: Vec<Node> = Vec::new();
    let mut table: Option<Table> = None;
    let mut cell: Option<PendingCell> = None;
    // Open annotations inside the cell being read, whose text is not the
    // cell's.
    let mut hidden: usize = 0;
    let mut cells_read: u64 = 0;
    let mut text_read: Count<Octets> = Count::ZERO;
    loop {
        let event = reader.read_event()?;
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(event, Event::Empty(_));
                let name = xml::local_name(e);
                if !empty && matches!(name.as_str(), "automatic-styles" | "font-face-decls") {
                    let node = subtree(&mut reader, e, &mut budget)?;
                    for n in node.walk() {
                        layout.declare(n);
                    }
                    declared.push(node);
                    continue;
                }
                if SHAPES.contains(&name.as_str()) {
                    if name != "frame" || empty {
                        report.record(XlsxConstruct::Shape, Outcome::Dropped);
                    }
                    if empty {
                        continue;
                    }
                    // The text of a shape is not the cell's.
                    let shape = subtree(&mut reader, e, &mut budget)?;
                    if name != "frame" {
                        continue;
                    }
                    let at = cell.as_ref().zip(table.as_ref());
                    let at = at.and_then(|(cell, table)| {
                        position(Spot {
                            row: table.row,
                            col: cell.col,
                        })
                    });
                    let object = read_frame(&shape, at, report);
                    if let (Some(object), Some(table)) = (object, table.as_mut()) {
                        table.objects.push(object);
                    }
                    continue;
                }
                if styles.is_none() && name == "body" {
                    let mut roots: Vec<&Node> = styles_root.into_iter().collect();
                    roots.extend(declared.iter());
                    styles = Some(Styles::new(&roots));
                }
                match name.as_str() {
                    "table" => {
                        // A table is a few bytes: the count is refused before
                        // the next one is read (`P51`).
                        if Count::<crate::WorkbookSheets>::of(sheets.len()) >= crate::MAX_SHEETS {
                            return Err(ContentError::TooManySheets);
                        }
                        let attrs = attributes(e)?;
                        let n = sheets.len() + 1;
                        let sheet_name = get(&attrs, "name")
                            .and_then(|n| Validated::<SheetName>::parse(n.to_owned()).ok())
                            .or_else(|| Validated::<SheetName>::parse(format!("Sheet{n}")).ok());
                        let Some(sheet_name) = sheet_name else {
                            continue;
                        };
                        let mut sheet = Sheet::named(sheet_name);
                        if get(&attrs, "style-name").is_some_and(|s| layout.hidden.contains(s)) {
                            sheet.visibility = Visibility::Hidden;
                            report.record(XlsxConstruct::HiddenSheet, Outcome::Carried);
                        }
                        if get(&attrs, "protected") == Some("true") {
                            report.record(XlsxConstruct::Protection, Outcome::Dropped);
                        }
                        let new = Table {
                            sheet,
                            columns: Vec::new(),
                            next_col: 0,
                            row: 0,
                            row_repeat: 1,
                            row_style: None,
                            row_cells: Vec::new(),
                            col: 0,
                            objects: Vec::new(),
                        };
                        if empty {
                            sheets.push(finish_sheet(new));
                            objects.push(Vec::new());
                        } else {
                            table = Some(new);
                        }
                    }
                    "table-column" => {
                        if let Some(t) = table.as_mut() {
                            read_column(e, t, &layout, report)?;
                        }
                    }
                    "table-row" => {
                        if let Some(t) = table.as_mut() {
                            start_row(e, t, &layout, report)?;
                            if empty {
                                finish_row(t, &mut cells_read, &mut text_read)?;
                            }
                        }
                    }
                    "table-cell" | "covered-table-cell" => {
                        if let (Some(t), Some(styles)) = (table.as_mut(), styles.as_mut()) {
                            let pending = PendingCell::open(e, t.col)?;
                            t.col = t.col.saturating_add(pending.repeat);
                            if empty {
                                finish_cell(pending, t, styles, report, &mut text_read)?;
                            } else {
                                cell = Some(pending);
                                hidden = 0;
                            }
                        }
                    }
                    "annotation" => {
                        report.record(XlsxConstruct::Comment, Outcome::Dropped);
                        if !empty {
                            hidden += 1;
                        }
                    }
                    "p" | "h" if hidden == 0 => {
                        if let Some(c) = cell.as_mut() {
                            c.start_paragraph();
                        }
                    }
                    "s" if hidden == 0 => {
                        if let Some(c) = cell.as_mut() {
                            let n = attributes(e)?
                                .iter()
                                .find(|a| a.local == "c")
                                .and_then(|a| a.value.parse::<usize>().ok())
                                .unwrap_or(1)
                                .min(1024);
                            // A mark of a few bytes writes a thousand. So the
                            // cell's text is held to the room left before it
                            // grows, whatever the cell keeps (audit `W708`).
                            let text = Count::<Octets>::of(c.text.len().saturating_add(n));
                            if text_read.plus(text) > crate::MAX_TEXT_BYTES {
                                return Err(ContentError::TooMuchText);
                            }
                            c.push_kept(&" ".repeat(n));
                        }
                    }
                    "tab" if hidden == 0 => {
                        if let Some(c) = cell.as_mut() {
                            c.push_kept("\t");
                        }
                    }
                    "line-break" if hidden == 0 => {
                        if let Some(c) = cell.as_mut() {
                            c.push_kept("\n");
                        }
                    }
                    "span" if hidden == 0 => {
                        if let Some(c) = cell.as_mut() {
                            c.mark_rich();
                        }
                    }
                    "a" if hidden == 0 && cell.is_some() => {
                        report.record(XlsxConstruct::Hyperlink, Outcome::Dropped);
                    }
                    "named-range" | "named-expression" => {
                        report.record(XlsxConstruct::DefinedName, Outcome::Dropped);
                    }
                    "database-range" => {
                        let filtered = attributes(e)?
                            .iter()
                            .any(|a| a.local == "display-filter-buttons" && a.value == "true");
                        if filtered {
                            report.record(XlsxConstruct::AutoFilter, Outcome::Dropped);
                        }
                    }
                    "data-pilot-table" if !empty => {
                        pilots.push(subtree(&mut reader, e, &mut budget)?);
                    }
                    "content-validation" => {
                        report.record(XlsxConstruct::DataValidation, Outcome::Dropped);
                    }
                    "conditional-format" => {
                        report.record(XlsxConstruct::ConditionalFormat, Outcome::Dropped);
                    }
                    "table-source" => {
                        report.record(XlsxConstruct::ExternalLink, Outcome::Dropped);
                    }
                    "spreadsheet" => {
                        let locked = attributes(e)?
                            .iter()
                            .any(|a| a.local == "structure-protected" && a.value == "true");
                        if locked {
                            report.record(XlsxConstruct::Protection, Outcome::Dropped);
                        }
                    }
                    _ => {}
                }
            }
            Event::End(ref e) => {
                let name = AsRef::<str>::as_ref(&e.local_name()).to_owned();
                match name.as_str() {
                    "annotation" => hidden = hidden.saturating_sub(1),
                    "table-cell" | "covered-table-cell" => {
                        if let (Some(t), Some(c), Some(s)) =
                            (table.as_mut(), cell.take(), styles.as_mut())
                        {
                            finish_cell(c, t, s, report, &mut text_read)?;
                        }
                    }
                    "table-row" => {
                        if let Some(t) = table.as_mut() {
                            finish_row(t, &mut cells_read, &mut text_read)?;
                        }
                    }
                    "table" => {
                        if let Some(mut t) = table.take() {
                            objects.push(std::mem::take(&mut t.objects));
                            sheets.push(finish_sheet(t));
                        }
                    }
                    _ => {}
                }
            }
            Event::Text(ref t) if hidden == 0 => {
                if let Some(c) = cell.as_mut().filter(|c| c.paragraphs > 0) {
                    c.push_raw(&t.xml10_content());
                }
            }
            Event::CData(ref t) if hidden == 0 => {
                if let Some(c) = cell.as_mut().filter(|c| c.paragraphs > 0) {
                    c.push_raw(&t.xml10_content());
                }
            }
            Event::GeneralRef(ref r) if hidden == 0 => {
                if let Some(c) = cell.as_mut().filter(|c| c.paragraphs > 0) {
                    push_reference(c, r)?;
                }
            }
            Event::DocType(_) => return Err(xml::document_type().into()),
            Event::Eof => break,
            _ => {}
        }
    }
    let list = styles.map(|s| s.list).unwrap_or_default();
    let list = if list.is_empty() {
        vec![crate::model::CellStyle::default()]
    } else {
        list
    };
    Ok(ReadContent {
        sheets,
        objects,
        pilots,
        styles: list,
    })
}

/// Append the character or the entity `r` stands for. A character
/// reference keeps its character, white space included.
fn push_reference(
    cell: &mut PendingCell,
    r: &quick_xml::events::BytesRef<'_>,
) -> Result<(), XmlError> {
    let mut text = String::new();
    xml::push_reference(&mut text, r)?;
    if r.resolve_char_ref()?.is_some() {
        cell.push_kept(&text);
    } else {
        cell.push_raw(&text);
    }
    Ok(())
}

fn read_column(
    e: &BytesStart<'_>,
    table: &mut Table,
    layout: &Layout,
    report: &mut Report,
) -> Result<(), XmlError> {
    let attrs = attributes(e)?;
    let repeat = count_of(&attrs, "number-columns-repeated");
    let first = table.next_col;
    let last = first.saturating_add(repeat - 1);
    table.next_col = last.saturating_add(1);
    if matches!(get(&attrs, "visibility"), Some("collapse" | "filter")) {
        report.record(XlsxConstruct::HiddenLine, Outcome::Dropped);
    }
    table.columns.push(ColumnRun {
        first,
        last,
        style: get(&attrs, "default-cell-style-name").map(str::to_owned),
    });
    let width = get(&attrs, "style-name").and_then(|s| layout.column_px.get(s).copied());
    let sized = width.filter(|px| (px.get() - LIBREOFFICE_COLUMN.get()).abs() > 0.05);
    let last_in_grid = last.min(u64::from(LAST_COL.get()));
    if let (Some(px), Ok(first), Ok(last)) =
        (sized, u32::try_from(first), u32::try_from(last_in_grid))
        && first <= last
    {
        table.sheet.column_widths.push(ColumnWidth {
            first: Pos::new(first),
            last: Pos::new(last),
            width: px,
        });
        report.record(XlsxConstruct::ColumnWidth, Outcome::Carried);
    }
    Ok(())
}

fn start_row(
    e: &BytesStart<'_>,
    table: &mut Table,
    layout: &Layout,
    report: &mut Report,
) -> Result<(), XmlError> {
    let attrs = attributes(e)?;
    table.row_repeat = count_of(&attrs, "number-rows-repeated");
    table.row_style = get(&attrs, "default-cell-style-name").map(str::to_owned);
    table.col = 0;
    table.row_cells.clear();
    if matches!(get(&attrs, "visibility"), Some("collapse" | "filter")) {
        report.record(XlsxConstruct::HiddenLine, Outcome::Dropped);
    }
    let height = get(&attrs, "style-name").and_then(|s| layout.row_px.get(s).copied());
    if let Some(px) = height {
        if table.row_repeat > MAX_STYLED_RUN {
            report.record(XlsxConstruct::RowHeight, Outcome::Dropped);
            return Ok(());
        }
        for k in 0..table.row_repeat {
            let row = table.row.saturating_add(k);
            let Some(row) = u32::try_from(row).ok().filter(|r| *r <= LAST_ROW.get()) else {
                break;
            };
            table.sheet.row_heights.push(RowHeight {
                row: Pos::new(row),
                height: px,
            });
            report.record(XlsxConstruct::RowHeight, Outcome::Carried);
        }
    }
    Ok(())
}

/// Close a row: its cells land once per row it repeats over. The cells
/// were charged to `text_read` once as they were read; each further copy is
/// charged here, before it is made (`P53`).
fn finish_row(
    table: &mut Table,
    cells_read: &mut u64,
    text_read: &mut Count<Octets>,
) -> Result<(), ContentError> {
    let cells = std::mem::take(&mut table.row_cells);
    let copies = table.row_repeat;
    let room = MAX_CELLS.get();
    if !cells.is_empty() {
        let total = (cells.len() as u64).saturating_mul(copies);
        *cells_read = cells_read.saturating_add(total);
        if *cells_read > room {
            return Err(ContentError::TooManyCells);
        }
        let row_text: Count<Octets> = cells.iter().map(Cell::text_bytes).sum();
        let more = row_text.get().saturating_mul(copies.saturating_sub(1));
        *text_read = text_read.plus(Count::new(more));
        if *text_read > crate::MAX_TEXT_BYTES {
            return Err(ContentError::TooMuchText);
        }
        for k in 0..copies {
            for c in &cells {
                let Some(row) = u32::try_from(u64::from(c.at.row.get()).saturating_add(k))
                    .ok()
                    .filter(|r| *r <= LAST_ROW.get())
                else {
                    continue;
                };
                let mut copy = c.clone();
                copy.at.row = Pos::new(row);
                table.sheet.cells.push(copy);
            }
        }
    }
    table.row = table.row.saturating_add(copies);
    Ok(())
}

/// The style a cell of `table` at `col` takes when it names none: its row's,
/// else its column's, else the default.
///
/// The column runs follow one another, each past the one before. So a
/// binary search finds the run of `col`, not a scan per cell (`W305`).
fn inherited_style(table: &Table, col: u64) -> String {
    table
        .row_style
        .clone()
        .or_else(|| {
            let at = table.columns.partition_point(|r| r.last < col);
            table
                .columns
                .get(at)
                .filter(|r| r.first <= col)
                .and_then(|r| r.style.clone())
        })
        .unwrap_or_else(|| DEFAULT.to_owned())
}

/// Close a cell: it lands once per column it repeats over, each copy
/// charged to `text_read` before it is made (`P53`).
fn finish_cell(
    cell: PendingCell,
    table: &mut Table,
    styles: &mut Styles,
    report: &mut Report,
    text_read: &mut Count<Octets>,
) -> Result<(), ContentError> {
    let style_name = cell
        .style
        .clone()
        .unwrap_or_else(|| inherited_style(table, cell.col));
    let style = styles.id(&style_name, report);
    let Some(at) = position(Spot {
        row: table.row,
        col: cell.col,
    }) else {
        return Ok(());
    };
    if cell.rich {
        report.record(XlsxConstruct::RichText, Outcome::Dropped);
    }
    let cached = cell.value();
    let mut content = Content::Value(cached.clone());
    if let Some(attribute) = &cell.formula {
        // A span the file spells near the top of the width overflows: it
        // reads as no range, never as a wrapped one (`W306`).
        let array = (cell.matrix != (1, 1))
            .then(|| {
                Some(Spot {
                    row: table.row.checked_add(cell.matrix.1)?.checked_sub(1)?,
                    col: cell.col.checked_add(cell.matrix.0)?.checked_sub(1)?,
                })
            })
            .flatten()
            .and_then(position)
            .map(|end| CellRange::spanning(at, end));
        match formula::excel_of(attribute) {
            Some(excel) => {
                if let Ok(formula) = Formula::from_excel(&excel, array, report) {
                    content = Content::Formula { formula, cached };
                }
            }
            None => {
                if attribute.contains("'file:") || attribute.contains("'http") {
                    report.record(XlsxConstruct::ExternalLink, Outcome::Dropped);
                }
                report.record(XlsxConstruct::ForeignFormula, Outcome::Dropped);
            }
        }
    }
    if cell.span != (1, 1) {
        let end = position(Spot {
            row: table.row.saturating_add(cell.span.1 - 1),
            col: cell.col.saturating_add(cell.span.0 - 1),
        });
        if let Some(end) = end {
            table.sheet.merges.push(CellRange::spanning(at, end));
            report.record(XlsxConstruct::Merge, Outcome::Carried);
        }
    }
    let empty = matches!(content, Content::Value(Value::Empty));
    if empty && style == StyleId::DEFAULT {
        return Ok(());
    }
    if empty && cell.repeat.saturating_mul(table.row_repeat) > MAX_STYLED_RUN {
        report.record(XlsxConstruct::Style, Outcome::Dropped);
        return Ok(());
    }
    for k in 0..cell.repeat {
        let Some(at) = position(Spot {
            row: table.row,
            col: cell.col.saturating_add(k),
        }) else {
            break;
        };
        let copy = Cell {
            at,
            content: content.clone(),
            style,
        };
        *text_read = text_read.plus(copy.text_bytes());
        if *text_read > crate::MAX_TEXT_BYTES {
            return Err(ContentError::TooMuchText);
        }
        table.row_cells.push(copy);
    }
    Ok(())
}

/// A place a table names as it counts its rows and columns, which a
/// repetition can carry past the grid.
#[derive(Clone, Copy)]
struct Spot {
    row: u64,
    col: u64,
}

/// The cell at `spot`, or `None` past the grid.
fn position(spot: Spot) -> Option<CellRef> {
    let row = u32::try_from(spot.row).ok()?;
    let col = u32::try_from(spot.col).ok()?;
    CellRef::new(Pos::new(row), Pos::new(col))
}

fn finish_sheet(table: Table) -> Sheet {
    let mut sheet = table.sheet;
    sheet.cells.sort_by_key(|c| c.at);
    sheet.cells.dedup_by_key(|c| c.at);
    sheet.merges.sort();
    sheet.merges.dedup();
    sheet.column_widths.sort_by_key(|c| c.first);
    sheet.row_heights.sort_by_key(|r| r.row);
    sheet.row_heights.dedup_by_key(|r| r.row);
    sheet
}
