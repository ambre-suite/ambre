//! The PDF export of a sheet (`features/ambre-spec-trame-pdf-export.md
//! section 3`).
//!
//! The export cuts the printed range into pages at row and column edges. It
//! draws each page with the screen's own sheet walk onto a recorded page
//! (`PDF-001`). The walk runs one page per slice, so the Logic thread serves
//! the view between two pages (`TRAME-IO-076`, `ARCH-030`). The PDF converter
//! module writes the recorded pages on the converter thread, never on the
//! Logic thread (`ARCH-124`). The sheet owes the request under a ticket, and
//! the answer hands over the file.
//!
//! The export reads the document and writes nothing to it (`PDF-002`). Each
//! slice packs the cells of its own page through the viewport's packer, so a
//! page holds what the screen shows. A command other than a scroll or a
//! selection lands the running export whole first, and so does a remote
//! delta. The document therefore stands still for the length of the walk.

use std::collections::{BTreeMap, VecDeque};

use ambre_bus::interop::{
    ConversionProgress, Direction, ExportedFile, FileFormat, InteropAnswer, InteropError, Outcome,
    Steps,
};
use ambre_canvas::{TextCache, Theme};
use ambre_client_core::ExportFilename;
use ambre_convert::{Conversion, ConvertError, Converted};
use ambre_core::id::{Id, Sheet};
use ambre_core::index::{Pos, Span};
use ambre_core::{Count, PrintUnit, Pt, Scale, StopCause, Surface, View};
use ambre_draw::list::{ListRecorder, PrintDocument, PrintPage, RecorderTables};
use ambre_draw::{Affine, DocumentWalk, DrawSurface, FontContext, Rect};
use ambre_xlsx::report::XlsxConstruct;

use super::floating::{Export, PrintedFiles};
use super::print_objects::{ObjectPage, PrintedObjects};
use super::*;
use crate::message::{
    PageSetup, PdfExport, PrintFit, PrintRange, TitleRow, TrameConstruct, TrameReport,
};
use crate::render::{
    CellContent, SheetAxes, SheetCell, SheetCells, SheetView, SheetWalk, TextPass,
};
use crate::ui::grid::CellData;
use crate::{COL_WIDTH, ROW_HEIGHT};

/// How much of a running export one call walks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintPace {
    /// One page, then the call returns (`ARCH-030`).
    Slice,
    /// Every page left, then the file (`ARCH-031`).
    Whole,
}

/// One page of a printed range: the columns and the rows it holds, and the
/// row that heads it when the title row repeats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PageCut {
    /// The columns of the page, a band of whole columns.
    pub(crate) cols: Span<Col>,
    /// The rows of the page, a band of whole rows.
    pub(crate) rows: Span<Row>,
    /// The title row drawn above the page's own rows, if any.
    pub(crate) title: Option<Pos<Row>>,
}

/// The rows one slice of an export measures before the pages are cut.
const MEASURED_ROWS: ambre_core::index::Len<Row> = ambre_core::index::Len::<Row>::new(512);

/// A range cut into pages, and the zoom every page draws at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pagination {
    /// The pixels of a page per pixel of the sheet.
    pub(crate) zoom: Scale<Doc, View>,
    /// The pages, down the rows first, then across the columns. Empty when
    /// the range would cut into more than the page bound (`TRAME-IO-108`).
    pub(crate) pages: Vec<PageCut>,
}

/// The part of a page the cells may cover: the paper less its margins, in
/// document pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PrintArea {
    /// The width the cells may cover.
    pub(crate) width: Px<Doc>,
    /// The height the cells may cover.
    pub(crate) height: Px<Doc>,
}

impl PrintArea {
    /// The area of the paper of `setup` inside its margins.
    pub(crate) fn of(setup: PageSetup) -> Self {
        let paper = setup.sheet();
        let m = setup.margins;
        Self {
            width: (paper.width - m.left - m.right).to_doc_px(),
            height: (paper.height - m.top - m.bottom).to_doc_px(),
        }
    }
}

/// A slack under which a band still fits: a sum of widths may miss an exact
/// fit by a rounding error.
const FIT_SLACK: Px<Surface> = Px::<Surface>::new(1e-6);

/// The most pages one PDF export of a sheet cuts. The recorder keeps every
/// page until the converter writes the file (`TRAME-IO-108`,
/// `ambre-spec-budgets.md section 6`).
pub(crate) const PDF_EXPORT_MAX_PAGES: Count<PrintedPages> = Count::<PrintedPages>::new(2_000);

/// The pages of one PDF export.
pub(crate) enum PrintedPages {}

impl ambre_core::NarrowCount for PrintedPages {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PrintedPages");
}

/// The room each band of an axis may fill.
#[derive(Clone, Copy)]
struct BandRoom {
    /// The room of the first band.
    first: Px<Surface>,
    /// The room of every later band.
    rest: Px<Surface>,
}

/// Cut `range` into pages of `area`, on `axes`, as `options` asks
/// (`TRAME-IO-072` to `TRAME-IO-074`).
///
/// A band of columns takes whole columns while it fits the width of the area.
/// A band of rows takes whole rows while it fits the height. A column or a row
/// too large for the area alone takes a page of its own, which clips it. A
/// hidden row takes no height and never opens a page.
pub(crate) fn paginate(
    range: CellRect,
    axes: &SheetAxes<'_>,
    area: PrintArea,
    options: PdfExport,
) -> Pagination {
    let col_width = |col: Pos<Col>| {
        Px::<Surface>::new(f64::from(
            axes.col_widths
                .get(&col)
                .copied()
                .unwrap_or(axes.col_width)
                .get(),
        ))
    };
    let row_height = |row: Pos<Row>| {
        if axes.is_hidden(row) {
            Px::<Surface>::ZERO
        } else {
            Px::<Surface>::new(f64::from(
                axes.row_heights
                    .get(&row)
                    .copied()
                    .unwrap_or(axes.row_height)
                    .get(),
            ))
        }
    };
    let total_width: Px<Surface> = range.cols().into_iter().map(col_width).sum();
    let area_width = Px::<Surface>::new(f64::from(area.width.get()));
    let zoom = match options.fit {
        PrintFit::Width if total_width > area_width => area_width.get() / total_width.get(),
        PrintFit::ActualSize | PrintFit::Width => 1.0,
    };
    let room_width = Px::<Surface>::new(area_width.get() / zoom);
    let room_height = Px::<Surface>::new(f64::from(area.height.get()) / zoom);

    let first = range.top_left.row;
    let title_height = row_height(first);
    // The title row repeats only where it leaves room for a row of the page.
    let title = (options.title_row == TitleRow::Repeated
        && range.row_count().get() > 1
        && title_height > Px::<Surface>::ZERO
        && title_height < room_height)
        .then_some(first);

    let col_bands = bands(
        range.cols(),
        col_width,
        BandRoom {
            first: room_width,
            rest: room_width,
        },
    );
    let row_bands = bands(
        range.rows(),
        row_height,
        BandRoom {
            first: room_height,
            rest: match title {
                Some(_) => room_height - title_height,
                None => room_height,
            },
        },
    );
    // A peer sizes the range with one far cell: the cut is counted before
    // a page is built (`TRAME-IO-108`).
    let count = Count::<PrintedPages>::of(col_bands.len().saturating_mul(row_bands.len()));
    if count > PDF_EXPORT_MAX_PAGES {
        return Pagination {
            zoom: Scale::<Doc, View>::positive(zoom),
            pages: Vec::new(),
        };
    }
    let pages = col_bands
        .iter()
        .flat_map(|&cols| {
            row_bands
                .iter()
                .enumerate()
                .map(move |(index, &rows)| PageCut {
                    cols,
                    rows,
                    title: title.filter(|_| index > 0),
                })
        })
        .collect();
    Pagination {
        zoom: Scale::<Doc, View>::positive(zoom),
        pages,
    }
}

/// Cut `span` into bands of whole positions. A band takes positions while
/// their sizes sum within its room, and always takes one.
fn bands<A: ambre_core::index::Axis>(
    span: Span<A>,
    size: impl Fn(Pos<A>) -> Px<Surface>,
    room: BandRoom,
) -> Vec<Span<A>> {
    let mut out = Vec::new();
    let mut start = span.start;
    let mut used = Px::<Surface>::ZERO;
    for pos in span {
        let size = size(pos);
        let fits = if out.is_empty() {
            room.first
        } else {
            room.rest
        };
        if pos != start && used + size > fits + FIT_SLACK {
            out.push(Span::new(start, pos));
            start = pos;
            used = Px::<Surface>::ZERO;
        }
        used += size;
    }
    out.push(Span::new(start, span.end));
    out
}

/// The cells of one page as the walk reads them, in the order of the grid.
/// The order makes two walks of one page record the same calls (`PDF-004`).
pub(crate) struct PrintCells(BTreeMap<CellPos, CellData>);

impl PrintCells {
    /// The walk's view of the packed cells `cells`.
    pub(crate) fn new(cells: Vec<DisplayCell>) -> Self {
        // One insert per cell, not `collect`. A collect into a map sorts
        // the pairs first, and that stable sort is one more large function in
        // Main (`ambre-spec-budgets.md section 5`). A later cell at a position
        // replaces an earlier one, as the collect did.
        let mut map = BTreeMap::new();
        for cell in cells {
            map.insert(CellPos::new(cell.row, cell.col), CellData::from(cell));
        }
        Self(map)
    }

    /// The heights of `all` the page `cut` lays out on: its rows, its title
    /// row, and the rows a merged block crosses to reach it. A position sums
    /// every height it is given, so a page is given its own alone.
    fn heights(
        &self,
        cut: &PageCut,
        all: &HashMap<Pos<Row>, Px<Doc>>,
    ) -> HashMap<Pos<Row>, Px<Doc>> {
        let masters = self
            .0
            .iter()
            .filter(|(_, cell)| cell.merge_span.is_some())
            .map(|(at, _)| at.row);
        let first = masters.fold(cut.rows.start, Pos::min);
        cut.title
            .into_iter()
            .chain(Span::new(first, cut.rows.end))
            .filter_map(|row| Some((row, *all.get(&row)?)))
            .collect()
    }
}

impl SheetCells for PrintCells {
    fn cell(&self, at: CellPos) -> Option<SheetCell<'_>> {
        self.0.get(&at).map(|c| SheetCell {
            content: c.content(&c.text),
            merge_span: c.merge_span,
        })
    }

    fn for_each_merge(&self, f: &mut dyn FnMut(CellPos, MergeSpan, CellContent<'_>)) {
        for (&at, c) in &self.0 {
            if let Some(span) = c.merge_span {
                f(at, span, c.content(&c.text));
            }
        }
    }
}

/// Draw the page `cut` onto any surface: the title row first when the page
/// repeats it, then the page's own rows below it. Each band is the screen's
/// sheet walk over its region of the sheet, under a camera that places the
/// region on the paper (`PDF-001`). The surface counts in points.
pub(crate) fn paint_page<S: DrawSurface>(
    surface: &mut S,
    cut: &PageCut,
    view: &SheetView<'_>,
    walk: &mut SheetWalk<'_>,
    zoom: Scale<Doc, View>,
    setup: PageSetup,
) {
    let axes = &view.axes;
    let area = PrintArea::of(setup);
    let left = f64::from(setup.margins.left.to_doc_px().get());
    let top_edge = f64::from(setup.margins.top.to_doc_px().get());
    let x0 = axes.col_x(cut.cols.start).get();
    let x1 = axes.col_x(cut.cols.end).get();
    let band = |rows: Span<Row>| {
        Rect::new(
            x0,
            axes.row_y(rows.start).get(),
            x1,
            axes.row_y(rows.end).get(),
        )
    };
    surface.push_transform(Affine::scale(1.0 / f64::from(Pt::DOC_PX)));
    surface.push_clip(Rect::new(
        left,
        top_edge,
        left + f64::from(area.width.get()),
        top_edge + f64::from(area.height.get()),
    ));
    let mut top = top_edge;
    let regions = cut
        .title
        .map(|row| band(Span::new(row, row.next())))
        .into_iter()
        .chain(std::iter::once(band(cut.rows)));
    for region in regions {
        surface.push_transform(
            Affine::translate((left, top))
                * Affine::scale(zoom.get())
                * Affine::translate((-region.x0, -region.y0)),
        );
        walk.walk(view, region, surface);
        surface.pop_transform();
        top += region.height() * zoom.get();
    }
    surface.pop_clip();
    surface.pop_transform();
}

/// A PDF export the user asked for: its sheet and the cells it covers.
#[derive(Clone)]
pub(super) struct PrintAsk {
    sheet: Id<Sheet>,
    range: CellRect,
    options: PdfExport,
}

/// A PDF export between two slices: the pages left to draw, the recorded
/// file so far, and the caches the walk keeps between pages.
pub(super) struct PrintJob {
    /// The rows whose height is not measured yet. The pages are cut once
    /// none is left.
    unmeasured: Span<Row>,
    /// The height of each measured row that differs from the default.
    row_heights: HashMap<Pos<Row>, Px<Doc>>,
    /// The printed range, and what the user asked of it.
    range: CellRect,
    options: PdfExport,
    /// The pages left, in print order.
    pages: VecDeque<PageCut>,
    /// The zoom every page draws at.
    zoom: Scale<Doc, View>,
    /// The page format every page draws on.
    setup: PageSetup,
    /// The rows the shared filter hides, sorted, as the walk reads them.
    hidden_rows: Vec<Pos<Row>>,
    /// The pages recorded so far, and every face once.
    document: PrintDocument,
    tables: RecorderTables,
    /// The objects over the cells, read once every row is measured.
    objects: Option<PrintedObjects>,
    /// The files of the pictures over the cells.
    files: PrintedFiles,
    /// The shaped text of the cells, kept from page to page.
    text_cache: TextCache,
    /// The name the file is handed to the browser under.
    filename: ambre_client_core::ExportFilename,
    /// The pages drawn so far, as the progress counts them.
    printed: Count<Steps>,
    /// Every page of the export.
    total: Count<Steps>,
}

/// The ground of a title on a page or in a file, which are always light.
pub(in crate::logic) fn light_header() -> ambre_core::Rgb {
    ambre_draw::list::rgba_of(Theme::Light.palette().header_bg).rgb()
}

impl TrameState {
    /// Whether a PDF export runs (`TRAME-IO-076`).
    #[must_use]
    pub fn is_printing(&self) -> bool {
        self.print_job.is_some() || !self.prints.is_empty()
    }

    /// Start a PDF export of the active sheet under `options`. Its pictures are
    /// fetched first. [`print_slice`](Self::print_slice) then measures its
    /// rows, cuts its pages and draws them.
    ///
    /// # Errors
    ///
    /// [`StopCause::NothingToConvert`] when the range holds no cell to print
    /// (`TRAME-IO-075`), and [`StopCause::PastBound`] when it would cut into
    /// more than the page bound (`TRAME-IO-108`).
    pub fn print_start(&mut self, options: PdfExport) -> Result<(), StopCause> {
        self.settle_whole_pivots();
        let Some(used) = self.print_extent() else {
            return Err(StopCause::NothingToConvert);
        };
        let range = match options.range {
            PrintRange::UsedRange => used,
            PrintRange::Selection => {
                let selection = self.selected().every_cell();
                let top_left = selection.top_left;
                let bottom_right = CellPos::new(
                    selection.bottom_right.row.min(used.bottom_right.row),
                    selection.bottom_right.col.min(used.bottom_right.col),
                );
                if top_left.row > bottom_right.row || top_left.col > bottom_right.col {
                    return Err(StopCause::NothingToConvert);
                }
                CellRect::spanning(top_left, bottom_right)
            }
        };
        let ask = PrintAsk {
            sheet: self.active_sheet.clone(),
            range,
            options,
        };
        let job = self.print_open(&ask, PrintedFiles::default())?;
        let pictures = self.sheet_pictures();
        if pictures.is_empty() {
            self.print_job = Some(job);
        } else {
            self.fetch_files(pictures, Export::Print(ask));
        }
        Ok(())
    }

    /// The export `ask` names, before its first slice, on the active sheet.
    fn print_open(&self, ask: &PrintAsk, files: PrintedFiles) -> Result<Box<PrintJob>, StopCause> {
        let PrintAsk { range, options, .. } = *ask;
        let mut hidden_rows: Vec<Pos<Row>> = self.hidden_rows.iter().copied().collect();
        hidden_rows.sort_unstable();
        let axes = SheetAxes {
            col_width: COL_WIDTH,
            row_height: ROW_HEIGHT,
            col_widths: &self.col_widths,
            row_heights: &self.row_heights,
            hidden_rows: &hidden_rows,
        };
        // The format the sheet stores, each field the gesture overrides in
        // its place (`TRAME-IO-022`, `TRAME-IO-100`). Neither is written
        // anywhere (`TRAME-IO-031`).
        let setup = self
            .page_setup(&self.active_sheet)
            .patched(options.page)
            .printable();
        let paper = setup.sheet();
        // The text can only make a row taller, so a range past the page bound
        // at these heights is refused before a row is measured.
        if paginate(range, &axes, PrintArea::of(setup), options)
            .pages
            .is_empty()
        {
            return Err(StopCause::PastBound);
        }
        let filename = ambre_client_core::ExportFilename::from_title(
            self.sheet_title(&self.active_sheet).as_str(),
            "sheet",
            ambre_client_core::ExportExtension::Pdf,
        );
        Ok(Box::new(PrintJob {
            unmeasured: range.rows(),
            row_heights: self.row_heights.clone(),
            range,
            options,
            pages: VecDeque::new(),
            zoom: Scale::<Doc, View>::positive(1.0),
            setup,
            hidden_rows,
            document: PrintDocument::new(PrintPage {
                width: paper.width.in_unit::<Pt>(),
                height: paper.height.in_unit::<Pt>(),
            }),
            tables: RecorderTables::default(),
            objects: None,
            files,
            text_cache: TextCache::new(),
            filename,
            printed: Count::ZERO,
            total: Count::ZERO,
        }))
    }

    /// Open the next export whose files came. The user may show another sheet
    /// by now: this one is walked whole, and the view keeps its own.
    fn print_next(&mut self, font_cx: &mut FontContext) -> Option<TrameOutcome> {
        let (ask, files) = self.prints.pop_front()?;
        let shown = (ask.sheet != self.active_sheet).then(|| self.active_sheet.clone());
        if shown.is_some() {
            if !self.all_sheet_ids().contains(&ask.sheet) {
                return Some(print_failed(StopCause::NothingToConvert));
            }
            self.active_sheet = ask.sheet.clone();
            self.reseed_active_sheet();
        }
        let mut outcome = None;
        match self.print_open(&ask, files) {
            Ok(job) => self.print_job = Some(job),
            Err(cause) => outcome = Some(print_failed(cause)),
        }
        if let Some(shown) = shown {
            if outcome.is_none() {
                outcome = Some(self.walk_print(font_cx, PrintPace::Whole));
            }
            self.active_sheet = shown;
            self.reseed_active_sheet();
        }
        outcome
    }

    /// Measure the next rows of `job`: as many as one pass shapes, and at most
    /// [`MEASURED_ROWS`]. Cut the pages once none is left (`TRAME-UI-264`). No
    /// page when the measured heights cut past the page bound (`TRAME-IO-108`).
    fn measure_print(&mut self, job: &mut PrintJob) {
        let start = job.unmeasured.start;
        let end = (start + MEASURED_ROWS).min(job.unmeasured.end);
        let asked = self.asked_heights(Span::new(start, end));
        job.row_heights.extend(
            asked
                .rows
                .into_iter()
                .filter_map(|(row, h)| Some((row, h?))),
        );
        job.unmeasured = Span::new(asked.rest.start, job.unmeasured.end);
        if !job.unmeasured.is_empty() {
            return;
        }
        let axes = SheetAxes {
            col_width: COL_WIDTH,
            row_height: ROW_HEIGHT,
            col_widths: &self.col_widths,
            row_heights: &job.row_heights,
            hidden_rows: &job.hidden_rows,
        };
        let cut = paginate(job.range, &axes, PrintArea::of(job.setup), job.options);
        job.zoom = cut.zoom;
        job.total = Count::<Steps>::of(cut.pages.len());
        job.pages = cut.pages.into();
    }

    /// The cells of the active sheet a print covers. They run from the first
    /// cell to the last one that holds a value, a style or a merged block, or that
    /// a chart covers. `None` on a sheet with none of the four.
    fn print_extent(&self) -> Option<CellRect> {
        let index = self.index.clone();
        let values = self.used_extent(&self.active_sheet, &index);
        let styled = self.styles.keys().copied();
        let merged = self.merges.values().copied();
        let last = values
            .into_iter()
            .chain(styled)
            .chain(merged)
            .chain(self.floating_extent())
            .reduce(|a, b| CellPos::new(a.row.max(b.row), a.col.max(b.col)))?;
        Some(CellRect::spanning(CellPos::ORIGIN, last))
    }

    /// Take `pace` of the exports that are ready: one page of the running one,
    /// or every page of each.
    pub fn print_slice(&mut self, font_cx: &mut FontContext, pace: PrintPace) -> TrameOutcome {
        let mut display = Vec::new();
        while self.is_printing() {
            let outcome = match self.print_job {
                Some(_) => Some(self.walk_print(font_cx, pace)),
                None => self.print_next(font_cx),
            };
            let walked = outcome.is_some();
            display.extend(outcome.into_iter().flat_map(|outcome| outcome.display));
            if walked && pace == PrintPace::Slice {
                break;
            }
        }
        TrameOutcome::display_only(display)
    }

    /// Walk `pace` of the running export: one page, or every page left. The
    /// slice that draws the last page owes the converter thread the write of
    /// the recorded file, and answers nothing yet (`ARCH-124`). A slice short
    /// of the end answers its progress. No slice answers a delta (`PDF-002`).
    fn walk_print(&mut self, font_cx: &mut FontContext, pace: PrintPace) -> TrameOutcome {
        let Some(mut job) = self.print_job.take() else {
            return TrameOutcome::display_only(Vec::new());
        };
        let indices = self.engine_indices();
        self.engine.compute_all_dirty(&indices);
        // The words of a chart leave in the language the user reads.
        ambre_commands::show_locale(job.options.language);
        while !job.unmeasured.is_empty() {
            self.measure_print(&mut job);
            if job.unmeasured.is_empty() {
                break;
            }
            if pace == PrintPace::Slice {
                self.print_job = Some(job);
                return TrameOutcome::display_only(Vec::new());
            }
        }
        if job.total == Count::ZERO {
            self.print_job = Some(job);
            return self.print_stop(StopCause::PastBound);
        }
        let palette = Theme::Light.palette();
        while let Some(cut) = job.pages.pop_front() {
            let cells = PrintCells::new(self.pack_page(&cut));
            let row_heights = cells.heights(&cut, &job.row_heights);
            let view = SheetView {
                cells: &cells,
                axes: SheetAxes {
                    col_width: COL_WIDTH,
                    row_height: ROW_HEIGHT,
                    col_widths: &self.col_widths,
                    row_heights: &row_heights,
                    hidden_rows: &job.hidden_rows,
                },
                palette,
                text_pass: TextPass::WithText,
                gridlines: crate::render::Gridlines::Shown,
            };
            let mut walk = SheetWalk {
                font_cx: &mut *font_cx,
                text_cache: &mut job.text_cache,
                cells_drawn: ambre_core::Count::<ambre_canvas::CellsDrawn>::ZERO,
            };
            let mut recorder = ListRecorder::new(&mut job.document, &mut job.tables);
            paint_page(&mut recorder, &cut, &view, &mut walk, job.zoom, job.setup);
            let page = ObjectPage {
                cut: &cut,
                axes: SheetAxes {
                    row_heights: &job.row_heights,
                    ..view.axes
                },
                zoom: job.zoom,
                setup: job.setup,
                palette,
            };
            let files = &mut job.files;
            let objects = job.objects.get_or_insert_with(|| {
                PrintedObjects::new(self.floating_views(), std::mem::take(files))
            });
            objects.paint(&mut recorder, &page, font_cx);
            recorder.finish();
            job.printed = job.printed.incremented();
            if pace == PrintPace::Slice {
                break;
            }
        }
        if !job.pages.is_empty() {
            let progress = ConversionProgress::new(Direction::Export, job.printed, job.total);
            self.print_job = Some(job);
            return TrameOutcome::display_only(vec![TrameEvent::Interop(InteropAnswer::Progress(
                progress,
            ))]);
        }
        let PrintJob {
            document,
            filename,
            objects,
            ..
        } = *job;
        let mut report = TrameReport::new(Direction::Export, FileFormat::Pdf);
        report.record_count(
            TrameConstruct::Excel(XlsxConstruct::Picture),
            Outcome::Dropped,
            objects.map_or(Count::ZERO, |objects| objects.missing()),
        );
        self.file_jobs.ask(
            ambre_bus::next_request(),
            Conversion::WritePdf {
                document: Box::new(document),
            },
            super::interop::FileJob::WritePdf {
                filename,
                report: Box::new(report),
            },
        );
        TrameOutcome::display_only(Vec::new())
    }

    /// Stop the running export with `cause`, and answer it: the converter
    /// module or the faces it needs are gone.
    pub fn print_stop(&mut self, cause: StopCause) -> TrameOutcome {
        if self.print_job.take().is_none() {
            return TrameOutcome::display_only(Vec::new());
        }
        print_failed(cause)
    }

    /// The display cells page `cut` draws: its band, its title row, and the
    /// master of each merged block that reaches into the page from outside.
    fn pack_page(&self, cut: &PageCut) -> Vec<DisplayCell> {
        let corner = |rows: Span<Row>| {
            let last_row = rows.last()?;
            let last_col = cut.cols.last()?;
            Some(CellRect::spanning(
                CellPos::new(rows.start, cut.cols.start),
                CellPos::new(last_row, last_col),
            ))
        };
        let band = corner(cut.rows);
        let title = cut.title.and_then(|row| corner(Span::new(row, row.next())));
        let windows: Vec<CellRect> = band.into_iter().chain(title).collect();
        let mut cells: Vec<DisplayCell> = windows
            .iter()
            .flat_map(|&window| self.pack_cells(window))
            .collect();
        let mut masters: Vec<CellPos> = self
            .merges
            .iter()
            .filter(|&(&master, &end)| {
                let block = CellRect::spanning(master, end);
                windows
                    .iter()
                    .any(|w| w.overlaps(block) && !w.contains(master))
            })
            .map(|(&master, _)| master)
            .collect();
        masters.sort_unstable();
        cells.extend(
            masters
                .into_iter()
                .flat_map(|master| self.pack_cells(CellRect::cell(master))),
        );
        cells
    }
}

/// The answer of an export stopped by `cause`.
fn print_failed(cause: StopCause) -> TrameOutcome {
    super::xlsx::failed(Direction::Export, InteropError::Stopped(cause))
}

/// The file the PDF module wrote for a sheet's export, handed over under
/// `filename`, or why there is none (`PDF-003`, `ARCH-124`).
pub(super) fn pdf_written(
    answer: Result<Converted, ConvertError>,
    filename: ExportFilename,
    report: TrameReport,
) -> TrameOutcome {
    let answer = match answer {
        Ok(Converted::File(data)) => InteropAnswer::ExportReady {
            file: ExportedFile {
                filename,
                media_type: ambre_core::MediaType::from("application/pdf"),
                data,
            },
            // The page holds what the screen's walk draws, so the file loses a
            // picture whose file did not come, and nothing else.
            report,
        },
        Ok(_) => InteropAnswer::failed(
            Direction::Export,
            InteropError::Stopped(StopCause::ConverterAnswered),
        ),
        Err(error) => {
            InteropAnswer::failed(Direction::Export, InteropError::Stopped(error.stop_cause()))
        }
    };
    TrameOutcome::display_only(vec![TrameEvent::Interop(answer)])
}

/// The unit tests of the print module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "print_tests.rs"]
mod tests;
