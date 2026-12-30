//! The cells a window shows, as the viewport, the frozen bands and a printed
//! page read them.

use ambre_core::Flag as _;
use ambre_core::index::Pos;

use super::cells::SheetLines;
use super::pivot::Face;
use super::*;
use crate::logic::formula::ACTIVE_SHEET;
use crate::message::{CellGround, FrozenView};

impl TrameState {
    /// The frozen pane of the active sheet for an answer over `window`. The
    /// cells of each frozen band outside the window join `cells`, so a band
    /// stays on screen however far the window scrolls (`TRAME-UI-192`). The
    /// sizes of the frozen lines before the window ride with the pane.
    pub(super) fn frozen_view(&self, window: CellRect, cells: &mut Vec<DisplayCell>) -> FrozenView {
        let pane = self.frozen_pane(&self.active_sheet);
        let (first, last) = (window.top_left, window.bottom_right);
        // The frozen lines the window does not already hold.
        let rows_before = pane.rows.min(first.row.len_from(Pos::<Row>::ZERO));
        let cols_before = pane.cols.min(first.col.len_from(Pos::<Col>::ZERO));
        let band = |top: CellPos, rows: Option<Pos<Row>>, cols: Option<Pos<Col>>| {
            Some(CellRect::spanning(top, CellPos::new(rows?, cols?)))
        };
        let origin = CellPos::new(Pos::<Row>::ZERO, Pos::<Col>::ZERO);
        let bands = [
            band(
                CellPos::new(Pos::<Row>::ZERO, first.col),
                rows_before.last(),
                Some(last.col),
            ),
            band(
                CellPos::new(first.row, Pos::<Col>::ZERO),
                Some(last.row),
                cols_before.last(),
            ),
            band(origin, rows_before.last(), cols_before.last()),
        ];
        for rect in bands.into_iter().flatten() {
            cells.extend(self.pack_cells(rect));
        }
        FrozenView {
            pane,
            row_heights: rows_before
                .span()
                .into_iter()
                .map(|r| self.row_height(r))
                .collect(),
            col_widths: cols_before
                .span()
                .into_iter()
                .map(|c| self.col_width(c))
                .collect(),
        }
    }

    /// The display cells of `window`, as the viewport serves them: computed
    /// text through its number format, the raw text, and the resolved style.
    /// The formula cache must be current.
    pub(super) fn pack_cells(&self, window: CellRect) -> Vec<DisplayCell> {
        let mut cells = Vec::with_capacity(
            window.row_count().get() as usize * window.col_count().get() as usize,
        );
        // One set of sheet layouts for the whole window: a cross-sheet formula
        // builds its sheet's index once, not once per cell.
        let lines = self.sheet_lines();
        // The forms this reader sees, read once for the window.
        let forms = self.shown_forms();
        // The link map, reached once for the window (`trame-cell-links`).
        let links = self.links_map(&self.active_sheet);
        // The conditional formats that meet the window, each parsed once.
        let conditions = self.cond_tests(window);

        for at in window.cells() {
            let CellPos { row, col } = at;
            // A merge master carries its span; a covered cell renders
            // blank (swallowed by the master). Both flag `is_merged`.
            let merge_span = self
                .merges
                .get(&at)
                .map(|&end| CellRect::spanning(at, end).extent());
            let is_covered = self.covered.contains(&at);
            let Face {
                word,
                style,
                weight,
                ground,
            } = self.face_at(at);
            let kind =
                CellValueKind::from_bool(!is_covered && word.is_none() && self.cell_is_numeric(at));
            let waits = !is_covered && word.is_none() && self.pivot_waits(ACTIVE_SHEET, at);
            let text = match word {
                _ if is_covered => String::new(),
                Some(word) => word,
                // Apply the cell's number format to its computed value
                // (`trame-number-formats`): a `General` cell is verbatim.
                None => match self.format_display(at, self.cell_text(at), &style, &forms) {
                    empty if empty.is_empty() && waits => ambre_commands::words!("Pivot table")
                        .pick(&self.language)
                        .into_string(),
                    text => text,
                },
            };
            // A matching rule overrides the stored style at display time
            // alone (`TRAME-FEAT-018`, `TRAME-FEAT-028`).
            let condition = (!is_covered)
                .then(|| conditions.style_at(at, &text))
                .flatten();
            let bar = condition.and_then(|painted| painted.bar);
            let condition = condition.map(|painted| painted.style);
            let bold = weight == Weight::Bold
                || self.bold.contains(&at)
                || condition.is_some_and(|c| c.bold == Weight::Bold);
            cells.push(DisplayCell {
                row,
                col,
                raw: self.bar_text(at, &lines, &text),
                text,
                bold: Weight::from_bool(bold),
                italic: Slant::from_bool(self.italic.contains(&at)),
                underline: style.underline,
                strikethrough: style.strikethrough,
                h_align: style.h_align,
                numeric: kind,
                overwide: style.format.overwide(kind),
                v_align: style.v_align,
                wrap: style.wrap,
                fg: condition.and_then(|c| c.fg).or(style.fg),
                bg: condition.and_then(|c| c.bg).or(style.bg),
                ground,
                bar,
                font: style.font.clone(),
                size: style.size,
                borders: style.borders,
                is_merged: Merge::from_bool(merge_span.is_some() || is_covered),
                merge_span,
                is_filtered: RowFilter::from_bool(self.hidden_rows.contains(&row)),
                link: if is_covered {
                    None
                } else {
                    Self::link_in(&links, &self.index, at)
                },
            });
        }
        cells
    }

    /// The cell `at` under its own style and the pivot table that stands
    /// there.
    pub(super) fn face_at(&self, at: CellPos) -> Face {
        let style = self.styles.get(&at).unwrap_or(&self.style_base);
        let covered = self.covered.contains(&at);
        (!covered)
            .then(|| self.pivot_face(ACTIVE_SHEET, at, style, self.language))
            .flatten()
            .unwrap_or_else(|| Face {
                word: None,
                style: style.clone(),
                weight: Weight::Regular,
                ground: CellGround::Sheet,
            })
    }

    /// The text the formula bar reads at `at`: `shown` over a figure of a
    /// pivot table, which holds no text of its own.
    fn bar_text(&self, at: CellPos, lines: &SheetLines<'_>, shown: &str) -> String {
        match self.edit_text(at, lines) {
            own if own.is_empty() && self.figure_at(at).is_some() => shown.to_owned(),
            own => own,
        }
    }

    /// The text an editor opens on at `at`. A cell a merge covers holds none.
    ///
    /// It takes the positions back from the stored lines, and the cross-sheet
    /// qualifiers from the stable id to the display name (`TRAME-228`,
    /// `trame-sheets`).
    pub(super) fn edit_text(&self, at: CellPos, lines: &SheetLines<'_>) -> String {
        if self.covered.contains(&at) {
            return String::new();
        }
        let source = self.formula_display(&self.cell_raw(at), &self.active_sheet, lines);
        self.edit_bar_text(at, source).into_string()
    }

    /// Every non-empty cell of grid column `col`, all rows, for an auto-fit
    /// (`TRAME-UI-128`). The viewport cache holds only the loaded window, so the
    /// canvas cannot measure a column whose content lies outside it.
    pub(super) fn column_content(&mut self, col: Pos<Col>) -> TrameOutcome {
        let indices = self.engine_indices();
        self.engine.compute_all_dirty(&indices);
        let cells = match Row::len(&self.index).last() {
            None => Vec::new(),
            Some(last) => self
                .pack_cells(CellRect::spanning(
                    CellPos::new(Pos::<Row>::ZERO, col),
                    CellPos::new(last, col),
                ))
                .into_iter()
                .filter(|cell| !cell.text.is_empty())
                .collect(),
        };
        TrameOutcome::display_only(vec![TrameEvent::ColumnContent { col, cells }])
    }
}
