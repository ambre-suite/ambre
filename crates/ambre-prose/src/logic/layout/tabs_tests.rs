use super::*;
use crate::logic::document;
use crate::logic::layout::measure::{EffectiveStyle, shape_paragraph};
use crate::message::ParagraphStyle;
use ambre_core::Weight;
use parley::{FontContext, LayoutContext};

fn contexts() -> (FontContext, LayoutContext<ParleyBrush>) {
    let mut font_cx = FontContext::new();
    for bytes in crate::logic::layout::fonts::shipped_faces() {
        crate::logic::layout::fonts::register_faces(&mut font_cx, &bytes);
    }
    (font_cx, LayoutContext::new())
}

fn style(paragraph: &ParagraphStyle) -> EffectiveStyle {
    EffectiveStyle::from_parts(
        &document::DocDefaults::default(),
        paragraph,
        Weight::Regular,
    )
}

/// Where the character at `byte` starts on its line, from the left indent.
fn x_of(layout: &Layout<ParleyBrush>, byte: usize) -> f32 {
    let cluster = parley::Cluster::from_byte_index(layout, byte).expect("a cluster");
    cluster.visual_offset().expect("an offset")
}

/// The stop `n` intervals from the left indent, in the pixels of the page.
fn stop(n: f32) -> f32 {
    DEFAULT_TAB_INTERVAL.to_doc_px().get() * n
}

fn assert_near(got: f32, want: f32) {
    assert!((got - want).abs() < 0.05, "{got} is not {want}");
}

/// `PROSE-FEAT-340`: each tab ends on the first default stop past where it
/// starts, one interval after the other.
#[test]
fn a_tab_ends_on_the_next_default_stop() {
    let (mut font_cx, mut layout_cx) = contexts();
    let text = "ab\tc\td";
    let layout = shape_paragraph(
        &mut font_cx,
        &mut layout_cx,
        (text, &[]),
        &style(&ParagraphStyle::default()),
        Px::<Doc>::new(600.0),
    );
    assert_near(x_of(&layout, 3), stop(1.0));
    assert_near(x_of(&layout, 5), stop(2.0));
}

/// `PROSE-FEAT-340`: a tab that starts past a stop runs to the next one,
/// and a tab that starts on a stop runs a whole interval.
#[test]
fn a_tab_past_or_on_a_stop_runs_to_the_next_one() {
    let (mut font_cx, mut layout_cx) = contexts();
    let text = "MMMMMMMM\tz\t\tw";
    let layout = shape_paragraph(
        &mut font_cx,
        &mut layout_cx,
        (text, &[]),
        &style(&ParagraphStyle::default()),
        Px::<Doc>::new(900.0),
    );
    let after = x_of(&layout, 9);
    assert!(after > x_of(&layout, 8));
    let n = (after / stop(1.0)).round();
    assert_near(after, stop(n));
    // The tab after `z` reaches the next stop, and the one after it, which
    // starts on that stop, a whole interval more.
    assert_near(x_of(&layout, 12), stop(n + 2.0));
}

/// `PROSE-FEAT-340`: the stops count from the left indent, so the
/// first-line indent moves where the first tab starts and never where it
/// ends.
#[test]
fn the_stops_count_from_the_left_indent() {
    let (mut font_cx, mut layout_cx) = contexts();
    let paragraph = ParagraphStyle {
        indent_left: Some(PrintLength::<Pt>::new(50.0)),
        indent_first: Some(PrintLength::<Pt>::new(10.0)),
        ..ParagraphStyle::default()
    };
    let layout = shape_paragraph(
        &mut font_cx,
        &mut layout_cx,
        ("\tx", &[]),
        &style(&paragraph),
        Px::<Doc>::new(600.0),
    );
    assert_near(x_of(&layout, 1), stop(1.0));
}

/// `PROSE-FEAT-340`: a tab that takes a line past the width breaks it, and
/// the tab on the next line counts from that line's start.
#[test]
fn a_tab_on_a_broken_line_counts_from_that_line() {
    let (mut font_cx, mut layout_cx) = contexts();
    let text = "aaaa bbbb cccc dddd eeee\tx";
    let layout = shape_paragraph(
        &mut font_cx,
        &mut layout_cx,
        (text, &[]),
        &style(&ParagraphStyle::default()),
        Px::<Doc>::new(100.0),
    );
    assert!(layout.len() > 1);
    assert_near(x_of(&layout, text.len() - 1), stop(1.0));
}

use crate::logic::layout::run::ShapedRun;
use crate::message::{TabAlignment, TabLeader, TabStop};

fn stopped(paragraph: &ParagraphStyle, stops: &[(f32, TabAlignment, TabLeader)]) -> EffectiveStyle {
    let mut style = style(paragraph);
    style.tab_stops = stops
        .iter()
        .map(|&(points, alignment, leader)| TabStop {
            position: PrintLength::<Pt>::new(points),
            alignment,
            leader,
        })
        .collect();
    style
}

/// A stop of `points`, in the pixels of the page.
fn at(points: f32) -> f32 {
    PrintLength::<Pt>::new(points).to_doc_px().get()
}

/// Where the character at `byte` ends on its line.
fn end_of(layout: &Layout<ParleyBrush>, byte: usize) -> f32 {
    let cluster = parley::Cluster::from_byte_index(layout, byte).expect("a cluster");
    cluster.visual_offset().expect("an offset") + cluster.advance()
}

fn shaped(text: &str, style: &EffectiveStyle) -> Layout<ParleyBrush> {
    let (mut font_cx, mut layout_cx) = contexts();
    shape_paragraph(
        &mut font_cx,
        &mut layout_cx,
        (text, &[]),
        style,
        Px::<Doc>::new(700.0),
    )
}

/// `PROSE-FEAT-343`: a tab ends on the first stop of its paragraph past its
/// start, and the default stops follow the last one.
#[test]
fn a_tab_ends_on_the_paragraph_stop_then_the_defaults() {
    let style = stopped(
        &ParagraphStyle::default(),
        &[(100.0, TabAlignment::Left, TabLeader::None)],
    );
    let layout = shaped("a\tb\tc", &style);
    assert_near(x_of(&layout, 2), at(100.0));
    let after = x_of(&layout, 4);
    assert_near(after, stop((after / stop(1.0)).round()));
    assert!(after > at(100.0));
}

/// `PROSE-FEAT-348`: a stop sits at its distance from the left edge of the
/// column, whatever the left indent.
#[test]
fn a_stop_counts_from_the_column_whatever_the_indent() {
    let paragraph = ParagraphStyle {
        indent_left: Some(PrintLength::<Pt>::new(40.0)),
        ..ParagraphStyle::default()
    };
    let style = stopped(&paragraph, &[(100.0, TabAlignment::Left, TabLeader::None)]);
    let layout = shaped("\tx", &style);
    // The layout counts from the left indent, 40 points in.
    assert_near(x_of(&layout, 1), at(60.0));
}

/// `PROSE-FEAT-344`: a centred stop centres the text after the tab on it.
#[test]
fn a_centred_stop_centres_the_text_after_the_tab() {
    let style = stopped(
        &ParagraphStyle::default(),
        &[(200.0, TabAlignment::Center, TabLeader::None)],
    );
    let layout = shaped("\tcentre", &style);
    let (start, end) = (x_of(&layout, 1), end_of(&layout, 6));
    assert_near((start + end) / 2.0, at(200.0));
}

/// `PROSE-FEAT-345`: a right stop ends the text after the tab on it, up to
/// the next tab.
#[test]
fn a_right_stop_ends_the_text_after_the_tab() {
    let style = stopped(
        &ParagraphStyle::default(),
        &[(300.0, TabAlignment::Right, TabLeader::None)],
    );
    let layout = shaped("Chapter\t12\tx", &style);
    assert_near(end_of(&layout, 9), at(300.0));
}

/// `PROSE-FEAT-346`: a decimal stop puts the first separator of the text
/// after the tab on it, and a text with none ends on it.
#[test]
fn a_decimal_stop_puts_the_separator_on_it() {
    let style = stopped(
        &ParagraphStyle::default(),
        &[(250.0, TabAlignment::Decimal, TabLeader::None)],
    );
    let layout = shaped("\t1234.5", &style);
    assert_near(x_of(&layout, 5), at(250.0));
    let bare = shaped("\t42", &style);
    assert_near(end_of(&bare, 2), at(250.0));
}

/// `PROSE-FEAT-347`: a tab whose stop carries a leader draws it over the
/// whole of its advance, and a tab with none draws nothing.
#[test]
fn a_leader_runs_over_the_tab_that_reaches_its_stop() {
    let style = stopped(
        &ParagraphStyle::default(),
        &[
            (100.0, TabAlignment::Left, TabLeader::None),
            (400.0, TabAlignment::Right, TabLeader::Dotted),
        ],
    );
    let text = "a\tTitle\t7";
    let layout = shaped(text, &style);
    let run = ShapedRun::styled(text, layout.clone(), &style);
    let marks = run.data().tab_leaders();
    assert_eq!(marks.len(), 1);
    let mark = marks.first().expect("one leader");
    assert_eq!(mark.leader, TabLeader::Dotted);
    assert_near(mark.from.get(), end_of(&layout, 6));
    assert_near(mark.to.get(), x_of(&layout, 8));
}

/// `PROSE-FEAT-357`: a justified line stretches its spaces and never its
/// tab, so the text after the tab stays on its stop.
#[test]
fn a_justified_line_leaves_its_tab_on_the_stop() {
    let (mut font_cx, mut layout_cx) = contexts();
    let paragraph = ParagraphStyle {
        align: Some(crate::message::Align::Justify),
        ..ParagraphStyle::default()
    };
    let text = "ab\tcd one two three four five six seven eight nine ten eleven twelve";
    let layout = shape_paragraph(
        &mut font_cx,
        &mut layout_cx,
        (text, &[]),
        &style(&paragraph),
        Px::<Doc>::new(300.0),
    );
    assert!(
        layout.len() > 1,
        "the paragraph wraps, so its first line is justified"
    );
    assert_near(x_of(&layout, 3), stop(1.0));
}

/// `PROSE-FEAT-357`: a tab whose stop lies past the column breaks the
/// line, and the text after it starts the next line.
#[test]
fn a_tab_past_the_right_indent_wraps() {
    let (mut font_cx, mut layout_cx) = contexts();
    let text = "abcdefghijklmnopqrstuv\tw";
    let width = stop(1.5);
    let layout = shape_paragraph(
        &mut font_cx,
        &mut layout_cx,
        (text, &[]),
        &style(&ParagraphStyle::default()),
        Px::<Doc>::new(width),
    );
    let tab_end = x_of(&layout, 23);
    assert!(
        layout.len() > 1 || tab_end <= width,
        "the text after the tab stays inside the column, at {tab_end}"
    );
}
