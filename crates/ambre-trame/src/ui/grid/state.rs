// ambre-trame/src/ui/grid/state.rs
// TrameUiState: construction, resize and zoom.

use super::*;
use crate::{COL_WIDTH, ROW_HEIGHT};
use ambre_client_core::cover::Clearance;
use ambre_core::Css;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::{Len, Pos};

/// All mutable UI state for the Trame grid on the UI Thread.
pub struct TrameUiState {
    /// The references of the open formula that read the active sheet, framed
    /// in their colours (`TRAME-UI-366`).
    pub(crate) formula_refs: Vec<crate::ui::formula_refs::ShownRef>,
    /// Top-left visible row (0-based).
    pub top_row: Pos<Row>,
    /// Top-left visible column (0-based).
    pub left_col: Pos<Col>,

    /// Current selection. Single-cell for now (`anchor == active`); the active
    /// cell drives the cursor, inline editor and formatting commands (`trame-selection`).
    pub selection: Selection,

    /// Number of full rows visible in the grid area (recomputed on resize).
    pub viewport_rows: Len<Row>,
    /// Number of full columns visible in the grid area.
    pub viewport_cols: Len<Col>,

    /// Canvas logical size in CSS pixels, set by ResizeObserver (`CANVAS-044`).
    pub canvas_width: Px<Surface>,
    pub canvas_height: Px<Surface>,

    /// Application zoom factor for the grid (1.0 = 100%). Scales cells, the
    /// row/col header strips and the cell font together (`trame-status-bar`).
    /// Pure local view state -- never persisted, never synced (like the scroll
    /// position). The browser's own page zoom (Ctrl+wheel / Ctrl+/-) is left
    /// untouched and zooms the whole page incl. chrome; this scales the grid only.
    pub zoom: ambre_core::Scale<ambre_core::Doc, ambre_core::View>,

    /// Whether the separators show (`CHROME-276`). View state, like the
    /// zoom: never persisted, never synced. The shell signal carries the
    /// whole look, and the grid keeps its two parts (`UI-THREAD-059`).
    pub gridlines: crate::render::Gridlines,
    /// Whether the header strips show (`CHROME-276`).
    pub headers: HeaderStrips,

    /// Cache of received cells: cell -> display data (text + formatting).
    ///
    /// A cell absent from the cache is shown as "pending" (grey background).
    /// Only cells within the last requested range + padding should be queried;
    /// we never evict entries because the grid is read-only for now.
    pub cell_cache: HashMap<CellPos, CellData>,

    /// Cells edited locally whose authoritative (recomputed) value has not yet
    /// arrived from the Logic thread. Rendered with a reduced-opacity veil so
    /// the optimistic value reads as "not yet confirmed". Cleared per cell when
    /// the next `ViewportData` carries it. UI-only derived state -- never synced.
    pub dirty_cells: HashSet<CellPos>,

    /// Cells whose formula evaluation failed, rendered with a small corner
    /// marker. Populated by [`TrameUiState::set_formula_error`], cleared when a
    /// valid value arrives. UI-only. No event of the bus calls the setter
    /// today, so only a test fills it.
    pub formula_errors: HashSet<CellPos>,

    /// Version of the last accepted `ViewportData` response (anti-flicker).
    pub accepted_version: ambre_core::Seq<ambre_bus::ViewportVersion>,

    /// Id of the sheet currently shown. Mirrors `TrameEvent::SheetList`; empty
    /// until the first one arrives. Tags the view's edit commands so they target
    /// the right sheet. The tab strip itself is DOM chrome (`SheetTabs`), fed by
    /// the same event -- the canvas only needs the active id, not the full list.
    pub active_sheet: Id<Sheet>,
    /// The name of that sheet, `None` until the Logic thread sent the tabs. A
    /// reference picked on it from another sheet takes it (`TRAME-UI-361`).
    pub(crate) active_name: Option<crate::message::SheetName>,

    /// Monotonically increasing version counter for outgoing `ScrollViewport` commands.
    pub(super) next_version: ambre_core::Seq<ambre_bus::ViewportVersion>,

    /// The version and the window of the last request for the whole window.
    /// A ranged change re-fetches its part of that window, unless a later
    /// request for the whole window already carries it (`TRAME-UI-184`).
    pub(super) full_request: Option<(ambre_core::Seq<ambre_bus::ViewportVersion>, CellRect)>,

    /// Grid column carrying the active shared filter, drawn with a funnel badge on
    /// its header (`trame-shared-filter`). `None` when no filter is active. Tracked from
    /// `TrameEvent::ViewportData`, with the rows the filter hides, and from
    /// `TrameEvent::FilterApplied` / `FilterCleared`; UI-only derived state.
    pub filtered_col: Option<Pos<Col>>,

    /// Whether this reader has a filter view open on the active sheet. The
    /// header strips then draw on a grey ground (`TRAME-UI-245`). Tracked
    /// from `TrameEvent::FilterViews`; UI-only, and no peer sees it.
    pub view_open: crate::ui::data_tools::ViewOpen,

    /// Whether a list rule covers the active cell, which then draws the arrow
    /// that opens its values (`TRAME-UI-246`). Tracked from
    /// `TrameEvent::StyleApplied` and `TrameEvent::DataRules`.
    pub list_arrow: crate::message::ListArrow,

    /// Absolute grid rows hidden by the active shared filter, sorted ascending
    /// (`trame-shared-filter`). Derived from the `is_filtered` flag of cached cells and
    /// rebuilt whenever the cache changes. The row axis collapses over these (see
    /// [`visible_offset`](Self::visible_offset)); fed to the renderer's
    /// `GridLayout`. UI-only derived state.
    pub hidden_rows: Vec<Pos<Row>>,

    /// Per-column widths (logical px) keyed by absolute grid column, fed by the
    /// Logic thread's `col_widths` viewport slice (`trame-resize`). A column
    /// with no entry uses the uniform [`COL_WIDTH`]. Drives every pixel mapping
    /// (the renderer's `GridLayout` and the hit-testing helpers below). UI-only
    /// derived state, mirrors the CRDT `col_widths_{sheet}` map.
    pub col_widths: HashMap<Pos<Col>, Px<Doc>>,
    /// Per-row heights (logical px) keyed by absolute grid row. Row analogue of
    /// [`col_widths`](Self::col_widths); absence uses [`ROW_HEIGHT`].
    pub row_heights: HashMap<Pos<Row>, Px<Doc>>,
    /// The cell a jump scrolled to, until the heights of its rows are known
    /// (`TRAME-UI-274`).
    pub(super) revealed: Option<CellPos>,

    /// The charts and the pictures over the cells of the active sheet.
    pub floating: crate::ui::floating::FloatingViews,

    /// The frozen pane of the active sheet, adopted from each viewport answer
    /// (`TRAME-UI-029`). Its rows are drawn under the column strip and its
    /// columns right of the row strip, whatever the scroll. The scroll origin
    /// never enters it: [`top_row`](Self::top_row) is at least its row count,
    /// and [`left_col`](Self::left_col) at least its column count
    /// (`TRAME-UI-193`).
    pub frozen: crate::message::FrozenPane,

    /// The range last copied/cut, drawn with animated marching-ants until the
    /// next copy or an Escape (`trame-clipboard`). `None` when nothing is on the
    /// clipboard. Stored as a rectangle in absolute grid coordinates. UI-only
    /// view state.
    pub clipboard_anchor: Option<CellRect>,

    /// While the fill handle is being dragged, the destination rectangle the
    /// release will fill (`trame-autofill`), normalized and always containing the
    /// source selection. `None` when no fill drag is in progress. Drawn as a
    /// dashed preview outline. UI-only view state.
    pub fill_preview: Option<CellRect>,

    /// While a header boundary is being dragged (`trame-resize`), the live
    /// guide line position. `Pos<Col>(x)` for a column resize (a vertical guide at
    /// logical x), `Pos<Row>(y)` for a row resize (a horizontal guide at y). `None`
    /// when no resize is in progress. UI-only view state.
    pub resize_preview: Option<ResizePreview>,

    /// The header boundary the pointer is hovering over the inline "+" zone of
    /// (`trame-headers`), drawn as a small "+" badge. `Some(ColInsert(i))` /
    /// `Some(RowInsert(i))` while hovered, `None` otherwise. UI-only view state.
    pub insert_hint: Option<HeaderHit>,

    /// The column/row header body the pointer is hovering over, tinted with
    /// `header_hover` for chrome-consistent hover feedback (`trame-sheets`).
    /// Only ever `Some(ColBody(_))` / `Some(RowBody(_))`; `None` otherwise.
    /// UI-only view state.
    pub hover_header: Option<HeaderHit>,

    /// While a selected column/row header is being dragged to a new position
    /// (Excel-style reorder), the target insertion slot. `Pos<Col>(i)` means the
    /// grabbed column would land left of column `i`, `Pos<Row>(i)` above row `i`.
    /// Drawn as a full-height/width guide line at that boundary. `None` when no
    /// reorder drag is in progress. UI-only view state.
    pub reorder_preview: Option<AxisPos>,

    /// Cells matched by the active Find query (`trame-find-replace`), drawn with a
    /// translucent highlight. Absolute grid cells from the last
    /// `TrameEvent::FindResult`; empty when the panel is closed or there is no
    /// match. UI-only view state, never synced.
    pub find_matches: Vec<CellPos>,

    /// What the open tool of `trame-tidy` would do, from the last
    /// `TrameEvent::Tidy`.
    pub preview: crate::ui::tidy_preview::Preview,

    /// The cells of the active sheet that hold an open comment thread, from
    /// the last `TrameEvent::SheetComments` (`TRAME-UI-221`). The overlay
    /// marks each one; the view keeps nothing else of the threads.
    pub comment_marks: Vec<CellPos>,

    /// The cells of the collaborators on the active sheet, from the last
    /// `TrameEvent::RemoteCursors`.
    pub colleagues: crate::ui::colleagues::Colleagues,
}

impl TrameUiState {
    /// The factors the grid supports (`ZOOM-002`). The chip lists the stops
    /// of the one ladder inside it (`ZOOM-006`).
    pub const ZOOM_RANGE: ambre_core::ZoomRange<ambre_core::Doc> = ambre_core::ZoomRange::new(
        ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(0.5),
        ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(2.0),
    );

    pub fn new(canvas_width: Px<Surface>, canvas_height: Px<Surface>) -> Self {
        let mut s = Self {
            top_row: Pos::<Row>::ZERO,
            left_col: Pos::<Col>::ZERO,
            selection: Selection::single(CellPos::ORIGIN),
            viewport_rows: Len::<Row>::ZERO,
            viewport_cols: Len::<Col>::ZERO,
            canvas_width,
            canvas_height,
            zoom: ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE,
            gridlines: crate::render::Gridlines::default(),
            headers: HeaderStrips::default(),
            cell_cache: HashMap::default(),
            dirty_cells: HashSet::default(),
            formula_errors: HashSet::default(),
            accepted_version: ambre_core::Seq::ZERO,
            active_sheet: Id::<Sheet>::from_text(String::new()),
            active_name: None,
            next_version: ambre_core::Seq::ZERO.next(),
            full_request: None,
            frozen: crate::message::FrozenPane::NONE,
            filtered_col: None,
            view_open: crate::ui::data_tools::ViewOpen::Closed,
            list_arrow: crate::message::ListArrow::Hidden,
            floating: crate::ui::floating::FloatingViews::default(),
            hidden_rows: Vec::new(),
            formula_refs: Vec::new(),
            col_widths: HashMap::default(),
            row_heights: HashMap::default(),
            revealed: None,
            resize_preview: None,
            insert_hint: None,
            hover_header: None,
            reorder_preview: None,
            clipboard_anchor: None,
            fill_preview: None,
            find_matches: Vec::new(),
            preview: crate::ui::tidy_preview::Preview::default(),
            comment_marks: Vec::new(),
            colleagues: crate::ui::colleagues::Colleagues::default(),
        };
        s.recompute_viewport_dims();
        s
    }

    /// Update canvas dimensions and recompute the visible range.
    pub fn resize(&mut self, width: Px<Surface>, height: Px<Surface>) {
        self.canvas_width = width;
        self.canvas_height = height;
        self.recompute_viewport_dims();
    }

    /// The name of the sheet the grid shows.
    pub(crate) fn shown_sheet_name(&self) -> &str {
        self.active_name.as_ref().map_or("", |name| name.as_str())
    }

    /// Bottom edge (logical px) of the scrollable grid area. The sheet-tab strip
    /// moved to DOM chrome (`SheetTabs`), so the grid now fills the full canvas
    /// height. The DOM strip occupies its own shell row outside this surface.
    pub fn grid_bottom(&self) -> Px<Surface> {
        self.canvas_height.max(self.header_h())
    }

    fn recompute_viewport_dims(&mut self) {
        let grid_h = (self.grid_bottom() - self.header_h()).max(Px::<Surface>::ZERO);
        let grid_w = (self.canvas_width - self.header_w()).max(Px::<Surface>::ZERO);
        let (row_h, col_w) = (self.scaled(ROW_HEIGHT), self.scaled(COL_WIDTH));
        // ceil() already accounts for the partially-visible row/col at the edge.
        // No +1 needed: viewport_rows is the count of rows that start within the
        // grid area, whether fully or partially visible. A window and a page
        // read it; a scroll to a cell counts the real sizes instead.
        self.viewport_rows = Len::<Row>::new((grid_h / row_h).ceil() as u32);
        self.viewport_cols = Len::<Col>::new((grid_w / col_w).ceil() as u32);
    }

    /// The grid's zoom, read through the one engine (`UI-THREAD-012`).
    pub fn zoom_engine(&self) -> ambre_core::Zoom<ambre_core::Doc> {
        ambre_core::Zoom::at(Self::ZOOM_RANGE, self.zoom)
    }

    /// Set the grid zoom factor (clamped to the grid's range), keeping the
    /// top-left scroll origin pinned. Recomputes the visible range. Returns
    /// `true` when the zoom actually changed, so the caller can repaint and
    /// re-request the (now differently sized) viewport.
    pub fn set_zoom(&mut self, zoom: ambre_core::Scale<ambre_core::Doc, ambre_core::View>) -> bool {
        let z = self.zoom_engine().to(zoom).factor();
        if (z.get() - self.zoom.get()).abs() < f64::EPSILON {
            return false;
        }
        self.zoom = z;
        self.recompute_viewport_dims();
        true
    }

    /// Show or hide the separators and the header strips (`CHROME-276`).
    /// A change of the strips moves every cell, so the visible range is
    /// recomputed. Returns `true` when the look changed.
    pub fn set_look(&mut self, look: GridLook) -> bool {
        if self.gridlines == look.gridlines && self.headers == look.headers {
            return false;
        }
        self.gridlines = look.gridlines;
        self.headers = look.headers;
        self.recompute_viewport_dims();
        true
    }

    /// Zoom to `asked` about a point of the canvas (`ZOOM-003`). The factor
    /// comes from the one engine, and the anchor is the grid's own mapping.
    /// The grid scrolls by whole cells, so the cell under the point stays.
    /// The frozen band and the first row and column bound that scroll. A point over a
    /// header or past the cells keeps the top-left cell. Returns `true`
    /// when the zoom changed.
    pub fn zoom_about(
        &mut self,
        asked: ambre_core::Scale<ambre_core::Doc, ambre_core::View>,
        at: ambre_core::Point<Px<ambre_core::View>>,
    ) -> bool {
        let under = self.cell_at(at);
        if !self.set_zoom(asked) {
            return false;
        }
        let Some(cell) = under else {
            return true;
        };
        // Variable sizes and hidden rows can leave the first pan a cell short.
        // The pan repeats until the cell is back or the grid stops.
        for _ in 0..4 {
            let Some(now) = self.cell_at(at) else {
                break;
            };
            if now == cell
                || !self.show_from(
                    self.top_row + (cell.row - now.row),
                    self.left_col + (cell.col - now.col),
                )
            {
                break;
            }
        }
        true
    }

    /// Zoom so the selection shows whole, its top-left cell at the top-left
    /// of the cells, through the one engine (`ZOOM-007`). A band of whole
    /// columns or rows frames its own axis alone. The factor is clamped to
    /// the grid's range, so a range too large to show stops at the floor.
    /// The selection stays as it was (`ZOOM-010`). The selection lands clear
    /// of the strips `clear` takes of the canvas (`ZOOM-011`). Returns `true`
    /// when the view moved.
    pub fn zoom_to_selection(&mut self, clear: Clearance) -> bool {
        self.frame_cells(
            self.selection.selected().every_cell(),
            self.selection.kind,
            clear,
        )
    }

    /// Zoom so the used range shows whole from the first cell, through the one
    /// engine (`CHROME-278`, `ZOOM-007`). The factor is clamped to the grid's
    /// range. The selection stays as it was (`ZOOM-010`), and the cells land
    /// clear of the strips `clear` takes of the canvas (`ZOOM-011`). Returns
    /// `true` when the view moved.
    pub fn fit_to_window(&mut self, used: CellRect, clear: Clearance) -> bool {
        let from_origin = CellRect::spanning(CellPos::ORIGIN, used.bottom_right);
        self.frame_cells(from_origin, SelKind::Cells, clear)
    }

    /// Zoom so `rect` shows whole, its top-left cell at the top-left of the
    /// cells. A band of `kind` frames its own axis alone.
    fn frame_cells(&mut self, rect: CellRect, kind: SelKind, clear: Clearance) -> bool {
        let zoom = self.zoom.get();
        // Past what the floor shows, the sum only proves the floor governs.
        let floor = Self::ZOOM_RANGE.floor().get();
        let cap_w = self.canvas_width.get() / floor;
        let cap_h = self.grid_bottom().get() / floor;
        let at_one = |len: Px<Doc>| f64::from(len.get());
        let mut cols = 0.0;
        for col in rect.top_left.col.through(rect.bottom_right.col) {
            cols += at_one(self.col_widths.get(&col).copied().unwrap_or(COL_WIDTH));
            if cols > cap_w {
                break;
            }
        }
        let mut rows = 0.0;
        for row in rect.top_left.row.through(rect.bottom_right.row) {
            if !self.is_row_hidden(row) {
                rows += at_one(self.row_heights.get(&row).copied().unwrap_or(ROW_HEIGHT));
            }
            if rows > cap_h {
                break;
            }
        }
        // The header strips and the frozen bands zoom with the cells, so they
        // join the content the canvas must hold.
        let chrome_w = (self.header_w() + self.frozen_w()).get() / zoom;
        let chrome_h = (self.header_h() + self.frozen_h()).get() / zoom;
        // A band leaves the other axis free: a sliver there never governs.
        let (across, down) = match kind {
            SelKind::Cells => (cols + chrome_w, rows + chrome_h),
            SelKind::Cols => (cols + chrome_w, f64::from(f32::MIN_POSITIVE)),
            SelKind::Rows => (f64::from(f32::MIN_POSITIVE), rows + chrome_h),
        };
        // The room ends short of the strips at the far edges (`ZOOM-011`). A
        // pair of strips that leaves an axis no room is dropped, as the board
        // drops it. A band keeps its other axis, so no strip moves that one.
        let strip = |v: Px<Css>| f64::from(v.get()).max(0.0);
        let pair = |near: Px<Css>, far: Px<Css>, room: Px<Surface>| {
            let (near, far) = (strip(near), strip(far));
            if near + far < room.get() {
                (near, far)
            } else {
                (0.0, 0.0)
            }
        };
        let (near_x, far_x) = pair(clear.left, clear.right, self.canvas_width);
        let (near_y, far_y) = pair(clear.top, clear.bottom, self.grid_bottom());
        let near_x = if kind == SelKind::Rows { 0.0 } else { near_x };
        let near_y = if kind == SelKind::Cols { 0.0 } else { near_y };
        let view = ambre_core::Vector::new(
            (self.canvas_width - Px::<Surface>::new(far_x)).view_length(),
            (self.grid_bottom() - Px::<Surface>::new(far_y)).view_length(),
        );
        // The grid scrolls by whole cells, so a strip at the near edge moves
        // the first cell shown back until the selection starts past it. The
        // cells walked join the content the room must hold.
        let (first_col, first_row) = (rect.top_left.col, rect.top_left.row);
        let lead_cols = |need: f64| {
            let (mut col, mut lead) = (first_col, 0.0);
            while lead < need
                && let Some(prev) = col.prev()
                && prev >= self.frozen.cols.as_end()
            {
                col = prev;
                lead += at_one(self.col_widths.get(&col).copied().unwrap_or(COL_WIDTH));
            }
            (col, lead)
        };
        let lead_rows = |need: f64| {
            let (mut row, mut top, mut lead) = (first_row, first_row, 0.0);
            while lead < need
                && let Some(prev) = row.prev()
                && prev >= self.frozen.rows.as_end()
            {
                row = prev;
                if !self.is_row_hidden(row) {
                    top = row;
                    lead += at_one(self.row_heights.get(&row).copied().unwrap_or(ROW_HEIGHT));
                }
            }
            (top, lead)
        };
        let leads = |z: f64| {
            (
                lead_cols(near_x / z - chrome_w),
                lead_rows(near_y / z - chrome_h),
            )
        };
        let frame = |lead_w: f64, lead_h: f64| {
            let content = ambre_core::Vector::new(
                Px::<Doc>::new((across + lead_w) as f32),
                Px::<Doc>::new((down + lead_h) as f32),
            );
            self.zoom_engine().framing(content, view)
        };
        let Some(mut framed) = frame(0.0, 0.0) else {
            return false;
        };
        let mut at = leads(framed.factor().get());
        // A longer walk lowers the zoom, which may ask a longer walk. The
        // zoom only falls and the walk only grows, so a few rounds settle.
        for _ in 0..8 {
            let Some(next) = frame(at.0.1, at.1.1) else {
                break;
            };
            if next.factor().get() >= framed.factor().get() {
                break;
            }
            framed = next;
            at = leads(framed.factor().get());
        }
        let ((lead_col, _), (lead_row, _)) = at;
        let zoomed = self.set_zoom(framed.factor());
        let top = match kind {
            SelKind::Cols => self.top_row,
            SelKind::Cells | SelKind::Rows => lead_row,
        };
        let left = match kind {
            SelKind::Rows => self.left_col,
            SelKind::Cells | SelKind::Cols => lead_col,
        };
        let scrolled = self.show_from(top, left);
        zoomed || scrolled
    }
}
