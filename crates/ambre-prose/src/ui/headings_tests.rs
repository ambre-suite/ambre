use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Px, View};

use crate::logic::ProseState;
use crate::message::{BlockId, HeadingLevel, Page, ProseCommand};
use crate::ui::state::ProseUiState;
use crate::ui::tests::laid_out;

/// A document of sixteen or more pages, a heading every twenty blocks from
/// the tenth, and a view that holds its first pages alone.
fn book() -> (ProseState, ProseUiState, Vec<BlockId>) {
    let (mut state, _) = laid_out(400, 60);
    let headings: Vec<BlockId> = state
        .root_blocks()
        .into_iter()
        .skip(10)
        .step_by(20)
        .collect();
    for heading in &headings {
        state.handle_command(ProseCommand::SetHeadingLevel {
            block_id: *heading,
            level: Some(HeadingLevel::H1),
        });
    }
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    for event in state.handle_command(ProseCommand::CountWords).display {
        ui.apply_event(&event);
    }
    ui.apply_event(&state.layout_event().expect("a layout"));
    assert_eq!(ui.headings.entries.len(), headings.len());
    (state, ui, headings)
}

/// Answer what the view asks for, as the Logic thread does.
fn serve(state: &mut ProseState, ui: &mut ProseUiState) {
    while let Some(command) = ui.window_request() {
        let _ = state.handle_command(command);
        let Some(event) = state.layout_event() else {
            return;
        };
        ui.apply_event(&event);
    }
}

/// `PROSE-UI-548`: no heading before the first, then the last one at or
/// before the first block the canvas shows, at each offset of the column.
#[test]
fn the_heading_in_view_is_the_last_one_at_or_above_the_top() {
    assert_eq!(ProseUiState::default().heading_in_view(), None, "no layout");
    let (mut state, mut ui, headings) = book();
    assert_eq!(ui.heading_in_view(), None, "before the first heading");
    let layout = state.full_layout().expect("a layout").clone();
    let tops: Vec<Px<Doc>> = headings
        .iter()
        .map(|heading| {
            let id = crate::logic::outcome::tree_id(*heading);
            let block = layout.blocks.iter().find(|b| b.block_id == id);
            let block = block.expect("the heading is placed");
            ui.column.page_top_y(block.page_start) + layout.first_part.body_top() + block.y_in_page
        })
        .collect();
    for (at, top) in tops.iter().enumerate().take(tops.len() - 2) {
        ui.viewport.scroll_y = *top;
        serve(&mut state, &mut ui);
        assert_eq!(ui.heading_in_view(), Some(headings[at]), "at its top");
        // Into the text of the section, a few lines down.
        ui.viewport.scroll_y = *top + Px::<Doc>::new(200.0);
        serve(&mut state, &mut ui);
        assert_eq!(ui.heading_in_view(), Some(headings[at]), "in its text");
    }
}

/// `PROSE-UI-548`: a scroll that outran the layout keeps the last answer,
/// and the pages that come correct it.
#[test]
fn the_heading_in_view_stands_while_its_pages_are_on_their_way() {
    let (mut state, mut ui, headings) = book();
    ui.go_to_heading(headings[1]);
    serve(&mut state, &mut ui);
    assert_eq!(ui.heading_in_view(), Some(headings[1]));
    ui.viewport.scroll_y = ui
        .column
        .page_top_y(ui.column.page_count.last().expect("a page"));
    assert_eq!(ui.heading_in_view(), Some(headings[1]), "not carried yet");
    serve(&mut state, &mut ui);
    assert_eq!(ui.heading_in_view(), headings.last().copied());
}

/// `PROSE-UI-549`: a heading too near the end to reach the top is the
/// heading in view after a jump, until the column moves.
#[test]
fn a_heading_near_the_end_stays_in_view_until_the_column_moves() {
    let (mut state, mut ui, headings) = book();
    // The last paragraph becomes a heading: it shows at the foot at most.
    let last = *state.root_blocks().last().expect("a block");
    state.handle_command(ProseCommand::SetHeadingLevel {
        block_id: last,
        level: Some(HeadingLevel::H2),
    });
    for event in state.handle_command(ProseCommand::CountWords).display {
        ui.apply_event(&event);
    }
    ui.go_to_heading(last);
    assert_eq!(ui.heading_in_view(), Some(last), "while its pages come");
    serve(&mut state, &mut ui);
    assert_eq!(ui.viewport.scroll_y, ui.column.max_scroll(&ui.viewport));
    assert_eq!(ui.heading_in_view(), Some(last));
    ui.viewport.scroll_y -= Px::<Doc>::new(1.0);
    assert_eq!(ui.heading_in_view(), headings.last().copied());
}

/// `PROSE-UI-550`, `PROSE-UI-551`: a jump shows the heading at the top of
/// the canvas, on a page the layout did not hold. It moves no caret, changes
/// no zoom and writes nothing.
#[test]
fn a_jump_shows_the_heading_at_the_top_and_writes_nothing() {
    let (mut state, mut ui, headings) = book();
    let (cursor, zoom) = (ui.cursor, ui.viewport.zoom);
    let before = state.export_snapshot();
    let far = headings[headings.len() - 3];
    ui.go_to_heading(far);
    serve(&mut state, &mut ui);
    let offset = ui.block_offset(far).expect("its pages came");
    assert_eq!(ui.viewport.scroll_y, offset);
    assert!(offset < ui.column.max_scroll(&ui.viewport), "at the top");
    assert_eq!((ui.cursor, ui.viewport.zoom), (cursor, zoom));
    assert_eq!(state.export_snapshot(), before);
}

/// `PROSE-UI-550`: a jump to a heading a peer deleted moves nothing, and the
/// view still asks for the pages a scroll reveals.
#[test]
fn a_jump_to_a_deleted_heading_moves_nothing_and_blocks_no_page() {
    let (mut state, mut ui, headings) = book();
    let gone = headings[5];
    state.handle_command(ProseCommand::DeleteBlock { block_id: gone });
    ui.apply_event(&state.layout_event().expect("a layout"));
    ui.go_to_heading(gone);
    assert_eq!(ui.viewport.scroll_y, Px::<Doc>::ZERO);
    ui.viewport.scroll_y = ui.column.page_top_y(Pos::<Page>::new(12));
    serve(&mut state, &mut ui);
    let page = Pos::<Page>::new(12);
    assert!(ui.shaped.pages().contains(page) && ui.shaped.pages().len() > Len::<Page>::ZERO);
}

/// `PROSE-UI-556`: the list docks from the width at which the page keeps its
/// printed size beside it, and floats one pixel under. A docked list stands
/// once the canvas gave its width up, and the text is not laid out again.
#[test]
fn the_list_docks_only_where_the_page_keeps_its_printed_size() {
    use super::{HeadingsDock, LIST_WIDTH};
    let blank = ProseUiState::default();
    assert_eq!(
        blank.headings_dock(HeadingsDock::Floating),
        HeadingsDock::Floating,
        "no layout yet"
    );
    let (_, mut ui, _) = book();
    let portrait = ui.shaped.layout.sheet_width();
    for sheet in [portrait, portrait * 1.5] {
        let shaped = std::sync::Arc::make_mut(&mut ui.shaped);
        std::sync::Arc::make_mut(&mut shaped.layout)
            .first_part
            .sheet
            .page_width = sheet;
        let page = Px::<View>::new(sheet.get() + 32.0);
        let height = Px::<View>::new(900.0);
        ui.resize(page + LIST_WIDTH, height);
        let floating = HeadingsDock::Floating;
        assert_eq!(ui.headings_dock(floating), HeadingsDock::Docked);
        ui.resize(page, height);
        assert_eq!(ui.headings_dock(HeadingsDock::Docked), HeadingsDock::Docked);
        assert_eq!(ui.wanted_flow(), None, "the page keeps its printed size");
        ui.resize(page + LIST_WIDTH - Px::<View>::new(1.0), height);
        assert_eq!(ui.headings_dock(floating), floating);
    }
}
