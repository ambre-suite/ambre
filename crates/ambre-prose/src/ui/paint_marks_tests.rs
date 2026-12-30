use ambre_client_core::FormattingMarks;
use ambre_core::index::Pos;
use ambre_core::{Count, Px, View};
use ambre_draw::testing::{DrawOp, Ops, RecordingSurface};
use ambre_draw::{BoundingBox, Color, Rect};

use super::{MarkKind, marks_of, paint_mark};
use crate::logic::ProseState;
use crate::logic::layout::run::RunChar;
use crate::logic::outcome::tree_id;
use crate::message::{BlockId, BlockInit, CursorPosition, DocChar};
use crate::ui::paint::PagePalette;
use crate::ui::state::ProseUiState;
use crate::ui::tests::append;

/// The ink of the marks in these tests: the muted ink of the light theme.
const MUTED: Color = Color::from_rgba8(111, 103, 92, 255);

fn palette() -> PagePalette {
    PagePalette {
        sheet: Color::from_rgba8(255, 255, 255, 255),
        rule: Color::from_rgba8(160, 160, 160, 255),
        sheet_border: Color::from_rgba8(200, 200, 200, 255),
        text: Color::from_rgba8(20, 20, 20, 255),
        accent: Color::from_rgba8(0, 90, 200, 255),
        warning: Color::from_rgba8(230, 160, 0, 255),
        success: Color::from_rgba8(0, 160, 60, 255),
        error: Color::from_rgba8(200, 30, 30, 255),
        muted: MUTED,
    }
}

/// A document of `blocks`, laid out, its view at 1200 by 900 pixels.
fn document(blocks: &[(BlockInit, &str)]) -> (ProseState, Vec<BlockId>, ProseUiState) {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let ids = blocks
        .iter()
        .map(|(init, text)| append(&mut state, init.clone(), text))
        .collect();
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(state.shaped_layout());
    (state, ids, ui)
}

/// Shape what the view shapes each frame, as the host does before a paint.
fn shape(ui: &mut ProseUiState) {
    let mut font_cx = parley::FontContext::new();
    for bytes in crate::logic::layout::fonts::shipped_faces() {
        crate::logic::layout::fonts::register_faces(&mut font_cx, &bytes);
    }
    let mut layout_cx = parley::LayoutContext::new();
    ui.shape_draft(&mut font_cx, &mut layout_cx);
}

fn paint(ui: &mut ProseUiState) -> RecordingSurface {
    shape(ui);
    let mut surface = RecordingSurface::new();
    ui.paint(&mut surface, &palette());
    surface
}

/// Whether an op is drawn in the ink of the marks.
fn inked(op: &DrawOp) -> bool {
    match op {
        DrawOp::FillRect { color, .. }
        | DrawOp::StrokeRect { color, .. }
        | DrawOp::StrokeLine { color, .. } => *color == MUTED,
        DrawOp::Glyphs { color, .. } => *color == Some(MUTED),
        _ => false,
    }
}

/// The marks of the run laid out for `block`.
fn kinds_of(ui: &ProseUiState, block: BlockId) -> Vec<(MarkKind, BoundingBox)> {
    let run = ui
        .shaped
        .blocks
        .get(&tree_id(block))
        .expect("the block is laid out");
    marks_of(run.data())
        .into_iter()
        .map(|mark| (mark.kind, mark.rect))
        .collect()
}

/// `PROSE-UI-430` to `PROSE-UI-433`: each hidden character takes its mark
/// on the box the layout gave it. The paragraph end comes last, after the
/// last character.
#[test]
fn each_hidden_character_takes_its_mark_where_the_layout_put_it() {
    let text = "one two\u{a0}three\tfour\nfive";
    let (_, ids, ui) = document(&[(BlockInit::Paragraph, text)]);
    let block = ids[0];
    let marks = kinds_of(&ui, block);
    let kinds: Vec<MarkKind> = marks.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(
        kinds,
        [
            MarkKind::Space,
            MarkKind::NoBreakSpace,
            MarkKind::Tab,
            MarkKind::LineBreak,
            MarkKind::ParagraphEnd,
        ]
    );
    let run = ui.shaped.blocks.get(&tree_id(block)).expect("a run");
    let data = run.data();
    let caret = |at: usize| data.caret_box(Pos::<RunChar>::from_usize(at));
    let near = |a: f64, b: f64| (a - b).abs() < 0.5;
    // The space and the no-break space each fill the box of their
    // character, between the two words around it.
    for (index, at) in [(0, 3), (1, 7)] {
        let rect = marks[index].1;
        assert!(
            near(rect.x0, caret(at).x0),
            "{rect:?} starts at its character"
        );
        assert!(near(rect.x1, caret(at + 1).x0), "{rect:?} ends at the next");
    }
    // The tab spans the advance the tab took, past the width of a space.
    let tab = marks[2].1;
    assert!(near(tab.x0, caret(13).x0) && near(tab.x1, caret(14).x0));
    assert!(tab.width() > marks[0].1.width());
    // The line break stands after `four`, on the first line, and the
    // pilcrow after `five`, on the second.
    let (line_break, end) = (marks[3].1, marks[4].1);
    assert!(near(line_break.x0, caret(18).x0) && near(line_break.y0, caret(18).y0));
    let last = data.caret_box(data.len().as_end());
    assert!(near(end.x0, last.x0) && near(end.y0, last.y0));
    assert!(end.y0 > line_break.y0, "the pilcrow ends the second line");
}

/// `PROSE-UI-430`, `PROSE-UI-434`: an empty paragraph shows its pilcrow at
/// its start, and a page break shows a dotted line across the column with
/// its label. The two never read alike.
#[test]
fn an_empty_paragraph_and_a_page_break_read_apart() {
    let (_, ids, mut ui) = document(&[
        (BlockInit::Paragraph, "Before"),
        (BlockInit::Paragraph, ""),
        (BlockInit::PageBreak, ""),
        (BlockInit::Paragraph, "After"),
    ]);
    let empty = kinds_of(&ui, ids[1]);
    assert_eq!(empty.len(), 1);
    assert_eq!(empty[0].0, MarkKind::ParagraphEnd);
    let start = ui
        .shaped
        .blocks
        .get(&tree_id(ids[1]))
        .expect("a run")
        .data()
        .caret_box(Pos::<RunChar>::ZERO);
    assert!((empty[0].1.x0 - start.x0).abs() < 0.5, "at its start");

    ui.formatting_marks = FormattingMarks::Shown;
    let surface = paint(&mut ui);
    let layout = &ui.shaped.layout;
    let left = f64::from(layout.first_part.sheet.margin_left.get());
    let right = left + f64::from(layout.first_part.sheet.content_width.get());
    let dots: Vec<_> = surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::StrokeLine { line, color, .. }
                if *color == MUTED && line.p0.y == line.p1.y && line.length() <= 2.0 + 1e-6 =>
            {
                Some(*line)
            }
            _ => None,
        })
        .collect();
    assert!(dots.len() > 40, "{} dots across the column", dots.len());
    for dot in &dots {
        assert!(dot.p0.x >= left - 0.01 && dot.p1.x <= right + 0.01);
    }
    let label = surface
        .ops()
        .iter()
        .any(|op| matches!(op, DrawOp::Glyphs { color, .. } if *color == Some(MUTED)));
    assert!(label, "the break carries its label");
}

/// `PROSE-UI-434`: the label of a page break reads in the interface
/// language.
#[test]
fn the_label_of_a_page_break_reads_the_interface_language() {
    use ambre_commands::{Locale, show_locale};
    let (_, _, mut ui) = document(&[(BlockInit::PageBreak, "")]);
    ui.formatting_marks = FormattingMarks::Shown;
    show_locale(Locale::Fr);
    shape(&mut ui);
    let french = ui
        .break_label
        .as_ref()
        .map(|labels| labels.words[0].to_owned());
    show_locale(Locale::En);
    shape(&mut ui);
    let english = ui
        .break_label
        .as_ref()
        .map(|labels| labels.words[0].to_owned());
    assert_eq!(french.as_deref(), Some("Saut de page"));
    assert_eq!(english.as_deref(), Some("Page break"));
    ui.formatting_marks = FormattingMarks::Hidden;
    shape(&mut ui);
    assert!(ui.break_label.is_none(), "hidden marks keep no label");
}

/// `PROSE-UI-435`, `PROSE-UI-436`: the marks draw over the glyphs in the
/// muted ink and move none of them. Every glyph run lands where it lands
/// with the marks hidden. A hidden mark draws nothing.
#[test]
fn the_marks_move_no_glyph_and_take_the_muted_ink() {
    let text = "A tab\there, a space and\na break.";
    let (_, _, mut ui) = document(&[
        (BlockInit::Paragraph, text),
        (BlockInit::Paragraph, ""),
        (BlockInit::Paragraph, text),
    ]);
    let glyphs = |surface: &RecordingSurface| -> Vec<DrawOp> {
        surface
            .ops()
            .iter()
            .filter(|op| matches!(op, DrawOp::Glyphs { .. }))
            .cloned()
            .collect()
    };
    let bare = paint(&mut ui);
    assert_eq!(
        bare.count(inked),
        Count::<Ops>::ZERO,
        "no mark while hidden"
    );
    let layout = std::sync::Arc::clone(&ui.shaped);
    ui.formatting_marks = FormattingMarks::Shown;
    let marked = paint(&mut ui);
    assert!(marked.count(inked) > Count::<Ops>::of(10));
    assert_eq!(glyphs(&bare), glyphs(&marked), "no glyph moved");
    assert!(
        std::sync::Arc::ptr_eq(&layout, &ui.shaped),
        "no layout asked"
    );
    assert!(marked.clips_balanced() && marked.transforms_balanced());
}

/// `PROSE-UI-439`: a mark draws in four primitives at most, whatever its
/// kind and its size.
#[test]
fn a_mark_draws_in_four_primitives_at_most() {
    for kind in [
        MarkKind::ParagraphEnd,
        MarkKind::Space,
        MarkKind::NoBreakSpace,
        MarkKind::Tab,
        MarkKind::LineBreak,
    ] {
        for height in [8.0, 18.0, 60.0] {
            let mut surface = RecordingSurface::new();
            paint_mark(
                &mut surface,
                MUTED,
                kind,
                Rect::new(10.0, 10.0, 30.0, 10.0 + height),
            );
            let drawn = surface.ops().len();
            assert!((1..=4).contains(&drawn), "{kind:?} drew {drawn} primitives");
            assert_eq!(surface.count(inked), Count::<Ops>::of(drawn));
        }
    }
}

/// `PROSE-UI-439`: a frame draws the marks of the blocks it builds alone,
/// so a long document costs what the canvas shows. The marks of a run are
/// built once and read again on the next frame.
#[test]
fn a_frame_draws_the_marks_of_the_pages_it_builds_alone() {
    let words = vec!["word"; 30].join(" ");
    let blocks: Vec<(BlockInit, &str)> = (0..400)
        .map(|_| (BlockInit::Paragraph, words.as_str()))
        .collect();
    let (_, _, mut ui) = document(&blocks);
    ui.formatting_marks = FormattingMarks::Shown;
    let first = paint(&mut ui);
    let pilcrows = |surface: &RecordingSurface| {
        surface.count(|op| matches!(op, DrawOp::FillRect { color, rect } if *color == MUTED && rect.height() > rect.width() * 1.05))
    };
    let drawn = pilcrows(&first);
    assert!(
        drawn > Count::<Ops>::ZERO,
        "the shown pages carry their marks"
    );
    assert!(
        drawn.get() < 120,
        "{} pilcrows for 400 paragraphs: the frame drew past what it built",
        drawn.get()
    );
    let built = ui.runs.built();
    let second = paint(&mut ui);
    assert_eq!(ui.runs.built(), built, "no run is built again");
    assert_eq!(first.ops(), second.ops());
}

/// `PROSE-UI-437`: a print draws no mark, whatever its user shows on
/// screen: the printed page is the same with the marks shown or hidden.
#[test]
fn a_print_draws_no_mark() {
    let (_, _, mut ui) = document(&[
        (BlockInit::Paragraph, "One two\tthree\nfour"),
        (BlockInit::Paragraph, ""),
        (BlockInit::PageBreak, ""),
    ]);
    let print = |ui: &mut ProseUiState| {
        shape(ui);
        let mut surface = RecordingSurface::new();
        ui.print_page(&mut surface, Pos::<crate::message::Page>::ZERO);
        surface
    };
    let hidden = print(&mut ui);
    ui.formatting_marks = FormattingMarks::Shown;
    let shown = print(&mut ui);
    assert_eq!(hidden.ops(), shown.ops());
    assert_eq!(shown.count(inked), Count::<Ops>::ZERO);
}

/// `PROSE-UI-438`: a screen reader hears the block at the caret by its
/// text alone, with the marks shown or hidden.
#[test]
fn a_screen_reader_hears_no_mark() {
    let (_, ids, mut ui) = document(&[(BlockInit::Paragraph, "One two\tthree")]);
    ui.cursor = Some(CursorPosition {
        block_id: ids[0],
        offset: Pos::<DocChar>::new(2),
        anchor: None,
    });
    let hidden = ui.caret_announcement();
    ui.formatting_marks = FormattingMarks::Shown;
    assert_eq!(ui.caret_announcement(), hidden);
    assert_eq!(
        hidden.map(|(_, said)| said),
        Some("Paragraph, One two\tthree".to_owned())
    );
}

/// `PROSE-UI-442`: the command of the palette and of the chord flips the
/// view alone. It answers as a view command, which carries no command for
/// the Logic thread, and the view asks for no layout.
#[test]
fn the_marks_command_flips_the_view_and_writes_nothing() {
    let (_, _, mut ui) = document(&[(BlockInit::Paragraph, "One two")]);
    paint(&mut ui);
    let asked = ui.window_request();
    let id = crate::ui::commands::FORMATTING_MARKS;
    assert_eq!(
        ui.formatting_marks,
        FormattingMarks::Hidden,
        "hidden by default"
    );
    assert!(ui.view_command(id).is_some());
    assert_eq!(ui.formatting_marks, FormattingMarks::Shown);
    assert_eq!(ui.window_request(), asked, "no request follows the toggle");
    assert!(ui.view_command(id).is_some());
    assert_eq!(ui.formatting_marks, FormattingMarks::Hidden);
}

/// `PROSE-UI-441`: a phone reads the text in one flow, and draws the
/// marks its user shows over that flow as a page does.
#[test]
fn a_phone_flow_draws_the_marks_its_user_shows() {
    let (mut state, _) = crate::ui::tests::laid_out(4, 60);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(370.0), Px::<View>::new(700.0));
    ui.apply_event(&state.layout_event().expect("a first layout"));
    crate::ui::tests::follow(&mut ui, &mut state);
    assert!(ui.shaped.layout.flow.is_some(), "a phone reads a flow");
    assert_eq!(paint(&mut ui).count(inked), Count::<Ops>::ZERO);
    ui.formatting_marks = FormattingMarks::Shown;
    let marked = paint(&mut ui);
    assert!(marked.count(inked) > Count::<Ops>::of(50));
}
