use super::*;
use ambre_core::index::{Pos, Span};
use ambre_core::{Byte, Doc, Px, Scale, View};
use ambre_draw::{Affine, Color, DrawSurface, FontContext, Point, PositionedLayoutItem};

fn doc_point(x: f32, y: f32) -> ambre_core::Point<Px<Doc>> {
    ambre_core::Point::new(
        ambre_core::Px::<ambre_core::Doc>::new(x),
        ambre_core::Px::<ambre_core::Doc>::new(y),
    )
}

fn style() -> TextEditorStyle {
    TextEditorStyle {
        weight: ambre_core::Bounded::<ambre_core::FontWeight>::REGULAR,
        italic: ambre_core::Slant::Upright,
        family: ambre_core::FontFamily::Sans,
        base_size: ambre_core::Px::<ambre_core::Doc>::new(16.0),
        color: Color::from_rgba8(0, 0, 0, 255),
        underline: ambre_core::Underline::Plain,
        strikethrough: ambre_core::Strikethrough::Plain,
        line_height: crate::LineHeight::Metrics,
    }
}

/// Drive the core in a native host test (system fonts, no browser). Char
/// motion + edits are deterministic here, which is what the Trame parity
/// corpus relies on (`ambre-trame/src/ui/grid` tests).
fn left() -> EditIntent {
    EditIntent::Left {
        select: Extend::Move,
        word: Stride::Char,
    }
}

#[test]
fn char_motion_then_insert_lands_at_caret() {
    let mut fcx = FontContext::default();
    let mut ed = TextEditor::new("hello world", style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE); // seeds caret at end
    ed.push(left());
    ed.push(left());
    ed.push(EditIntent::Insert("X".to_owned()));
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.text(), "hello worXld");
}

#[test]
fn backspace_and_delete_selection() {
    let mut fcx = FontContext::default();
    let mut ed = TextEditor::new("abc", style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    ed.push(EditIntent::Backspace);
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.text(), "ab");
    ed.push(EditIntent::SelectAll);
    ed.push(EditIntent::DeleteSelection);
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.text(), "");
}

/// An edit that leaves the buffer as it opened commits nothing. The close
/// path asks for a body and gets `None`, so no command is sent for a caret
/// that only moved (`toile-connectors`, `toile-text-editing`).
#[test]
fn an_unchanged_buffer_commits_nothing() {
    let mut fcx = FontContext::default();
    let mut ed = TextEditor::new("cost", style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    ed.push(left());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.committed_text(), None, "a caret move is not an edit");
    ed.push(EditIntent::Insert("!".to_owned()));
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.committed_text().as_deref(), Some("cos!t"));
}

#[test]
fn select_all_reports_whole_buffer() {
    let mut fcx = FontContext::default();
    let mut ed = TextEditor::new("hello world", style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    ed.push(EditIntent::SelectAll);
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.selected_text().as_deref(), Some("hello world"));
}

#[test]
fn newline_makes_multi_line_text() {
    let mut fcx = FontContext::default();
    let mut ed = TextEditor::new("a", style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    ed.push(EditIntent::Newline);
    ed.push(EditIntent::Insert("b".to_owned()));
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.text(), "a\nb");
}

/// The IME preedit hint: parley underlines the composing range, and `render`
/// relies on that to redraw the underline `draw_glyphs` drops. Assert the
/// composing run carries the underline decoration (and that `ComposeEnd`
/// clears it) so the render path has something to draw.
#[test]
fn ime_preedit_run_is_underlined() {
    let mut fcx = FontContext::default();
    let mut ed = TextEditor::new("", style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    ed.push(EditIntent::Compose("abc".to_owned()));
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);

    let underlined = ed
        .editor
        .try_layout()
        .expect("layout after flush")
        .lines()
        .flat_map(|l| l.items())
        .any(|item| match item {
            PositionedLayoutItem::GlyphRun(run) => run.style().underline.is_some(),
            _ => false,
        });
    assert!(underlined, "composing preedit run should be underlined");

    ed.push(EditIntent::ComposeEnd("abc".to_owned()));
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.text(), "abc");
    let still_underlined = ed
        .editor
        .try_layout()
        .expect("layout after flush")
        .lines()
        .flat_map(|l| l.items())
        .any(|item| match item {
            PositionedLayoutItem::GlyphRun(run) => run.style().underline.is_some(),
            _ => false,
        });
    assert!(
        !still_underlined,
        "committed text should not stay underlined"
    );
}

/// Recording moves nothing: the buffer reads the same until the flush
/// (`CANVAS-049`).
#[test]
fn recording_an_action_leaves_the_buffer_alone() {
    let mut fcx = FontContext::default();
    let mut ed = TextEditor::new("abc", style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    ed.push(EditIntent::Insert("X".to_owned()));
    ed.push(EditIntent::Backspace);
    ed.push(EditIntent::SelectAll);
    assert_eq!(ed.text(), "abc", "a recorded action applied itself early");
    assert_eq!(ed.selected_text(), None);
    assert_eq!(ed.committed_text(), None);
}

/// Every recorded action lands at paint time, in order: two inserts and a
/// motion between them all show in the buffer after one flush
/// (`CANVAS-047`).
#[test]
fn every_recorded_action_applies_at_the_flush() {
    let mut fcx = FontContext::default();
    let mut ed = TextEditor::new("ab", style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    ed.push(EditIntent::Insert("1".to_owned()));
    ed.push(left());
    ed.push(left());
    ed.push(EditIntent::Insert("2".to_owned()));
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.text(), "a2b1");
}

/// A replace swaps the exact bytes it names and leaves the caret after
/// its text. A range off a char boundary or past the end changes nothing,
/// and a selection reads no caret (`CANVAS-077`).
#[test]
fn a_replace_swaps_its_range_and_puts_the_caret_after_it() {
    let mut fcx = FontContext::default();
    let mut ed = TextEditor::new("hé @bo x", style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(
        ed.caret().map(Pos::<Byte>::to_usize),
        Some("hé @bo x".len())
    );
    let replace = |start, end, text: &str| EditIntent::Replace {
        start: Pos::<Byte>::new(start),
        end: Pos::<Byte>::new(end),
        text: text.to_owned(),
    };
    ed.push(replace(4, 7, "@Bob"));
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.text(), "hé @Bob x");
    assert_eq!(
        ed.caret().map(Pos::<Byte>::get),
        Some(8),
        "the caret follows the new text"
    );
    ed.push(replace(2, 3, "!"));
    ed.push(replace(0, 99, "!"));
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.text(), "hé @Bob x", "a broken range replaced text");
    ed.push(EditIntent::SelectAll);
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.caret(), None, "a selection is no caret");
}

/// A rewrite reads the buffer and its selection, and sets both. A
/// composition that holds keeps its text whole (`CANVAS-111`).
#[test]
fn a_rewrite_sets_the_text_and_the_selection() {
    let mut fcx = FontContext::default();
    let mut ed = TextEditor::new("h\u{e9} b", style());
    let mut flush = |ed: &mut TextEditor| {
        ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    };
    flush(&mut ed);
    // The caret is at the end: the text before it doubles, and is selected.
    ed.rewrite(|text, held| {
        let head = text.get(..held.start.to_usize())?;
        let len = head.len();
        Some((
            format!("{head}{text}"),
            Span::from_usize_range(len..len * 2),
        ))
    });
    flush(&mut ed);
    assert_eq!(ed.text(), "h\u{e9} bh\u{e9} b");
    assert_eq!(ed.selected_text().as_deref(), Some("h\u{e9} b"));
    assert_eq!(ed.selection().map(Span::to_usize_range), Some(5..10));
    ed.rewrite(|_, _| None);
    flush(&mut ed);
    assert_eq!(ed.selection().map(Span::to_usize_range), Some(5..10));
    ed.set_compose("x");
    ed.rewrite(|_, held| Some((String::new(), held)));
    ed.commit_compose("x");
    flush(&mut ed);
    assert_eq!(ed.text(), "h\u{e9} bx", "a composition was rewritten");
}

/// The flush drains the queue: nothing is left behind, and a second flush
/// with no new action changes nothing (`CANVAS-050`).
#[test]
fn a_flush_leaves_the_queue_empty() {
    let mut fcx = FontContext::default();
    let mut ed = TextEditor::new("ab", style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    ed.push(EditIntent::Insert("X".to_owned()));
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert!(ed.intents.is_empty(), "an action stayed in the queue");
    assert_eq!(ed.text(), "abX");
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.text(), "abX", "a second flush typed the key again");
}

/// Under a caller transform, the selection band and the caret are paths,
/// so the transform carries them. No `fill_rect` is recorded, which maps a
/// bounding box alone (`CANVAS-041`).
#[test]
fn the_caret_and_selection_are_drawn_as_paths() {
    use ambre_draw::testing::{DrawOp, RecordingSurface};
    let mut fcx = FontContext::default();
    let mut ed = TextEditor::new("abc", style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    ed.push(EditIntent::Left {
        select: Extend::Select,
        word: Stride::Char,
    });
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.selected_text().as_deref(), Some("c"));

    let selection = Color::from_rgba8(0, 0, 255, 255);
    let mut surface = RecordingSurface::new();
    surface.push_transform(Affine::rotate(0.5));
    ed.render(
        &mut surface,
        Point::new(10.0, 20.0),
        selection,
        Caret::Shown,
    );
    surface.pop_transform();

    let band = selection.with_alpha(0.30);
    let ink = style().color;
    let paths = |c: Color| {
        surface
            .count(|op| matches!(op, DrawOp::FillPath { color: Some(k) } if *k == c))
            .get()
    };
    assert!(paths(band) >= 1, "the selection band is not a path");
    assert!(paths(ink) >= 1, "the caret is not a path");
    assert_eq!(
        surface
            .count(|op| matches!(op, DrawOp::FillRect { .. }))
            .get(),
        0,
        "a fill_rect maps only its bounding box under a rotation"
    );
}

/// The faces the suite ships, which the spans pick among.
fn shipped() -> FontContext {
    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");
    let faces = [
        "NotoSans-Regular.ttf",
        "NotoSans-Bold.ttf",
        "NotoSans-Italic.ttf",
        "DejaVuSansMono.ttf",
    ];
    crate::fonts::font_context_from_bytes(
        faces
            .iter()
            .map(|file| std::fs::read(format!("{DIR}{file}")).expect("a shipped face"))
            .map(ambre_core::Payload::new),
    )
}

fn span(range: std::ops::Range<usize>) -> TextSpan {
    TextSpan {
        range: Span::<Byte>::from_usize_range(range),
        ..TextSpan::default()
    }
}

/// The caret of the editor, in its local frame.
fn caret_x(ed: &mut TextEditor) -> f64 {
    ed.caret_local().expect("a caret").x0
}

/// A bold span widens what it covers. The caret, a line move and a click
/// all read where the span draws the text, not the plain layout
/// (`CANVAS-078`).
#[test]
fn a_click_lands_on_the_char_a_span_draws_under_it() {
    let mut fcx = shipped();
    let mut ed = TextEditor::new(&"w".repeat(20), style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    let plain = caret_x(&mut ed);
    let bold = TextSpan {
        weight: Some(ambre_core::Bounded::<ambre_core::FontWeight>::BOLD),
        ..span(0..20)
    };
    ed.set_spans(&mut fcx, vec![bold]);
    let wide = caret_x(&mut ed);
    assert!(wide > plain * 1.05, "the caret ignores the span");
    for _ in 0..4 {
        ed.move_left();
    }
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.caret().map(Pos::<Byte>::get), Some(16));
    let sixteenth = ed.caret_local().expect("a caret");
    ed.move_end();
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.caret().map(Pos::<Byte>::get), Some(20));
    assert!(
        (caret_x(&mut ed) - wide).abs() < 0.5,
        "End read the plain line"
    );
    let y = (sixteenth.y0 + sixteenth.y1) / 2.0;
    ed.point_down(doc_point(sixteenth.x0 as f32, y as f32));
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(
        ed.caret().map(Pos::<Byte>::get),
        Some(16),
        "the click read the plain layout"
    );
    ed.set_spans(&mut fcx, Vec::new());
    assert!(
        (caret_x(&mut ed) - sixteenth.x0 * plain / wide).abs() < 1.0,
        "with no span, the plain layout serves again"
    );
}

/// A span's indent starts the lines of its paragraph past it, zoomed
/// with the text. The glyphs, a click and the caret all read them there
/// (`CANVAS-085`).
#[test]
fn an_indented_paragraph_draws_and_puts_its_caret_past_the_indent() {
    let mut fcx = shipped();
    let mut ed = TextEditor::new("top\nheld", style());
    ed.flush(
        &mut fcx,
        Px::<View>::new(1000.0),
        Scale::<Doc, View>::positive(2.0),
    );
    let flat = ed.caret_local().expect("a caret");
    let indent = TextSpan {
        indent: Px::<Doc>::new(12.0),
        ..span(4..8)
    };
    ed.set_spans(&mut fcx, vec![indent]);
    let end = ed.caret_local().expect("a caret");
    assert!(
        (end.x0 - flat.x0 - 24.0).abs() < 0.5,
        "the zoomed indent moves the caret"
    );
    let y = (end.y0 + end.y1) / 2.0;
    ed.point_down(doc_point(25.0, y as f32));
    ed.flush(
        &mut fcx,
        Px::<View>::new(1000.0),
        Scale::<Doc, View>::positive(2.0),
    );
    assert_eq!(
        ed.caret(),
        Some(Pos::<Byte>::new(4)),
        "a click past the indent lands at the start"
    );
    assert!(
        (caret_x(&mut ed) - 24.0).abs() < 0.5,
        "the caret stands past the indent"
    );
    let starts: Vec<f32> = ed
        .layout()
        .expect("a layout")
        .lines()
        .flat_map(|line| line.items())
        .filter_map(|item| match item {
            PositionedLayoutItem::GlyphRun(run) => Some(run.offset()),
            PositionedLayoutItem::InlineBox(_) => None,
        })
        .collect();
    let [top, held] = starts.as_slice() else {
        panic!("a run a line, got {starts:?}");
    };
    assert!(*top < 0.5 && (held - 24.0).abs() < 0.5, "got {starts:?}");
}

/// The layout handed out is the one the editor draws: the spans' own
/// while it holds spans, the plain one otherwise (`CANVAS-082`).
#[test]
fn the_layout_handed_out_is_the_one_drawn() {
    let mut fcx = shipped();
    let mut ed = TextEditor::new(&"w".repeat(20), style());
    assert!(ed.layout().is_none(), "no layout before the first flush");
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    let plain = ed.layout().expect("a layout").full_width();
    let bold = TextSpan {
        weight: Some(ambre_core::Bounded::<ambre_core::FontWeight>::BOLD),
        ..span(0..20)
    };
    ed.set_spans(&mut fcx, vec![bold]);
    let wide = ed.layout().expect("a layout").full_width();
    assert!(wide > plain * 1.05, "the plain layout over spans");
    ed.set_spans(&mut fcx, Vec::new());
    let back = ed.layout().expect("a layout").full_width();
    assert!((back - plain).abs() < 0.5, "the spans' layout with no span");
}

/// A typed emoji closed by a presentation selector draws from the emoji
/// face, with no span (`CANVAS-090`). The parley editor lays a text out
/// in its one family, so the editor lays such a text out apart.
#[test]
fn a_typed_selected_emoji_draws_from_the_emoji_face() {
    const EMOJI: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ambre-app/fonts/NotoColorEmoji.ttf"
    );
    let face = std::fs::read(EMOJI).expect("the workspace ships the face");
    let emoji_len = face.len();
    let mut fcx = shipped();
    ambre_draw::register_face(
        &mut fcx,
        &ambre_draw::FontFace::new(ambre_core::Payload::new(face)),
    );
    let mut ed = TextEditor::new("ok ", style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    let faces = |ed: &TextEditor| -> Vec<(u32, usize)> {
        let mut out = Vec::new();
        for line in ed.layout().expect("a layout").lines() {
            for item in line.items() {
                if let PositionedLayoutItem::GlyphRun(run) = item {
                    let face = run.run().font().data.as_ref().len();
                    out.extend(run.glyphs().map(|g| (g.id, face)));
                }
            }
        }
        out
    };
    assert!(faces(&ed).iter().all(|(_, face)| *face != emoji_len));
    ed.insert("\u{2764}\u{FE0F}");
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    let glyphs = faces(&ed);
    let from_emoji = glyphs.iter().filter(|(_, face)| *face == emoji_len).count();
    assert_eq!(from_emoji, 1, "{glyphs:?}");
    assert!(
        glyphs.iter().all(|(id, _)| *id != 0),
        "drew tofu: {glyphs:?}"
    );
    // The caret sits after the sequence, on the layout drawn.
    assert_eq!(ed.caret().map(Pos::<Byte>::get), Some(9));
}

/// The caret's line is the one drawn: a wrapped line, not the text
/// between two breaks. At a wrap, End reads the line it ended, and no
/// caret reads no line (`CANVAS-083`).
#[test]
fn the_caret_line_is_the_line_drawn() {
    let mut fcx = shipped();
    let mut ed = TextEditor::new("wwww", style());
    assert_eq!(ed.caret_line(), None, "no line before the first flush");
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    let word = ed.layout().expect("a layout").full_width();
    ed.set_text("wwww wwww wwww");
    // Room for one word and its space, never two.
    ed.flush(
        &mut fcx,
        Px::<View>::new(word * 1.5),
        Scale::<Doc, View>::ONE,
    );
    assert_eq!(ed.layout().expect("a layout").len(), 3, "three lines drawn");
    assert_eq!(ed.caret().map(Pos::<Byte>::get), Some(14));
    assert_eq!(
        ed.caret_line().map(Span::<Byte>::to_usize_range),
        Some(10..14),
        "the last line drawn"
    );
    ed.move_up();
    ed.flush(
        &mut fcx,
        Px::<View>::new(word * 1.5),
        Scale::<Doc, View>::ONE,
    );
    assert_eq!(
        ed.caret_line().map(Span::<Byte>::to_usize_range),
        Some(5..10),
        "the middle line"
    );
    ed.move_end();
    ed.flush(
        &mut fcx,
        Px::<View>::new(word * 1.5),
        Scale::<Doc, View>::ONE,
    );
    assert_eq!(
        ed.caret_line().map(Span::<Byte>::to_usize_range),
        Some(5..10),
        "End stays on its line"
    );
    ed.push(EditIntent::SelectAll);
    ed.flush(
        &mut fcx,
        Px::<View>::new(word * 1.5),
        Scale::<Doc, View>::ONE,
    );
    assert_eq!(ed.caret_line(), None, "a selection reads no line");
}

/// Over the spans, a run of line moves keeps its column through a short
/// line, in one flush or across several. A move of another kind aims at
/// a new column (`CANVAS-080`).
#[test]
fn a_line_move_over_spans_keeps_its_column() {
    let mut fcx = shipped();
    let ten = "w".repeat(10);
    let mut ed = TextEditor::new(&format!("{ten}\nw\n{ten}"), style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    ed.set_spans(&mut fcx, vec![span(0..23)]);
    assert_eq!(ed.caret().map(Pos::<Byte>::get), Some(23));
    ed.move_up();
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(
        ed.caret().map(Pos::<Byte>::get),
        Some(12),
        "the short line holds the caret"
    );
    ed.move_up();
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(
        ed.caret().map(Pos::<Byte>::get),
        Some(10),
        "the column survived the short line"
    );
    ed.move_down();
    ed.move_down();
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(
        ed.caret().map(Pos::<Byte>::get),
        Some(23),
        "two moves in one flush keep it too"
    );
    // A move of another kind aims at its own column.
    for _ in 0..9 {
        ed.move_left();
    }
    ed.move_up();
    ed.move_up();
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.caret().map(Pos::<Byte>::get), Some(1));
}

/// Each span draws its range in its own look. That is a face of its
/// weight, its slant or its family, an ink, an underline, a strikethrough
/// and a tint (`CANVAS-079`).
#[test]
fn a_span_draws_its_range_in_its_own_look() {
    use ambre_draw::testing::{DrawOp, RecordingSurface};
    let mut fcx = shipped();
    let faces = |spans: Vec<TextSpan>, fcx: &mut FontContext| {
        let mut ed = TextEditor::new("ab cd", style());
        ed.flush(fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
        ed.set_spans(fcx, spans);
        let layout = &ed.styled.as_ref().expect("a layout of the spans").layout;
        let mut ids: Vec<u64> = Vec::new();
        for line in layout.lines() {
            for item in line.items() {
                if let PositionedLayoutItem::GlyphRun(run) = item {
                    ids.push(run.run().font().data.id());
                }
            }
        }
        ids.dedup();
        ids.len()
    };
    let bold = TextSpan {
        weight: Some(ambre_core::Bounded::<ambre_core::FontWeight>::BOLD),
        ..span(0..2)
    };
    let italic = TextSpan {
        italic: ambre_core::Slant::Italic,
        ..span(0..2)
    };
    let code = TextSpan {
        family: Some(ambre_core::FontFamily::Mono),
        ..span(0..2)
    };
    for (look, spans) in [("weight", bold), ("slant", italic), ("family", code)] {
        assert_eq!(faces(vec![spans], &mut fcx), 2, "the {look} takes no face");
    }

    let (ink, tint) = (
        Color::from_rgba8(200, 0, 0, 255),
        Color::from_rgba8(0, 200, 0, 255),
    );
    let link = TextSpan {
        color: Some(ink),
        underline: ambre_core::Underline::Underlined,
        strikethrough: ambre_core::Strikethrough::Struck,
        background: Some(tint),
        ..span(3..5)
    };
    let mut ed = TextEditor::new("ab cd", style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    ed.set_spans(&mut fcx, vec![link]);
    let mut surface = RecordingSurface::new();
    ed.render(
        &mut surface,
        Point::new(0.0, 0.0),
        Color::from_rgba8(0, 0, 255, 255),
        Caret::Hidden,
    );
    let glyphs = |c: Color| {
        surface
            .count(|op| matches!(op, DrawOp::Glyphs { color: Some(k), .. } if *k == c))
            .get()
    };
    let paths = |c: Color| {
        surface
            .count(|op| matches!(op, DrawOp::FillPath { color: Some(k) } if *k == c))
            .get()
    };
    assert_eq!(glyphs(ink), 1, "the span's ink");
    assert_eq!(glyphs(style().color), 1, "the rest keeps the pinned ink");
    assert_eq!(
        paths(ink),
        2,
        "the underline and the strike, in the span's ink"
    );
    assert_eq!(paths(tint), 1, "the tint behind the span");
}

/// The spans are the host's: an edit moves none, and a range the edit
/// left past the buffer draws nothing (`CANVAS-042`).
#[test]
fn an_edit_moves_no_span() {
    let mut fcx = shipped();
    let mut ed = TextEditor::new("abcd", style());
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    let pinned = vec![TextSpan {
        weight: Some(ambre_core::Bounded::<ambre_core::FontWeight>::BOLD),
        ..span(2..4)
    }];
    ed.set_spans(&mut fcx, pinned.clone());
    ed.push(EditIntent::Backspace);
    ed.push(EditIntent::Backspace);
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.text(), "ab");
    assert_eq!(ed.spans(), pinned, "the core moved a span");
    let mut surface = ambre_draw::testing::RecordingSurface::new();
    ed.render(
        &mut surface,
        Point::new(0.0, 0.0),
        style().color,
        Caret::Shown,
    );
    assert_eq!(ed.caret().map(Pos::<Byte>::get), Some(2));
}

/// `CANVAS-118`: a word goes as far as the caret moves by word. A line break
/// stops it, and goes when the caret touches it. A selection goes whole.
#[test]
fn a_word_erased_ends_where_a_move_by_word_does() {
    use ambre_core::StepDirection::{Backward, Forward};
    let erased = |text: &str, at: usize, direction| {
        let mut fcx = FontContext::default();
        let mut ed = TextEditor::new(text, style());
        let caret = Pos::<Byte>::from_usize(at);
        ed.push(EditIntent::Replace {
            start: caret,
            end: caret,
            text: String::new(),
        });
        ed.push(EditIntent::EraseWord(direction));
        ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
        (ed.text(), ed.caret().map(Pos::to_usize))
    };
    for (text, at, direction, left, caret) in [
        ("one two", 7, Backward, "one ", 4),
        ("one two ", 8, Backward, "one ", 4),
        ("one two", 6, Backward, "one o", 4),
        ("one two", 0, Forward, " two", 0),
        ("one two", 3, Forward, "one", 3),
        ("one two", 4, Forward, "one ", 4),
        ("one\ntwo", 4, Backward, "onetwo", 3),
        ("one\ntwo", 3, Forward, "onetwo", 3),
        ("one\n two", 5, Backward, "one\ntwo", 4),
        ("one\ntwo", 1, Forward, "o\ntwo", 1),
        ("one", 0, Backward, "one", 0),
        ("one", 3, Forward, "one", 3),
        // A word written from right to left, its first letter on the right.
        (
            "\u{5d0}\u{5d1} \u{5d2}\u{5d3}",
            9,
            Backward,
            "\u{5d0}\u{5d1} ",
            5,
        ),
    ] {
        let found = erased(text, at, direction);
        assert_eq!(found, (left.to_owned(), Some(caret)), "{text:?} at {at}");
    }
    let mut fcx = FontContext::default();
    let mut ed = TextEditor::new("one two three", style());
    ed.push(EditIntent::SelectAll);
    ed.push(EditIntent::EraseWord(Backward));
    ed.flush(&mut fcx, Px::<View>::new(1000.0), Scale::<Doc, View>::ONE);
    assert_eq!(ed.text(), "");
}

/// `CANVAS-121`: the line erased is the one drawn, with spans of their own size
/// or not. At its start, the letter before goes. A selection goes whole.
#[test]
fn a_line_erased_starts_where_the_drawn_line_does() {
    for spans in [
        Vec::new(),
        vec![TextSpan {
            size: Some(Px::<Doc>::new(30.0)),
            ..span(0..4)
        }],
    ] {
        let mut fcx = shipped();
        let mut ed = TextEditor::new("one two three four", style());
        ed.set_spans(&mut fcx, spans);
        let mut flush = |ed: &mut TextEditor| {
            ed.flush(&mut fcx, Px::<View>::new(90.0), Scale::<Doc, View>::ONE);
        };
        flush(&mut ed);
        let line = ed.caret_line().expect("a line");
        let start = line.start.to_usize();
        assert!(start > 0, "the text wraps");
        let kept = ed.text().get(..start).expect("a boundary").to_owned();
        ed.push(EditIntent::EraseLine);
        flush(&mut ed);
        assert_eq!(ed.text(), kept);
        assert_eq!(ed.caret().map(Pos::to_usize), Some(start));

        ed.push(EditIntent::SelectAll);
        ed.push(EditIntent::EraseLine);
        flush(&mut ed);
        assert_eq!(ed.text(), "");
        ed.push(EditIntent::Insert("a\n".to_owned()));
        ed.push(EditIntent::EraseLine);
        flush(&mut ed);
        assert_eq!(ed.text(), "a", "at the start of a line, the break goes");
    }
}

/// A formula holds no space. A host that asks for it gets a word broken at the
/// wrap width, with colours pinned or not. Another host keeps the word whole.
#[test]
fn a_word_past_the_width_breaks_when_the_host_asks() {
    for spans in [Vec::new(), vec![span(0..4)]] {
        for (word_break, breaks) in [
            (ambre_core::WordBreak::Whole, false),
            (ambre_core::WordBreak::Anywhere, true),
        ] {
            let mut fcx = shipped();
            let mut ed = TextEditor::new("abcdefghijklmnopqrstuvwxyz", style());
            ed.set_word_break(word_break);
            ed.flush(&mut fcx, Px::<View>::new(60.0), Scale::<Doc, View>::ONE);
            ed.set_spans(&mut fcx, spans.clone());
            let lines = ed.layout().map_or(0, |layout| layout.len());
            assert_eq!(lines > 1, breaks, "{word_break:?}: {lines} lines");
        }
    }
}
