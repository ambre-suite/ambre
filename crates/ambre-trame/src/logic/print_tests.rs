use super::*;
use crate::message::PageSetupPatch;
use ambre_convert::Converter;
use ambre_core::index::Len;
use ambre_draw::list::DrawOp as Op;
use ambre_draw::testing::{RecordingSurface, shipped_font_context};

/// The converter the Logic thread's host build hands in: the engine,
/// linked in place.
fn converter() -> Converter {
    Converter::load(
        ambre_core::ConverterFamily::Pdf,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the engine")
}

fn col(n: u32) -> Pos<Col> {
    Pos::<Col>::new(n)
}

fn row(n: u32) -> Pos<Row> {
    Pos::<Row>::new(n)
}

/// The range from A1 to the cell at `rows` x `cols`.
fn range(rows: u32, cols: u32) -> CellRect {
    CellRect::spanning(CellPos::ORIGIN, CellPos::new(row(rows - 1), col(cols - 1)))
}

/// The axes of a sheet whose columns default to 80 px and rows to 20 px,
/// but for `widths`, `heights` and `hidden`. The cases below derive their
/// breaks from these figures. The pagination reads the defaults it is
/// handed, so the cases hold whatever the grid draws.
fn axes<'a>(
    widths: &'a HashMap<Pos<Col>, Px<Doc>>,
    heights: &'a HashMap<Pos<Row>, Px<Doc>>,
    hidden: &'a [Pos<Row>],
) -> SheetAxes<'a> {
    SheetAxes {
        col_width: Px::<Doc>::new(80.0),
        row_height: Px::<Doc>::new(20.0),
        col_widths: widths,
        row_heights: heights,
        hidden_rows: hidden,
    }
}

fn area() -> PrintArea {
    PrintArea::of(PageSetup::default())
}

fn options(fit: PrintFit, title_row: TitleRow) -> PdfExport {
    PdfExport {
        range: PrintRange::UsedRange,
        fit,
        title_row,
        ..PdfExport::default()
    }
}

/// `TRAME-IO-072`, `TRAME-IO-077`: a range of default cells breaks after
/// the last whole column and row a page holds. The pages run down the
/// rows first, then across the columns.
#[test]
fn breaks_fall_on_row_and_column_edges() {
    let (w, h) = (HashMap::default(), HashMap::default());
    let cut = paginate(
        range(200, 30),
        &axes(&w, &h, &[]),
        area(),
        options(PrintFit::ActualSize, TitleRow::Off),
    );
    // 697.7 px of width hold 8 columns of 80 px; 1026.5 px of height
    // hold 51 rows of 20 px.
    let cols = [(0, 8), (8, 16), (16, 24), (24, 30)];
    let rows = [(0, 51), (51, 102), (102, 153), (153, 200)];
    let expected: Vec<PageCut> = cols
        .iter()
        .flat_map(|&(c0, c1)| {
            rows.iter().map(move |&(r0, r1)| PageCut {
                cols: Span::new(col(c0), col(c1)),
                rows: Span::new(row(r0), row(r1)),
                title: None,
            })
        })
        .collect();
    assert_eq!(cut.pages, expected);
    assert_eq!(cut.zoom.get(), 1.0);
}

/// `TRAME-IO-072`: a column wider than the page takes a page of its own,
/// and a hidden row takes no height, so it opens no page.
#[test]
fn a_wide_column_stands_alone_and_a_hidden_row_opens_no_page() {
    let mut w = HashMap::default();
    w.insert(col(1), Px::<Doc>::new(2000.0));
    let h = HashMap::default();
    let hidden: Vec<Pos<Row>> = (51..60).map(row).collect();
    let cut = paginate(
        range(60, 3),
        &axes(&w, &h, &hidden),
        area(),
        options(PrintFit::ActualSize, TitleRow::Off),
    );
    let bands: Vec<(Span<Col>, Span<Row>)> = cut.pages.iter().map(|p| (p.cols, p.rows)).collect();
    let all = Span::new(row(0), row(60));
    assert_eq!(
        bands,
        [
            (Span::new(col(0), col(1)), all),
            (Span::new(col(1), col(2)), all),
            (Span::new(col(2), col(3)), all),
        ]
    );
}

/// `TRAME-IO-073`, `TRAME-IO-078`: fit to width shrinks a wide range
/// until one band holds every column, and leaves a narrow range at its
/// size.
#[test]
fn fit_to_width_shrinks_a_wide_range_and_never_enlarges() {
    let (w, h) = (HashMap::default(), HashMap::default());
    let wide = paginate(
        range(10, 30),
        &axes(&w, &h, &[]),
        area(),
        options(PrintFit::Width, TitleRow::Off),
    );
    assert!(wide.pages.iter().all(|p| p.cols == range(10, 30).cols()));
    let expected = f64::from(area().width.get()) / 2400.0;
    assert!((wide.zoom.get() - expected).abs() < 1e-9);
    let narrow = paginate(
        range(10, 2),
        &axes(&w, &h, &[]),
        area(),
        options(PrintFit::Width, TitleRow::Off),
    );
    assert_eq!(narrow.zoom.get(), 1.0);
}

/// `TRAME-IO-074`: the repeated first row heads every page but the first
/// of each column band, and takes its height from each such page.
#[test]
fn the_title_row_heads_every_page_below_the_first() {
    let (w, h) = (HashMap::default(), HashMap::default());
    let cut = paginate(
        range(120, 10),
        &axes(&w, &h, &[]),
        area(),
        options(PrintFit::ActualSize, TitleRow::Repeated),
    );
    let heads: Vec<(Option<Pos<Row>>, Span<Row>)> =
        cut.pages.iter().map(|p| (p.title, p.rows)).collect();
    let column = [
        (None, Span::new(row(0), row(51))),
        (Some(row(0)), Span::new(row(51), row(101))),
        (Some(row(0)), Span::new(row(101), row(120))),
    ];
    assert_eq!(heads, [column, column].concat());
}

proptest::proptest! {
    /// `TRAME-IO-072`: whatever the sizes, the bands of an axis cover the
    /// range once, in order, and each fits its room or holds one position.
    #[test]
    fn bands_cover_the_range_once_and_each_fits(
        widths in proptest::collection::vec(1.0f32..1500.0, 1..60),
    ) {
        let w: HashMap<Pos<Col>, Px<Doc>> = widths
            .iter()
            .enumerate()
            .map(|(i, &px)| (col(i as u32), Px::<Doc>::new(px)))
            .collect();
        let h = HashMap::default();
        let cut = paginate(
            range(1, widths.len() as u32),
            &axes(&w, &h, &[]),
            area(),
            options(PrintFit::ActualSize, TitleRow::Off),
        );
        let room = f64::from(area().width.get());
        let mut next = col(0);
        for page in &cut.pages {
            proptest::prop_assert_eq!(page.cols.start, next);
            let used: f64 = page.cols.into_iter().map(|c| f64::from(widths[c.get() as usize])).sum();
            proptest::prop_assert!(used <= room + 1e-6 || page.cols.len() == Len::<Col>::new(1));
            next = page.cols.end;
        }
        proptest::prop_assert_eq!(next, col(widths.len() as u32));
    }
}

/// A workbook holding `text(r, c)` in each cell of `rows` x `cols`.
fn sheet(rows: u32, cols: u32, text: impl Fn(u32, u32) -> String) -> TrameState {
    let mut state = TrameState::new();
    let cells = (0..rows)
        .flat_map(|r| (0..cols).map(move |c| (r, c)))
        .map(|(r, c)| (CellPos::new(row(r), col(c)), text(r, c)))
        .collect();
    state.handle_command(TrameCommand::SetCellsBatch { cells });
    state
}

/// Merge `rect` in `state`, and check that the merge landed. A merge
/// over a covered cell that holds a value is refused, so the caller
/// leaves the covered cells empty.
fn merge(state: &mut TrameState, rect: CellRect) {
    state.merge_rect(rect);
    assert!(
        state.merges.contains_key(&rect.top_left),
        "the covered cells are empty, so the merge lands"
    );
}

/// Whether `(r, c)` is a covered cell of a block whose master is a
/// cell of `masters` and whose size is two by two.
fn covered(masters: &[(u32, u32)], r: u32, c: u32) -> bool {
    masters.iter().any(|&(mr, mc)| {
        (mr..=mr + 1).contains(&r) && (mc..=mc + 1).contains(&c) && (r, c) != (mr, mc)
    })
}

/// Run a whole export of `state` a slice at a time, then the write it
/// owes, as the converter thread runs it. Answers the outcome of each
/// slice, and the file the write answers.
fn export(
    state: &mut TrameState,
    font_cx: &mut FontContext,
    options: PdfExport,
) -> (Vec<TrameOutcome>, Vec<u8>) {
    state.print_start(options).expect("the range holds cells");
    let converter = converter();
    let mut outcomes = Vec::new();
    while state.is_printing() {
        outcomes.push(state.print_slice(font_cx, PrintPace::Slice));
    }
    let written: Vec<TrameOutcome> = state
        .take_file_requests()
        .into_iter()
        .filter_map(|(ticket, conversion)| {
            state.handle_file_converted(ticket, converter.convert(&conversion))
        })
        .collect();
    let file = written
        .iter()
        .flat_map(|o| &o.display)
        .find_map(|event| match event {
            TrameEvent::Interop(InteropAnswer::ExportReady { file, .. }) => {
                Some(file.data.as_bytes().to_vec())
            }
            _ => None,
        })
        .expect("the write answers the file");
    (outcomes, file)
}

/// The words of each page of `file`, read by an extractor that shares
/// no code with the writer.
fn page_words(file: &[u8]) -> Vec<Vec<String>> {
    pdf_extract::extract_text_from_mem_by_pages(file)
        .expect("the file reads")
        .iter()
        .map(|page| page.split_whitespace().map(str::to_owned).collect())
        .collect()
}

/// `ARCH-124`: the slice that draws the last page answers no file. It
/// owes the converter thread the write, whose answer hands the file
/// over once, and a module that did not run fails the export.
#[test]
fn the_last_page_owes_its_write_to_the_converter_thread() {
    let mut state = sheet(100, 1, |r, _| format!("r{r}"));
    let mut font_cx = shipped_font_context();
    let converter = converter();
    state
        .print_start(options(PrintFit::ActualSize, TitleRow::Off))
        .expect("the range holds cells");
    let mut outcomes = Vec::new();
    while state.is_printing() {
        outcomes.push(state.print_slice(&mut font_cx, PrintPace::Slice));
    }
    assert!(
        !outcomes
            .iter()
            .flat_map(|o| &o.display)
            .any(|event| matches!(
                event,
                TrameEvent::Interop(InteropAnswer::ExportReady { .. })
            )),
        "no slice answers the file"
    );
    let requests = state.take_file_requests();
    let [(ticket, conversion)] = requests.as_slice() else {
        panic!("one write is owed: {}", requests.len());
    };
    assert!(matches!(conversion, Conversion::WritePdf { .. }));
    let written = state
        .handle_file_converted(*ticket, converter.convert(conversion))
        .expect("the ticket is the sheet's own");
    assert!(matches!(
        written.display.as_slice(),
        [TrameEvent::Interop(InteropAnswer::ExportReady { file, .. })]
            if file.data.as_bytes().starts_with(b"%PDF-")
    ));
    assert!(
        state
            .handle_file_converted(*ticket, converter.convert(conversion))
            .is_none(),
        "a ticket answers once"
    );
    state
        .print_start(options(PrintFit::ActualSize, TitleRow::Off))
        .expect("the range holds cells");
    let _ = state.print_slice(&mut font_cx, PrintPace::Whole);
    let [(lost, _)] = state.take_file_requests()[..] else {
        panic!("one write is owed");
    };
    let failed = state
        .handle_file_converted(lost, Err(ambre_convert::ConvertError::Absent))
        .expect("the ticket is the sheet's own");
    assert!(matches!(
        failed.display.as_slice(),
        [TrameEvent::Interop(InteropAnswer::Failed(_))]
    ));
}

/// `TRAME-IO-074`, `TRAME-IO-076`: a column of 100 labels prints on three
/// pages, one slice each. The second and the third page start with the
/// repeated first row, then their own first row. A page holds 39 rows of
/// the default height, and 38 under the repeated row.
#[test]
fn the_repeated_row_heads_each_printed_page() {
    let mut state = sheet(100, 1, |r, _| format!("r{r}"));
    let mut font_cx = shipped_font_context();
    let (outcomes, file) = export(
        &mut state,
        &mut font_cx,
        options(PrintFit::ActualSize, TitleRow::Repeated),
    );
    assert_eq!(outcomes.len(), 3, "one page per slice");
    let pages = page_words(&file);
    let heads: Vec<&[String]> = pages.iter().map(|p| &p[..2]).collect();
    assert_eq!(heads, [["r0", "r1"], ["r0", "r39"], ["r0", "r77"]]);
    assert_eq!(pages[2].last().map(String::as_str), Some("r99"));
}

/// `TRAME-IO-072`, `TRAME-IO-077`: twelve labelled columns print on two
/// pages at their size, the break after the seventh column. Each label
/// reads back whole, on one page.
#[test]
fn a_wide_row_breaks_at_a_column_edge() {
    let mut state = sheet(1, 12, |_, c| format!("c{c}"));
    let mut font_cx = shipped_font_context();
    let (_, file) = export(
        &mut state,
        &mut font_cx,
        options(PrintFit::ActualSize, TitleRow::Off),
    );
    let pages = page_words(&file);
    let label =
        |range: std::ops::Range<u32>| -> Vec<String> { range.map(|c| format!("c{c}")).collect() };
    assert_eq!(pages, [label(0..7), label(7..12)]);
    // Fit to width puts the twelve columns on one page.
    let (_, fitted) = export(
        &mut state,
        &mut font_cx,
        options(PrintFit::Width, TitleRow::Off),
    );
    assert_eq!(page_words(&fitted), [label(0..12)]);
}

/// `TRAME-IO-075`: the selection prints alone, cut to the used range, and
/// a sheet with nothing to print writes no file and says why.
#[test]
fn the_selection_prints_alone_and_an_empty_sheet_stops() {
    let mut state = sheet(4, 4, |r, c| format!("v{r}{c}"));
    state.handle_command(TrameCommand::SetActiveCell {
        row: row(1),
        col: col(1),
        corner_row: row(9),
        corner_col: col(2),
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
    let mut font_cx = shipped_font_context();
    let selection = PdfExport {
        range: PrintRange::Selection,
        ..PdfExport::default()
    };
    let (_, file) = export(&mut state, &mut font_cx, selection);
    assert_eq!(
        page_words(&file),
        [["v11", "v12", "v21", "v22", "v31", "v32"]]
    );
    // Whole columns print their used rows.
    state.handle_command(TrameCommand::SetActiveCell {
        row: row(0),
        col: col(3),
        corner_row: row(0),
        corner_col: col(3),
        extra: vec![],
        kind: crate::SelectionKind::Cols,
    });
    let (_, file) = export(&mut state, &mut font_cx, selection);
    assert_eq!(page_words(&file), [["v03", "v13", "v23", "v33"]]);
    let mut empty = TrameState::new();
    assert_eq!(
        empty.print_start(PdfExport::default()),
        Err(StopCause::NothingToConvert)
    );
    assert!(!empty.is_printing());
}

/// `PDF-004`: two exports of one peer write the same bytes, and so does a
/// second peer fed the shipped faces. A third peer fed no face writes
/// another file, which shows the comparison can fail.
#[test]
fn two_peers_holding_the_same_faces_export_one_file() {
    // Two merged blocks on one page: a walk that met them in the order
    // of a hash table would draw them in either order.
    let masters = [(2, 0), (40, 0)];
    let mut a = sheet(60, 3, |r, c| {
        if covered(&masters, r, c) {
            String::new()
        } else {
            format!("cell {r} {c}")
        }
    });
    for (top, left) in masters {
        merge(
            &mut a,
            CellRect::spanning(
                CellPos::new(row(top), col(left)),
                CellPos::new(row(top + 1), col(left + 1)),
            ),
        );
    }
    let mut b = TrameState::new();
    b.import_snapshot(&a.export_snapshot())
        .expect("a snapshot this build wrote reads back");
    let mut c = TrameState::new();
    c.import_snapshot(&a.export_snapshot())
        .expect("a snapshot this build wrote reads back");
    let options = options(PrintFit::Width, TitleRow::Repeated);
    let (_, first) = export(&mut a, &mut shipped_font_context(), options);
    let (_, again) = export(&mut a, &mut shipped_font_context(), options);
    let (_, peer) = export(&mut b, &mut shipped_font_context(), options);
    let (_, faceless) = export(&mut c, &mut FontContext::new(), options);
    assert!(first.starts_with(b"%PDF"));
    assert_eq!(first, again);
    assert_eq!(first, peer);
    assert_ne!(first, faceless);
}

/// `TRAME-IO-079`: an export leaves the active cell, the selection and
/// the sheet shown as they were.
#[test]
fn a_print_leaves_the_selection_and_the_sheet_shown() {
    let mut state = sheet(70, 3, |r, c| format!("{r}{c}"));
    state.handle_command(TrameCommand::SetActiveCell {
        row: row(2),
        col: col(1),
        corner_row: row(4),
        corner_col: col(2),
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
    let view = |s: &TrameState| (s.active, s.selected(), s.active_sheet.clone());
    let before = view(&state);
    let _ = export(
        &mut state,
        &mut shipped_font_context(),
        options(PrintFit::Width, TitleRow::Repeated),
    );
    assert_eq!(view(&state), before);
}

/// `PDF-002`: no slice of an export answers a delta, and the document's
/// version vector reads the same after the export.
#[test]
fn a_pdf_export_leaves_the_oplog_unchanged() {
    let mut state = sheet(130, 2, |r, c| format!("{r}:{c}"));
    let before = state.doc.oplog_vv();
    let (outcomes, _) = export(
        &mut state,
        &mut shipped_font_context(),
        options(PrintFit::Width, TitleRow::Repeated),
    );
    assert!(outcomes.len() > 1, "the export runs in slices");
    assert!(outcomes.iter().all(|o| o.update.is_none()));
    assert_eq!(state.doc.oplog_vv(), before);
}

/// `PDF-006`: pages of text, fills, borders and a merged block record
/// glyphs and vector fills, and no image paint.
#[test]
fn a_printed_page_paints_no_image() {
    let mut state = sheet(80, 3, |r, c| {
        if covered(&[(5, 0)], r, c) {
            String::new()
        } else {
            format!("{r}{c}")
        }
    });
    merge(
        &mut state,
        CellRect::spanning(CellPos::new(row(5), col(0)), CellPos::new(row(6), col(1))),
    );
    state
        .print_start(options(PrintFit::Width, TitleRow::Off))
        .expect("the range holds cells");
    let mut font_cx = shipped_font_context();
    // Every page but the last, whose slice owes the file.
    let _ = state.print_slice(&mut font_cx, PrintPace::Slice);
    let job = state.print_job.as_ref().expect("a page is left");
    let ops: Vec<&Op> = job.document.pages.iter().flatten().collect();
    assert!(ops.iter().any(|op| matches!(op, Op::Glyphs { .. })));
    assert!(ops.iter().any(|op| matches!(op, Op::FillRect { .. })));
    assert!(
        !ops.iter()
            .any(|op| matches!(op, Op::Image { .. } | Op::EncodedImage { .. }))
    );
}

/// `TRAME-IO-083`: a merged block across a row break and a column break
/// prints on each of the four pages it reaches. Each page fills the whole
/// block inside the clip of its own band. So each page shows one quarter,
/// and the four quarters tile the block.
#[test]
fn a_merge_across_a_break_prints_its_part_on_each_page() {
    // The breaks fall after column 8 and after row 51. The block covers
    // rows 50 and 51 and columns 7 and 8: one cell sits on each page.
    let mut state = sheet(60, 10, |r, c| {
        if covered(&[(50, 7)], r, c) {
            String::new()
        } else {
            format!("{r}{c}")
        }
    });
    let master = CellPos::new(row(50), col(7));
    merge(
        &mut state,
        CellRect::spanning(master, CellPos::new(row(51), col(8))),
    );
    let hidden = Vec::new();
    let axes = axes(&state.col_widths, &state.row_heights, &hidden);
    let cut = paginate(
        range(60, 10),
        &axes,
        area(),
        options(PrintFit::ActualSize, TitleRow::Off),
    );
    let x = |c: u32| axes.col_x(col(c)).get();
    let y = |r: u32| axes.row_y(row(r)).get();
    let block = Rect::new(x(7), y(50), x(9), y(52));
    let mut font_cx = shipped_font_context();
    let mut cache = TextCache::new();
    let shown: Vec<Rect> = cut
        .pages
        .iter()
        .map(|page| {
            let cells = PrintCells::new(state.pack_page(page));
            let view = SheetView {
                cells: &cells,
                axes,
                palette: Theme::Light.palette(),
                text_pass: TextPass::WithText,
                gridlines: crate::render::Gridlines::Shown,
            };
            let mut surface = RecordingSurface::new();
            paint_page(
                &mut surface,
                page,
                &view,
                &mut SheetWalk {
                    font_cx: &mut font_cx,
                    text_cache: &mut cache,
                    cells_drawn: ambre_core::Count::<ambre_canvas::CellsDrawn>::ZERO,
                },
                Scale::<Doc, View>::ONE,
                PageSetup::default(),
            );
            // The innermost clip is the walk's band, in sheet coordinates.
            use ambre_draw::testing::DrawOp as Rec;
            let mut clips: Vec<Rect> = Vec::new();
            let mut fill = None;
            for op in surface.ops() {
                match op {
                    Rec::PushClip { rect } => clips.push(*rect),
                    Rec::PopClip => {
                        clips.pop();
                    }
                    Rec::FillRect { rect, .. } if *rect == block => {
                        fill = clips.last().map(|clip| clip.intersect(block));
                    }
                    _ => {}
                }
            }
            fill.expect("each page fills the whole block under its band clip")
        })
        .collect();
    assert_eq!(
        shown,
        [
            Rect::new(x(7), y(50), x(8), y(51)),
            Rect::new(x(7), y(51), x(8), y(52)),
            Rect::new(x(8), y(50), x(9), y(51)),
            Rect::new(x(8), y(51), x(9), y(52)),
        ],
        "pages run down, then across: one quarter of the block each"
    );
}

/// `PDF-001`, `TRAME-IO-023`: a page draws the screen's own sheet walk
/// over its region, call for call. A label too wide for its column stops
/// at its non-empty neighbour. Its run lands inside a clip that ends at
/// the column edge. The run holds fewer glyphs than the label: its head,
/// then the ellipsis the screen draws.
#[test]
fn a_page_draws_the_walk_the_screen_draws() {
    let long = "a label far too wide for its column";
    let state = sheet(3, 3, |r, c| match (r, c) {
        (0, 0) => long.to_owned(),
        _ => format!("{r}{c}"),
    });
    let cut = PageCut {
        cols: Span::new(col(0), col(3)),
        rows: Span::new(row(0), row(3)),
        title: None,
    };
    let cells = PrintCells::new(state.pack_page(&cut));
    let hidden = Vec::new();
    let view = SheetView {
        cells: &cells,
        axes: axes(&state.col_widths, &state.row_heights, &hidden),
        palette: Theme::Light.palette(),
        text_pass: TextPass::WithText,
        gridlines: crate::render::Gridlines::Shown,
    };
    let mut font_cx = shipped_font_context();
    let mut cache = TextCache::new();
    let mut page = RecordingSurface::new();
    let zoom = Scale::<Doc, View>::ONE;
    paint_page(
        &mut page,
        &cut,
        &view,
        &mut SheetWalk {
            font_cx: &mut font_cx,
            text_cache: &mut cache,
            cells_drawn: ambre_core::Count::<ambre_canvas::CellsDrawn>::ZERO,
        },
        zoom,
        PageSetup::default(),
    );
    let region = Rect::new(
        0.0,
        0.0,
        view.axes.col_x(col(3)).get(),
        view.axes.row_y(row(3)).get(),
    );
    let mut screen = RecordingSurface::new();
    SheetWalk {
        font_cx: &mut font_cx,
        text_cache: &mut cache,
        cells_drawn: ambre_core::Count::<ambre_canvas::CellsDrawn>::ZERO,
    }
    .walk(&view, region, &mut screen);
    assert!(page.holds_walk(&screen), "the page draws the screen's walk");

    use ambre_draw::testing::DrawOp as Rec;
    let edge = view.axes.col_x(col(1)).get();
    let clipped = screen.ops().windows(2).any(|pair| {
        matches!(
            pair,
            [Rec::PushClip { rect }, Rec::Glyphs { glyph_count, .. }]
                if rect.x0 == 0.0 && rect.x1 == edge
                    && glyph_count.get() > 1
                    && (glyph_count.get() as usize) < long.chars().count()
        )
    });
    assert!(
        clipped,
        "the long label ends on an ellipsis at its column edge"
    );
}

/// `TRAME-IO-130`: a number too wide for its column prints marks, never its
/// digits, and the word beside it keeps its own.
#[test]
fn a_number_too_wide_for_its_column_prints_marks() {
    let mut state = sheet(1, 2, |_, c| {
        if c == 0 { "1234567.5" } else { "ok" }.to_owned()
    });
    state.handle_command(TrameCommand::SetCellStyle {
        patch: crate::message::StylePatch {
            format: Some(crate::message::CellFormat::Currency),
            ..Default::default()
        },
    });
    state.handle_command(TrameCommand::ResizeCol {
        version: ambre_core::Seq::nth(1),
        sheet_id: state.active_sheet.clone(),
        col: col(0),
        width: Px::<Doc>::new(40.0),
    });
    let (_, file) = export(
        &mut state,
        &mut shipped_font_context(),
        options(PrintFit::ActualSize, TitleRow::Off),
    );
    let pages = page_words(&file);
    let words = &pages[0];
    assert!(words.contains(&"ok".to_owned()), "{words:?}");
    let marks = words.iter().find(|w| w.starts_with('#'));
    assert!(
        marks.is_some_and(|w| w.len() > 1 && w.bytes().all(|b| b == b'#')),
        "{words:?}"
    );
    assert!(
        !words
            .iter()
            .any(|w| w.contains(|c: char| c.is_ascii_digit())),
        "{words:?}"
    );
}

/// `TRAME-395`: the PDF prints the rounding the cell shows.
#[test]
fn a_printed_number_rounds_as_the_cell_does() {
    let mut state = sheet(1, 1, |_, _| "1234.5".to_owned());
    state.handle_command(TrameCommand::SetCellStyle {
        patch: crate::message::StylePatch {
            format: Some(crate::message::CellFormat::Number),
            decimals: Some(ambre_core::Bounded::new(0)),
            ..Default::default()
        },
    });
    let (_, file) = export(
        &mut state,
        &mut shipped_font_context(),
        options(PrintFit::ActualSize, TitleRow::Off),
    );
    let words = &page_words(&file)[0];
    assert!(words.contains(&"1235".to_owned()), "{words:?}");
}

// -- The stored page setup (`TRAME-IO-022`, `TRAME-IO-031`,
// `TRAME-IO-084` to `TRAME-IO-087`).

use crate::message::{PageMargins, PageOrientation, PaperSize};

/// The size of each page of `file` in points, read from its `MediaBox`.
/// The parser of the extractor reads it, and shares no code with the writer.
fn page_sizes(file: &[u8]) -> Vec<(f32, f32)> {
    let doc = pdf_extract::Document::load_mem(file).expect("the file reads");
    doc.get_pages()
        .values()
        .map(|id| {
            let page = doc.get_dictionary(*id).expect("a page");
            let mut found = page.get(b"MediaBox");
            if found.is_err() {
                found = doc
                    .get_object(
                        page.get(b"Parent")
                            .and_then(|p| p.as_reference())
                            .expect("a parent"),
                    )
                    .and_then(|parent| parent.as_dict())
                    .and_then(|parent| parent.get(b"MediaBox"));
            }
            let edges: Vec<f32> = found
                .and_then(|b| b.as_array())
                .expect("a media box")
                .iter()
                .map(|n| n.as_float().expect("a number"))
                .collect();
            (edges[2] - edges[0], edges[3] - edges[1])
        })
        .collect()
}

/// Whether `size` is `width` by `height` points, within a rounding.
fn is_size(size: (f32, f32), width: f32, height: f32) -> bool {
    (size.0 - width).abs() < 0.5 && (size.1 - height).abs() < 0.5
}

fn set_page(state: &mut TrameState, patch: PageSetupPatch) -> TrameOutcome {
    state.handle_command(TrameCommand::SetPageSetup {
        sheet_id: None,
        patch,
    })
}

fn orientation(side: PageOrientation) -> PageSetupPatch {
    PageSetupPatch {
        orientation: Some(side),
        ..PageSetupPatch::default()
    }
}

fn paper(size: PaperSize) -> PageSetupPatch {
    PageSetupPatch {
        paper: Some(size),
        ..PageSetupPatch::default()
    }
}

/// `TRAME-IO-084`: a sheet that stores no setup prints on A4 portrait,
/// half an inch inside each edge.
#[test]
fn a_sheet_with_no_stored_setup_prints_on_a4_portrait() {
    let mut state = sheet(1, 12, |_, c| format!("c{c}"));
    assert_eq!(
        state.page_setup(&state.active_sheet.clone()),
        PageSetup {
            paper: PaperSize::A4,
            orientation: PageOrientation::Portrait,
            margins: PageMargins::even(ambre_core::PrintLength::new(12.7)),
        }
    );
    let (_, file) = export(
        &mut state,
        &mut shipped_font_context(),
        options(PrintFit::ActualSize, TitleRow::Off),
    );
    let sizes = page_sizes(&file);
    assert_eq!(sizes.len(), 2, "eight columns of 80 px fill an A4 width");
    assert!(sizes.iter().all(|s| is_size(*s, 595.3, 841.9)), "{sizes:?}");
}

/// `TRAME-IO-084`: a sheet that stores no paper prints on Letter under a
/// locale whose region prints on it, and on A4 under any other. A paper
/// the sheet stores wins over the locale.
#[test]
fn a_sheet_with_no_stored_paper_prints_on_the_paper_of_its_locale() {
    let mut state = sheet(1, 12, |_, c| format!("c{c}"));
    let at = state.active_sheet.clone();
    let _ = state.set_document_locale(&ambre_client_core::DocumentLocale::parse("en-US").unwrap());
    assert_eq!(state.page_setup(&at).paper, PaperSize::Letter);
    assert_eq!(state.stored_page_setup(&at).paper, PaperSize::Letter);
    let (_, file) = export(
        &mut state,
        &mut shipped_font_context(),
        options(PrintFit::ActualSize, TitleRow::Off),
    );
    let sizes = page_sizes(&file);
    assert!(sizes.iter().all(|s| is_size(*s, 612.0, 792.0)), "{sizes:?}");

    let _ = state.set_document_locale(&ambre_client_core::DocumentLocale::parse("fr-FR").unwrap());
    assert_eq!(state.page_setup(&at).paper, PaperSize::A4);

    let _ = state.set_document_locale(&ambre_client_core::DocumentLocale::parse("en-US").unwrap());
    let _ = set_page(
        &mut state,
        PageSetupPatch {
            paper: Some(PaperSize::A3),
            ..PageSetupPatch::default()
        },
    );
    assert_eq!(state.page_setup(&at).paper, PaperSize::A3);
}

/// `TRAME-IO-022`: Alice sets A3 landscape on her sheet, and Bob, who
/// was told nothing, exports it on A3 landscape. The twelve columns then
/// fit one page at their size. The other sheet keeps A4.
#[test]
fn an_export_prints_on_the_setup_a_peer_stored() {
    let mut alice = sheet(1, 12, |_, c| format!("c{c}"));
    let out = set_page(
        &mut alice,
        PageSetupPatch {
            paper: Some(PaperSize::A3),
            orientation: Some(PageOrientation::Landscape),
            margins: None,
        },
    );
    assert!(out.update.is_some(), "the setup is an edit that travels");
    let mut bob = TrameState::new();
    bob.import_snapshot(&alice.export_snapshot())
        .expect("a snapshot this build wrote reads back");
    let (_, file) = export(
        &mut bob,
        &mut shipped_font_context(),
        options(PrintFit::ActualSize, TitleRow::Off),
    );
    let sizes = page_sizes(&file);
    assert_eq!(sizes.len(), 1, "an A3 landscape width holds twelve columns");
    assert!(is_size(sizes[0], 1190.6, 841.9), "{sizes:?}");
    assert_eq!(
        page_words(&file),
        [(0..12).map(|c| format!("c{c}")).collect::<Vec<_>>()]
    );
    // A second sheet stores nothing of its own.
    bob.handle_command(TrameCommand::CreateSheet {
        name: crate::logic::test_support::sheet("Two"),
    });
    let two = bob
        .sheet_order_ids()
        .into_iter()
        .find(|id| *id != super::super::document::schema::default_sheet())
        .expect("the second sheet");
    assert_eq!(bob.page_setup(&two), PageSetup::default());
}

/// `TRAME-IO-100`: the sheet stores A3, and an export that overrides
/// the orientation alone prints A3 landscape. The paper it left unset
/// comes from the stored setup, and the stored setup stays portrait.
#[test]
fn an_override_of_one_field_keeps_the_stored_others() {
    let mut state = sheet(1, 12, |_, c| format!("c{c}"));
    let _ = set_page(&mut state, paper(PaperSize::A3));
    let landscape = PdfExport {
        page: orientation(PageOrientation::Landscape),
        ..options(PrintFit::ActualSize, TitleRow::Off)
    };
    let (_, file) = export(&mut state, &mut shipped_font_context(), landscape);
    let sizes = page_sizes(&file);
    assert!(!sizes.is_empty());
    assert!(
        sizes.iter().all(|s| is_size(*s, 1190.6, 841.9)),
        "{sizes:?}"
    );
    let stored = state.page_setup(&state.active_sheet.clone());
    assert_eq!(stored.paper, PaperSize::A3);
    assert_eq!(stored.orientation, PageOrientation::Portrait);
}

/// `TRAME-IO-031`: an export with a one-off landscape override prints
/// landscape, answers no delta, leaves the oplog as it was and the stored
/// setup portrait.
#[test]
fn an_override_prints_once_and_writes_nothing() {
    let mut state = sheet(1, 12, |_, c| format!("c{c}"));
    let before = state.doc.oplog_vv();
    let landscape = PdfExport {
        page: PageSetupPatch {
            orientation: Some(PageOrientation::Landscape),
            ..PageSetupPatch::default()
        },
        ..options(PrintFit::ActualSize, TitleRow::Off)
    };
    let (outcomes, file) = export(&mut state, &mut shipped_font_context(), landscape);
    let sizes = page_sizes(&file);
    assert!(sizes.iter().all(|s| is_size(*s, 841.9, 595.3)), "{sizes:?}");
    assert!(outcomes.iter().all(|o| o.update.is_none()));
    assert_eq!(state.doc.oplog_vv(), before);
    assert_eq!(
        state.page_setup(&state.active_sheet.clone()),
        PageSetup::default()
    );
    // The next export, with no override, prints portrait again.
    let (_, again) = export(
        &mut state,
        &mut shipped_font_context(),
        options(PrintFit::ActualSize, TitleRow::Off),
    );
    assert!(page_sizes(&again).iter().all(|s| is_size(*s, 595.3, 841.9)));
}

/// `TRAME-IO-085`: margins that leave less than an inch to print on are
/// refused, and write nothing. A stored blend that leaves no area reads
/// back with the default margins, on every peer alike.
#[test]
fn margins_that_leave_no_printable_area_are_refused_and_read_as_default() {
    let mut state = sheet(1, 1, |_, _| "x".to_owned());
    let before = state.doc.oplog_vv();
    let out = set_page(
        &mut state,
        PageSetupPatch {
            margins: Some(PageMargins::even(ambre_core::PrintLength::new(100.0))),
            ..PageSetupPatch::default()
        },
    );
    assert!(out.update.is_none());
    assert!(out.display.iter().any(|e| matches!(
        e,
        TrameEvent::Error {
            refusal: crate::message::TrameRefusal::NoPrintableArea
        }
    )));
    assert_eq!(state.doc.oplog_vv(), before);
    // 90 mm top and bottom fit A4 portrait, 297 mm tall. A peer then
    // turns the page, 210 mm tall: the blend leaves 30 mm, still an inch.
    // 95 mm leaves 20 mm, under an inch, and reads as the default margins.
    let sheet_id = state.active_sheet.clone();
    let map = state
        .doc
        .get_map(SheetContainer::of(SheetRoot::PageSetup, &sheet_id).as_str());
    for (key, value) in [
        ("margin_top_mm", 95.0),
        ("margin_bottom_mm", 95.0),
        ("orientation", -1.0),
    ] {
        if value < 0.0 {
            map.insert(key, "landscape").expect("a write");
        } else {
            map.insert(key, value).expect("a write");
        }
    }
    state.doc.commit();
    let read = state.page_setup(&sheet_id);
    assert_eq!(read.orientation, PageOrientation::Landscape);
    assert_eq!(read.margins, PageMargins::NORMAL);
    // A word no build writes reads as the default of its field.
    map.insert("paper", "b5").expect("a write");
    state.doc.commit();
    assert_eq!(state.page_setup(&sheet_id).paper, PaperSize::A4);
}

/// `TRAME-IO-086`: Alice sets A3 while Bob turns the page landscape. Each
/// delta writes its own field, so both peers converge on A3 landscape.
#[test]
fn two_peers_changing_two_fields_keep_both() {
    let mut alice = sheet(1, 1, |_, _| "x".to_owned());
    let mut bob = TrameState::new();
    bob.import_snapshot(&alice.export_snapshot())
        .expect("a snapshot this build wrote reads back");
    let from_alice = set_page(&mut alice, paper(PaperSize::A3));
    let from_bob = set_page(&mut bob, orientation(PageOrientation::Landscape));
    for (out, to) in [(&from_alice, &mut bob), (&from_bob, &mut alice)] {
        let update = out.update.as_ref().expect("a delta");
        let _ = to.apply_remote(update);
    }
    let expected = PageSetup {
        paper: PaperSize::A3,
        orientation: PageOrientation::Landscape,
        margins: PageMargins::NORMAL,
    };
    let sheet_id = alice.active_sheet.clone();
    assert_eq!(alice.page_setup(&sheet_id), expected);
    assert_eq!(bob.page_setup(&sheet_id), expected);
}

/// `TRAME-IO-087`: a page setup change is one undo item, and the redo
/// brings it back.
#[test]
fn a_page_setup_change_is_one_undo_item() {
    let mut state = sheet(1, 1, |_, _| "x".to_owned());
    let sheet_id = state.active_sheet.clone();
    let wide = PageSetupPatch {
        paper: Some(PaperSize::Legal),
        margins: Some(PageMargins::WIDE),
        ..PageSetupPatch::default()
    };
    set_page(&mut state, wide);
    let changed = state.page_setup(&sheet_id);
    assert_eq!(changed.paper, PaperSize::Legal);
    assert_eq!(changed.margins, PageMargins::WIDE);
    state.handle_command(TrameCommand::Undo);
    assert_eq!(state.page_setup(&sheet_id), PageSetup::default());
    state.handle_command(TrameCommand::Redo);
    assert_eq!(state.page_setup(&sheet_id), changed);
}

/// `TRAME-IO-108`: one far cell would cut the sheet into more pages than
/// the bound, so the export builds no page and stops with its reason. A
/// range within the bound keeps every page. The far cell lies within the
/// lines one write may add (`MATERIALIZE_ROWS`), so it lands, and still cuts
/// the sheet into some 25 000 pages.
#[test]
fn an_export_past_the_page_bound_stops_and_builds_no_page() {
    let (w, h) = (HashMap::default(), HashMap::default());
    let far = paginate(
        range(100_000, 1_000),
        &axes(&w, &h, &[]),
        area(),
        options(PrintFit::ActualSize, TitleRow::Off),
    );
    assert!(far.pages.is_empty());
    let near = paginate(
        range(200, 30),
        &axes(&w, &h, &[]),
        area(),
        options(PrintFit::ActualSize, TitleRow::Off),
    );
    assert_eq!(near.pages.len(), 16);
    let mut state = TrameState::new();
    state.handle_command(TrameCommand::SetCellsBatch {
        cells: vec![(CellPos::new(row(9_999), col(999)), "far".to_owned())],
    });
    assert_eq!(
        state
            .cell_raw(CellPos::new(row(9_999), col(999)))
            .into_string(),
        "far",
        "the far cell lands"
    );
    assert_eq!(
        state.print_start(options(PrintFit::ActualSize, TitleRow::Off)),
        Err(StopCause::PastBound)
    );
    assert!(!state.is_printing());
}

/// A sheet of four rows with a chart of `kind` at `cell`, under a title.
fn charted(kind: ambre_chart::ChartKind, cell: CellPos) -> TrameState {
    use crate::message::{FloatingPlace, FloatingWrite};
    let mut state = sheet(5, 3, |r, c| match (r, c) {
        (0, 0) => String::new(),
        (0, c) => format!("Region{c}"),
        (r, 0) => format!("Month{r}"),
        (r, c) => format!("{}", r * 10 + c),
    });
    let write = |state: &mut TrameState, write| {
        let sheet_id = state.active_sheet.clone();
        state.handle_command(TrameCommand::Floating { sheet_id, write })
    };
    let place = FloatingPlace {
        cell,
        inset: ambre_core::Point::new(Px::<Doc>::new(4.0), Px::<Doc>::new(4.0)),
        size: ambre_core::Size::new(Px::<Doc>::new(420.0), Px::<Doc>::new(280.0)),
    };
    let range = range(5, 3);
    let made = write(&mut state, FloatingWrite::AddChart { range, place });
    let id = made.display.iter().find_map(|event| match event {
        TrameEvent::Floating(sheet) => sheet.made.clone(),
        _ => None,
    });
    let title = Some(ambre_core::Validated::new("Turnover"));
    write(
        &mut state,
        FloatingWrite::Set {
            id: id.expect("the chart is made"),
            settings: vec![
                ambre_chart::ChartSetting::Kind(kind),
                ambre_chart::ChartSetting::Title(title),
            ],
        },
    );
    state
}

/// `CHART-025`: a PDF draws the chart over its cells, as vectors.
/// The page holds the title, a label and the name of each series.
#[test]
fn a_chart_prints_over_its_cells() {
    let mut state = charted(
        ambre_chart::ChartKind::Columns,
        CellPos::new(row(6), col(0)),
    );
    let (_, file) = export(
        &mut state,
        &mut shipped_font_context(),
        PdfExport::default(),
    );
    let pages = page_words(&file);
    assert_eq!(pages.len(), 1, "the chart needs no page of its own");
    let count = |word: &str| pages[0].iter().filter(|held| *held == word).count();
    assert_eq!(count("Turnover"), 1);
    assert_eq!(count("Month2"), 2, "once in its cell, once under the chart");
    assert_eq!(count("Region1"), 2);
    let text = String::from_utf8_lossy(&file);
    assert!(!text.contains("/Subtype /Image"));
}

/// `CHART-057`: a chart with nothing to draw says why in its own box.
#[test]
fn a_chart_with_nothing_to_draw_says_why() {
    let mut state = charted(ambre_chart::ChartKind::Pie, CellPos::new(row(6), col(0)));
    for r in 1..5 {
        state.enter_text(row(r), col(1), "-3".to_owned());
    }
    let fonts = &mut shipped_font_context();
    let (_, file) = export(&mut state, fonts, PdfExport::default());
    let words = page_words(&file).concat().join(" ");
    let why = "No value above zero to share out";
    assert!(words.contains(why), "{words}");
}

/// `CHART-025`, `TRAME-IO-132`: a chart past the last cell widens the printed
/// range. One across a page edge stands on both pages, below the title row.
#[test]
fn a_chart_past_the_cells_opens_the_pages_it_needs() {
    let place = CellPos::new(row(38), col(0));
    let mut state = charted(ambre_chart::ChartKind::Lines, place);
    let options = options(PrintFit::ActualSize, TitleRow::Repeated);
    state.print_start(options).expect("it starts");
    let mut font_cx = shipped_font_context();
    let mut areas = Vec::new();
    while state.is_printing() {
        state.print_slice(&mut font_cx, PrintPace::Slice);
        areas.push(state.is_printing());
    }
    assert!(areas.len() > 1, "the chart crosses the edge of a page");
    let (_, file) = export(&mut state, &mut font_cx, options);
    let pages = page_words(&file);
    assert_eq!(pages.len(), 2);
    let turnover = |page: &Vec<String>| page.iter().filter(|word| *word == "Turnover").count();
    assert_eq!(turnover(&pages[0]), 1, "the title stands on the first page");
    // The second page shows the foot of the chart, below the title row.
    assert!(pages[1].iter().filter(|word| *word == "Region1").count() >= 1);
}

/// `TRAME-UI-402`: a page draws a chart after the text of the cells it covers,
/// so the file shows none of it through the chart.
#[test]
fn a_printed_chart_covers_the_text_under_it() {
    use ambre_draw::list::DrawOp;
    let mut state = charted(ambre_chart::ChartKind::Columns, CellPos::ORIGIN);
    state.print_start(PdfExport::default()).expect("it starts");
    state.print_slice(&mut shipped_font_context(), PrintPace::Slice);
    let asked = state.take_file_requests();
    let ops = asked
        .into_iter()
        .find_map(|(_, asked)| match asked {
            Conversion::WritePdf { document } => document.pages.into_iter().next(),
            _ => None,
        })
        .expect("one page");
    let said = |word: &str| {
        let holds = |op: &DrawOp| matches!(op, DrawOp::Glyphs { text, .. } if text == word);
        ops.iter().position(holds).expect("the page says it")
    };
    let cell = said("11");
    let title = said("Turnover");
    assert!(cell < title, "the chart is drawn over its cells");
    let ground = ops[cell..title]
        .iter()
        .any(|op| matches!(op, DrawOp::FillRect { rect, .. } if rect.width() > 400.0));
    assert!(ground, "the ground of the chart hides them");
}

/// `CHART-026`: a file takes the light colours, whatever the screen shows.
#[test]
fn a_printed_chart_takes_the_light_colours() {
    let state = charted(ambre_chart::ChartKind::Columns, CellPos::ORIGIN);
    let mut objects = super::super::print_objects::PrintedObjects::new(
        state.floating_views(),
        PrintedFiles::default(),
    );
    let (widths, heights) = (HashMap::default(), HashMap::default());
    let cut = PageCut {
        cols: Span::new(col(0), col(9)),
        rows: Span::new(row(0), row(30)),
        title: None,
    };
    let page = ObjectPage {
        cut: &cut,
        axes: axes(&widths, &heights, &[]),
        zoom: Scale::<Doc, View>::positive(1.0),
        setup: PageSetup::default(),
        inks: crate::render::PictureInks::of(Theme::Light.palette()),
    };
    let mut surface = RecordingSurface::default();
    objects.paint(&mut surface, &page, &mut shipped_font_context());
    let light = ambre_chart::ChartInks::LIGHT.of_slot(Pos::new(0));
    let painted = format!("{:?}", surface.ops());
    assert!(painted.contains(&format!("{light:?}")), "{painted}");
    let dark = ambre_chart::ChartInks::DARK.of_slot(Pos::new(0));
    assert!(!painted.contains(&format!("{dark:?}")));
}

/// `CHART-056`: the word that names the pooled slices of a pie leaves in the
/// language of the user who exports.
#[test]
fn a_printed_chart_speaks_the_language_of_the_user() {
    for (language, word) in [
        (ambre_commands::Locale::En, "Others"),
        (ambre_commands::Locale::Fr, "Autres"),
    ] {
        let mut state = sheet(41, 2, |r, c| match (r, c) {
            (r, 0) => format!("Part{r}"),
            (0, _) => "Share".to_owned(),
            (r, _) => format!("{r}"),
        });
        let sheet_id = state.active_sheet.clone();
        let place = crate::message::FloatingPlace {
            cell: CellPos::new(row(0), col(3)),
            inset: ambre_core::Point::new(Px::<Doc>::ZERO, Px::<Doc>::ZERO),
            size: ambre_core::Size::new(Px::<Doc>::new(420.0), Px::<Doc>::new(900.0)),
        };
        let add = crate::message::FloatingWrite::AddChart {
            range: range(41, 2),
            place,
        };
        state.handle_command(TrameCommand::Floating {
            sheet_id: sheet_id.clone(),
            write: add,
        });
        let id = state.floating_views()[0].id.clone();
        let pie = ambre_chart::ChartSetting::Kind(ambre_chart::ChartKind::Pie);
        state.handle_command(TrameCommand::Floating {
            sheet_id,
            write: crate::message::FloatingWrite::Set {
                id,
                settings: vec![pie],
            },
        });
        let options = PdfExport {
            language,
            ..PdfExport::default()
        };
        let (_, file) = export(&mut state, &mut shipped_font_context(), options);
        let words = page_words(&file).concat();
        assert!(words.iter().any(|held| held == word), "{word}: {words:?}");
    }
}

/// `PIVOT-012`: a print covers a pivot table and draws its words and figures.
#[test]
fn a_print_draws_a_pivot_table_past_the_stored_cells() {
    let mut state = crate::logic::pivot::orders(1);
    crate::logic::pivot::by_region(&mut state, CellPos::new(row(0), col(4)));
    let asked = options(PrintFit::Width, TitleRow::Off);
    let (_, file) = export(&mut state, &mut shipped_font_context(), asked);
    let pages = page_words(&file);
    let words = pages.concat();
    for word in ["Sum", "15", "21", "Total", "36"] {
        assert!(words.iter().any(|held| held == word), "{word} in {words:?}");
    }
}
