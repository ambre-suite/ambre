//! The ground of a code block, on screen and in print.

use super::CODE_GROUND;
use crate::logic::ProseState;
use crate::logic::layout::run::{CODE_FOOT, CODE_SIDE, NAME_ROOM};
use crate::message::{BlockInit, Page};
use crate::ui::state::ProseUiState;
use crate::ui::tests::append;
use ambre_core::index::Pos;
use ambre_core::{Px, View};
use ambre_draw::Rect;
use ambre_draw::testing::{DrawOp, RecordingSurface};

fn document() -> ProseState {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    state
}

fn view_of(state: &mut ProseState) -> ProseUiState {
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(3000.0));
    ui.apply_layout(state.shaped_layout());
    ui
}

/// The grounds `surface` was filled with, in the order drawn.
fn grounds(surface: &RecordingSurface) -> Vec<Rect> {
    surface
        .ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::FillRect { rect, color } if *color == CODE_GROUND => Some(*rect),
            _ => None,
        })
        .collect()
}

fn printed(ui: &mut ProseUiState, page: usize) -> RecordingSurface {
    let mut surface = RecordingSurface::new();
    ui.print_page(&mut surface, Pos::<Page>::from_usize(page));
    surface
}

/// `PROSE-UI-681`: the ground takes in the name, the code and a margin around
/// them, on screen and in print. It stays inside the text column, and two
/// codes that follow each other keep a gap between their grounds.
#[test]
fn a_code_block_stands_on_a_ground_of_its_own() {
    let mut state = document();
    let code = || BlockInit::CodeBlock { lang: None };
    let _ = append(&mut state, code(), "let a = 1;\nlet b = 2;");
    let _ = append(&mut state, code(), "end");
    let _ = append(&mut state, BlockInit::Paragraph, "After");
    let mut ui = view_of(&mut state);
    let layout = std::sync::Arc::clone(&ui.shaped.layout);
    let mut screen = RecordingSurface::new();
    ui.paint(&mut screen, &crate::ui::paint::tests::palette());
    let drawn = grounds(&screen);
    let paper = grounds(&printed(&mut ui, 0));
    assert_eq!(drawn.len(), 2);
    assert_eq!(drawn, paper, "the print draws what the screen shows");
    let (left, right) = (
        f64::from(layout.first_part.sheet.margin_left.get()),
        f64::from(
            (layout.first_part.sheet.margin_left + layout.first_part.sheet.content_width).get(),
        ),
    );
    for ground in &drawn {
        assert!((ground.x0 - left).abs() < 0.01 && (ground.x1 - right).abs() < 0.01);
    }
    let block = &layout.blocks[1];
    let run = ui.shaped.blocks.get(&block.block_id).expect("the code");
    assert_eq!(run.data().indent(), CODE_SIDE, "the text stands inside");
    let tall = f64::from((NAME_ROOM + block.height + CODE_FOOT).get());
    assert!((drawn[0].height() - tall).abs() < 0.01, "{:?}", drawn[0]);
    assert!(drawn[1].y0 - drawn[0].y1 >= 5.9, "a gap between the two");
    let after = f64::from((layout.first_part.body_top() + layout.blocks[3].y_in_page).get());
    assert!(after - drawn[1].y1 >= 5.9, "a gap before the text");
}

/// `PROSE-UI-681`: a code cut by the end of a page stands on a ground on each
/// page. The name has its room on the first page alone.
#[test]
fn a_code_cut_by_a_page_keeps_its_ground_on_both() {
    let mut state = document();
    let text = vec!["line"; 90].join("\n");
    let _ = append(&mut state, BlockInit::CodeBlock { lang: None }, &text);
    let mut ui = view_of(&mut state);
    let body_top = f64::from(ui.shaped.layout.first_part.body_top().get());
    let first = grounds(&printed(&mut ui, 0));
    let second = grounds(&printed(&mut ui, 1));
    assert_eq!((first.len(), second.len()), (1, 1));
    assert!(first[0].height() > 300.0);
    assert!((second[0].y0 - body_top).abs() < 0.01, "{:?}", second[0]);
}
