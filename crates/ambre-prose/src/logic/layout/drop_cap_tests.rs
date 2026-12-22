use super::*;
use crate::logic::document;
use crate::logic::layout::measure::shipped_measurer;
use crate::logic::layout::run::{Affinity, LineEdge, RunChar, RunLine, ShapedRun};
use crate::message::{DropCapLines, ParagraphStyle};
use ambre_core::index::Span as Range;
use ambre_core::{Bounded, FontFamily, Point};

/// Enough words that a column of 300 pixels breaks them into many lines.
const LONG: &str = "Once upon a time there was a quick brown fox that jumped over \
                    the lazy dog, and then it jumped over another one, and over a \
                    third after that, and it never stopped jumping at all.";

const WIDTH: Px<Doc> = Px::<Doc>::new(300.0);

fn plain() -> EffectiveStyle {
    EffectiveStyle::from_parts(
        &document::DocDefaults::default(),
        &ParagraphStyle::default(),
        ambre_core::Weight::Regular,
    )
}

fn capped(cap: DropCap) -> EffectiveStyle {
    EffectiveStyle {
        drop_cap: Some(cap),
        ..plain()
    }
}

fn shaped(text: &str, style: &EffectiveStyle) -> ShapedRun {
    let mut measurer = shipped_measurer();
    let (_, _, run) = measurer.measure_with_lines((text, &[]), style, WIDTH, &[], None);
    run
}

/// The baseline of line `line`, in the run.
fn baseline(run: &ParleyRunData, line: usize) -> f32 {
    let (line, shift) = run
        .line(Pos::<RunLine>::from_usize(line))
        .expect("the line is shaped");
    line.metrics().baseline + shift.get()
}

/// The left edge of line `line`, in the run.
fn line_left(run: &ParleyRunData, line: usize) -> f32 {
    let (line, _) = run
        .line(Pos::<RunLine>::from_usize(line))
        .expect("the line is shaped");
    line.metrics().inline_min_coord
}

/// The cap height of a layout's first glyph run.
fn cap_of(layout: &Layout<ParleyBrush>) -> f32 {
    cap_height(layout).expect("the shipped faces tell their cap height")
}

/// The advance of the letter's one line.
fn advance(letter: &Letter<'_>) -> f32 {
    letter
        .layout
        .lines()
        .next()
        .map_or(0.0, |line| line.metrics().advance)
}

/// The baseline of the letter, in the run.
fn letter_baseline(letter: &Letter<'_>) -> f32 {
    letter.y.get()
        + letter
            .layout
            .lines()
            .next()
            .map_or(0.0, |line| line.metrics().baseline)
}

#[test]
fn the_letter_is_the_first_grapheme_and_its_quote() {
    let end = |text: &str| letter_end(text).map(Pos::<Byte>::to_usize);
    assert_eq!(end("Once"), Some(1));
    // A letter and its combining accent are one grapheme.
    assert_eq!(end("e\u{301}t\u{e9}"), Some(3));
    // A quotation mark before the letter is taken along.
    assert_eq!(end("\u{AB}Oui\u{BB}"), Some(3));
    assert_eq!(end("\u{201C}Yes"), Some(4));
    assert_eq!(end("\"A"), Some(2));
    // A lone mark is the letter itself.
    assert_eq!(end("\""), Some(1));
    assert_eq!(end(""), None);
    assert_eq!(end(" Once"), None);
    assert_eq!(end("\tOnce"), None);
}

#[test]
fn a_dropped_letter_spans_its_lines() {
    for lines in [2_u8, 3, 5] {
        let cap = DropCap {
            lines: Bounded::<DropCapLines>::new(lines).expect("in range"),
            ..DropCap::dropped()
        };
        let run = shaped(LONG, &capped(cap));
        let data = run.data();
        let letter = data.letter().expect("a letter");
        assert_eq!(letter.text, "O");
        // Its baseline is the baseline of its last line.
        let last = usize::from(lines) - 1;
        assert!(
            (letter_baseline(&letter) - baseline(data, last)).abs() < 0.5,
            "{lines} lines: {} against {}",
            letter_baseline(&letter),
            baseline(data, last)
        );
        // Its top is the cap height of the first line.
        let (first, _) = data.line(Pos::<RunLine>::ZERO).expect("a first line");
        let text_cap = first
            .items()
            .find_map(|item| match item {
                ambre_draw::PositionedLayoutItem::GlyphRun(glyphs) => {
                    glyphs.run().metrics().cap_height
                }
                ambre_draw::PositionedLayoutItem::InlineBox(_) => None,
            })
            .expect("a cap height");
        let top = letter_baseline(&letter) - cap_of(letter.layout);
        let wanted = baseline(data, 0) - text_cap;
        assert!(
            (top - wanted).abs() < 1.0,
            "{lines} lines: the top {top} against {wanted}"
        );
    }
}

#[test]
fn the_lines_beside_the_letter_wrap_around_it() {
    let cap = DropCap {
        distance: ambre_core::PrintLength::<ambre_core::Pt>::new(6.0),
        ..DropCap::dropped()
    };
    let run = shaped(LONG, &capped(cap.clone()));
    let data = run.data();
    let letter = data.letter().expect("a letter");
    let room = advance(&letter) + cap.distance.to_doc_px().get();
    assert!(data.line_count().to_usize() > 4, "{:?}", data.line_count());
    for line in 0..3 {
        assert!(
            (line_left(data, line) - room).abs() < 0.01,
            "line {line} starts at {}",
            line_left(data, line)
        );
        let (shaped, _) = data.line(Pos::<RunLine>::from_usize(line)).expect("a line");
        assert!(room + shaped.metrics().advance <= WIDTH.get() + 0.5);
    }
    for line in 3..data.line_count().to_usize() {
        assert!(line_left(data, line).abs() < 0.01, "line {line}");
    }
    // The text after the letter starts past it, on the first line.
    let after = data.caret_box(Pos::<RunChar>::from_usize(1));
    assert!((after.x0 as f32 - room).abs() < 0.5, "{after:?}");
}

#[test]
fn a_letter_in_the_margin_leaves_the_lines_whole() {
    let cap = DropCap {
        position: DropCapPosition::InMargin,
        distance: ambre_core::PrintLength::<ambre_core::Pt>::new(4.0),
        ..DropCap::dropped()
    };
    let run = shaped(LONG, &capped(cap.clone()));
    let data = run.data();
    let letter = data.letter().expect("a letter");
    let end = letter.x.get() + advance(&letter) + cap.distance.to_doc_px().get();
    assert!(end.abs() < 0.01, "the letter ends {end} from the indent");
    for line in 0..data.line_count().to_usize() {
        assert!(line_left(data, line).abs() < 0.01, "line {line}");
    }
    // The text breaks where it breaks with no letter, its first one aside.
    let bare = shaped(&LONG[1..], &plain());
    assert_eq!(data.line_count(), bare.data().line_count());
}

#[test]
fn a_short_paragraph_is_as_tall_as_its_letter() {
    let style = capped(DropCap::dropped());
    let mut measurer = shipped_measurer();
    let (metrics, _, run) = measurer.measure_with_lines(("Hi", &[]), &style, WIDTH, &[], None);
    let (one, _, _) = measurer.measure_with_lines(("Hi", &[]), &plain(), WIDTH, &[], None);
    assert_eq!(run.data().line_count().to_usize(), 1);
    let three = one.text_height.get() * 3.0;
    assert!(
        (metrics.text_height.get() - three).abs() < 1.0,
        "{} against {three}",
        metrics.text_height.get()
    );
    // The letter stands inside the height the paragraph takes.
    let letter = run.data().letter().expect("a letter");
    assert!(letter_baseline(&letter) <= metrics.text_height.get());
}

#[test]
fn the_letter_takes_the_font_of_the_drop_cap() {
    // One measurer for all: each loads the faces anew, under new ids.
    let mut measurer = shipped_measurer();
    let mut font_of = |cap: DropCap, family: FontFamily| {
        let style = EffectiveStyle {
            font_family: family,
            ..capped(cap)
        };
        let (_, _, run) = measurer.measure_with_lines((LONG, &[]), &style, WIDTH, &[], None);
        let letter = run.data().letter().expect("a letter");
        let line = letter.layout.lines().next().expect("a line");
        line.items()
            .find_map(|item| match item {
                ambre_draw::PositionedLayoutItem::GlyphRun(glyphs) => {
                    Some(glyphs.run().font().data.id())
                }
                ambre_draw::PositionedLayoutItem::InlineBox(_) => None,
            })
            .expect("a glyph run")
    };
    let serif_text = font_of(DropCap::dropped(), FontFamily::Serif);
    let sans_text = font_of(DropCap::dropped(), FontFamily::Sans);
    assert_ne!(
        serif_text, sans_text,
        "the paragraph's font sets the letter"
    );
    let serif_cap = DropCap {
        font: Some(FontFamily::Serif),
        ..DropCap::dropped()
    };
    assert_eq!(font_of(serif_cap, FontFamily::Sans), serif_text);
}

#[test]
fn a_press_on_the_letter_sets_the_caret_beside_it() {
    let run = shaped(LONG, &capped(DropCap::dropped()));
    let data = run.data();
    let letter = data.letter().expect("a letter");
    let middle_y = Px::<Doc>::new(baseline(data, 1));
    let left = Px::<Doc>::new(advance(&letter) * 0.2);
    let right = Px::<Doc>::new(advance(&letter) * 0.8);
    assert_eq!(data.offset_at(Point::new(left, middle_y)).get(), 0);
    assert_eq!(data.offset_at(Point::new(right, middle_y)).get(), 1);
    // Under the letter, the press falls on the text again.
    let under = Px::<Doc>::new(baseline(data, 3));
    assert!(data.offset_at(Point::new(left, under)).get() > 1);
}

#[test]
fn the_caret_and_the_selection_cover_the_letter() {
    let run = shaped(LONG, &capped(DropCap::dropped()));
    let data = run.data();
    let letter = data.letter().expect("a letter");
    let caret = data.caret_box(Pos::<RunChar>::ZERO);
    assert!((caret.x0 as f32 - letter.x.get()).abs() < 0.5, "{caret:?}");
    let line_height = data.line_tops()[1].get();
    assert!(
        (caret.y1 - caret.y0) as f32 > line_height * 2.0,
        "{caret:?}"
    );
    let boxes = data.range_boxes(Range::<RunChar>::new(
        Pos::<RunChar>::ZERO,
        Pos::<RunChar>::from_usize(5),
    ));
    let first = boxes.first().expect("a box over the letter");
    assert!((first.x0 as f32 - letter.x.get()).abs() < 0.5, "{first:?}");
    assert!((first.x1 - first.x0) as f32 >= advance(&letter) - 0.5);
    assert!((first.y1 - first.y0) as f32 > line_height * 2.0);
    // And the text after it, on the first line.
    assert_eq!(boxes.len(), 2, "{boxes:?}");
    assert!(boxes[1].x0 as f32 >= advance(&letter) - 0.5);
}

#[test]
fn home_on_the_first_line_goes_before_the_letter() {
    let run = shaped(LONG, &capped(DropCap::dropped()));
    let data = run.data();
    let inside = Pos::<RunChar>::from_usize(6);
    let (home, _) = data.line_edge(inside, Affinity::Downstream, LineEdge::Start);
    assert_eq!(home.get(), 0);
    let (end, _) = data.line_edge(inside, Affinity::Downstream, LineEdge::End);
    let line_end = data
        .line_start(Pos::<RunLine>::from_usize(1))
        .expect("a second line");
    assert_eq!(data.byte_of(end), line_end);
    // The letter stands on the first line.
    assert_eq!(
        data.line_of(Pos::<RunChar>::ZERO, Affinity::Downstream),
        Pos::<RunLine>::ZERO
    );
    // Home on the second line stays on it.
    let second = data.offset_of_byte(line_end + ambre_core::index::Len::<Byte>::of(3));
    let (home, _) = data.line_edge(second, Affinity::Downstream, LineEdge::Start);
    assert_eq!(data.byte_of(home), line_end);
}
