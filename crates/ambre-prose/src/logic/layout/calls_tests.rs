use super::*;
use crate::logic::document;
use crate::logic::layout::measure::shipped_measurer;
use crate::logic::layout::run::ShapedRun;
use crate::message::ParagraphStyle;
use ambre_draw::PositionedLayoutItem;

const WIDTH: Px<Doc> = Px::<Doc>::new(300.0);

fn style() -> EffectiveStyle {
    EffectiveStyle::from_parts(
        &document::DocDefaults::default(),
        &ParagraphStyle::default(),
        ambre_core::Weight::Regular,
    )
}

/// `text` shaped, each call numbered in the order of the text.
fn shaped(text: &str) -> ShapedRun {
    let calls = text
        .chars()
        .enumerate()
        .filter(|&(_, c)| c == CARRIER)
        .map(|(at, _)| Pos::<DocChar>::from_usize(at))
        .enumerate()
        .map(|(n, at)| (at, Ordinal::<FootnoteCall>::from_position(n)));
    let mut marks = Vec::new();
    number(&mut marks, text, calls);
    let (_, _, run) =
        shipped_measurer().measure_with_lines((text, &marks), &style(), WIDTH, &[], None);
    run
}

fn x_at(run: &ShapedRun, at: u32) -> f64 {
    run.data().caret_box(Pos::<RunChar>::new(at)).x0
}

/// `PROSE-UI-638`: the call is as wide as its number, which stands in that
/// room, over the baseline. The line is as tall as without a call.
#[test]
fn a_call_is_as_wide_as_its_number_and_leaves_the_line_as_tall() {
    let run = shaped("Body\u{fffc} text");
    let data = run.data();
    let number = data.call_numbers().next().expect("a number");
    assert_eq!(number.text, "1");
    let width = f64::from(number.layout.full_width());
    assert!(width > 1.0, "a number has a width");
    assert!((x_at(&run, 5) - x_at(&run, 4) - width).abs() < 0.01);
    assert!((f64::from(number.x.get()) - x_at(&run, 4)).abs() < 0.01);
    let (line, _) = data.line(Pos::<RunLine>::ZERO).expect("a line");
    let own = number
        .layout
        .lines()
        .next()
        .expect("a line")
        .metrics()
        .baseline;
    assert!(
        number.y.get() + own < line.metrics().baseline - 2.0,
        "the number stands over the baseline"
    );
    assert_eq!(data.height(), shaped("Body text").data().height());
}

/// `PROSE-UI-638`: the call itself draws no glyph with an ink, not even the
/// sign of a missing one.
#[test]
fn the_call_draws_no_glyph_of_its_own() {
    let run = shaped("a\u{fffc}b");
    let (line, _) = run.data().line(Pos::<RunLine>::ZERO).expect("a line");
    let space = shaped("a b");
    let (spaced, _) = space.data().line(Pos::<RunLine>::ZERO).expect("a line");
    let ids = |line: &parley::Line<'_, ParleyBrush>| {
        let mut ids = Vec::new();
        for item in line.items() {
            if let PositionedLayoutItem::GlyphRun(glyphs) = item {
                ids.extend(glyphs.positioned_glyphs().map(|glyph| glyph.id));
            }
        }
        ids
    };
    let blank = ids(&spaced)[1];
    let drawn = ids(&line);
    assert!(
        drawn.len() == 2 || (drawn.len() == 3 && drawn[1] == blank),
        "the call draws nothing: {drawn:?}"
    );
}

/// `PROSE-UI-640`: no line starts with a call. The number follows its word.
#[test]
fn a_call_stays_on_the_line_of_the_word_before_it() {
    for words in 1..40 {
        let text = format!("{}end\u{fffc} after", "word ".repeat(words));
        let run = shaped(&text);
        let data = run.data();
        let number = data.call_numbers().next().expect("a number");
        let end = Pos::<Byte>::from_usize(words * 5 + 2);
        assert_eq!(number.line, data.line_at_byte(end), "{words} words");
    }
}

/// `PROSE-UI-638`: each call has its own number, and one of two digits takes
/// more room than one of one digit.
#[test]
fn each_call_draws_its_own_number() {
    let run = shaped(&"a\u{fffc} ".repeat(10));
    let numbers: Vec<_> = run.data().call_numbers().collect();
    let texts: Vec<&str> = numbers.iter().map(|number| number.text).collect();
    assert_eq!(texts, ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"]);
    assert!(numbers[9].layout.full_width() > numbers[0].layout.full_width() * 1.5);
}

/// `PROSE-UI-638`: text typed right after a call keeps its letters: the mark
/// that grows over it numbers the call alone.
#[test]
fn text_typed_after_a_call_keeps_its_letters() {
    let run = shaped("a\u{fffc}");
    assert_eq!(
        run.data().marks_before(run.data().len().as_end()).call,
        None
    );
    let mut marks = run.data().marks().to_vec();
    for mark in &mut marks {
        mark.end += Len::<Byte>::of(2);
    }
    let (_, _, typed) = shipped_measurer().measure_with_lines(
        ("a\u{fffc}bc", &marks),
        &style(),
        WIDTH,
        &[],
        Some(&run),
    );
    let whole = shaped("a\u{fffc}bc");
    assert_eq!(typed.data().call_numbers().count(), 1);
    assert!((x_at(&typed, 4) - x_at(&whole, 4)).abs() < 0.01);
}
