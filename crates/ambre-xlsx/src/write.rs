//! The writer: a [`Workbook`] into the bytes of an xlsx package.
//!
//! The package holds the parts Excel needs and nothing else: the workbook,
//! one worksheet per sheet, the styles and the shared strings. No timestamp
//! enters it, so one workbook always writes the same bytes.

use std::collections::HashMap;
use std::fmt::Write as _;

use ambre_core::{Count, Payload};

use crate::cellref::CellRef;
use crate::conditional::{Condition, ConditionalFormat, Highlight};
use crate::formula::Formula;
use crate::model::{Cell, Content, FrozenPane, Sheet, Value, Visibility, Workbook};
use crate::opc::{self, PackageWriter, PartName, RelKind, RelTarget};
use crate::read::{column_width_attr, row_height_attr};
use crate::report::{Outcome, Report, XlsxConstruct};
use crate::rules::{CompareOp, DataValidation, ValidationRule, list_formula};
use crate::{Exported, XlsxError, styles, xml};

const MAIN_NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

const WORKBOOK_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml";
const WORKSHEET_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml";
const STYLES_TYPE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml";
const STRINGS_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml";

const WORKSHEET_REL: RelKind =
    RelKind::new("http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet");
const STYLES_REL: RelKind =
    RelKind::new("http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles");
const THEME_TYPE: &str = "application/vnd.openxmlformats-officedocument.theme+xml";
const THEME_REL: RelKind =
    RelKind::new("http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme");
const STRINGS_REL: RelKind = RelKind::new(
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings",
);
const COMMENTS_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml";
const VML_TYPE: &str = "application/vnd.openxmlformats-officedocument.vmlDrawing";
const COMMENTS_REL: RelKind =
    RelKind::new("http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments");
const VML_REL: RelKind =
    RelKind::new("http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing");
const HYPERLINK_REL: RelKind =
    RelKind::new("http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink");

/// The shared strings of a written workbook, each text once.
#[derive(Default)]
struct Strings {
    index: HashMap<String, usize>,
    list: Vec<String>,
    uses: usize,
}

impl Strings {
    fn intern(&mut self, text: &str) -> usize {
        self.uses += 1;
        if let Some(&at) = self.index.get(text) {
            return at;
        }
        let at = self.list.len();
        self.index.insert(text.to_owned(), at);
        self.list.push(text.to_owned());
        at
    }
}

/// Write `workbook` as an xlsx package.
pub(crate) fn write(workbook: &Workbook) -> Result<Exported, XlsxError> {
    if workbook.sheets.is_empty() {
        return Err(XlsxError::NoSheet);
    }
    let mut seen: Vec<String> = Vec::new();
    for sheet in &workbook.sheets {
        let folded = sheet.name.as_str().to_lowercase();
        if seen.contains(&folded) {
            return Err(XlsxError::DuplicateSheetName(sheet.name.clone()));
        }
        seen.push(folded);
    }
    let mut report = Report::default();
    let mut package = PackageWriter::new();
    let main = part("xl/workbook.xml")?;
    package.relate(
        &opc::root(),
        RelKind::OFFICE_DOCUMENT,
        RelTarget::Part(main.clone()),
    );

    // Excel opens on a visible tab: a workbook whose every sheet is hidden
    // shows its first one.
    let first_visible = workbook
        .sheets
        .iter()
        .position(|s| s.visibility == Visibility::Visible);
    if first_visible.is_none() {
        report.record(XlsxConstruct::HiddenSheet, Outcome::Approximated);
    }
    let active = first_visible.unwrap_or(0);

    let mut strings = Strings::default();
    let mut dxfs: Vec<Highlight> = Vec::new();
    let mut charts = Count::ZERO;
    let mut sheet_entries = String::new();
    for (n, sheet) in workbook.sheets.iter().enumerate() {
        let name = part(&format!("xl/worksheets/sheet{}.xml", n + 1))?;
        let tab = if n == active {
            Tab::Selected
        } else {
            Tab::Background
        };
        let drawing = notes_parts(&mut package, &name, sheet, n + 1, &mut report)?;
        let links = link_rels(&mut package, &name, sheet, &mut report);
        let floating = crate::drawing::write(
            &mut package,
            &name,
            &sheet.floating,
            &mut charts,
            &mut report,
        )?;
        let related = Related {
            drawing,
            floating,
            links,
        };
        let written = Written {
            strings: &mut strings,
            dxfs: &mut dxfs,
        };
        let xml = sheet_xml(sheet, tab, &related, workbook, written, &mut report);
        package.part(
            name.clone(),
            Some(WORKSHEET_TYPE),
            Payload::new(xml.into_bytes()),
        );
        let id = package.relate(&main, WORKSHEET_REL, RelTarget::Part(name));
        let id = id.as_str();
        let hidden = sheet.visibility == Visibility::Hidden && n != active;
        if hidden {
            report.record(XlsxConstruct::HiddenSheet, Outcome::Carried);
        }
        let _ = write!(
            sheet_entries,
            "<sheet name=\"{}\" sheetId=\"{}\"{} r:id=\"{id}\"/>",
            xml::escape(sheet.name.as_str()),
            n + 1,
            if hidden { " state=\"hidden\"" } else { "" },
        );
    }

    let styles_part = part("xl/styles.xml")?;
    let styles = if workbook.styles.is_empty() {
        vec![crate::model::CellStyle::default()]
    } else {
        workbook.styles.clone()
    };
    package.part(
        styles_part.clone(),
        Some(STYLES_TYPE),
        Payload::new(styles::write(&styles, &dxfs, &mut report).into_bytes()),
    );
    package.relate(&main, STYLES_REL, RelTarget::Part(styles_part));
    report.record_count(
        XlsxConstruct::Style,
        Outcome::Carried,
        Count::of(styles.len().saturating_sub(1)),
    );

    if charts > Count::ZERO {
        let theme = part("xl/theme/theme1.xml")?;
        let bytes = ambre_chart_codec::THEME.as_bytes().to_vec();
        package.part(theme.clone(), Some(THEME_TYPE), Payload::new(bytes));
        package.relate(&main, THEME_REL, RelTarget::Part(theme));
    }

    if !strings.list.is_empty() {
        let strings_part = part("xl/sharedStrings.xml")?;
        package.part(
            strings_part.clone(),
            Some(STRINGS_TYPE),
            Payload::new(strings_xml(&strings).into_bytes()),
        );
        package.relate(&main, STRINGS_REL, RelTarget::Part(strings_part));
    }

    let workbook_xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <workbook xmlns=\"{MAIN_NS}\" xmlns:r=\"{REL_NS}\">\
         <bookViews><workbookView activeTab=\"{active}\"/></bookViews>\
         <sheets>{sheet_entries}</sheets>\
         <calcPr calcId=\"191029\" fullCalcOnLoad=\"1\"/></workbook>"
    );
    package.part(
        main,
        Some(WORKBOOK_TYPE),
        Payload::new(workbook_xml.into_bytes()),
    );

    report.record_count(
        XlsxConstruct::Sheet,
        Outcome::Carried,
        Count::of(workbook.sheets.len()),
    );
    let bytes = package.finish().map_err(XlsxError::Package)?;
    Ok(Exported {
        bytes: bytes.into_role(),
        report,
    })
}

pub(crate) fn part(name: &str) -> Result<PartName, XlsxError> {
    PartName::new(name).ok_or(XlsxError::NotAWorkbook)
}

/// Whether a sheet's tab is the one Excel opens on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Background,
    Selected,
}

/// Append the sheet view of the worksheet part to `out`: whether its tab is
/// selected, and its frozen pane when it freezes one. The pane that scrolls
/// on both axes is the bottom-right one, so Excel names the active pane
/// after the axes that hold a frozen band.
fn sheet_view_xml(out: &mut String, frozen: FrozenPane, tab: Tab, report: &mut Report) {
    let selected = match tab {
        Tab::Background => "",
        Tab::Selected => " tabSelected=\"1\"",
    };
    if frozen.is_none() {
        let _ = write!(
            out,
            "<sheetViews><sheetView{selected} workbookViewId=\"0\"/></sheetViews>"
        );
        return;
    }
    let active = match (frozen.rows.is_zero(), frozen.cols.is_zero()) {
        (false, false) => "bottomRight",
        (false, true) => "bottomLeft",
        _ => "topRight",
    };
    let top_left = CellRef {
        row: frozen.rows.as_end(),
        col: frozen.cols.as_end(),
    };
    let _ = write!(
        out,
        "<sheetViews><sheetView{selected} workbookViewId=\"0\"><pane"
    );
    if !frozen.cols.is_zero() {
        let _ = write!(out, " xSplit=\"{}\"", frozen.cols.get());
    }
    if !frozen.rows.is_zero() {
        let _ = write!(out, " ySplit=\"{}\"", frozen.rows.get());
    }
    let _ = write!(
        out,
        " topLeftCell=\"{top_left}\" activePane=\"{active}\" state=\"frozen\"/></sheetView></sheetViews>"
    );
    report.record(XlsxConstruct::FrozenPane, Outcome::Carried);
}

/// Add the comments part and the VML drawing of the notes of `sheet`, the
/// sheet numbered `number`, related to its part `name`. Answers the id the
/// worksheet names its drawing by, `None` for a sheet with no note.
fn notes_parts(
    package: &mut PackageWriter,
    name: &PartName,
    sheet: &Sheet,
    number: usize,
    report: &mut Report,
) -> Result<Option<opc::RelId>, XlsxError> {
    if sheet.notes.is_empty() {
        return Ok(None);
    }
    let comments = part(&format!("xl/comments{number}.xml"))?;
    let vml = part(&format!("xl/drawings/vmlDrawing{number}.vml"))?;
    package.part(
        comments.clone(),
        Some(COMMENTS_TYPE),
        Payload::new(crate::notes::comments_xml(&sheet.notes).into_bytes()),
    );
    package.part(
        vml.clone(),
        Some(VML_TYPE),
        Payload::new(crate::notes::vml_xml(&sheet.notes, number).into_bytes()),
    );
    package.relate(name, COMMENTS_REL, RelTarget::Part(comments));
    let id = package.relate(name, VML_REL, RelTarget::Part(vml));
    report.record_count(
        XlsxConstruct::Comment,
        Outcome::Carried,
        Count::of(sheet.notes.len()),
    );
    Ok(Some(id))
}

/// What a worksheet names by the id of a relationship of its part.
struct Related {
    /// The VML drawing of its notes, when it holds any.
    drawing: Option<opc::RelId>,
    /// The drawing of the charts over its cells, when it holds any.
    floating: Option<opc::RelId>,
    /// Each link, and the relationship that holds its address.
    links: Vec<(crate::cellref::CellRef, opc::RelId)>,
}

/// Relate the address of each link of `sheet` to its part `name`, an
/// external target. The address leaves as the document holds it: the file
/// carries it, and a reader of the file decides what it opens.
fn link_rels(
    package: &mut PackageWriter,
    name: &PartName,
    sheet: &Sheet,
    report: &mut Report,
) -> Vec<(crate::cellref::CellRef, opc::RelId)> {
    report.record_count(
        XlsxConstruct::Hyperlink,
        Outcome::Carried,
        Count::of(sheet.links.len()),
    );
    sheet
        .links
        .iter()
        .map(|link| {
            let target = RelTarget::External(link.address.clone());
            (link.at, package.relate(name, HYPERLINK_REL, target))
        })
        .collect()
}

/// What the sheets of one workbook gather for the parts written after them.
struct Written<'a> {
    strings: &'a mut Strings,
    /// The styles of the conditional formats, each once: its place is its
    /// `dxfId`.
    dxfs: &'a mut Vec<Highlight>,
}

/// The worksheet part of `sheet`, with what it names by relationship.
fn sheet_xml(
    sheet: &Sheet,
    tab: Tab,
    related: &Related,
    workbook: &Workbook,
    written: Written<'_>,
    report: &mut Report,
) -> String {
    let Written { strings, dxfs } = written;
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <worksheet xmlns=\"{MAIN_NS}\" xmlns:r=\"{REL_NS}\">"
    );
    if let (Some(first), Some(last)) = (sheet.cells.first(), sheet.cells.last()) {
        let (top, bottom) = (first.at.row, last.at.row);
        let left = sheet
            .cells
            .iter()
            .map(|c| c.at.col)
            .min()
            .unwrap_or(first.at.col);
        let right = sheet
            .cells
            .iter()
            .map(|c| c.at.col)
            .max()
            .unwrap_or(last.at.col);
        let range = crate::cellref::CellRange::spanning(
            crate::cellref::CellRef {
                row: top,
                col: left,
            },
            crate::cellref::CellRef {
                row: bottom,
                col: right,
            },
        );
        let _ = write!(out, "<dimension ref=\"{range}\"/>");
    }
    sheet_view_xml(&mut out, sheet.frozen, tab, report);
    out.push_str("<sheetFormatPr defaultRowHeight=\"15\"/>");
    if !sheet.column_widths.is_empty() {
        out.push_str("<cols>");
        for c in &sheet.column_widths {
            let _ = write!(
                out,
                "<col min=\"{}\" max=\"{}\" width=\"{}\" customWidth=\"1\"/>",
                u64::from(c.first.get()) + 1,
                u64::from(c.last.get()) + 1,
                column_width_attr(c.width)
            );
            report.record(XlsxConstruct::ColumnWidth, Outcome::Carried);
        }
        out.push_str("</cols>");
    }
    out.push_str("<sheetData>");
    let mut heights = sheet.row_heights.iter().peekable();
    let mut cells = sheet.cells.iter().peekable();
    loop {
        let next_cell_row = cells.peek().map(|c| c.at.row);
        let next_height_row = heights.peek().map(|h| h.row);
        let row = match (next_cell_row, next_height_row) {
            (None, None) => break,
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
        };
        let _ = write!(out, "<row r=\"{}\"", u64::from(row.get()) + 1);
        if let Some(h) = heights.next_if(|h| h.row == row) {
            let _ = write!(
                out,
                " ht=\"{}\" customHeight=\"1\"",
                row_height_attr(h.height)
            );
            report.record(XlsxConstruct::RowHeight, Outcome::Carried);
        }
        out.push('>');
        while let Some(cell) = cells.next_if(|c| c.at.row == row) {
            cell_xml(&mut out, cell, workbook, strings, report);
        }
        out.push_str("</row>");
    }
    out.push_str("</sheetData>");
    if !sheet.merges.is_empty() {
        let _ = write!(out, "<mergeCells count=\"{}\">", sheet.merges.len());
        for m in &sheet.merges {
            let _ = write!(out, "<mergeCell ref=\"{m}\"/>");
            report.record(XlsxConstruct::Merge, Outcome::Carried);
        }
        out.push_str("</mergeCells>");
    }
    conditional_xml(&mut out, &sheet.conditional_formats, dxfs, report);
    validations_xml(&mut out, &sheet.validations, report);
    if !related.links.is_empty() {
        out.push_str("<hyperlinks>");
        for (at, id) in &related.links {
            let _ = write!(out, "<hyperlink ref=\"{at}\" r:id=\"{}\"/>", id.as_str());
        }
        out.push_str("</hyperlinks>");
    }
    out.push_str(
        "<pageMargins left=\"0.7\" right=\"0.7\" top=\"0.75\" bottom=\"0.75\" header=\"0.3\" footer=\"0.3\"/>",
    );
    if let Some(id) = &related.floating {
        let _ = write!(out, "<drawing r:id=\"{}\"/>", id.as_str());
    }
    if let Some(id) = &related.drawing {
        let _ = write!(out, "<legacyDrawing r:id=\"{}\"/>", id.as_str());
    }
    out.push_str("</worksheet>");
    out
}

/// The `conditionalFormatting` elements of a sheet, after its merges, as the
/// schema orders them. Each rule stops the rules after it when it holds:
/// Trame draws the first rule that matches. Each style joins `dxfs` once. A
/// rule with no range is dropped and counted.
fn conditional_xml(
    out: &mut String,
    rules: &[ConditionalFormat],
    dxfs: &mut Vec<Highlight>,
    report: &mut Report,
) {
    for rule in rules {
        let Some(anchor) = rule.ranges.first().map(|r| r.first()) else {
            report.record(XlsxConstruct::ConditionalFormat, Outcome::Dropped);
            continue;
        };
        let dxf = dxfs
            .iter()
            .position(|d| *d == rule.highlight)
            .unwrap_or_else(|| {
                dxfs.push(rule.highlight);
                dxfs.len() - 1
            });
        let sqref: Vec<String> = rule.ranges.iter().map(ToString::to_string).collect();
        let (kind, formulas): (&str, Vec<String>) = match &rule.test {
            Condition::Compare { op, first, second } => {
                let mut operands = vec![first.clone()];
                if op.is_range() {
                    operands.push(second.clone());
                }
                ("cellIs", operands)
            }
            Condition::Contains(_) => ("containsText", Vec::new()),
            Condition::BeginsWith(_) => ("beginsWith", Vec::new()),
            Condition::Expression(formula) => ("expression", vec![formula.clone()]),
            Condition::Blank => ("containsBlanks", Vec::new()),
            Condition::NotBlank => ("notContainsBlanks", Vec::new()),
            Condition::Error => ("containsErrors", Vec::new()),
        };
        let _ = write!(
            out,
            "<conditionalFormatting sqref=\"{}\"><cfRule type=\"{kind}\" dxfId=\"{dxf}\" priority=\"{}\" stopIfTrue=\"1\"",
            sqref.join(" "),
            rule.priority
        );
        match &rule.test {
            Condition::Compare { op, .. } => {
                let _ = write!(out, " operator=\"{}\"", op.word());
            }
            Condition::Contains(text) => {
                let _ = write!(
                    out,
                    " operator=\"containsText\" text=\"{}\"",
                    xml::escape(text)
                );
            }
            Condition::BeginsWith(text) => {
                let _ = write!(
                    out,
                    " operator=\"beginsWith\" text=\"{}\"",
                    xml::escape(text)
                );
            }
            _ => {}
        }
        out.push('>');
        for formula in formulas
            .iter()
            .chain(rule.test.implied_formula(anchor).iter())
        {
            let _ = write!(out, "<formula>{}</formula>", xml::escape(formula));
        }
        out.push_str("</cfRule></conditionalFormatting>");
        report.record(XlsxConstruct::ConditionalFormat, Outcome::Carried);
    }
}

/// The `dataValidations` element of a sheet, after its merges, as the
/// schema orders them. A list value that holds a comma or a quote has no
/// spelling, so its rule is dropped and counted.
fn validations_xml(out: &mut String, rules: &[DataValidation], report: &mut Report) {
    let written: Vec<(&DataValidation, String, Option<String>)> = rules
        .iter()
        .filter_map(|rule| {
            let operands = match &rule.rule {
                ValidationRule::List(values) => list_formula(values).map(|f| (f, None)),
                ValidationRule::ListRef(reference) => Some((reference.clone(), None)),
                ValidationRule::Decimal(c)
                | ValidationRule::Whole(c)
                | ValidationRule::TextLength(c)
                | ValidationRule::Date(c) => {
                    let second = (c.op == CompareOp::Between).then(|| c.second.to_string());
                    Some((c.first.to_string(), second))
                }
            };
            if operands.is_none() {
                report.record(XlsxConstruct::DataValidation, Outcome::Dropped);
            }
            operands.map(|(first, second)| (rule, first, second))
        })
        .collect();
    if written.is_empty() {
        return;
    }
    let _ = write!(out, "<dataValidations count=\"{}\">", written.len());
    for (rule, first, second) in written {
        let (kind, op) = match &rule.rule {
            ValidationRule::List(_) | ValidationRule::ListRef(_) => ("list", None),
            ValidationRule::Date(c) => ("date", Some(c.op)),
            ValidationRule::Decimal(c) => ("decimal", Some(c.op)),
            ValidationRule::Whole(c) => ("whole", Some(c.op)),
            ValidationRule::TextLength(c) => ("textLength", Some(c.op)),
        };
        let sqref: Vec<String> = rule.ranges.iter().map(ToString::to_string).collect();
        let _ = write!(out, "<dataValidation type=\"{kind}\"");
        if let Some(op) = op {
            let _ = write!(out, " operator=\"{}\"", op.word());
        }
        let _ = write!(
            out,
            " errorStyle=\"{}\" allowBlank=\"1\" showErrorMessage=\"1\"",
            rule.on_invalid.word()
        );
        if !rule.message.is_empty() {
            let _ = write!(out, " error=\"{}\"", xml::escape(&rule.message));
        }
        let _ = write!(
            out,
            " sqref=\"{}\"><formula1>{}</formula1>",
            sqref.join(" "),
            xml::escape(&first)
        );
        if let Some(second) = second {
            let _ = write!(out, "<formula2>{second}</formula2>");
        }
        out.push_str("</dataValidation>");
        report.record(XlsxConstruct::DataValidation, Outcome::Carried);
    }
    out.push_str("</dataValidations>");
}

/// One `c` element.
fn cell_xml(
    out: &mut String,
    cell: &Cell,
    workbook: &Workbook,
    strings: &mut Strings,
    report: &mut Report,
) {
    let style = cell.style.slot().get();
    let style_attr = if style == 0 || style as usize >= workbook.styles.len() {
        String::new()
    } else {
        format!(" s=\"{style}\"")
    };
    report.record(XlsxConstruct::Cell, Outcome::Carried);
    match &cell.content {
        Content::Value(value) => value_cell_xml(out, cell, &style_attr, value, strings),
        Content::TrameFormula { formula, cached } => match Formula::from_ambre(formula.as_str()) {
            Ok(formula) => formula_xml(out, cell, &style_attr, &formula, cached, strings, report),
            // A Trame text whose Excel spelling passes the cap of the format
            // leaves as its value, and the report names the loss.
            Err(_) => {
                report.record(XlsxConstruct::Formula, Outcome::Approximated);
                value_cell_xml(out, cell, &style_attr, cached, strings);
            }
        },
        Content::Formula { formula, cached } => {
            formula_xml(out, cell, &style_attr, formula, cached, strings, report);
        }
    }
}

/// One `c` element that holds a value.
fn value_cell_xml(
    out: &mut String,
    cell: &Cell,
    style_attr: &str,
    value: &Value,
    strings: &mut Strings,
) {
    let (t, v) = value_xml(value, strings, ValueSlot::Typed);
    let _ = write!(out, "<c r=\"{}\"{style_attr}{t}", cell.at);
    match v {
        Some(v) => {
            let _ = write!(out, "><v>{v}</v></c>");
        }
        None => out.push_str("/>"),
    }
}

/// One `c` element that holds a formula and its last value.
fn formula_xml(
    out: &mut String,
    cell: &Cell,
    style_attr: &str,
    formula: &Formula,
    cached: &Value,
    strings: &mut Strings,
    report: &mut Report,
) {
    {
        {
            let (t, v) = value_xml(cached, strings, ValueSlot::FormulaResult);
            let _ = write!(out, "<c r=\"{}\"{style_attr}{t}>", cell.at);
            match formula.array() {
                Some(range) => {
                    let _ = write!(out, "<f t=\"array\" ref=\"{range}\">");
                }
                None => out.push_str("<f>"),
            }
            out.push_str(&xml::escape(formula.excel()));
            out.push_str("</f>");
            if let Some(v) = v {
                let _ = write!(out, "<v>{v}</v>");
            }
            out.push_str("</c>");
            let construct = if formula.ambre().is_some() {
                XlsxConstruct::Formula
            } else {
                XlsxConstruct::ForeignFormula
            };
            report.record(construct, Outcome::Carried);
        }
    }
}

/// Where a value sits: as the cell's own value, or as a formula's result.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ValueSlot {
    Typed,
    FormulaResult,
}

/// The `t` attribute and the `v` text of a value.
fn value_xml(
    value: &Value,
    strings: &mut Strings,
    slot: ValueSlot,
) -> (&'static str, Option<String>) {
    match value {
        Value::Empty => ("", None),
        Value::Number(n) if n.is_finite() => ("", Some(n.to_string())),
        Value::Number(_) => (" t=\"e\"", Some("#NUM!".to_owned())),
        Value::Text(text) => match slot {
            ValueSlot::Typed => (" t=\"s\"", Some(strings.intern(text).to_string())),
            ValueSlot::FormulaResult => (" t=\"str\"", Some(xml::escape(text).into_owned())),
        },
        Value::Boolean(b) => (" t=\"b\"", Some(if *b { "1" } else { "0" }.to_owned())),
        Value::Error(e) => (" t=\"e\"", Some(xml::escape(e.code()).into_owned())),
    }
}

fn strings_xml(strings: &Strings) -> String {
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <sst xmlns=\"{MAIN_NS}\" count=\"{}\" uniqueCount=\"{}\">",
        strings.uses,
        strings.list.len()
    );
    for text in &strings.list {
        let keep_space =
            text.starts_with(char::is_whitespace) || text.ends_with(char::is_whitespace);
        let _ = write!(
            out,
            "<si><t{}>{}</t></si>",
            if keep_space {
                " xml:space=\"preserve\""
            } else {
                ""
            },
            xml::escape(text)
        );
    }
    out.push_str("</sst>");
    out
}
