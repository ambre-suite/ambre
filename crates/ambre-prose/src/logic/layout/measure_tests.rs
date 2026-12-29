use super::*;
use crate::logic::layout::run::{RunChar, RunSegment};
use crate::message::Align;
use ambre_core::Byte;
use ambre_core::index::Span;
use ambre_core::{PrintLength, Pt};
use parley::BoundingBox;

fn style() -> EffectiveStyle {
    EffectiveStyle::from_parts(
        &document::DocDefaults::default(),
        &ParagraphStyle::default(),
        Weight::Regular,
    )
}

/// Enough words that no reasonable width holds them on one line.
const LONG: &str = "The quick brown fox jumps over the lazy dog, and then \
                    it jumps over another one, and over a third after that.";

/// What `picture` reads of a run, compared whole between two runs.
#[derive(Debug, PartialEq)]
struct Picture {
    /// Where each line starts.
    starts: Vec<usize>,
    /// The top of each line.
    tops: Vec<f32>,
    /// The baseline of each line, in the run.
    baselines: Vec<f32>,
    /// Each caret offset, its rounded box, and the offset its center hits.
    carets: Vec<(u32, [i64; 4], u32)>,
    /// The rounded boxes of an inner range.
    boxes: Vec<[i64; 4]>,
}

/// Every line of `run`: where it starts, its top, its baseline in the
/// run, and every caret box.
fn picture(run: &ShapedRun) -> Picture {
    let data = run.data();
    let starts = (0..data.line_count().get())
        .filter_map(|line| data.line_start(Pos::<crate::logic::layout::run::RunLine>::new(line)))
        .map(Pos::<Byte>::to_usize)
        .collect();
    let baselines = data
        .lines()
        .map(|(line, shift)| line.metrics().baseline + shift.get())
        .collect();
    let carets = (0..=data.len().get())
        .map(|offset| {
            let caret = data.caret_box_at(
                Pos::<RunChar>::new(offset),
                if offset % 2 == 0 {
                    crate::logic::layout::run::Affinity::Upstream
                } else {
                    crate::logic::layout::run::Affinity::Downstream
                },
            );
            let back = data.offset_at(ambre_core::Point::new(
                ambre_core::Px::<ambre_core::Doc>::new(caret.x0 as f32 + 0.1),
                ambre_core::Px::<ambre_core::Doc>::new(((caret.y0 + caret.y1) / 2.0) as f32),
            ));
            (offset, rounded(caret), back.get())
        })
        .collect();
    let boxes = data
        .range_boxes(Span::<RunChar>::new(
            Pos::<RunChar>::new(1),
            data.len().saturating_sub(Len::<RunChar>::ONE).as_end(),
        ))
        .into_iter()
        .map(rounded)
        .collect();
    let tops = data.line_tops().into_iter().map(Px::<Doc>::get).collect();
    Picture {
        starts,
        tops,
        baselines,
        carets,
        boxes,
    }
}

fn rounded(rect: BoundingBox) -> [i64; 4] {
    let round = |v: f64| (v * 100.0).round() as i64;
    [
        round(rect.x0),
        round(rect.y0),
        round(rect.x1),
        round(rect.y1),
    ]
}

/// `PROSE-128`: a run shaped again from the line before an edit breaks,
/// draws and places its caret as a run shaped whole would.
#[test]
fn a_run_shaped_from_the_edit_on_matches_one_shaped_whole() {
    let mut indented = style();
    indented.indent_first = Px::<Doc>::new(40.0);
    let mut centered = style();
    centered.align = Align::Center;
    let bold = |text: &str| {
        vec![MarkedSpan {
            start: Pos::<Byte>::new(20),
            end: Pos::<Byte>::from_usize(text.len() / 2),
            bold: Some(Weight::Bold),
            ..MarkedSpan::default()
        }]
    };
    let plain = |_: &str| Vec::new();
    shaped_in_part_as_whole(&style(), &plain);
    shaped_in_part_as_whole(&indented, &bold);
    shaped_in_part_as_whole(&centered, &bold);
}

/// The words of `run`, drawn by the page walk's own glyph path and
/// written as a PDF, as an extractor reads them back (`PDF-005`).
#[cfg(not(target_arch = "wasm32"))]
fn read_back(run: &ShapedRun) -> String {
    use ambre_draw::list::{ListRecorder, PrintDocument, PrintPage, RecorderTables};
    let mut document = PrintDocument::new(PrintPage {
        width: ambre_core::PrintLength::new(400.0),
        height: ambre_core::PrintLength::new(2000.0),
    });
    let mut tables = RecorderTables::default();
    let mut recorder = ListRecorder::new(&mut document, &mut tables);
    crate::ui::walk_run::draw_shape(
        &mut recorder,
        run,
        ambre_draw::Point::new(10.0, 10.0),
        ambre_draw::Color::from_rgba8(0, 0, 0, 255),
    );
    recorder.finish();
    let converter = ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Pdf,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the engine");
    let Ok(ambre_convert::Converted::File(bytes)) =
        converter.convert(&ambre_convert::Conversion::WritePdf {
            document: Box::new(document),
        })
    else {
        panic!("the page writes");
    };
    pdf_extract::extract_text_from_mem(bytes.as_bytes()).expect("the file reads")
}

/// A paragraph re-shaped in part after each edit still reads back as its
/// text (`PDF-005`). A kept segment counts its bytes in an
/// older text, so each line must read its characters at its own offset.
/// The edits insert and erase, so a segment lands both before and after
/// the bytes of the text it reads. A ligature and a combining mark ride
/// along.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_paragraph_shaped_in_part_reads_back_as_its_text() {
    let compact = |t: &str| t.split_whitespace().collect::<String>();
    let mut measurer = super::shipped_measurer();
    let style = style();
    let width = Px::<Doc>::new(300.0);
    let mut text = format!("{} office cafe\u{301}", LONG.repeat(3));
    let (_, _, mut run) = measurer.measure_with_lines((&text, &[]), &style, width, &[], None);
    assert_eq!(compact(&read_back(&run)), compact(&text));
    let edits = [
        (text.len() * 2 / 3, "inserted ", 0),
        (40, "", 12),
        (text.len() / 2, "more words here ", 0),
        (20, "", 30),
    ];
    let mut partial = 0;
    for (at, insert, erase) in edits {
        let mut at = at.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        let end = (at + erase).min(text.len());
        text.replace_range(at..end, insert);
        let (_, _, next) =
            measurer.measure_with_lines((&text, &[]), &style, width, &[], Some(&run));
        if next.data().segment_count() > Len::<RunSegment>::ONE {
            partial += 1;
        }
        assert_eq!(
            compact(&read_back(&next)),
            compact(&text),
            "after {insert:?}"
        );
        run = next;
    }
    assert!(partial > 0, "an edit re-shaped a paragraph in part");
}

fn shaped_in_part_as_whole(style: &EffectiveStyle, marks_of: &dyn Fn(&str) -> Vec<MarkedSpan>) {
    let mut measurer = super::shipped_measurer();
    let style = style.clone();
    let width = 300.0;
    let mut text = LONG.repeat(12);
    let marks = marks_of(&text);
    let (_, _, mut run) =
        measurer.measure_with_lines((&text, &marks), &style, Px::<Doc>::new(width), &[], None);
    // Type at the end, in the middle, near the start; erase; paste a
    // long word; and keep going past the segment cap.
    let edits: Vec<(usize, &str, usize)> = (0..40)
        .map(|step| match step % 5 {
            0 => (text.len(), "a", 0),
            1 => (text.len() / 2, "b ", 0),
            2 => (90, "c", 0),
            3 => (text.len() / 3, "", 3),
            _ => (text.len() * 3 / 4, " unbreakablewordthatislong ", 0),
        })
        .collect();
    let mut partial = 0;
    for (at, insert, erase) in edits {
        let mut at = at.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        let end = (at + erase).min(text.len());
        text.replace_range(at..end, insert);
        let marks = marks_of(&text);
        let before = measurer.shaped();
        let (metrics, _, next) = measurer.measure_with_lines(
            (&text, &marks),
            &style,
            Px::<Doc>::new(width),
            &[],
            Some(&run),
        );
        let (whole_metrics, _, whole) =
            measurer.measure_with_lines((&text, &marks), &style, Px::<Doc>::new(width), &[], None);
        assert_eq!(measurer.shaped(), before.plus(Count::<ShapedRuns>::new(2)));
        if next.data().segment_count() > Len::<RunSegment>::ONE {
            partial += 1;
        }
        assert_eq!(metrics, whole_metrics, "heights after an edit at {at}");
        assert_eq!(
            picture(&next),
            picture(&whole),
            "lines after an edit at {at}"
        );
        run = next;
    }
    assert!(partial > 10, "the shortcut was taken {partial} times");
}

/// `PROSE-128`: an edit near the start of a long paragraph shapes a
/// few lines around it and keeps the rest, moved by what it added. The
/// run still breaks, draws and places its caret as a whole shape does.
#[test]
fn an_edit_near_the_start_shapes_a_few_lines_and_keeps_the_rest() {
    let mut measurer = super::shipped_measurer();
    let style = style();
    let width = 300.0;
    let base = LONG.repeat(12);
    let bold = |text: &str| {
        vec![MarkedSpan {
            start: Pos::<Byte>::from_usize(text.len() - 200),
            end: Pos::<Byte>::from_usize(text.len() - 100),
            bold: Some(Weight::Bold),
            ..MarkedSpan::default()
        }]
    };
    let (_, _, run) = measurer.measure_with_lines(
        (&base, &bold(&base)),
        &style,
        Px::<Doc>::new(width),
        &[],
        None,
    );
    assert!(run.data().line_count().get() > 20);
    // A letter, one in the first line, and two accented ones. A key
    // moves a word or two, and a few lines take it back. An erased
    // word and a pasted phrase can move every break after them, and the
    // rest of the paragraph is shaped.
    let edits: [(usize, &str, usize, usize); 5] = [
        (30, "x", 0, 4),
        (45, "", 6, usize::MAX),
        (3, "q", 0, 4),
        (50, "\u{e9}\u{e8}", 0, 4),
        (60, " averyveryverylongwordindeed ", 0, usize::MAX),
    ];
    for (at, insert, erase, most) in edits {
        let mut text = base.clone();
        text.replace_range(at..at + erase, insert);
        let marks = bold(&text);
        let (metrics, _, windowed) = measurer.measure_with_lines(
            (&text, &marks),
            &style,
            Px::<Doc>::new(width),
            &[],
            Some(&run),
        );
        let (whole_metrics, _, whole) =
            measurer.measure_with_lines((&text, &marks), &style, Px::<Doc>::new(width), &[], None);
        let fresh = windowed.data().fresh_lines(run.data());
        assert!(fresh <= most, "{fresh} lines shaped for an edit at {at}");
        assert_eq!(metrics, whole_metrics, "heights after an edit at {at}");
        assert_eq!(
            picture(&windowed),
            picture(&whole),
            "lines after an edit at {at}"
        );
    }
}

/// `PROSE-128`: a mark changed after the edit is drawn: the window
/// runs to the end rather than keep lines shaped without it.
#[test]
fn a_mark_changed_past_the_edit_is_shaped_again() {
    let mut measurer = super::shipped_measurer();
    let style = style();
    let text = LONG.repeat(12);
    let (_, _, run) =
        measurer.measure_with_lines((&text, &[]), &style, Px::<Doc>::new(300.0), &[], None);
    let edited = format!("x{text}");
    let marks = [MarkedSpan {
        start: Pos::<Byte>::from_usize(edited.len() - 300),
        end: Pos::<Byte>::from_usize(edited.len() - 10),
        bold: Some(Weight::Bold),
        ..MarkedSpan::default()
    }];
    let (_, _, windowed) = measurer.measure_with_lines(
        (&edited, &marks),
        &style,
        Px::<Doc>::new(300.0),
        &[],
        Some(&run),
    );
    let (_, _, whole) =
        measurer.measure_with_lines((&edited, &marks), &style, Px::<Doc>::new(300.0), &[], None);
    assert_eq!(picture(&windowed), picture(&whole));
}

/// `PROSE-128`: a style or a width that changed shapes the run whole.
#[test]
fn a_new_width_shapes_the_run_whole() {
    let mut measurer = super::shipped_measurer();
    let style = style();
    let text = LONG.repeat(6);
    let (_, _, run) =
        measurer.measure_with_lines((&text, &[]), &style, Px::<Doc>::new(300.0), &[], None);
    let longer = format!("{text}x");
    let (_, _, wider) = measurer.measure_with_lines(
        (&longer, &[]),
        &style,
        Px::<Doc>::new(320.0),
        &[],
        Some(&run),
    );
    assert_eq!(wider.data().segment_count(), Len::<RunSegment>::ONE);
    let (_, _, same) = measurer.measure_with_lines(
        (&longer, &[]),
        &style,
        Px::<Doc>::new(300.0),
        &[],
        Some(&run),
    );
    assert_eq!(same.data().segment_count(), Len::<RunSegment>::new(2));
}

#[test]
fn a_narrow_width_breaks_a_run_into_more_lines_than_a_wide_one() {
    let mut measurer = super::shipped_measurer();
    let style = style();
    let wide = measurer.measure(LONG, &style, Px::<Doc>::new(2000.0));
    let narrow = measurer.measure(LONG, &style, Px::<Doc>::new(120.0));
    assert!(narrow.line_count > wide.line_count);
    assert!(narrow.text_height > wide.text_height);
}

#[test]
fn the_line_tops_climb_and_end_at_the_measured_height() {
    let mut measurer = super::shipped_measurer();
    let metrics = measurer.measure(LONG, &style(), Px::<Doc>::new(200.0));
    assert!(metrics.line_count.get() >= 2);
    for pair in metrics.line_tops.windows(2) {
        let [first, second] = pair else { continue };
        assert!(second >= first);
    }
    assert_eq!(metrics.line_tops.first(), Some(&Px::<Doc>::ZERO));
    assert_eq!(metrics.line_tops.last(), Some(&metrics.text_height));
}

#[test]
fn a_height_holding_no_whole_line_fits_none_of_them() {
    let mut measurer = super::shipped_measurer();
    let metrics = measurer.measure(LONG, &style(), Px::<Doc>::new(200.0));
    assert_eq!(
        metrics.lines_fitting_in(Px::<Doc>::new(0.0)),
        Len::<BlockLine>::ZERO
    );
    assert_eq!(
        metrics.lines_fitting_in(metrics.text_height),
        metrics.line_count
    );
    let two = Len::<BlockLine>::new(2);
    let two_lines = metrics.height_of_first(two);
    assert_eq!(metrics.lines_fitting_in(two_lines), two);
}

#[test]
fn a_font_size_in_points_is_measured_in_pixels() {
    // 96 DPI: twelve points is sixteen pixels, and nothing rounds on the
    // way (`features/ambre-spec-prose-pagination.md section 2`).
    assert!((PrintLength::<Pt>::new(12.0).to_doc_px().get() - 16.0).abs() < 0.001);
    assert!((PrintLength::<Pt>::new(72.0).to_doc_px().get() - 96.0).abs() < 0.001);
}

#[test]
fn the_body_size_lays_out_as_every_view_lays_it_out() {
    // Trame and Toile read `FontSize::to_px` too, so twelve points draw at
    // one height in all three applications.
    let defaults = document::DocDefaults {
        font_size: ambre_core::FontSize::from_whole_points(12),
        ..document::DocDefaults::default()
    };
    let style = EffectiveStyle::from_parts(&defaults, &ParagraphStyle::default(), Weight::Regular);
    let twelve = ambre_core::FontSize::from_whole_points(12);
    assert_eq!(style.font_size, twelve.to_px());
    assert_eq!(style.font_size, Px::<Doc>::new(16.0));
}

#[test]
fn two_indents_wider_than_the_page_still_leave_a_width_to_break_against() {
    let mut style = style();
    style.indent_left = Px::<Doc>::new(900.0);
    style.indent_right = Px::<Doc>::new(900.0);
    assert_eq!(style.text_width(Px::<Doc>::new(400.0)), Px::<Doc>::new(0.0));
}

#[test]
fn an_exact_line_height_is_the_height_every_line_takes() {
    let mut measurer = super::shipped_measurer();
    let mut style = style();
    style.line_height = LineHeight::Absolute(30.0);
    style.at_least_floor = None;
    let metrics = measurer.measure(LONG, &style, Px::<Doc>::new(200.0));
    assert!(metrics.line_count.get() >= 2);
    let expected = 30.0 * metrics.line_count.get() as f32;
    assert!((metrics.text_height - Px::<Doc>::new(expected)).abs() < Px::<Doc>::new(0.5));
}

#[test]
fn an_at_least_floor_taller_than_the_font_raises_every_line() {
    let mut measurer = super::shipped_measurer();
    let mut style = style();
    style.line_height = LineHeight::MetricsRelative(1.0);
    style.at_least_floor = None;
    let natural = measurer.measure(LONG, &style, Px::<Doc>::new(200.0));
    style.at_least_floor = Some(Px::<Doc>::new(60.0));
    let floored = measurer.measure(LONG, &style, Px::<Doc>::new(200.0));
    assert_eq!(floored.line_count, natural.line_count);
    assert!(floored.text_height > natural.text_height);
}

#[test]
fn an_at_least_floor_below_the_font_leaves_the_lines_alone() {
    let mut measurer = super::shipped_measurer();
    let mut style = style();
    style.line_height = LineHeight::MetricsRelative(1.0);
    style.at_least_floor = None;
    let natural = measurer.measure(LONG, &style, Px::<Doc>::new(200.0));
    style.at_least_floor = Some(Px::<Doc>::new(1.0));
    let floored = measurer.measure(LONG, &style, Px::<Doc>::new(200.0));
    assert_eq!(floored, natural);
}

/// A measurer holding Tinos, the face with the widths of Times New Roman.
fn with_tinos() -> Measurer {
    let mut measurer = shipped_measurer();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");
    let bytes = std::fs::read(format!("{dir}Tinos-Regular.ttf")).expect("the Tinos face ships");
    measurer.register_faces(&ambre_draw::FontFace::new(ambre_core::Payload::new(bytes)));
    measurer
}

/// A line of a Word file in Times New Roman 12 pt, 604.8 px wide set as is,
/// and its sixteen spaces.
const WORD_LINE: &str = "enfant. Ils avaient eu une fille, Thébis. Elle était mariée \
                         depuis des années et habitait à Siranaï.";

#[test]
fn a_justified_line_tightens_its_spaces_to_hold_a_word_as_word_does() {
    // A short word may stand past the end by a third of itself and a
    // twelfth of the size (`PROSE-FEAT-371`). A quarter of the spaces take
    // that back. "à" is 7.1 px at 16 px: it may stand 3.8 px past.
    let mut measurer = with_tinos();
    let text = format!("{WORD_LINE} à");
    let mut style = style();
    style.font_family = ambre_core::FontFamily::from("Times New Roman".to_owned());
    style.font_size = Px::<Doc>::new(16.0);
    let natural = {
        let (_, run) = measurer.measure_run(&text, &style, Px::<Doc>::new(2000.0));
        run.data()
            .lines()
            .map(|(line, _)| line.metrics().advance)
            .sum::<f32>()
    };
    let mut lines = |align: Align, over: f32| {
        style.align = align;
        measurer
            .measure(&text, &style, Px::<Doc>::new(natural - over))
            .line_count
            .to_usize()
    };
    assert_eq!(
        lines(Align::Justify, 3.3),
        1,
        "3.3 px past: Word keeps the word"
    );
    assert_eq!(
        lines(Align::Justify, 4.5),
        2,
        "4.5 px past: Word breaks before it"
    );
    // A line not justified sets its spaces as they are.
    assert_eq!(lines(Align::Left, 3.3), 2);
}

#[test]
fn the_last_line_of_a_justified_paragraph_keeps_its_spaces_whole() {
    // The last line is not stretched, so it shows its spaces as they are,
    // as Word sets it (`PROSE-FEAT-371`).
    let mut measurer = with_tinos();
    let advance = |measurer: &mut Measurer, align: Align| {
        let mut style = style();
        style.font_family = ambre_core::FontFamily::from("Times New Roman".to_owned());
        style.font_size = Px::<Doc>::new(16.0);
        style.align = align;
        let text = format!("{WORD_LINE} Elle ne leur avait pas donné de descendance.");
        // Wide enough that both alignments break the same.
        let (_, run) = measurer.measure_run(&text, &style, Px::<Doc>::new(620.0));
        let lines: Vec<f32> = run
            .data()
            .lines()
            .map(|(line, _)| line.metrics().advance)
            .collect();
        assert_eq!(lines.len(), 2);
        *lines.last().expect("a last line")
    };
    let justified = advance(&mut measurer, Align::Justify);
    let left = advance(&mut measurer, Align::Left);
    assert!(
        (justified - left).abs() < 0.01,
        "the last line is {justified} px, not {left}"
    );
}

/// `PROSE-FEAT-371`: a span of its own colour inside a justified line
/// leaves the line where Word breaks it. The line keeps the word its spaces
/// take back, as it does with the text all in one colour.
#[test]
fn a_coloured_span_leaves_a_justified_line_where_it_breaks() {
    let mut measurer = with_tinos();
    let text = format!("{WORD_LINE} \u{e0}");
    let mut style = style();
    style.font_family = ambre_core::FontFamily::from("Times New Roman".to_owned());
    style.font_size = Px::<Doc>::new(16.0);
    let natural = {
        let (_, run) = measurer.measure_run(&text, &style, Px::<Doc>::new(2000.0));
        run.data()
            .lines()
            .map(|(line, _)| line.metrics().advance)
            .sum::<f32>()
    };
    style.align = Align::Justify;
    let width = Px::<Doc>::new(natural - 3.3);
    let lines = |measurer: &mut Measurer, marks: &[MarkedSpan]| {
        measurer.shape(&text, marks, &style, width).len()
    };
    assert_eq!(
        lines(&mut measurer, &[]),
        1,
        "in one colour, the line keeps the word"
    );
    // The space after "enfant." in a colour of its own.
    let span = |start: usize, end: usize, ink: Option<ambre_core::Rgba>| MarkedSpan {
        start: Pos::<Byte>::from_usize(start),
        end: Pos::<Byte>::from_usize(end),
        ink,
        ..MarkedSpan::default()
    };
    let coloured = [
        span(0, 7, None),
        span(7, 8, Some(ambre_core::Rgba::from_bits(0xff00_00ff))),
        span(8, text.len(), None),
    ];
    assert_eq!(
        lines(&mut measurer, &coloured),
        1,
        "a coloured space changes nothing"
    );
}

/// `PROSE-FEAT-371`: the piece after a hyphen stands past the end by a third
/// of itself at most, with no slack. Word breaks "ajouta-t-" / "il." where
/// it keeps a word as wide after a space.
#[test]
fn a_piece_after_a_hyphen_stands_past_the_end_by_a_third_of_itself_at_most() {
    let mut measurer = with_tinos();
    let mut style = style();
    style.font_family = ambre_core::FontFamily::from("Times New Roman".to_owned());
    style.font_size = Px::<Doc>::new(16.0);
    let advance = |measurer: &mut Measurer, text: &str| {
        let (_, run) = measurer.measure_run(text, &style, Px::<Doc>::new(2000.0));
        run.data()
            .lines()
            .map(|(line, _)| line.metrics().advance)
            .sum::<f32>()
    };
    let piece = advance(&mut measurer, "il.");
    let lines = |measurer: &mut Measurer, text: &str| {
        let natural = advance(measurer, text);
        let mut justified = style.clone();
        justified.align = Align::Justify;
        // Past the end by 0.34 of the last piece.
        let width = Px::<Doc>::new(natural - 0.34 * piece);
        measurer
            .measure(text, &justified, width)
            .line_count
            .to_usize()
    };
    assert_eq!(
        lines(&mut measurer, &format!("{WORD_LINE} ajouta-t-il.")),
        2,
        "after a hyphen, the piece goes to the next line"
    );
    assert_eq!(
        lines(&mut measurer, &format!("{WORD_LINE} ajouta il.")),
        1,
        "after a space, the word stays"
    );
}

/// `PROSE-IO-171`: a table cut before its end draws the bottom edge of the
/// row above the cut, which the page holds. The first rows take their
/// height and that edge. The whole table takes its height alone.
#[test]
fn a_cut_before_the_end_adds_what_stands_under_the_fragment() {
    let metrics = TextMetrics {
        text_height: Px::<Doc>::new(30.0),
        line_count: Len::<BlockLine>::new(3),
        line_tops: vec![
            Px::<Doc>::ZERO,
            Px::<Doc>::new(10.0),
            Px::<Doc>::new(20.0),
            Px::<Doc>::new(30.0),
        ],
        cut_foot: Px::<Doc>::new(1.5),
    };
    assert_eq!(
        metrics.height_of_first(Len::<BlockLine>::new(1)),
        Px::<Doc>::new(11.5)
    );
    assert_eq!(
        metrics.height_of_first(Len::<BlockLine>::new(3)),
        Px::<Doc>::new(30.0)
    );
    assert_eq!(
        metrics.lines_fitting_in(Px::<Doc>::new(21.0)),
        Len::<BlockLine>::new(1)
    );
}

/// `PROSE-FEAT-372`: a pair of letters Times New Roman kerns, such as "AV",
/// is set at the sum of its advances. Word sets a run so when it asks for no
/// kerning, its default.
#[test]
fn a_kerned_pair_is_set_at_the_sum_of_its_advances() {
    let mut measurer = with_tinos();
    let mut style = style();
    style.font_family = ambre_core::FontFamily::from("Times New Roman".to_owned());
    style.font_size = Px::<Doc>::new(16.0);
    let mut advance = |text: &str| {
        let (_, run) = measurer.measure_run(text, &style, Px::<Doc>::new(2000.0));
        run.data()
            .lines()
            .map(|(line, _)| line.metrics().advance)
            .sum::<f32>()
    };
    let pairs = advance("AVAVAVAV");
    let apart = 4.0 * (advance("A") + advance("V"));
    assert!(
        (pairs - apart).abs() < 0.01,
        "{pairs} px set, {apart} px apart"
    );
}

/// A measurer holding the regular style of the shipped face in `file`.
fn with_face(file: &str) -> Measurer {
    let mut measurer = shipped_measurer();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");
    let bytes = std::fs::read(format!("{dir}{file}")).expect("the face ships");
    measurer.register_faces(&ambre_draw::FontFace::new(ambre_core::Payload::new(bytes)));
    measurer
}

/// How far apart two lines of `LONG` stand, set in `family` at 11 pt with
/// `line_height`.
fn line_pitch(measurer: &mut Measurer, family: &str, line_height: LineHeight) -> f32 {
    let mut style = style();
    style.font_family = ambre_core::FontFamily::Other(family.to_owned());
    style.font_size = ambre_core::FontSize::from_whole_points(11).to_px();
    style.line_height = line_height;
    style.at_least_floor = None;
    let metrics = measurer.measure(LONG, &style, Px::<Doc>::new(200.0));
    match metrics.line_tops.as_slice() {
        [top, next, ..] => (*next - *top).get(),
        _ => panic!("`LONG` breaks into two lines at least"),
    }
}

/// Eleven points, in pixels.
const ELEVEN_PT: f32 = 11.0 * 96.0 / 72.0;

#[test]
fn a_single_line_stands_at_the_height_of_its_face() {
    // Word and Google Docs set a single line at the height of the face:
    // 1.22 times the size for Calibri. A line at the size alone would stand
    // tighter (`PROSE-169`).
    let mut measurer = with_face("Carlito-Regular.ttf");
    let calibri = line_pitch(&mut measurer, "Calibri", LineHeight::FontSizeRelative(1.0));
    assert!(
        (calibri - ELEVEN_PT * 1.2207).abs() < 0.05,
        "{calibri} px apart"
    );
    let double = line_pitch(&mut measurer, "Calibri", LineHeight::FontSizeRelative(2.0));
    assert!((double - 2.0 * calibri).abs() < 0.05, "{double} px apart");
}

#[test]
fn a_metric_face_spaces_as_the_family_it_stands_in_for() {
    // EB Garamond draws Garamond. Its lines stand at the height of Garamond
    // whichever name the text gives, never at the height of its own file
    // (`PROSE-170`).
    let mut measurer = with_face("EBGaramond-Regular.ttf");
    let single = LineHeight::FontSizeRelative(1.0);
    let garamond = line_pitch(&mut measurer, "Garamond", single);
    let eb = line_pitch(&mut measurer, "EB Garamond", single);
    assert!(
        (garamond - ELEVEN_PT * 1.1719).abs() < 0.05,
        "{garamond} px apart"
    );
    assert!(
        (eb - garamond).abs() < 0.01,
        "{eb} px against {garamond} px"
    );
    let own = line_pitch(
        &mut measurer,
        "EB Garamond",
        LineHeight::MetricsRelative(1.0),
    );
    assert!((own - garamond).abs() > 0.5, "the file sets {own} px");
}

#[test]
fn a_new_document_spaces_its_lines_one_and_a_half_times_the_size() {
    // The default multiple is read against the height of the body face, and
    // lands where a multiple of the size alone set it before (`PROSE-171`).
    let mut measurer = shipped_measurer();
    let defaults = document::DocDefaults::default();
    let style = EffectiveStyle::from_parts(&defaults, &ParagraphStyle::default(), Weight::Regular);
    let metrics = measurer.measure(LONG, &style, Px::<Doc>::new(200.0));
    let pitch = match metrics.line_tops.as_slice() {
        [top, next, ..] => (*next - *top).get(),
        _ => panic!("`LONG` breaks into two lines at least"),
    };
    let wanted = 1.5 * style.font_size.get();
    assert!(
        (pitch - wanted).abs() < wanted * 0.01,
        "{pitch} px apart, {wanted} px wanted"
    );
}
