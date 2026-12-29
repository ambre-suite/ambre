use crate::logic::layout::run::RunChar;
use crate::message::DocChar;
use ambre_core::index::Pos;
use ambre_core::{Doc, Point, Px, View};
use ambre_draw::HitTest;

use crate::logic::outcome::block_id;
use crate::ui::state::ProseUiState;
use crate::ui::tests::laid_out;

/// Where a block's code-point offset is drawn on the canvas, the way the
/// painter places it.
fn drawn_at(ui: &ProseUiState, index: usize, offset: u32) -> (f32, f32) {
    let layout = &ui.shaped.layout;
    let block = &layout.blocks[index];
    let run = ui.shaped.blocks[&block.block_id].data();
    let caret = run.caret_box(Pos::<RunChar>::new(offset));
    let x = layout.first_part.sheet.margin_left
        + run.indent()
        + Px::<Doc>::new(caret.x0 as f32)
        + Px::<Doc>::new(0.5);
    let y_doc = ui.column.page_top_y(block.page_start)
        + layout.first_part.body_top()
        + block.y_in_page
        + Px::<Doc>::new((caret.y0 + caret.y1) as f32 / 2.0);
    let scale = ui.viewport.scale();
    (
        (ui.column.left(&ui.viewport) + Px::<View>::new(x.get() * scale)).get(),
        (y_doc - ui.viewport.scroll_y).get() * scale,
    )
}

#[test]
fn a_block_never_painted_resolves_a_point_off_its_shaped_runs() {
    let (_, shaped) = laid_out(80, 50);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    // Scroll to a far block no paint ever reached.
    let far = ui.shaped.layout.blocks.len() - 2;
    let page = ui.shaped.layout.blocks[far].page_start;
    ui.viewport.scroll_y = ui.column.page_top_y(page);
    assert_eq!(
        ui.runs.built(),
        ambre_core::Count::<crate::ui::cache::Builds>::ZERO
    );
    for offset in [0, 7, 42] {
        let (x, y) = drawn_at(&ui, far, offset);
        let hit = ui.hit_test(Point::new(Px::<View>::new(x), Px::<View>::new(y)));
        let expected = block_id(ui.shaped.layout.blocks[far].block_id);
        assert_eq!(hit, Some((expected, Pos::<DocChar>::new(offset))));
    }
    // Resolving built nothing: the drawing state is a paint's alone.
    assert_eq!(
        ui.runs.built(),
        ambre_core::Count::<crate::ui::cache::Builds>::ZERO
    );
}

/// `PROSE-UI-236`: a block whose run the Logic thread dropped, then
/// shaped again, resolves a point as it did before the drop.
#[test]
fn a_block_whose_run_was_dropped_resolves_a_point_as_before() {
    let (mut state, _) = laid_out(400, 60);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    let show = |state: &mut crate::logic::ProseState, first: usize, last: usize| {
        let _ = state.handle_command(crate::message::ProseCommand::ShowPages {
            first: Pos::<crate::message::Page>::from_usize(first),
            last: Pos::<crate::message::Page>::from_usize(last),
        });
        state.layout_event().expect("a new window is handed over")
    };
    ui.apply_event(&show(&mut state, 0, 7));
    let pages = ui.shaped.layout.page_count.to_usize();
    let index = 1;
    let expected = block_id(ui.shaped.layout.blocks[index].block_id);
    let points: Vec<(f32, f32)> = [0, 7, 42]
        .into_iter()
        .map(|offset| drawn_at(&ui, index, offset))
        .collect();
    let held = state.runs_held();
    // The view goes to the end, far past the margin of the first page, and
    // the runs of the start are dropped.
    assert!(pages > 30);
    let _ = show(&mut state, pages - 8, pages - 1);
    assert!(state.runs_held() < held);
    ui.apply_event(&show(&mut state, 0, 7));
    for (point, offset) in points.into_iter().zip([0, 7, 42]) {
        let hit = ui.hit_test(Point::new(
            Px::<View>::new(point.0),
            Px::<View>::new(point.1),
        ));
        assert_eq!(hit, Some((expected, Pos::<DocChar>::new(offset))));
    }
}

#[test]
fn a_layout_with_no_page_resolves_no_position() {
    let ui = ProseUiState::default();
    assert_eq!(
        ui.hit_test(Point::new(Px::<View>::new(10.0), Px::<View>::new(10.0))),
        None
    );
}
