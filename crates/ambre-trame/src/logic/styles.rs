// ambre-trame/src/logic/styles.rs.rs
// Cell formatting: persist, reseed, set_cell_style
//
// Part of the `TrameState` impl, split out of the original logic.rs by concern.
// Submodule of `logic`, so it reaches the private fields/helpers of the parent
// module through the `use super::*` glob.

use super::*;
use ambre_client_core::{Grouping, NumberForms};
use ambre_core::Flag as _;
use ambre_core::id::{Id, Sheet};
use serde::{Deserialize, Serialize};

/// A cell's whole visual style as one CRDT record. Bold/italic are not part of
/// [`CellStyle`]: the toolbar reports them separately, via their own sets. They
/// ride here alongside it, so the record is the *entire* style of a cell.
/// postcard-encoded into the single `cellstyle_{sheet}` register (see
/// [`SheetRoot::CellStyle`]). Storing the whole style in one LWW register, rather
/// than scattering it over ~11 per-attribute maps, is the convergence invariant
/// (`trame-schema`, `TRAME-016`). Two peers that concurrently restyle the same
/// cell race exactly once, so the merged style is always one writer's, never a
/// per-attribute blend.
#[derive(Serialize, Deserialize, Default)]
pub(super) struct StyleRecord {
    pub(super) bold: ambre_core::Weight,
    pub(super) italic: ambre_core::Slant,
    pub(super) style: CellStyle,
}

impl StyleRecord {
    /// The record `bytes` encode, or `None` for bytes no layout reads.
    ///
    /// A record of schema version 10 holds no currency, and one of version 9
    /// no grouping either. Each is a last field, and `None` encodes as one
    /// zero byte. So such a record is the version-11 record of the same style
    /// without its last one or two bytes. Two zero bytes complete either, and
    /// the decoder leaves the bytes it does not read (`TRAME-334`,
    /// `TRAME-339`).
    pub(super) fn decode(bytes: &[u8]) -> Option<Self> {
        postcard::from_bytes::<Self>(bytes).ok().or_else(|| {
            let mut padded = Vec::with_capacity(bytes.len() + 2);
            padded.extend_from_slice(bytes);
            padded.extend_from_slice(&[0, 0]);
            postcard::from_bytes::<Self>(&padded).ok()
        })
    }
}

impl TrameState {
    /// Mirror a cell's whole style -- bold/italic plus its [`CellStyle`] -- into
    /// the single `cellstyle_{sheet}` register. A default (unstyled) cell is
    /// removed from the map so it never accumulates a dead entry. Does **not**
    /// commit or flush: every caller batches many cell writes (a style selection,
    /// a paste) and commits + flushes the whole group once. The batch is then a
    /// single undo item and a single broadcast delta. Committing here would split
    /// the batch into one undo item per cell. It would also, mid-batch, strip the
    /// intervening ops out of the broadcast delta (mirrors [`write_cell`]).
    pub(super) fn write_cell_style(&mut self, pos: CellPos) -> Option<()> {
        let record = StyleRecord {
            bold: ambre_core::Weight::from_bool(self.bold.contains(&pos)),
            italic: ambre_core::Slant::from_bool(self.italic.contains(&pos)),
            style: self
                .styles
                .get(&pos)
                .cloned()
                .unwrap_or_else(|| self.style_base.clone()),
        };
        // Styling a cell pins an identity to it, so it must be materialized just
        // like an edited value. Beyond the cap there is nothing to persist.
        self.materialize(pos).ok()?;
        let key = self.index.key_at(pos)?;
        let map = self
            .doc
            .get_map(SheetContainer::of(SheetRoot::CellStyle, &self.active_sheet).as_str());
        if record.bold == ambre_core::Weight::Regular
            && record.italic == ambre_core::Slant::Upright
            && record.style == self.style_base
        {
            // Back to the default under every live element, so no style a
            // hidden element holds shows through (`TRAME-279`).
            for key in self.index.keys_at(pos) {
                if map.get(key.as_str()).is_some() {
                    let _ = map.delete(key.as_str());
                }
            }
        } else {
            // postcard is deterministic, so both peers encode the same style to
            // the same bytes. The register is compared by CRDT metadata, not the
            // payload, so the encoding only has to round-trip.
            let bytes = postcard::to_allocvec(&record).unwrap_or_default();
            let _ = map.insert(key.as_str(), bytes);
        }
        Some(())
    }

    // -------------------------------------------------------------------------
    // Rich manual formatting (`trame-cell-styles`)
    // -------------------------------------------------------------------------

    /// Apply a [`StylePatch`] to every cell of the tracked selection, then persist
    /// the merged styles in the CRDT. Reports the active cell's resulting style so
    /// the toolbar reflects the selection. Bold/italic fold into their dedicated
    /// sets (and the `format_{sheet}` map); the rest into the cell's [`CellStyle`]
    /// (the `style_{sheet}` / colour / font containers).
    pub(super) fn set_cell_style(&mut self, patch: StylePatch) -> TrameOutcome {
        // A gesture that changes no attribute writes nothing: no line, no undo
        // item, no delta (`TRAME-189`).
        if patch == StylePatch::default() {
            return TrameOutcome::display_only(vec![]);
        }
        // A size outside the cell range is refused whole, as a spreadsheet
        // refuses a typed one (`CANVAS-088`).
        if let Some(Some(size)) = patch.size
            && !(crate::message::CELL_FONT_SIZE_MIN..=crate::message::CELL_FONT_SIZE_MAX)
                .contains(&size)
        {
            return TrameOutcome::display_only(vec![TrameEvent::Error {
                refusal: crate::message::TrameRefusal::FontSizeOutOfRange,
            }]);
        }
        // Bounding box for the border perimeter, and the deduplicated cell set for
        // the writes (`TRAME-UI-129`): every rectangle the user selected.
        let bounds = self.selection_bounds();
        let cells = self.selected_cells();
        // A cell given the Currency format keeps the workbook's currency of
        // this moment, and any other format drops it (`TRAME-338`).
        let currency = matches!(patch.format, Some(CellFormat::Currency))
            .then(|| self.document_locale().currency())
            .flatten();
        // A cell with no line to key its style by is refused whole, never
        // drawn with a style the document does not hold (`TRAME-193`). It lies
        // past the materialization cap, or the session is out of fresh uids.
        let mut refused: HashMap<CellPos, Unmaterialized> = HashMap::default();
        for &cell in &cells {
            if self.covered.contains(&cell) {
                continue;
            }
            if let Err(why) = self.materialize(cell) {
                refused.insert(cell, why);
            }
        }
        for &cell in &cells {
            // Cells covered by a merge are swallowed by their master: they
            // render blank, so styling them is pointless. For `All` borders
            // it is actively wrong, since it would draw interior edges
            // inside the merged block. The master carries the whole span's
            // style.
            if self.covered.contains(&cell) || refused.contains_key(&cell) {
                continue;
            }
            // Bold/italic live in their own in-memory sets; they are folded
            // back into the single style record by `persist_cell_style` below.
            if let Some(b) = patch.bold {
                if b == Weight::Bold {
                    self.bold.insert(cell);
                } else {
                    self.bold.remove(&cell);
                }
            }
            if let Some(i) = patch.italic {
                if i == Slant::Italic {
                    self.italic.insert(cell);
                } else {
                    self.italic.remove(&cell);
                }
            }
            // Everything else lives in the cell's `CellStyle`.
            let mut style = self
                .styles
                .get(&cell)
                .cloned()
                .unwrap_or_else(|| self.style_base.clone());
            // A number in General turns to Number before a step or a
            // grouping, with the places it shows (`TRAME-332`).
            let shown = self.cell_is_numeric(cell).then(|| self.cell_text(cell));
            promote_general(&mut style, &patch, shown.as_deref());
            apply_patch_to_style(&mut style, &patch);
            if patch.format.is_some() {
                style.currency = currency.clone();
            }
            // Resolve the selection-level border edit into this cell's edges.
            // Merge-aware: a master's perimeter follows its full span, and
            // interior edges fall between adjacent selected cells. Every
            // preset is additive (touches only its own edges) except `None`,
            // which clears all four.
            if let Some(edit) = patch.border {
                let end = self.merges.get(&cell).copied().unwrap_or(cell);
                let (first, last) = (bounds.top_left, bounds.bottom_right);
                // Perimeter membership within the selection rectangle.
                let top_p = cell.row == first.row;
                let bottom_p = end.row == last.row;
                let left_p = cell.col == first.col;
                let right_p = end.col == last.col;
                // Interior membership (edge shared with an adjacent cell).
                let top_i = cell.row > first.row;
                let bottom_i = end.row < last.row;
                let left_i = cell.col > first.col;
                let right_i = end.col < last.col;
                // Targeted edges in [top, right, bottom, left] order.
                let targeted = match edit.preset {
                    BorderPreset::None => [true; 4],
                    BorderPreset::All => [true; 4],
                    BorderPreset::Outline => [top_p, right_p, bottom_p, left_p],
                    BorderPreset::Inner => [top_i, right_i, bottom_i, left_i],
                    BorderPreset::InnerHorizontal => [top_i, false, bottom_i, false],
                    BorderPreset::InnerVertical => [false, right_i, false, left_i],
                    BorderPreset::Top => [top_p, false, false, false],
                    BorderPreset::Bottom => [false, false, bottom_p, false],
                    BorderPreset::Left => [false, false, false, left_p],
                    BorderPreset::Right => [false, right_p, false, false],
                };
                let new_edge = (edit.preset != BorderPreset::None).then_some(CellBorder {
                    style: edit.style,
                    color: edit.color,
                });
                let slots = [
                    &mut style.borders.top,
                    &mut style.borders.right,
                    &mut style.borders.bottom,
                    &mut style.borders.left,
                ];
                for (slot, &hit) in slots.into_iter().zip(targeted.iter()) {
                    if hit {
                        *slot = new_edge;
                    }
                }
            }
            if style == self.style_base {
                self.styles.remove(&cell);
            } else {
                self.styles.insert(cell, style.clone());
            }
            let _ = self.write_cell_style(cell);
        }
        // Single trailing commit for every style write in the selection -> one
        // undo item, one delta.
        self.doc.commit();
        let update = self.flush_delta();
        // The active cell's resolved state drives the toolbar; DataReset re-fetches
        // the restyled viewport (number-format reformat, colours, borders).
        let mut display = vec![self.style_state_event(), TrameEvent::DataReset];
        let beyond_cap = refused
            .values()
            .filter(|why| **why == Unmaterialized::BeyondCap)
            .count();
        if beyond_cap > 0 {
            display.push(TrameEvent::Error {
                refusal: crate::message::TrameRefusal::NotFormattedBeyondCap(
                    ambre_core::Count::of(beyond_cap),
                ),
            });
        }
        for why in [Unmaterialized::IdsExhausted, Unmaterialized::Unwritten] {
            if refused.values().any(|w| *w == why) {
                display.push(why.notice());
            }
        }
        TrameOutcome {
            display,
            update,
            ephemeral: None,
        }
    }

    /// Whether the cell at `at` computes to a number, before its format
    /// renders it. The one test behind `HAlign::Auto`, for the grid and the
    /// toolbar alike (`TRAME-UI-093`, `TRAME-UI-094`, `TRAME-186`).
    pub(super) fn cell_is_numeric(&self, at: CellPos) -> bool {
        matches!(
            self.engine.evaluated_value(self.active_cell_id(at)),
            Some(CellValue::Number(n)) if n.is_finite()
        )
    }

    /// The master of the merged block covering `cell`, or `cell` itself when no
    /// block covers it.
    fn merge_master(&self, cell: CellPos) -> CellPos {
        if !self.covered.contains(&cell) {
            return cell;
        }
        self.merges
            .iter()
            .find(|&(&master, &end)| CellRect::spanning(master, end).contains(cell))
            .map_or(cell, |(&master, _)| master)
    }

    /// The active cell's resolved formatting, for the toolbar controls. Inside a
    /// merged block that is the block's style, the one the user sees, which its
    /// master carries (`TRAME-188`).
    pub(super) fn style_state_event(&self) -> TrameEvent {
        let shown = self.merge_master(self.active);
        TrameEvent::StyleApplied {
            style: self
                .styles
                .get(&shown)
                .cloned()
                .unwrap_or_else(|| self.style_base.clone()),
            bold: Weight::from_bool(self.bold.contains(&shown)),
            italic: Slant::from_bool(self.italic.contains(&shown)),
            merged: Merge::from_bool(
                self.merges.contains_key(&self.active) || self.covered.contains(&self.active),
            ),
            // The test the viewport pack hands the renderer (`TRAME-UI-094`).
            numeric: CellValueKind::from_bool(self.cell_is_numeric(shown)),
        }
    }

    /// Rebuild the in-memory bold/italic sets and [`Self::styles`] map from the
    /// active sheet's single `cellstyle_{sheet}` register. Called after any import
    /// so a reload or a peer's formatting edit is reflected. Requires
    /// [`Self::index`] to be current (the keys are stable id pairs, mapped back to
    /// grid positions).
    pub(super) fn reseed_styles(&mut self) {
        self.style_base = CellStyle {
            v_align: super::document::schema::base_v_align(&self.doc),
            ..CellStyle::default()
        };
        self.bold.clear();
        self.italic.clear();
        self.styles.clear();

        let LoroValue::Map(entries) = self
            .doc
            .get_map(SheetContainer::of(SheetRoot::CellStyle, &self.active_sheet).as_str())
            .get_value()
        else {
            return;
        };
        let (shown, read) = super::cells::shown_cells(&self.index, entries.iter());
        // A key no build writes is said, never read in silence (`TRAME-248`).
        if read == crate::logic::document::LineRead::Skipped {
            self.note_unreadable_key();
        }
        for (cell, _, value) in shown {
            let LoroValue::Binary(bytes) = value else {
                continue;
            };
            let Some(record) = StyleRecord::decode(bytes) else {
                // Skip rather than crash the reseed, but say so. A cell that
                // silently loses its formatting is a workbook that looks intact
                // and is not (`SCHEMA-003`).
                self.note_undecodable(bytes);
                continue;
            };
            if record.bold == Weight::Bold {
                self.bold.insert(cell);
            }
            if record.italic == Slant::Italic {
                self.italic.insert(cell);
            }
            // A default `CellStyle` is not tracked in `styles` (absence == default);
            // the bold/italic sets above still hold the rest of the record.
            if record.style != self.style_base {
                self.styles.insert(cell, record.style);
            }
        }
    }

    /// The text a cell of the active sheet shows: its computed text through its
    /// number format. Find, replace and export read this, so a cell reads the
    /// same wherever it is shown as text (`TRAME-108`).
    pub(super) fn displayed_text(&self, at: CellPos, forms: &NumberForms) -> String {
        let text = self.cell_text(at);
        match self.styles.get(&at) {
            Some(style) => self.format_display(at, text, style, forms),
            None => self.format_display(at, text, &self.style_base, forms),
        }
    }

    /// The style `cellstyle_{sheet}` stores for a cell of any sheet, or `None`
    /// for the default. An undecodable record reads as the default here: the
    /// reseed of that sheet is what reports it (`SCHEMA-003`).
    pub(super) fn stored_style(
        &self,
        sheet_id: &Id<Sheet>,
        index: &SheetIndex,
        at: CellPos,
    ) -> Option<CellStyle> {
        let map = self
            .doc
            .get_map(SheetContainer::of(SheetRoot::CellStyle, sheet_id).as_str());
        match super::cells::cell_value(&map, index, at) {
            Some(LoroValue::Binary(bytes)) => {
                StyleRecord::decode(&bytes).map(|record| record.style)
            }
            _ => None,
        }
    }

    /// Apply a cell's number format to its computed display `text`, in
    /// `forms` (`trame-number-formats`, `TRAME-110`). A currency shows the
    /// code its cell keeps (`TRAME-338`), else the workbook's (`TRAME-337`). A `Text` cell and a
    /// non-numeric value render verbatim. A `General` number keeps its digits
    /// and takes the decimal mark of `forms`.
    pub(super) fn format_display(
        &self,
        _at: CellPos,
        text: String,
        style: &CellStyle,
        forms: &NumberForms,
    ) -> String {
        match style.format {
            CellFormat::Text => text,
            CellFormat::General => forms.localize(&text, Grouping::Ungrouped),
            _ => match crate::logic::formula::types::finite_number(&text) {
                Some(v) => {
                    // Only a currency with no kept code reads the registers,
                    // so a viewport of numbers pays nothing for them. A
                    // workbook of version 10 keeps its code in the defaults
                    // (`TRAME-339`).
                    let base;
                    let currency = match (&style.format, &style.currency) {
                        (CellFormat::Currency, Some(code)) => {
                            ambre_client_core::currency_symbol_of(code)
                        }
                        (CellFormat::Currency, None) => {
                            match super::document::schema::base_currency(&self.doc) {
                                Some(code) => {
                                    base = code;
                                    ambre_client_core::currency_symbol_of(&base)
                                }
                                None => self.document_locale().currency_symbol(),
                            }
                        }
                        _ => "",
                    };
                    format_number(v, style, forms, currency)
                }
                None => text,
            },
        }
    }
}
