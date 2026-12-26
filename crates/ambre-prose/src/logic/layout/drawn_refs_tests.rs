use super::*;
use crate::logic::document::DocDefaults;
use crate::logic::layout::marked::ShownRef;
use crate::logic::layout::measure::{EffectiveStyle, shipped_measurer};
use crate::logic::layout::run::{Affinity, LineEdge, RunLine, ShapedRun};
use crate::message::ParagraphStyle;
use ambre_core::{Doc, Point, Px};

const WIDTH: Px<Doc> = Px::<Doc>::new(300.0);
const LONG: &str = "The results of the second quarter and what they mean for the team in the north";

fn style() -> EffectiveStyle {
    EffectiveStyle::from_parts(
        &DocDefaults::default(),
        &ParagraphStyle::default(),
        ambre_core::Weight::Regular,
    )
}

/// The mark of the reference at character `at` of `text`, `extra` bytes too
/// long, as a mark that grew over typed text is.
fn mark(text: &str, at: usize, shown: &str, extra: usize) -> MarkedSpan {
    let start = text.char_indices().nth(at).expect("a character").0;
    MarkedSpan {
        start: Pos::<Byte>::from_usize(start),
        end: Pos::<Byte>::from_usize(start + CARRIER.len_utf8() + extra),
        reference: Some(ShownRef::new(shown.into())),
        ..MarkedSpan::default()
    }
}

fn shaped(text: &str, marks: &[MarkedSpan], previous: Option<&ShapedRun>) -> ShapedRun {
    shipped_measurer()
        .measure_with_lines((text, marks), &style(), WIDTH, &[], previous)
        .2
}

fn at(offset: usize) -> Pos<RunChar> {
    Pos::<RunChar>::from_usize(offset)
}

/// `PROSE-UI-686`: the glyphs are those of the text shown, and the run still
/// holds the text of the document.
#[test]
fn a_reference_is_shaped_as_the_text_it_shows() {
    let text = "See \u{fffc}, please";
    let run = shaped(text, &[mark(text, 4, "Results", 0)], None);
    let data = run.data();
    assert_eq!(data.drawn_text(), "See Results, please");
    assert_eq!(data.text(), text);
    assert_eq!(data.len().to_usize(), text.chars().count());
    let plain = shaped("See Results, please", &[], None);
    for (inside, outside) in [(0, 0), (4, 4), (5, 11), (13, 19)] {
        assert_eq!(
            data.caret_box(at(inside)),
            plain.data().caret_box(at(outside)),
            "character {inside}"
        );
    }
}

/// `PROSE-UI-686`: a long reference wraps between its words, as text does.
#[test]
fn a_long_reference_wraps_as_text_does() {
    let text = "See \u{fffc}.";
    let run = shaped(text, &[mark(text, 4, LONG, 0)], None);
    let plain = shaped(&format!("See {LONG}."), &[], None);
    assert!(plain.data().line_count().to_usize() > 1);
    assert_eq!(run.data().line_count(), plain.data().line_count());
    assert!(run.data().full_width() <= WIDTH);
}

/// `PROSE-UI-084`: a press, a key and a double press see one character. No
/// place inside the text shown is a place of the document.
#[test]
fn no_caret_falls_inside_a_reference() {
    let text = "See \u{fffc}.";
    let run = shaped(text, &[mark(text, 4, LONG, 0)], None);
    let data = run.data();
    assert_eq!(data.grapheme_after(at(4)), Some(at(5)));
    assert_eq!(data.grapheme_before(at(5)), Some(at(4)));
    assert_eq!(data.word_before(at(5)), Some(at(4)));
    assert_eq!(data.word_after(at(4)), Some(at(5)));
    assert_eq!(data.word_around(at(4)), Span::new(at(4), at(5)));
    let boxes = data.range_boxes(Span::new(at(4), at(5)));
    assert_eq!(boxes.len(), data.line_count().to_usize());
    // The first line holds the start of the reference, the last its end.
    let press = |rect: &ambre_draw::BoundingBox, x: f64| {
        data.offset_at(Point::new(
            Px::<Doc>::new(x as f32),
            Px::<Doc>::new(((rect.y0 + rect.y1) / 2.0) as f32),
        ))
    };
    assert_eq!(press(&boxes[0], boxes[0].x0 + 2.0), at(4));
    let last = boxes.last().expect("a line");
    assert_eq!(press(last, last.x1 - 2.0), at(5));
}

/// `PROSE-UI-084`: End and Start stay on the line the caret is on, and a
/// step down always leaves the line it was on.
#[test]
fn a_caret_leaves_a_line_a_reference_wraps_on() {
    let text = "See \u{fffc}. And after";
    let run = shaped(text, &[mark(text, 4, LONG, 0)], None);
    let data = run.data();
    let (first, last) = (
        Pos::<RunLine>::ZERO,
        data.line_of(at(6), Affinity::Downstream),
    );
    assert!(last > first);
    let (end, side) = data.line_edge(at(1), Affinity::Downstream, LineEdge::End);
    assert_eq!((end, data.line_of(end, side)), (at(4), first));
    let (start, side) = data.line_edge(at(6), Affinity::Downstream, LineEdge::Start);
    assert_eq!((start, data.line_of(start, side)), (at(5), last));
    let (down, side) = data.at_line(last, Px::<Doc>::ZERO);
    assert_eq!((down, data.line_of(down, side)), (at(5), last));
    let (up, side) = data.at_line(first, WIDTH);
    assert_eq!((up, data.line_of(up, side)), (at(4), first));
}

/// `PROSE-UI-686`: text typed right after a reference is no part of it,
/// though the mark of the view grew over that text.
#[test]
fn text_typed_after_a_reference_is_text() {
    let text = "See \u{fffc}ab";
    let run = shaped(text, &[mark(text, 4, "Results", 2)], None);
    assert_eq!(run.data().drawn_text(), "See Resultsab");
    assert_eq!(run.data().marks_before(at(5)).reference, None);
    assert_eq!(run.data().grapheme_after(at(5)), Some(at(6)));
}

/// `PROSE-UI-686`: a paragraph with references shaped again after an edit
/// stands as one shaped whole. The edit is a key, or a reference that shows
/// another text.
#[test]
fn an_edit_around_a_reference_shapes_as_the_whole_would() {
    let body = "word ".repeat(80);
    let before = format!("{body}\u{fffc} {body}\u{fffc} {body}");
    let marks = |text: &str, first: &str| {
        let carriers: Vec<usize> = text
            .chars()
            .enumerate()
            .filter(|&(_, c)| c == CARRIER)
            .map(|(at, _)| at)
            .collect();
        vec![
            mark(text, carriers[0], first, 0),
            mark(text, carriers[1], "page 12", 0),
        ]
    };
    let previous = shaped(&before, &marks(&before, LONG), None);
    let typed = format!("{body}\u{fffc} more {body}\u{fffc} {body}");
    for (text, first) in [(typed.as_str(), LONG), (before.as_str(), "Short")] {
        let marks = marks(text, first);
        let again = shaped(text, &marks, Some(&previous));
        let whole = shaped(text, &marks, None);
        assert_eq!(again.data().height(), whole.data().height());
        for offset in 0..text.chars().count() {
            assert_eq!(
                again.data().caret_box(at(offset)),
                whole.data().caret_box(at(offset)),
                "character {offset}"
            );
        }
    }
}
