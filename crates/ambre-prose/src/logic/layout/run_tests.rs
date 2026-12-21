use crate::logic::document;
use crate::logic::layout::measure::{EffectiveStyle, shipped_measurer};
use crate::logic::layout::run::RunChar;
use crate::message::ParagraphStyle;
use ambre_core::index::{Pos, Span};
use ambre_core::{Doc, Point, Px};

fn style() -> EffectiveStyle {
    EffectiveStyle::from_parts(
        &document::DocDefaults::default(),
        &ParagraphStyle::default(),
        ambre_core::Weight::Regular,
    )
}

/// A shaped run is document text, so its `Debug` prints counts and
/// never the text.
#[test]
fn a_shaped_run_prints_counts_and_never_its_text() {
    let mut measurer = shipped_measurer();
    let (_, run) = measurer.measure_run("confidential", &style(), Px::<Doc>::new(400.0));
    let printed = format!("{run:?} {:?}", run.data());
    assert!(!printed.contains("confidential"), "{printed}");
    assert!(printed.contains("chars: RunCount(12)"), "{printed}");
}

#[test]
fn a_point_resolves_to_the_offset_the_caret_box_puts_there() {
    let mut measurer = shipped_measurer();
    let (_, run) = measurer.measure_run("h\u{e9}llo world", &style(), Px::<Doc>::new(400.0));
    let run = run.data();
    for offset in (0..=run.len().get()).map(Pos::<RunChar>::new) {
        let caret = run.caret_box(offset);
        let back = run.offset_at(Point::new(
            Px::<Doc>::new(caret.x0 as f32 + 0.1),
            Px::<Doc>::new((caret.y0 + caret.y1) as f32 / 2.0),
        ));
        assert_eq!(back, offset, "offset {}", offset.get());
    }
}

/// `PROSE-FEAT-309`: the first line starts at its indent, and the lines
/// after it at the left edge. A caret in an empty paragraph sits where
/// its text will start.
#[test]
fn the_first_line_starts_at_its_indent() {
    let mut measurer = shipped_measurer();
    let mut indented = style();
    indented.indent_first = Px::<Doc>::new(40.0);
    let text = "one two three four five six seven eight nine ten eleven";
    let (plain_metrics, plain) = measurer.measure_run(text, &style(), Px::<Doc>::new(120.0));
    let (metrics, run) = measurer.measure_run(text, &indented, Px::<Doc>::new(120.0));
    let run = run.data();
    assert!(metrics.line_count >= plain_metrics.line_count);
    let lines = run.range_boxes(Span::<RunChar>::from_len(Pos::<RunChar>::ZERO, run.len()));
    assert!((lines[0].x0 - 40.0).abs() < 1e-3);
    assert!(lines[1..].iter().all(|line| line.x0.abs() < 1e-3));
    assert!((run.caret_box(Pos::<RunChar>::ZERO).x0 - 40.0).abs() < 1e-3);
    // A click inside the indent lands before the first character.
    assert_eq!(
        run.offset_at(Point::new(Px::<Doc>::new(5.0), Px::<Doc>::new(5.0))),
        Pos::<RunChar>::ZERO
    );
    // The plain run is untouched.
    assert!(plain.data().caret_box(Pos::<RunChar>::ZERO).x0.abs() < 1e-3);
    let (_, empty) = measurer.measure_run("", &indented, Px::<Doc>::new(120.0));
    assert!((empty.data().caret_box(Pos::<RunChar>::ZERO).x0 - 40.0).abs() < 1e-3);
    assert!(
        (empty
            .data()
            .caret_box_at(Pos::<RunChar>::ZERO, super::Affinity::Upstream)
            .x0
            - 40.0)
            .abs()
            < 1e-3
    );
}

/// `PROSE-FEAT-310`: a negative first-line indent starts the first line
/// that far left of the left indent, and every later line at the left
/// indent. The first line breaks over the room it gains.
#[test]
fn a_hanging_first_line_starts_left_of_the_others() {
    let mut measurer = shipped_measurer();
    let mut hanging = style();
    hanging.indent_first = Px::<Doc>::new(-30.0);
    let text = "one two three four five six seven eight nine ten eleven";
    let (_, run) = measurer.measure_run(text, &hanging, Px::<Doc>::new(120.0));
    let run = run.data();
    let lines = run.range_boxes(Span::<RunChar>::from_len(Pos::<RunChar>::ZERO, run.len()));
    assert!(lines.len() > 1, "the text takes several lines");
    assert!(
        (lines[0].x0 + 30.0).abs() < 1e-3,
        "the first line starts 30 px left: {}",
        lines[0].x0
    );
    assert!(lines[1..].iter().all(|line| line.x0.abs() < 1e-3));
    assert!(
        lines[0].x1 - lines[0].x0 > 120.0,
        "the first line breaks over 150 px: {}",
        lines[0].x1 - lines[0].x0
    );
    assert!((run.caret_box(Pos::<RunChar>::ZERO).x0 + 30.0).abs() < 1e-3);
}

/// `PROSE-FEAT-368`: EB Garamond stands in for Garamond with Garamond's
/// width. Each character is set out by the tracking of the face, so a line
/// is as long as the source drew it. The oracle is the face's own advance
/// table: "minimum minimum minimum" is 12.037 em wide in EB Garamond.
#[test]
fn garamond_is_set_to_the_width_of_the_source_face() {
    let mut measurer = shipped_measurer();
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ambre-app/fonts/EBGaramond-Regular.ttf"
    ))
    .expect("the face ships");
    measurer.register_faces(&ambre_draw::FontFace::new(ambre_core::Payload::<
        ambre_core::FontBytes,
    >::new(bytes)));
    let mut garamond = style();
    garamond.font_family = ambre_core::FontFamily::from_label("Garamond");
    garamond.font_size = Px::<Doc>::new(20.0);
    let text = "minimum minimum minimum";
    let (_, run) = measurer.measure_run(text, &garamond, Px::<Doc>::new(2000.0));
    let run = run.data();
    let line = run.range_boxes(Span::<RunChar>::from_len(Pos::<RunChar>::ZERO, run.len()))[0];
    let tracking = ambre_core::MetricFace::EbGaramond.tracking();
    assert!(tracking > 0.0, "the face is set out");
    let expected = (12.037 + 23.0 * f64::from(tracking)) * 20.0;
    let drawn = line.x1 - line.x0;
    assert!(
        (drawn - expected).abs() < 1.0,
        "drawn {drawn}, expected {expected}"
    );
}

#[test]
fn a_range_covers_one_box_per_line_it_crosses() {
    let mut measurer = shipped_measurer();
    let text = "one two three four five six seven eight nine ten eleven";
    let (metrics, run) = measurer.measure_run(text, &style(), Px::<Doc>::new(90.0));
    assert!(metrics.line_count.get() > 2);
    let whole = run.data().range_boxes(Span::<RunChar>::from_len(
        Pos::<RunChar>::ZERO,
        run.data().len(),
    ));
    assert_eq!(whole.len(), metrics.line_count.to_usize());
    assert!(
        run.data()
            .range_boxes(Span::<RunChar>::new(
                Pos::<RunChar>::new(3),
                Pos::<RunChar>::new(3)
            ))
            .is_empty()
    );
}

#[test]
fn a_shaped_layout_moves_to_another_thread_and_draws_there() {
    let (_, shaped) = crate::ui::tests::laid_out(3, 10);
    let lines = std::thread::spawn(move || {
        shaped
            .blocks
            .values()
            .map(|run| run.data().line_tops().len())
            .sum::<usize>()
    })
    .join()
    .expect("the drawing thread returns");
    assert!(lines >= 3);
}

/// `PROSE-FEAT-370`: an empty paragraph with a first-line indent stands one
/// line high, as it does without the indent. The indent is room before the
/// text, not a line of no height.
#[test]
fn an_empty_paragraph_with_a_first_line_indent_keeps_its_line() {
    let mut measurer = shipped_measurer();
    let plain = measurer.measure("", &style(), Px::<Doc>::new(600.0));
    let mut indented = style();
    indented.indent_first = Px::<Doc>::new(300.0);
    let with_indent = measurer.measure("", &indented, Px::<Doc>::new(600.0));
    assert!(plain.text_height > Px::<Doc>::ZERO);
    assert!(
        (with_indent.text_height - plain.text_height).abs() < Px::<Doc>::new(0.5),
        "the line stands {:?} high with the indent, {:?} without",
        with_indent.text_height,
        plain.text_height
    );
}
