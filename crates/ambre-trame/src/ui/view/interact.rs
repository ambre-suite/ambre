// ambre-trame/src/ui/view/interact.rs
// TrameView: resize application, fill and reorder drags, axis selection.

use super::*;
use crate::LAST_COL;
use crate::logic::document::Line;
use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Px};

/// Where a line grabbed at `from` lands when dropped before `slot`, or `None`
/// when the drop leaves it in place. `LoroMovableList::mov` takes the index
/// after the source is removed, so a slot past the origin shifts down by one.
fn reorder_target<L: Line>(from: Pos<L>, slot: Pos<L>) -> Option<Pos<L>> {
    if slot == from || slot.prev() == Some(from) {
        return None;
    }
    if slot > from { slot.prev() } else { Some(slot) }
}

impl TrameView {
    /// A press with no Shift on a column or row header body. A press on a
    /// selected header grabs it for a reorder; any other press selects.
    pub(crate) fn press_header(&mut self, line: AxisPos) {
        if self.axis_sel_contains(line) {
            // Press on an already-selected header: grab it for an Excel-style
            // drag reorder rather than re-selecting.
            self.reorder_drag = Some(line);
            self.state.reorder_preview = Some(line);
        } else {
            self.select_axis(line);
            self.axis_drag = Some(line.kind());
        }
    }

    /// Columns a column resize applies to: the whole-column selection's band when
    /// the dragged column is part of it, else just the dragged column.
    pub(crate) fn resize_target_cols(&self, c: Pos<Col>) -> Vec<Pos<Col>> {
        let sel = &self.state.selection;
        if sel.band_contains(AxisPos::Col(c)) {
            return sel.live_rect().cols().into_iter().collect();
        }
        vec![c]
    }

    /// Rows a row resize applies to (row analogue of [`resize_target_cols`]).
    pub(crate) fn resize_target_rows(&self, r: Pos<Row>) -> Vec<Pos<Row>> {
        let sel = &self.state.selection;
        if sel.band_contains(AxisPos::Row(r)) {
            return sel.live_rect().rows().into_iter().collect();
        }
        vec![r]
    }

    /// Emit a `ResizeCol`, then update the local metric cache so the grid
    /// reflows before the echoing `DataReset` confirms it (`TRAME-UI-041`).
    ///
    /// A size is a document write, so it goes out lossless: a full queue
    /// holds it (`BUS-011`). The local map takes the width only once the outbox
    /// carries the command: a width the document never took hides the loss
    /// (`TRAME-UI-127`).
    pub(crate) fn send_resize_col(&mut self, col: Pos<Col>, width: Px<Doc>) {
        let version = self.state.bump_version();
        let cmd = TrameCommand::ResizeCol {
            version,
            sheet_id: self.state.active_sheet.clone(),
            col,
            width,
        };
        if self.send_command_lossless(cmd).is_err() {
            tracing::error!("Trame: the resize was dropped, the column keeps its width");
            return;
        }
        self.state.col_widths.insert(col, width);
        self.viewport_changed = true;
        self.needs_full = true;
    }

    /// Emit a `ResizeRow` (row analogue of [`send_resize_col`]).
    pub(crate) fn send_resize_row(&mut self, row: Pos<Row>, height: Px<Doc>) {
        let version = self.state.bump_version();
        let cmd = TrameCommand::ResizeRow {
            version,
            sheet_id: self.state.active_sheet.clone(),
            row,
            height,
        };
        if self.send_command_lossless(cmd).is_err() {
            tracing::error!("Trame: the resize was dropped, the row keeps its height");
            return;
        }
        self.state.row_heights.insert(row, height);
        self.viewport_changed = true;
        self.needs_full = true;
    }

    /// Request a column auto-fit (double-click on the border, `trame-resize`).
    /// The viewport cache holds the loaded rows only. So the column's whole
    /// content is asked of the Logic thread, and the paint after the answer
    /// measures it (`TRAME-UI-128`). A column is never resized from a part of
    /// its content.
    pub(crate) fn auto_fit_col(&mut self, c: Pos<Col>) {
        if self
            .send_command_lossless(TrameCommand::RequestColumnContent { col: c })
            .is_err()
        {
            tracing::error!("Trame: the auto-fit request was refused, the column keeps its width");
        }
    }

    pub(crate) fn auto_fit_row(&mut self, r: Pos<Row>) {
        self.pending_autofit = Some(HeaderHit::RowBorder(r));
        self.edit_dirty = true;
    }

    /// Measure a row's cached cells and emit a resize sized to its content
    /// (`trame-resize`). UI-side over the viewport cache: the parley layouts of every
    /// cached cell of the row are measured. The max natural extent, plus padding and
    /// clamped to the minimum, becomes the new height.
    pub(crate) fn resolve_autofit(
        &mut self,
        hit: HeaderHit,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
    ) {
        match hit {
            // A column auto-fit measures the whole column the Logic thread
            // returns (`auto_fit_col`), never this cache.
            HeaderHit::ColBorder(_) => {}
            HeaderHit::RowBorder(r) => {
                let mut max_h = 0.0f32;
                for (at, data) in self.state.cell_cache.iter() {
                    if at.row != r || data.text.is_empty() {
                        continue;
                    }
                    let size = crate::render::cell_font_size(data.size);
                    let lyt = text_cache.get_or_build(
                        font_cx,
                        &data.text,
                        ambre_canvas::Look {
                            weight: data.bold.into(),
                            slant: data.italic,
                            family: data.font.as_ref(),
                            ..ambre_canvas::Look::body(size, Px::<Doc>::new(f32::MAX))
                        },
                    );
                    max_h = max_h.max(lyt.height());
                }
                let height = if max_h > 0.0 {
                    Px::<Doc>::new(max_h + 4.0).max(crate::ui::grid::MIN_ROW_HEIGHT)
                } else {
                    crate::ui::grid::ROW_HEIGHT
                };
                self.send_resize_row(r, height);
            }
            _ => {}
        }
    }

    /// Inline "+" insert at a column boundary (`trame-headers`): move the tracked
    /// active cell onto column `c`. Then fire the existing `InsertColLeft` intent
    /// so the Logic thread resolves the position exactly as from the menu.
    ///
    /// The intent is a document mutation, so it goes out lossless (`BUS-023`).
    /// A command the outbox took nowhere selects no band: a whole-column
    /// selection would read as an insertion that never happened (`BUS-018`).
    pub(crate) fn insert_col_at(&mut self, c: Pos<Col>) {
        self.select_cell(CellPos::new(self.state.active_row(), c));
        if self
            .send_command_lossless(TrameCommand::InsertColLeft)
            .is_err()
        {
            tracing::error!("Trame: the insert was dropped, no column was added");
            return;
        }
        // Select the freshly created column (it lands at `c`) so the insertion
        // reads as a clear whole-column band rather than a silent shift.
        self.select_axis(AxisPos::Col(c));
    }

    pub(crate) fn insert_row_at(&mut self, r: Pos<Row>) {
        self.select_cell(CellPos::new(r, self.state.active_col()));
        if self
            .send_command_lossless(TrameCommand::InsertRowAbove)
            .is_err()
        {
            tracing::error!("Trame: the insert was dropped, no row was added");
            return;
        }
        // Select the freshly created row (it lands at `r`) for the same feedback.
        self.select_axis(AxisPos::Row(r));
    }

    /// Finish an autofill drag (`trame-autofill`): emit `FillRange` over the source +
    /// dragged extent, grow the selection to cover the filled range, then clear
    /// the drag/preview. A drag that never left the source (no extension) is a
    /// no-op beyond clearing the state.
    pub(crate) fn end_fill_drag(&mut self, mods: ambre_core::Flags<ambre_commands::ModifierKeys>) {
        // The drag is over: drop the crosshair (the next hover re-arms it).
        self.set_cursor(GridCursor::Unset);
        self.hover_cursor = GridCursor::Unset;
        let (Some((src, block)), Some(dest)) =
            (self.fill_drag.take(), self.state.fill_preview.take())
        else {
            self.fill_drag = None;
            self.state.fill_preview = None;
            self.edit_dirty = true;
            return;
        };
        self.edit_dirty = true;
        if dest == src {
            return; // No extension: nothing to fill.
        }
        // Ctrl inverts the default Excel/Sheets behaviour. But the single- vs
        // multi-cell test is per fill line, that is, on the source extent *along the
        // drag axis*. A vertical drag fills column lines, so it cares about the
        // source row count; a horizontal drag cares about the source col count. A
        // single source value along that axis forces a +1 numeric Series; a
        // multi-value source forces a verbatim Copy. Without Ctrl, Auto lets the
        // Logic thread pick Series vs Copy.
        //
        // A merged source counts blocks, not raw cells, along the drag axis. One
        // block is a single value (Ctrl -> +1 Series), and several blocks are
        // several values (Ctrl -> Copy). `block` is the merge span; divide the
        // source extent by it to get the block count along the axis.
        let vertical =
            dest.top_left.row < src.top_left.row || dest.bottom_right.row > src.bottom_right.row;
        let single_line = if block != MergeSpan::CELL {
            let n = if vertical {
                src.row_count().get() / block.rows.get().max(1)
            } else {
                src.col_count().get() / block.cols.get().max(1)
            };
            n == 1
        } else if vertical {
            src.row_count() == Len::<Row>::ONE
        } else {
            src.col_count() == Len::<Col>::ONE
        };
        let mode = match (
            mods.contains(ambre_commands::ModifierKeys::PRIMARY),
            single_line,
        ) {
            (false, _) => FillMode::Auto,
            (true, true) => FillMode::Series,
            (true, false) => FillMode::Copy,
        };
        let cmd = TrameCommand::FillRange {
            sheet_id: self.state.active_sheet.clone(),
            src,
            dest,
            mode,
        };
        if self.send_command_lossless(cmd).is_err() {
            // The fill never left, so the selection must not grow over cells the
            // document never wrote (`BUS-018`, `TRAME-UI-133`).
            tracing::error!("Trame: the fill was refused, the selection stays on the source");
            self.announce_active();
            return;
        }
        // Grow the selection to the whole filled rectangle, the active cell on
        // its top-left, matching Sheets after a fill-handle drag.
        self.state.selection.anchor = dest.top_left;
        self.state.selection.corner = dest.bottom_right;
        self.state.selection.extra.clear();
        self.viewport_changed = true;
        if let Err(SendError::Refused) = self.send_command_lossless(self.set_active_cmd()) {
            tracing::error!("Trame: the outbox is full, the fill selection was dropped");
        }
        self.announce_active();
    }

    /// Select a cell directly (pointer hit), keeping Logic and the pipe in sync.
    pub(crate) fn select_cell(&mut self, at: CellPos) {
        // The active cell is the anchor of a range (`TRAME-UI-030`). A press on
        // it collapses the range, and only a lone cell stays as it is.
        let sel = &self.state.selection;
        if at == self.state.active_cell() && !sel.is_multi() && sel.kind == SelKind::Cells {
            self.park_input_on(at);
            return;
        }
        self.state.select(at);
        self.viewport_changed = true;
        if let Err(SendError::Refused) = self.send_command_lossless(self.set_active_cmd()) {
            tracing::error!("Trame: the outbox is full, the cell selection was dropped");
        }
        self.park_input_on(at);
        self.announce_active();
    }

    /// Build the active-cell report for a whole-axis selection (`trame-selection`).
    /// The band carries no extent across the other axis. The Logic thread resolves
    /// that extent from the used range (`TRAME-UI-033`).
    pub(crate) fn axis_active_cmd(&self) -> TrameCommand {
        self.set_active_cmd()
    }

    /// Whether the current whole-axis selection runs on `line`'s axis and its
    /// band covers `line`. Gates the reorder-drag grab: a press on an already
    /// selected header starts a move, any other press selects.
    pub(crate) fn axis_sel_contains(&self, line: AxisPos) -> bool {
        self.state.selection.band_contains(line)
    }

    /// Finish a header reorder drag (Excel-style): drop the grabbed column/row at
    /// the previewed insertion slot. It emits `MoveColumn` / `MoveRow` unless it
    /// lands back on its origin, then reselects the moved band and clears the
    /// drag. The slot is an "insert before" position (see [`reorder_target`]).
    pub(crate) fn end_reorder_drag(&mut self) {
        let Some(grabbed) = self.reorder_drag.take() else {
            return;
        };
        let slot = self.state.reorder_preview.take();
        self.edit_dirty = true;
        // Dropping on the origin's own slot or the one just past it is a no-op.
        let (cmd, moved) = match (grabbed, slot) {
            (AxisPos::Col(from), Some(AxisPos::Col(slot))) => {
                let Some(to) = reorder_target(from, slot) else {
                    return;
                };
                (TrameCommand::MoveColumn { from, to }, AxisPos::Col(to))
            }
            (AxisPos::Row(from), Some(AxisPos::Row(slot))) => {
                let Some(to) = reorder_target(from, slot) else {
                    return;
                };
                (TrameCommand::MoveRow { from, to }, AxisPos::Row(to))
            }
            _ => return,
        };
        // A move is a document mutation, so it goes out lossless (`BUS-023`). A
        // command the outbox took nowhere reselects nothing: a band drawn at the
        // destination would read as a move that never happened (`BUS-018`).
        if self.send_command_lossless(cmd).is_err() {
            tracing::error!("Trame: the move was dropped, the line stays where it was");
            return;
        }
        // Keep the moved column/row selected at its new position.
        self.select_axis(moved);
    }

    /// Select a whole column/row band from a header click (`trame-selection`) and report
    /// it to Logic as a used-range rectangle.
    pub(crate) fn select_axis(&mut self, line: AxisPos) {
        self.state.selection = Selection::axis(line, line);
        self.viewport_changed = true;
        if let Err(SendError::Refused) = self.send_command_lossless(self.axis_active_cmd()) {
            tracing::error!("Trame: the outbox is full, the axis select was dropped");
        }
        self.announce_active();
    }

    /// Extend the active whole-axis band to `to` (Shift+click or a header
    /// drag), keeping the anchor. A band on the other axis, or no band, stays.
    /// A band extension changes the selection, so it refreshes the aggregates
    /// like every other selection path (`TRAME-UI-109`).
    pub(crate) fn extend_axis(&mut self, to: AxisPos) {
        if self.state.selection.kind != to.kind() {
            return;
        }
        self.state.selection.extend_axis(to);
        self.viewport_changed = true;
        if let Err(SendError::Refused) = self.send_command_lossless(self.axis_active_cmd()) {
            tracing::error!("Trame: the outbox is full, the axis extend was dropped");
        }
        self.announce_active();
    }

    /// Select the whole sheet from the header corner (`trame-selection`): a column band
    /// spanning every column.
    pub(crate) fn select_all(&mut self) {
        self.state.selection =
            Selection::axis(AxisPos::Col(Pos::<Col>::ZERO), AxisPos::Col(LAST_COL));
        self.viewport_changed = true;
        if let Err(SendError::Refused) = self.send_command_lossless(self.axis_active_cmd()) {
            tracing::error!("Trame: the outbox is full, the select-all was dropped");
        }
        self.announce_active();
    }
}

/// The width a column auto-fit gives the column holding `cells`: the widest
/// natural text, plus the cell padding, never under the minimum. A column with
/// no content takes the default width (`trame-resize`). `cells` is the whole
/// column (`TRAME-UI-128`).
pub(crate) fn fit_column_width(
    cells: &[crate::DisplayCell],
    font_cx: &mut FontContext,
    text_cache: &mut TextCache,
) -> Px<Doc> {
    let pad = (crate::render::CELL_PAD_X * 2.0).get();
    let widest = cells
        .iter()
        .filter(|cell| !cell.text.is_empty())
        .map(|cell| {
            let size = crate::render::cell_font_size(cell.size);
            text_cache
                .get_or_build(
                    font_cx,
                    &cell.text,
                    ambre_canvas::Look {
                        weight: cell.bold.into(),
                        slant: cell.italic,
                        family: cell.font.as_ref(),
                        ..ambre_canvas::Look::body(size, Px::<Doc>::new(f32::MAX))
                    },
                )
                .width()
        })
        .fold(0.0f32, f32::max);
    if cells.iter().any(|cell| !cell.text.is_empty()) {
        Px::<Doc>::new(widest + pad).max(crate::ui::grid::MIN_COL_WIDTH)
    } else {
        crate::ui::grid::COL_WIDTH
    }
}

/// The unit tests of the interact module.
#[cfg(test)]
#[path = "interact_tests.rs"]
mod tests;
