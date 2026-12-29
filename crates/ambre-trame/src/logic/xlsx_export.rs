//! The Excel export (`trame-import-export`).
//!
//! Part of the `TrameState` impl. This file maps the workbook onto the plain
//! model of `ambre-xlsx`, which the Office converter module writes as bytes
//! (`ambre-spec-architecture.md section 2`). No plaintext file ever reaches
//! the relay (`ZK-001`).

use super::cells::SheetLines;
use super::floating::{BookExport, Export};
use super::styles::StyleRecord;
use super::xlsx::SheetFile;
use super::xlsx_cells::{break_dangling, verbatim_formula};
use super::*;
use crate::logic::formula::text::CellText;
use crate::logic::formula::types::FormulaError;
use crate::message::{TrameConstruct, TrameReport};
use ambre_bus::interop::{Direction, Outcome};
use ambre_core::ContentHash;
use ambre_core::Payload;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::{IdxVec, Len, Pos};
use ambre_xlsx::book::{Book, BookCell, BookContent, BookSheet};
use ambre_xlsx::model as xl;
use ambre_xlsx::picture::MediaSlot;
use ambre_xlsx::report::XlsxConstruct;

/// The Excel value of an evaluated Trame value. A circular reference, which
/// Excel spells with no error, leaves as `#VALUE!` and is reported.
fn excel_value(value: &CellValue, report: &mut TrameReport) -> xl::Value {
    match value {
        CellValue::Number(n) => xl::Value::Number(*n),
        CellValue::Text(text) => xl::Value::Text(text.clone()),
        CellValue::Boolean(b) => xl::Value::Boolean(*b),
        CellValue::Empty | CellValue::Range(_) => xl::Value::Empty,
        CellValue::Error(e) => xl::Value::Error(match e {
            FormulaError::BrokenRef => xl::ErrorValue::Ref,
            FormulaError::DivisionByZero => xl::ErrorValue::DivisionByZero,
            FormulaError::TypeError => xl::ErrorValue::Value,
            FormulaError::NumError => xl::ErrorValue::Num,
            FormulaError::NaError => xl::ErrorValue::NotAvailable,
            FormulaError::NameError | FormulaError::ParseError(_) => xl::ErrorValue::Name,
            FormulaError::Blocked => xl::ErrorValue::Spill,
            FormulaError::CircularReference => {
                report.record(
                    TrameConstruct::Excel(XlsxConstruct::ErrorValue),
                    Outcome::Approximated,
                );
                xl::ErrorValue::Value
            }
        }),
    }
}

/// The Excel position of a grid position.
pub(super) fn excel_ref(at: CellPos) -> Option<ambre_xlsx::cellref::CellRef> {
    ambre_xlsx::cellref::CellRef::new(Pos::new(at.row.get()), Pos::new(at.col.get()))
}

/// The place of the style `bytes` in `book`. Each distinct style leaves once,
/// by its stored bytes.
fn style_slot(book: &mut Book, bytes: Payload<ambre_xlsx::book::StyleBytes>) -> xl::StyleId {
    let held = book.styles.iter().position(|style| *style == bytes);
    let slot = held.unwrap_or_else(|| {
        book.styles.push(bytes);
        book.styles.len() - 1
    });
    Pos::from_index(slot).map_or(xl::StyleId::DEFAULT, xl::StyleId::at)
}

/// What the export reads one sheet through.
struct ExportSheet<'a, 'l> {
    id: &'a Id<Sheet>,
    idx: Pos<EngineSheet>,
    index: &'a SheetIndex,
    lines: &'a SheetLines<'l>,
    /// Every live sheet: a qualifier naming another is a deleted sheet.
    live: &'a HashSet<Id<Sheet>>,
}

impl TrameState {
    /// Owe the converter thread the write of the workbook in `file`, once the
    /// files of its pictures came. The walk of the workbook runs now.
    ///
    /// Every sheet leaves, hidden ones hidden. Each formula leaves in its display
    /// form: each reference at its position, each sheet by its name
    /// (`TRAME-IO-017`, `TRAME-IO-048`). A reference to a deleted line or
    /// sheet leaves as `#REF!` (`TRAME-IO-018`). The export writes nothing
    /// (`TRAME-IO-047`). A form that does not encode fails.
    pub(super) fn ask_workbook_write(&mut self, file: SheetFile) -> TrameOutcome {
        let mut report = TrameReport::new(Direction::Export, file.format());
        let (book, title, media) = self.excel_workbook(&mut report);
        let filename = ambre_client_core::ExportFilename::from_title(
            title.as_ref().map_or("", SheetName::as_str),
            "workbook",
            file.extension(),
        );
        let export = BookExport {
            book,
            file,
            filename,
            report,
        };
        self.fetch_files(media, Export::Book(Box::new(export)))
    }

    /// Trame's form of the whole workbook, and the name of its first sheet,
    /// which titles the file. The module brings each name to Excel's rule
    /// and orders the cells and the sizes. The addresses name the file of each
    /// picture, which the form does not hold yet. An untouched default sheet beside
    /// other sheets is left out.
    pub(super) fn excel_workbook(
        &self,
        report: &mut TrameReport,
    ) -> (
        Book,
        Option<SheetName>,
        IdxVec<MediaSlot, Validated<ContentHash>>,
    ) {
        let names = self.sheet_names();
        let hidden = self.hidden_sheet_ids();
        let live: HashSet<Id<Sheet>> = self.all_sheet_ids().into_iter().collect();
        let lines = self.sheet_lines();
        let mut book = Book {
            sheets: Vec::new(),
            styles: vec![Payload::new(Vec::new())],
            media: ambre_core::index::IdxVec::new(),
        };
        let mut media = IdxVec::new();
        let mut title = None;
        // The default sheet of a new workbook, left empty beside imported
        // ones, is no part of the user's work. Writing it would add a sheet
        // to the file at each round trip (`TRAME-IO-082`).
        let skipped = self.untouched_default_sheet();
        for id in self.sheet_order_ids() {
            if skipped.as_ref() == Some(&id) {
                continue;
            }
            let Some(&idx) = self.engine_sheet_by_id.get(&id) else {
                continue;
            };
            let name = names
                .get(&id)
                .cloned()
                .unwrap_or_else(|| SheetName::of_id(&id));
            if title.is_none() {
                title = Some(name.clone());
            }
            let index = if id == self.active_sheet {
                self.index.clone()
            } else {
                self.build_sheet_index(&id)
            };
            let cells_map = self.sheet_map(SheetRoot::Cells, &id);
            let style_map = self.sheet_map(SheetRoot::CellStyle, &id);
            let mut places: Vec<CellPos> = Vec::new();
            let mut seen: HashSet<CellPos> = HashSet::default();
            for map in [&cells_map, &style_map] {
                if let LoroValue::Map(entries) = map.get_value() {
                    let (shown, _) = super::cells::shown_cells(&index, entries.iter());
                    places.extend(
                        shown
                            .into_iter()
                            .filter_map(|(at, _, _)| seen.insert(at).then_some(at)),
                    );
                }
            }
            let read = ExportSheet {
                id: &id,
                idx,
                index: &index,
                lines: &lines,
                live: &live,
            };
            let tables = self.pivot_file_cells(idx, &index, |at| {
                match super::cells::cell_value(&style_map, &index, at) {
                    Some(LoroValue::Binary(bytes)) => StyleRecord::decode(&bytes),
                    _ => None,
                }
                .unwrap_or_default()
            });
            let pivots = self.exported_pivots(
                idx,
                &tables,
                |sheet| {
                    names
                        .get(sheet)
                        .cloned()
                        .unwrap_or_else(|| SheetName::of_id(sheet))
                        .as_str()
                        .to_owned()
                },
                report,
            );
            let of_tables: HashSet<CellPos> = tables.iter().map(|cell| cell.at).collect();
            let mut cells = Vec::with_capacity(places.len() + tables.len());
            for at in places.into_iter().filter(|at| !of_tables.contains(at)) {
                let Some(excel_at) = excel_ref(at) else {
                    continue;
                };
                let style = match super::cells::cell_value(&style_map, &index, at) {
                    Some(LoroValue::Binary(bytes)) => {
                        style_slot(&mut book, Payload::new(bytes.to_vec()))
                    }
                    _ => xl::StyleId::DEFAULT,
                };
                let raw = match super::cells::cell_value(&cells_map, &index, at) {
                    Some(LoroValue::String(s)) => CellText::new(s.to_string()),
                    _ => CellText::default(),
                };
                cells.push(BookCell {
                    at: excel_at,
                    content: self.excel_content(&read, at, raw, report),
                    style,
                });
            }
            for cell in tables {
                let Some(at) = excel_ref(cell.at) else {
                    continue;
                };
                let style = Payload::new(postcard::to_allocvec(&cell.style).unwrap_or_default());
                cells.push(BookCell {
                    at,
                    // A value alone, with no formula to work it out again.
                    content: BookContent::Formula {
                        trame: None,
                        excel: None,
                        cached: excel_value(&cell.value, report),
                    },
                    style: style_slot(&mut book, style),
                });
            }
            book.sheets.push(BookSheet {
                name: name.as_str().to_owned(),
                visibility: if hidden.contains(&id) {
                    xl::Visibility::Hidden
                } else {
                    xl::Visibility::Visible
                },
                cells,
                merges: self
                    .resolved_merges(&id, &index)
                    .into_iter()
                    .filter_map(|r| {
                        Some(ambre_xlsx::cellref::CellRange::spanning(
                            excel_ref(r.top_left)?,
                            excel_ref(r.bottom_right)?,
                        ))
                    })
                    .collect(),
                column_widths: self.excel_widths(&id, &index),
                row_heights: self.excel_heights(&id, &index),
                validations: self.excel_validations(&id, &index, report),
                conditional_formats: self.excel_conditions(&read, report),
                frozen: {
                    let pane = self.frozen_pane(&id);
                    xl::FrozenPane {
                        rows: Len::new(pane.rows.get()),
                        cols: Len::new(pane.cols.get()),
                    }
                },
                notes: self.excel_notes(&id, &index),
                links: self.excel_links(&id, &index),
                floating: self.exported_objects(&id, &index, &lines, &mut media, report),
                pivots,
            });
        }
        (book, title, media)
    }

    /// The data validations of `id` as Excel states them (`TRAME-IO-118`).
    /// An exclusive range closed on both sides leaves with its ends admitted,
    /// and is reported approximated (`TRAME-IO-119`).
    fn excel_validations(
        &self,
        id: &Id<Sheet>,
        index: &SheetIndex,
        report: &mut TrameReport,
    ) -> Vec<ambre_xlsx::rules::DataValidation> {
        let mut widened = 0;
        let rules = self
            .validations_of(id, index)
            .iter()
            .filter_map(|rule| {
                super::xlsx_rules::excel_validation(rule, &|id| {
                    self.sheet_id_to_name.get(id).map(|n| n.as_str().to_owned())
                })
            })
            .map(|(rule, fidelity)| {
                widened += usize::from(fidelity == super::xlsx_rules::Fidelity::EndsAdmitted);
                rule
            })
            .collect();
        report.record_count(
            TrameConstruct::Excel(XlsxConstruct::DataValidation),
            Outcome::Approximated,
            ambre_core::Count::<ambre_bus::interop::Occurrences>::of(widened),
        );
        rules
    }

    /// The conditional formats of `sheet` as Excel states them, ranked in
    /// the order Trame applies them. A rule a formula of which no longer
    /// parses is dropped and counted (`TRAME-IO-123`).
    fn excel_conditions(
        &self,
        sheet: &ExportSheet<'_, '_>,
        report: &mut TrameReport,
    ) -> Vec<ambre_xlsx::conditional::ConditionalFormat> {
        let excel_formula = |stored: &str| -> Option<String> {
            let raw = CellText::<StoredForm>::new(stored.to_owned());
            let display = self.formula_display(&raw, sheet.id, sheet.lines);
            let ast = parse_formula(display.formula_body()?).ok()?;
            let text = format!("={}", render::render(&break_dangling(ast, sheet.live)));
            let formula = ambre_xlsx::formula::Formula::from_ambre(&text).ok()?;
            Some(formula.excel().to_owned())
        };
        let rules = self.cond_formats_of(sheet.id, sheet.index);
        let mut written = Vec::with_capacity(rules.len());
        for rule in &rules {
            let outcome = super::xlsx_conditions::excel_outcome(&rule.rule);
            let rank = u32::try_from(written.len() + 1).unwrap_or(u32::MAX);
            match super::xlsx_conditions::excel_condition(rule, rank, &excel_formula) {
                Some(excel) => {
                    written.push(excel);
                    if outcome == Outcome::Approximated {
                        report.record(
                            TrameConstruct::Excel(XlsxConstruct::ConditionalFormat),
                            outcome,
                        );
                    }
                }
                None => report.record(
                    TrameConstruct::Excel(XlsxConstruct::ConditionalFormat),
                    Outcome::Dropped,
                ),
            }
        }
        written
    }

    /// Trame's form of the cell `at` of `sheet`, from its raw text.
    fn excel_content(
        &self,
        sheet: &ExportSheet<'_, '_>,
        at: CellPos,
        raw: CellText<StoredForm>,
        report: &mut TrameReport,
    ) -> BookContent {
        let ExportSheet {
            id,
            idx,
            index,
            lines,
            live,
        } = sheet;
        if let Some(excel) = verbatim_formula(&raw) {
            // A peer can store any text behind the marker. One that reaches
            // past the workbook leaves as the text the cell shows, so no
            // desktop spreadsheet runs it (`TRAME-IO-106`, audit `W465`). The
            // report names each one, so the user knows (`TRAME-IO-109`).
            if reaches_out(excel) {
                report.record(
                    TrameConstruct::Excel(XlsxConstruct::ForeignFormula),
                    Outcome::Approximated,
                );
                // Behind the quote prefix, the text is never read again as a
                // formula, here or after an import (`TRAME-IO-110`).
                return BookContent::Literal(format!("{}={excel}", ambre_xlsx::book::QUOTE_PREFIX));
            }
            // Restored as it came, byte for byte (`TRAME-IO-011`).
            return BookContent::Formula {
                trame: None,
                excel: Validated::parse(excel.to_owned()).ok(),
                cached: xl::Value::Empty,
            };
        }
        if !raw.is_formula() {
            return BookContent::Literal(raw.into_string());
        }
        let display = self.formula_display(&raw, id, lines);
        let text = match display.formula_body().map(parse_formula) {
            Some(Ok(ast)) => format!("={}", render::render(&break_dangling(ast, live))),
            _ => display.as_str().to_owned(),
        };
        let cached = index
            .resolve(at)
            .and_then(|(rl, cl)| self.engine.evaluated_value(CellId::bound(*idx, rl, cl)))
            .map_or(xl::Value::Empty, |v| excel_value(&v, report));
        BookContent::Formula {
            trame: Validated::parse(text).ok(),
            excel: None,
            cached,
        }
    }

    /// The column widths `col_widths_{sheet}` stores for the sheet `id`, one
    /// entry per column.
    /// The notes of sheet `id`, one per cell that holds a thread
    /// (`TRAME-IO-112`). Each reply is a line under its author, the threads of
    /// one cell in id order. A thread without a cell leaves no note
    /// (`TRAME-IO-113`).
    fn excel_notes(&self, id: &Id<Sheet>, index: &SheetIndex) -> Vec<xl::Note> {
        let mut notes: Vec<xl::Note> = Vec::new();
        for thread in self.threads_of(id, index) {
            let Some(at) = thread.at.and_then(excel_ref) else {
                continue;
            };
            let name = |reply: &crate::message::CellReply| {
                reply
                    .author
                    .as_ref()
                    .map(|n| n.as_str().to_owned())
                    .unwrap_or_default()
            };
            let lines: Vec<String> = thread
                .replies
                .iter()
                .map(|reply| format!("{}:\n{}", name(reply), reply.text))
                .collect();
            if lines.is_empty() {
                continue;
            }
            let text = lines.join("\n");
            match notes.iter_mut().find(|note| note.at == at) {
                Some(note) => {
                    note.text.push_str("\n\n");
                    note.text.push_str(&text);
                }
                None => {
                    // The note names the author of its first reply. Excel
                    // opens a note with that line, and an import strips it.
                    let author = thread.replies.first().map(name).unwrap_or_default();
                    notes.push(xl::Note { at, author, text });
                }
            }
        }
        notes
    }

    fn excel_widths(&self, id: &Id<Sheet>, index: &SheetIndex) -> Vec<xl::ColumnWidth> {
        let LoroValue::Map(widths) = self.sheet_map(SheetRoot::ColWidths, id).get_value() else {
            return Vec::new();
        };
        widths
            .iter()
            .filter_map(|(key, value)| {
                let col = Pos::new(index.col_pos(&Uid::parse(key)?)?.get());
                Some(xl::ColumnWidth {
                    first: col,
                    last: col,
                    width: super::metrics::COL_SIZES.read(value)?,
                })
            })
            .collect()
    }

    /// The row heights `row_heights_{sheet}` stores for the sheet `id`.
    fn excel_heights(&self, id: &Id<Sheet>, index: &SheetIndex) -> Vec<xl::RowHeight> {
        let LoroValue::Map(heights) = self.sheet_map(SheetRoot::RowHeights, id).get_value() else {
            return Vec::new();
        };
        heights
            .iter()
            .filter_map(|(key, value)| {
                Some(xl::RowHeight {
                    row: Pos::new(index.row_pos(&Uid::parse(key)?)?.get()),
                    height: super::metrics::ROW_SIZES.read(value)?,
                })
            })
            .collect()
    }
}

/// The functions of a desktop spreadsheet that reach past the workbook: a
/// fetch, a server, a library call or a link. Ambre runs none of them.
const OUTSIDE_CALLS: [&str; 8] = [
    "WEBSERVICE",
    "RTD",
    "CALL",
    "REGISTER",
    "REGISTER.ID",
    "EXEC",
    "HYPERLINK",
    "IMAGE",
];

/// Whether the Excel formula `excel` reaches past the workbook. It does
/// through a call of [`OUTSIDE_CALLS`], a dynamic data exchange (`|`) or a
/// link to another workbook, which a part stores as `[1]`. A table column, `T[Col]`, stays
/// inside. The text between double quotes is skipped, so a string that names
/// one of them is no call.
pub(super) fn reaches_out(excel: &str) -> bool {
    let mut outside = excel.split('"').step_by(2);
    outside.any(|code| {
        let linked = code
            .split('[')
            .skip(1)
            .any(|after| after.starts_with(|c: char| c.is_ascii_digit()));
        if linked || code.contains('|') {
            return true;
        }
        let upper = code.to_ascii_uppercase();
        let mut rest = upper.as_str();
        while let Some(open) = rest.find('(') {
            let head = rest.get(..open).unwrap_or_default();
            let name = head
                .rsplit(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_')))
                .next()
                .unwrap_or_default();
            let name = name.strip_prefix("_XLFN.").unwrap_or(name);
            if OUTSIDE_CALLS.contains(&name) {
                return true;
            }
            rest = rest.get(open + 1..).unwrap_or_default();
        }
        false
    })
}

#[cfg(test)]
#[path = "xlsx_export_tests.rs"]
mod tests;
