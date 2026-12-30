// ambre-trame/src/logic/clipboard.rs
//
// Copy and paste of a range (`trame-clipboard`).
//
// A grid copy reaches the Logic thread: the UI sends `CopyRange`, and
// `copy_range` reads the whole selection from the document, never a viewport.
// Only an in-cell text selection is copied on the UI thread alone. A paste also
// runs here: reindexing a formula's relative references and applying styles
// both need the document model the UI does not hold. The paste of a cut moves
// its block instead (`cut`).
//
// Submodule of `logic`, so it reaches the parent's private items through
// `use super::*`.

use super::*;
use crate::logic::formula::shift::shift_formula;
use crate::logic::formula::text::CellText;
use crate::logic::formula::turn::turn_formula;
use crate::message::PayloadOrigin;
use ambre_core::CellsPart;
use ambre_core::Flag as _;

ambre_core::define_flag! {
    /// Whether pasted cells bring their format.
    enum PastedFormat {
        /// The destination keeps its own.
        Kept,
        /// The format comes with the cell.
        Brought,
    }
}

impl TrameState {
    /// Paste `payload` with its top-left landing on `target`
    /// (`trame-clipboard`). Each pasted cell lands `(dr, dc)` from it.
    ///
    /// A formula's relative references shift by the same `(target - src)`
    /// offset, and an anchored axis stays (`TRAME-367`). The carried
    /// [`CellStyle`] (plus bold/italic) is written verbatim.
    ///
    /// The whole paste is a single undo group, so one paste = one undo item. Blank
    /// source cells are omitted from the payload and leave their destination
    /// untouched (Excel/Sheets behaviour). Returns the standard write outcome (a
    /// `DataReset` so the UI re-fetches the pasted region, plus the CRDT delta).
    pub(super) fn paste_range(
        &mut self,
        target: CellPos,
        payload: ClipboardPayload,
    ) -> TrameOutcome {
        self.paste_cells(target, payload, PastedFormat::Brought)
    }

    /// Paste one `part` of `payload` on `target`, as one undo item
    /// (`TRAME-UI-390` to `TRAME-UI-393`).
    pub(super) fn paste_part(
        &mut self,
        part: CellsPart,
        target: CellPos,
        mut payload: ClipboardPayload,
    ) -> TrameOutcome {
        if payload.covers_none() {
            return TrameOutcome::display_only(vec![TrameEvent::Error {
                refusal: crate::message::TrameRefusal::NoCellsCopied,
            }]);
        }
        match part {
            CellsPart::Values => {
                for cell in &mut payload.cells {
                    if let Some(value) = cell.value.take() {
                        cell.raw = value;
                    }
                }
                self.paste_cells(target, payload, PastedFormat::Kept)
            }
            CellsPart::Formulas => self.paste_cells(target, payload, PastedFormat::Kept),
            CellsPart::Formats => self.paste_formats(target, &payload),
            CellsPart::Turned => {
                let source = CellPos::new(payload.src_row, payload.src_col);
                let mut payload = payload.turned();
                for cell in &mut payload.cells {
                    let (dr, dc) = crate::message::turned_extent(cell.dr, cell.dc);
                    let from = CellPos::new(source.row + dr, source.col + dc);
                    let to = CellPos::new(target.row + cell.dr, target.col + cell.dc);
                    let raw = CellText::<SourceForm>::new(std::mem::take(&mut cell.raw));
                    cell.raw = turn_formula(&raw, from, to).into_string();
                }
                // Each formula already reads from where it lands.
                (payload.src_row, payload.src_col) = (target.row, target.col);
                self.paste_cells(target, payload, PastedFormat::Brought)
            }
        }
    }

    /// Paste the formats of `payload` alone. The destination takes the format
    /// of every copied cell, blank or not, and no text changes
    /// (`TRAME-UI-392`).
    fn paste_formats(&mut self, target: CellPos, payload: &ClipboardPayload) -> TrameOutcome {
        let last = MergeSpan::new(payload.rows, payload.cols).last_from(target);
        let block = CellRect::spanning(target, last);
        let mut formats: std::collections::BTreeMap<CellPos, ClipboardCell> =
            std::collections::BTreeMap::new();
        // A plain cell of the source takes a format away, so each format the
        // block holds is written over. A whole column costs its own formats.
        let held = self.styles.keys().chain(&self.bold).chain(&self.italic);
        for at in held.filter(|at| block.contains(**at)) {
            let plain = ClipboardCell {
                style: self.style_base.clone(),
                ..ClipboardCell::default()
            };
            formats.insert(*at, plain);
        }
        for cell in payload.cells.iter().chain(&payload.blanks) {
            let at = CellPos::new(target.row + cell.dr, target.col + cell.dc);
            formats.insert(at, cell.clone());
        }
        let gate = self.gate();
        for (at, cell) in formats {
            if self.covered.contains(&at) || !self.opens(&gate, CellRect::cell(at)) {
                continue;
            }
            // A plain format needs no line of its own.
            let plain = cell.bold == Weight::Regular
                && cell.italic == Slant::Upright
                && cell.style == self.style_base;
            if plain && !self.holds_format(at) {
                continue;
            }
            match self.materialize(at) {
                Ok(_) => self.apply_pasted_style(at, &cell),
                Err(refused) => self.write_refusals.push(WriteRefusal::from(refused)),
            }
        }
        let mut outcome = self.finish_cell_writes();
        outcome.display.insert(0, self.style_state_event());
        outcome
    }

    /// Whether the cell `at` has a format of its own.
    fn holds_format(&self, at: CellPos) -> bool {
        self.styles.contains_key(&at) || self.bold.contains(&at) || self.italic.contains(&at)
    }

    /// Write the cells of `payload` with its top-left on `target`, each with
    /// its format when `format` brings it.
    fn paste_cells(
        &mut self,
        target: CellPos,
        payload: ClipboardPayload,
        format: PastedFormat,
    ) -> TrameOutcome {
        if payload.cells.is_empty() {
            return TrameOutcome::display_only(vec![]);
        }
        // A text of another program brings no format, so the cell keeps its own.
        let format = match payload.origin {
            PayloadOrigin::Foreign => PastedFormat::Kept,
            PayloadOrigin::Sheet => format,
        };
        // The reindex offset, constant across every pasted formula.
        let dr = target.row - payload.src_row;
        let dc = target.col - payload.src_col;
        let land = |cell: &ClipboardCell| CellPos::new(target.row + cell.dr, target.col + cell.dc);

        let written = payload.cells.iter().filter(|cell| !cell.raw.is_empty());
        self.add_lines_for(written.map(land));

        // The rules are read once for the paste (`TRAME-FEAT-081`).
        let gate = self.gate();
        let mut others = self.other_engine_indices();
        for cell in &payload.cells {
            let at = land(cell);
            // A formula's relative refs reindex by the paste offset; a literal is
            // copied verbatim. A text of another program reads as a typed one
            // does. The shifted text is in display form -- `write_cell`
            // re-canonicalizes it, so cross-sheet qualifiers survive
            // (`trame-sheets`).
            let raw = CellText::<SourceForm>::new(cell.raw.clone());
            let (text, typed_in) = match payload.origin {
                PayloadOrigin::Foreign => {
                    let typed = self.typed_source(at, raw);
                    (typed.text, typed.format)
                }
                PayloadOrigin::Sheet if raw.is_formula() => (shift_formula(&raw, dr, dc), None),
                PayloadOrigin::Sheet => (raw, None),
            };
            // A refused cell keeps its value and its style.
            if !self.pass_gate(&gate, at, text.as_str()) {
                continue;
            }
            // The value and the style both need the cell's lines. A cell short
            // of them is refused once, and the refusal is reported, as a fill
            // reports it. A cell with no line is blank and unstyled already, so
            // an empty unstyled paste leaves nothing to refuse (`TRAME-243`).
            if let Err(refused) = self.materialize(at) {
                let styled = format == PastedFormat::Brought
                    && (cell.bold == Weight::Bold
                        || cell.italic == Slant::Italic
                        || cell.style != self.style_base);
                if !text.as_str().is_empty() || styled {
                    self.write_refusals.push(WriteRefusal::from(refused));
                }
                continue;
            }
            if let Some(shown) = &typed_in {
                self.format_typed(at, shown);
            }
            self.write_cell_of(at, &text, &mut others);
            if format == PastedFormat::Brought {
                self.apply_pasted_style(at, cell);
            }
        }

        self.finish_cell_writes()
    }

    /// Build the [`ClipboardPayload`] for the tracked selection from the document
    /// (`trame-clipboard`), replied via [`TrameEvent::Clipboard`].
    ///
    /// This is the authoritative, Logic-side counterpart of the old UI
    /// viewport-cache builder (`ui/grid/geometry.rs`). The whole selection is read
    /// from the CRDT, never culled to a viewport, so a copy after `Ctrl+A` or a
    /// scroll-extend is complete. Blank cells are omitted, and they leave their
    /// paste destination untouched.
    ///
    /// The per-cell [`CellStyle`] is taken verbatim from the tracked style
    /// register. Number format and decimals, which the viewport did not surface,
    /// therefore survive the round-trip. Non-mutating: emits a display-only
    /// outcome with the single clipboard event.
    pub(super) fn copy_range(&self, ticket: ambre_bus::CopyTicket) -> TrameOutcome {
        // The whole selection: the bounding box is the payload shape, and every
        // deduplicated cell fills it (`TRAME-UI-129`). Gaps in a disjoint
        // selection stay blank, which paste leaves untouched.
        let payload = self.payload_of(self.selection_bounds(), self.selected_cells());
        TrameOutcome::display_only(vec![TrameEvent::Clipboard(ticket, payload)])
    }

    /// The payload of `positions` of the active sheet, inside `bounds`.
    pub(super) fn payload_of(
        &self,
        bounds: CellRect,
        positions: impl IntoIterator<Item = CellPos>,
    ) -> ClipboardPayload {
        let first = bounds.top_left;
        let mut cells = Vec::new();
        let mut blanks = Vec::new();
        for pos in positions {
            let raw = self.cell_source(pos);
            // What a formula shows, for the paste of the values.
            let value = raw.is_formula().then(|| {
                let value = self.engine.evaluated_value(self.active_cell_id(pos));
                literal_text(value.unwrap_or(CellValue::Empty))
            });
            // A figure of a pivot table leaves as its value, a title as its
            // words.
            let face = self.face_at(pos);
            let raw = if raw.is_empty() {
                let figure = match face.word {
                    Some(word) => Some(CellValue::Text(word)),
                    None => self.figure_at(pos),
                };
                figure.map_or_else(String::new, literal_text)
            } else {
                raw.into_string()
            };
            let part = match raw.is_empty() {
                true if !self.holds_format(pos) => continue,
                true => &mut blanks,
                false => &mut cells,
            };
            part.push(ClipboardCell {
                dr: pos.row.len_from(first.row),
                dc: pos.col.len_from(first.col),
                raw,
                value,
                bold: Weight::from_bool(face.weight == Weight::Bold || self.bold.contains(&pos)),
                italic: Slant::from_bool(self.italic.contains(&pos)),
                style: face.style,
            });
        }
        ClipboardPayload {
            origin: PayloadOrigin::Sheet,
            src_row: first.row,
            src_col: first.col,
            rows: bounds.row_count(),
            cols: bounds.col_count(),
            cells,
            blanks,
        }
    }

    /// Write a pasted cell's formatting into the single `cellstyle_{sheet}`
    /// register, mirroring the per-cell tail of
    /// [`set_cell_style`](Self::set_cell_style). Bold/italic go into their own
    /// in-memory sets, the rest into the cell's `CellStyle`, and
    /// [`write_cell_style`](Self::write_cell_style) folds the whole thing into one
    /// record.
    ///
    /// Like [`write_cell`](Self::write_cell) it does not commit. The whole paste is
    /// committed once by [`finish_cell_writes`](Self::finish_cell_writes), so a
    /// styled paste is a single undo item. Borders are taken verbatim from the
    /// source cell: no selection-level preset resolution, since the source already
    /// carries resolved per-edge borders.
    pub(super) fn apply_pasted_style(&mut self, pos: CellPos, cell: &ClipboardCell) {
        if cell.bold == Weight::Bold {
            self.bold.insert(pos);
        } else {
            self.bold.remove(&pos);
        }
        if cell.italic == Slant::Italic {
            self.italic.insert(pos);
        } else {
            self.italic.remove(&pos);
        }
        // A default style is not tracked (absence == default) so the map never
        // accumulates dead keys.
        if cell.style == self.style_base {
            self.styles.remove(&pos);
        } else {
            self.styles.insert(pos, cell.style.clone());
        }
        let _ = self.write_cell_style(pos);
    }
}

/// The text a cell stores to read as `value` again (`TRAME-UI-390`). A number
/// is written whole, whatever its format hides. A text that would read as a
/// number or a formula stands behind the quote prefix.
fn literal_text(value: CellValue) -> String {
    match value {
        // Neither has a plain text: a formula of the value alone is one.
        CellValue::Boolean(true) => "=TRUE".to_owned(),
        CellValue::Boolean(false) => "=FALSE".to_owned(),
        CellValue::Error(_) if parses(&value.to_display()) => format!("={}", value.to_display()),
        CellValue::Text(text)
            if text.starts_with(['=', ambre_xlsx::book::QUOTE_PREFIX])
                || crate::logic::formula::types::finite_number(&text).is_some() =>
        {
            format!("{}{text}", ambre_xlsx::book::QUOTE_PREFIX)
        }
        value => value.to_display(),
    }
}

/// Whether the text `shown` of an error is one a formula can write.
fn parses(shown: &str) -> bool {
    matches!(
        crate::logic::formula::parser::parse_formula(shown),
        Ok(crate::logic::formula::types::Expr::Literal(
            CellValue::Error(_)
        ))
    )
}

/// The unit tests of the special paste.
#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;
