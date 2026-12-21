use super::{BarJump, BarPress, MIN_THUMB, ScrollBar, TrackSide};
use crate::logic::layout::pass::PageLayout;
use crate::logic::layout::run::ShapedLayout;
use crate::message::{Page, ProseCommand};
use crate::ui::state::ProseUiState;
use crate::ui::tests::laid_out;
use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Px, Scale, View};
use proptest::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

/// A layout of `pages` pages of 800 by 1000 document pixels.
fn pages(pages: u32) -> ShapedLayout {
    ShapedLayout::new(
        ambre_core::Seq::nth(1),
        Arc::new(PageLayout {
            page_width: Px::<Doc>::new(800.0),
            page_height: Px::<Doc>::new(1000.0),
            page_count: Len::<Page>::new(pages),
            ..PageLayout::default()
        }),
        HashMap::new(),
        HashMap::new(),
        HashMap::new(),
    )
}

/// A view of 1200 by `height` screen pixels on `count` pages, at `zoom`.
fn a_view(count: u32, height: f32, zoom: f64) -> ProseUiState {
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(height));
    ui.apply_layout(pages(count));
    ui.viewport.zoom = Scale::<Doc, View>::positive(zoom);
    ui.clamp_scroll();
    ui
}

/// The bar of a view that has one.
fn bar(ui: &ProseUiState) -> ScrollBar {
    ui.scroll_bar()
        .expect("the column is taller than the canvas")
}

/// `PROSE-UI-399`: the bar shows at the right edge of the canvas while
/// the column is taller than it. It shows neither before a layout nor
/// while the column fits.
#[test]
fn the_bar_shows_only_while_the_column_is_taller_than_the_canvas() {
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    assert_eq!(ui.scroll_bar(), None, "no layout yet");
    ui.apply_layout(pages(0));
    assert_eq!(ui.scroll_bar(), None, "a layout with no page");
    let tall = a_view(3, 900.0, 1.0);
    let shown = bar(&tall);
    assert_eq!(shown.canvas_width, Px::<View>::new(1200.0));
    assert_eq!(shown.track, Px::<View>::new(900.0));
    assert_eq!(shown.page_count, Len::<Page>::new(3));
    // One page and its ground are 1064 document pixels: a canvas of 1100
    // holds them, at a hundred per cent.
    assert_eq!(a_view(1, 1100.0, 1.0).scroll_bar(), None, "the column fits");
    assert!(
        a_view(1, 1100.0, 2.0).scroll_bar().is_some(),
        "zoomed, it does not"
    );
}

proptest! {
    /// `PROSE-UI-400`: the thumb takes the canvas share of the track, never
    /// under 32 px. Its top sits at the fraction of its travel the offset
    /// sits at in the scroll range. It stays inside the track.
    #[test]
    fn the_thumb_stands_for_the_part_of_the_column_shown(
        count in 1u32..400,
        height in 40.0f32..2000.0,
        zoom in 0.25f64..4.0,
        at in 0.0f32..1.0,
    ) {
        let mut ui = a_view(count, height, zoom);
        let range = ui.column.max_scroll(&ui.viewport);
        prop_assume!(range > Px::<Doc>::ZERO);
        ui.viewport.scroll_y = range * at;
        let shown = bar(&ui);
        let share = ui.viewport.visible_height() / ui.column.total_height;
        let length = (height * share).max(MIN_THUMB.get()).min(height);
        prop_assert!((shown.thumb_length.get() - length).abs() < 1e-3);
        prop_assert!(shown.thumb_length >= MIN_THUMB.min(shown.track));
        prop_assert!(shown.thumb_top >= Px::<View>::ZERO);
        prop_assert!(shown.thumb_top + shown.thumb_length <= shown.track + Px::<View>::new(1e-3));
        let travel = shown.travel().get();
        prop_assert!((shown.thumb_top.get() - travel * at).abs() <= 1e-3 * travel.max(1.0));
    }

    /// `PROSE-UI-401`, `PROSE-UI-404`: a dragged thumb moves the column so
    /// the thumb sits where the pointer put it, up to the ends. The zoom,
    /// the horizontal offset and the column stay as they were.
    #[test]
    fn a_dragged_thumb_moves_the_column_and_the_thumb_follows(
        count in 2u32..400,
        height in 200.0f32..2000.0,
        zoom in 0.25f64..4.0,
        top in -500.0f32..3000.0,
    ) {
        let mut ui = a_view(count, height, zoom);
        prop_assume!(ui.scroll_bar().is_some());
        let (column, zoom, scroll_x) = (ui.column, ui.viewport.zoom, ui.viewport.scroll_x);
        ui.scroll_bar_jump(BarJump::Thumb(Px::<View>::new(top)));
        let moved = bar(&ui);
        let want = top.clamp(0.0, moved.travel().get());
        prop_assert!((moved.thumb_top.get() - want).abs() <= 1e-2 * want.max(1.0));
        let range = ui.column.max_scroll(&ui.viewport);
        prop_assert!(ui.viewport.scroll_y >= Px::<Doc>::ZERO && ui.viewport.scroll_y <= range);
        prop_assert_eq!(ui.column, column);
        prop_assert_eq!(ui.viewport.zoom, zoom);
        prop_assert_eq!(ui.viewport.scroll_x, scroll_x);
    }
}

/// `PROSE-UI-401`: a thumb dragged to either end shows either end of the
/// column, and a top that is no number goes back to the top.
#[test]
fn a_thumb_dragged_past_an_end_stops_at_it() {
    let mut ui = a_view(50, 900.0, 1.0);
    ui.scroll_bar_jump(BarJump::Thumb(Px::<View>::new(1.0e6)));
    assert_eq!(ui.viewport.scroll_y, ui.column.max_scroll(&ui.viewport));
    ui.scroll_bar_jump(BarJump::Thumb(Px::<View>::new(-1.0e6)));
    assert_eq!(ui.viewport.scroll_y, Px::<Doc>::ZERO);
    ui.scroll_bar_jump(BarJump::Thumb(Px::<View>::new(f32::NAN)));
    assert_eq!(ui.viewport.scroll_y, Px::<Doc>::ZERO);
}

/// `PROSE-UI-402`: a press on the track brings the top of the next page
/// toward it to the top of the canvas, up to the clamp. Above, a page cut
/// by the canvas is the next one. A press on the thumb is no press on the
/// track.
#[test]
fn a_press_on_the_track_turns_to_the_next_page_toward_it() {
    let mut ui = a_view(10, 900.0, 1.0);
    let top = |ui: &ProseUiState, page: u32| ui.column.page_top_y(Pos::<Page>::new(page));
    let shown = bar(&ui);
    assert_eq!(
        shown.press_at(shown.thumb_top + shown.thumb_length * 0.5),
        BarPress::Thumb
    );
    assert_eq!(
        shown.press_at(shown.thumb_top + shown.thumb_length + Px::<View>::new(1.0)),
        BarPress::Track(TrackSide::Below)
    );
    ui.scroll_bar_jump(BarJump::Page(TrackSide::Below));
    assert_eq!(ui.viewport.scroll_y, top(&ui, 1));
    ui.scroll_bar_jump(BarJump::Page(TrackSide::Below));
    assert_eq!(ui.viewport.scroll_y, top(&ui, 2));
    let moved = bar(&ui);
    assert_eq!(
        moved.press_at(moved.thumb_top - Px::<View>::new(1.0)),
        BarPress::Track(TrackSide::Above)
    );
    ui.scroll_bar_jump(BarJump::Page(TrackSide::Above));
    assert_eq!(ui.viewport.scroll_y, top(&ui, 1));
    // The canvas cuts the second page: its start comes first.
    ui.viewport.scroll_y = top(&ui, 1) + Px::<Doc>::new(300.0);
    ui.scroll_bar_jump(BarJump::Page(TrackSide::Above));
    assert_eq!(ui.viewport.scroll_y, top(&ui, 1));
    ui.scroll_bar_jump(BarJump::Page(TrackSide::Above));
    ui.scroll_bar_jump(BarJump::Page(TrackSide::Above));
    assert_eq!(ui.viewport.scroll_y, top(&ui, 0), "the first page stops it");
    for _ in 0..20 {
        ui.scroll_bar_jump(BarJump::Page(TrackSide::Below));
    }
    assert_eq!(ui.viewport.scroll_y, ui.column.max_scroll(&ui.viewport));
}

/// `PROSE-UI-403`: the bar names the page at the top of the canvas, the
/// one the status bar counts, and the page count.
#[test]
fn the_bar_names_the_page_at_the_top_of_the_canvas() {
    let mut ui = a_view(40, 900.0, 1.0);
    assert_eq!(bar(&ui).page, Pos::<Page>::ZERO);
    ui.viewport.scroll_y = ui.column.page_top_y(Pos::<Page>::new(17)) + Px::<Doc>::new(10.0);
    let shown = bar(&ui);
    assert_eq!(shown.page, Pos::<Page>::new(17));
    assert_eq!(shown.page_count, Len::<Page>::new(40));
    let first = ui.column.visible_pages(&ui.viewport).expect("pages").start;
    assert_eq!(shown.page, first, "the status bar's page");
}

/// `PROSE-UI-404`: a jump to a far page writes nothing to
/// the document, and the pages it reveals are asked for as after a scroll.
#[test]
fn a_jump_writes_nothing_and_asks_for_the_pages_it_reveals() {
    let (mut logic, _) = laid_out(400, 60);
    let before = logic.export_snapshot();
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_event(&logic.layout_event().expect("a layout"));
    assert_eq!(ui.window_request(), None, "the first pages are carried");
    let travel = bar(&ui).travel();
    ui.scroll_bar_jump(BarJump::Thumb(travel * 0.5));
    let built = ui.column.built_pages(&ui.viewport).expect("a page");
    let Some(ProseCommand::ShowPages { first, last }) = ui.window_request() else {
        panic!("the pages under the canvas are asked for");
    };
    assert!(first <= built.start && last >= built.last().expect("a page"));
    assert_eq!(logic.export_snapshot(), before);
}
