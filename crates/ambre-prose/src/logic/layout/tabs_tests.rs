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
