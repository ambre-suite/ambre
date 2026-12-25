use super::*;
use crate::text_cache::{Look, TextCache};
use ambre_core::{Doc, View};

const WIDTH: f32 = 200.0;

fn font_cx() -> parley::FontContext {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ambre-app/fonts/NotoSans-Regular.ttf"
    );
    let face = std::fs::read(path).unwrap_or_default();
    crate::fonts::font_context_from_bytes([ambre_core::Payload::new(face)])
}

/// Where each line of `text` starts and ends its words, `aligns` set on its
/// paragraphs in order.
fn lines(text: &str, aligns: &[Option<TextAlign>], indent: u16) -> Vec<(f32, f32)> {
    let mut at = 0;
    let spans: Vec<SpanShape> = text
        .split_inclusive('\n')
        .zip(aligns)
        .map(|(line, align)| {
            let range = Span::<Byte>::from_usize_range(at..at + line.len());
            at += line.len();
            SpanShape {
                range,
                indent: Px::new(indent),
                align: *align,
                ..SpanShape::default()
            }
        })
        .collect();
    let mut cx = font_cx();
    let mut cache = TextCache::new();
    let look = Look::body(Px::<Doc>::new(16.0), Px::<Doc>::new(WIDTH));
    let layout = cache.get_or_build_look(&mut cx, text, look, &spans);
    layout
        .lines()
        .map(|line| {
            let runs: Vec<(f32, f32)> = line
                .items()
                .filter_map(|item| match item {
                    parley::PositionedLayoutItem::GlyphRun(run) => {
                        Some((run.offset(), run.offset() + run.advance()))
                    }
                    parley::PositionedLayoutItem::InlineBox(_) => None,
                })
                .collect();
            let start = runs.first().map_or(0.0, |run| run.0);
            let end = runs.last().map_or(0.0, |run| run.1);
            (start, end - line.metrics().trailing_whitespace)
        })
        .collect()
}

/// `CANVAS-113`: each paragraph of one layout takes its own alignment.
#[test]
fn each_paragraph_takes_its_own_alignment() {
    use TextAlign::{Center, Justify, Left, Right};
    let long = "some words that wrap on two lines";
    let text = format!("ab\nab\nab\n{long}\n{long}");
    let aligns = [Some(Left), Some(Center), Some(Right), Some(Justify), None];
    let set = lines(&text, &aligns, 0);
    assert_eq!(set.len(), 7, "{set:?}");
    let near = |a: f32, b: f32| (a - b).abs() < 0.5;
    assert!(near(set[0].0, 0.0));
    assert!(near(set[1].0 + set[1].1, WIDTH), "centred: {:?}", set[1]);
    assert!(near(set[2].1, WIDTH), "at the right: {:?}", set[2]);
    // A justified line reaches both edges, and the last one does not.
    assert!(near(set[3].0, 0.0) && near(set[3].1, WIDTH), "{:?}", set[3]);
    assert!(set[4].1 < WIDTH - 5.0, "{:?}", set[4]);
    // The same words with no alignment of their own stay unspread.
    assert!(
        near(set[5].0, 0.0) && set[5].1 < WIDTH - 1.0,
        "{:?}",
        set[5]
    );
}

/// `CANVAS-113`: the paragraphs around a justified one break where they do
/// alone.
#[test]
fn a_mix_of_alignments_breaks_each_line_where_it_broke_alone() {
    let long = "several words of many widths that wrap on more lines than two";
    let alone = lines(long, &[Some(TextAlign::Center)], 10);
    let text = format!("{long}\n{long}");
    let mixed = lines(
        &text,
        &[Some(TextAlign::Center), Some(TextAlign::Justify)],
        10,
    );
    for (a, b) in alone.iter().zip(&mixed) {
        assert!(
            (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5,
            "{a:?} {b:?}"
        );
    }
    assert_eq!(mixed.len(), 2 * alone.len());
}

/// `CANVAS-113`: an empty paragraph, the last one included, starts at its
/// indent, so a marker and a caret have a place to stand.
#[test]
fn an_empty_paragraph_starts_at_its_indent() {
    let text = "one\n\n";
    let mut cx = font_cx();
    let mut cache = TextCache::new();
    let look = Look::body(Px::<Doc>::new(16.0), Px::<Doc>::new(WIDTH));
    let held = |range| SpanShape {
        range: Span::<Byte>::from_usize_range(range),
        indent: Px::new(24),
        ..SpanShape::default()
    };
    let layout = cache.get_or_build_look(&mut cx, text, look, &[held(4..5), held(5..5)]);
    let start = |at| paragraph_start(layout, Pos::from_usize(at)).map(|p| p.x.get());
    assert_eq!(
        [start(0), start(4), start(5)],
        [Some(0.0), Some(24.0), Some(24.0)]
    );
    assert_eq!(start(2), None, "no paragraph starts there");
}

/// A span's indent starts each line of the paragraphs it holds that far
/// right, a wrapped line too, and narrows them by as much. The paragraph
/// after it starts at the edge again. Parley 0.10 breaks a CR LF twice, and
/// the empty paragraph between the two starts at the edge (`CANVAS-084`).
#[test]
fn an_indent_starts_each_line_of_its_paragraphs_past_it() {
    let mut cx = font_cx();
    let mut cache = TextCache::new();
    let long = "word ".repeat(20);
    let text = format!("top\r\n{long}\r\nend");
    let indent = SpanShape {
        range: Span::<Byte>::from_usize_range(5..5 + long.len() + 2),
        indent: Px::<crate::space::WholeParley>::new(12),
        ..SpanShape::default()
    };
    let layout = cache.get_or_build_spans(
        &mut cx,
        &text,
        Px::<View>::new(14.0),
        Px::<View>::new(200.0),
        &[indent],
    );
    let lines: Vec<(f32, f32)> = layout
        .lines()
        .map(|line| {
            let m = line.metrics();
            (
                m.inline_min_coord,
                m.inline_min_coord + m.advance - m.trailing_whitespace,
            )
        })
        .collect();
    // The held range ends past the second CR LF. The empty paragraph
    // inside that CR LF is held, and the one inside the first is not.
    let [(top, _), (gap, _), held @ .., (end, _)] = lines.as_slice() else {
        panic!("five paragraphs, got {lines:?}");
    };
    assert_eq!((*top, *end), (0.0, 0.0), "the paragraphs around it");
    assert_eq!(*gap, 0.0, "the empty paragraph inside the first CR LF");
    assert!(held.len() >= 2, "the paragraph wraps, got {held:?}");
    assert!(
        held.iter()
            .all(|(start, end)| *start == 12.0 && *end <= 200.0),
        "each of its lines starts past the indent, within the width: {held:?}"
    );
    let paragraphs: Vec<_> = paragraphs("a\r\nb\n\u{2029}")
        .map(Span::<Byte>::to_usize_range)
        .collect();
    assert_eq!(paragraphs, [0..1, 2..2, 3..4, 5..5, 8..8]);
}
