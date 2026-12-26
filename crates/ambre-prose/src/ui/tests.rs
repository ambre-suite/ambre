use super::*;
use crate::logic::ProseState;
use crate::logic::layout::pass::PageLayout;
use crate::logic::layout::run::{RunChar, ShapedLayout};
use crate::logic::outcome::block_id;
use crate::message::DocChar;
use crate::message::{BlockId, BlockInit, FindCommand, Page, ProseCommand, TocEntry};
use crate::ui::state::ProseUiState;
use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Px, View};
use ambre_draw::kinetic::ScrollStep;
use std::collections::HashMap;
use std::sync::Arc;

/// The step of a finger dragged up by `dy` screen pixels, which scrolls
/// the column down by as much.
/// A point of the view, from the canvas's corner.
pub(crate) fn view_at(x: f32, y: f32) -> ambre_core::Point<ambre_core::Px<ambre_core::View>> {
    ambre_core::Point::new(
        ambre_core::Px::<ambre_core::View>::new(x),
        ambre_core::Px::<ambre_core::View>::new(y),
    )
}

pub(crate) fn down(dy: f32) -> ScrollStep {
    ScrollStep::dragged(view_at(0.0, dy), view_at(0.0, 0.0))
}

/// Append one block at the root, after the last one, holding `text`.
pub(crate) fn append(state: &mut ProseState, init: BlockInit, text: &str) -> BlockId {
    let last = *state.root_blocks().last().expect("a root block");
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(last),
        init,
        style_id: None,
    });
    let id = *state.root_blocks().last().expect("the block was inserted");
    if !text.is_empty() {
        state.handle_command(ProseCommand::InsertText {
            block_id: id,
            pos: Pos::<DocChar>::ZERO,
            text: text.to_owned(),
        });
    }
    id
}

/// A document of `paragraphs` paragraphs of `words` words each, laid out
/// on the faces the application ships.
pub(crate) fn laid_out(paragraphs: usize, words: usize) -> (ProseState, ShapedLayout) {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let text = vec!["word"; words].join(" ");
    for _ in 0..paragraphs {
        append(&mut state, BlockInit::Paragraph, &text);
    }
    let shaped = state.shaped_layout();
    (state, shaped)
}

/// Answer every page the view asks for, as the host does once a frame,
/// until the view asks for nothing more.
pub(crate) fn follow(ui: &mut ProseUiState, state: &mut ProseState) {
    while let Some(command) = ui.window_request() {
        let _ = state.handle_command(command);
        if let Some(event) = state.layout_event() {
            ui.apply_event(&event);
        }
    }
}

/// `PROSE-125`: a layout handed to the view carries the pages it asked
/// for, and no block of another page.
#[test]
fn a_layout_carries_the_pages_asked_for_alone() {
    let (mut state, _) = laid_out(400, 60);
    let _ = state.handle_command(ProseCommand::ShowPages {
        first: Pos::<Page>::new(10),
        last: Pos::<Page>::new(12),
    });
    let Some(crate::message::ProseEvent::LayoutShaped { layout }) = state.layout_event() else {
        panic!("a new window is handed over");
    };
    let shaped = layout.shared::<ShapedLayout>().expect("a shaped layout");
    assert!(shaped.layout.page_count.get() > 20);
    assert_eq!(
        shaped.pages(),
        Pos::<Page>::new(10).through(Pos::<Page>::new(12))
    );
    assert!(!shaped.layout.blocks.is_empty());
    for block in &shaped.layout.blocks {
        let span = block.page_span();
        assert!(
            block.last_page() >= Pos::<Page>::new(10) && span.start <= Pos::<Page>::new(12),
            "{span:?} is outside"
        );
    }
    // Every run and table is one of a block the window carries, or a band.
    let carried: std::collections::HashSet<_> =
        shaped.layout.blocks.iter().map(|b| b.block_id).collect();
    let bands = shaped
        .blocks
        .keys()
        .filter(|id| !carried.contains(id))
        .count();
    assert!(bands <= 4, "{bands} runs of blocks outside the window");
}

/// `PROSE-UI-211`: scrolling past the pages carried asks for the pages
/// around the canvas, and once they come back asks for nothing more.
#[test]
fn a_scroll_asks_for_the_pages_around_the_canvas() {
    let (mut state, _) = laid_out(400, 60);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_event(&state.layout_event().expect("a layout"));
    assert_eq!(ui.window_request(), None, "the first pages are carried");
    ui.scroll_by(down(
        ui.column.page_top_y(Pos::<Page>::new(30)).get() * ui.viewport.scale(),
    ));
    let built = ui.column.built_pages(&ui.viewport).expect("a page");
    let Some(ProseCommand::ShowPages { first, last }) = ui.window_request() else {
        panic!("the pages under the canvas are asked for");
    };
    let built_last = built.last().expect("a page");
    assert!(first <= built.start && last >= built_last);
    assert_eq!(ui.window_request(), None, "a request is made once");
    let _ = state.handle_command(ProseCommand::ShowPages { first, last });
    let event = state.layout_event().expect("a layout");
    ui.apply_event(&event);
    assert!(ui.shaped.pages().contains(built.start));
    assert!(ui.shaped.pages().contains(built_last));
    assert_eq!(ui.window_request(), None);
}

/// `PROSE-UI-212`: revealing a block the layout does not carry asks for
/// its pages, then scrolls to it once a layout carries it.
#[test]
fn revealing_a_block_not_carried_asks_for_it_then_shows_it() {
    let (mut state, _) = laid_out(400, 60);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_event(&state.layout_event().expect("a layout"));
    let far = state
        .full_layout()
        .and_then(|p| p.blocks.last().map(|b| (b.block_id, b.page_start)))
        .expect("a block");
    let block = crate::logic::outcome::block_id(far.0);
    assert!(!ui.shaped.carries(&far.0));
    ui.reveal_block(block);
    assert_eq!(
        ui.viewport.scroll_y,
        Px::<Doc>::new(0.0),
        "nothing moves before the block comes"
    );
    let Some(command) = ui.window_request() else {
        panic!("the block is asked for");
    };
    assert_eq!(command, ProseCommand::ShowBlock { block_id: block });
    let _ = state.handle_command(command);
    let event = state.layout_event().expect("a layout");
    ui.apply_event(&event);
    assert!(ui.shaped.carries(&far.0));
    assert!(
        ui.column
            .visible_pages(&ui.viewport)
            .expect("a page")
            .contains(far.1)
    );
}

/// `FIND-004`: each step of a search brings its current match into the
/// window. When the layout in force does not hold the match, the view
/// asks for its pages. A match already in the window moves nothing.
#[test]
fn each_step_of_a_search_brings_its_match_into_view() {
    let (mut state, _) = laid_out(0, 0);
    append(&mut state, BlockInit::Paragraph, "needle at the top");
    let body = vec!["word"; 60].join(" ");
    for _ in 0..400 {
        append(&mut state, BlockInit::Paragraph, &body);
    }
    append(&mut state, BlockInit::Paragraph, "needle at the end");
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_event(&state.layout_event().expect("a layout"));
    let in_view = |ui: &ProseUiState| {
        let hit = ui.find_matches[ui.find_current.expect("a current match").to_usize()];
        let (top, bottom) = ui
            .flow_span(
                hit.block_id,
                hit.range.start,
                crate::logic::layout::run::Affinity::Downstream,
            )
            .expect("the match is laid out");
        let scroll = ui.viewport.scroll_y;
        top >= scroll && bottom <= scroll + ui.viewport.visible_height()
    };
    let mut step = |ui: &mut ProseUiState, command| {
        for event in state.handle_command(command).display {
            ui.apply_event(&event);
        }
        follow(ui, &mut state);
    };

    step(
        &mut ui,
        ProseCommand::Find(FindCommand::FindStart {
            query: ambre_bus::app::find::FindText::new("needle".to_owned()).map(|text| {
                ambre_bus::app::find::FindQuery::new(text, crate::message::FindOptions::default())
            }),
        }),
    );
    assert_eq!(
        ui.viewport.scroll_y,
        Px::<Doc>::new(0.0),
        "the first match is in view"
    );
    step(&mut ui, ProseCommand::Find(FindCommand::FindNext));
    assert!(ui.viewport.scroll_y > Px::<Doc>::new(0.0));
    assert!(in_view(&ui), "the last match is brought into view");
    step(&mut ui, ProseCommand::Find(FindCommand::FindNext));
    assert!(in_view(&ui), "the wrap brings the first one back");
}

/// `PROSE-FEAT-448`: a list of matches read again after an edit moves the
/// highlights and scrolls nothing. The author may type far from the match.
#[test]
fn a_list_read_again_scrolls_nothing() {
    let (mut state, _) = laid_out(0, 0);
    let first = append(&mut state, BlockInit::Paragraph, "needle at the top");
    let body = vec!["word"; 60].join(" ");
    for _ in 0..40 {
        append(&mut state, BlockInit::Paragraph, &body);
    }
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_event(&state.layout_event().expect("a layout"));
    let query = ambre_bus::app::find::FindText::new("needle".to_owned()).map(|text| {
        ambre_bus::app::find::FindQuery::new(text, crate::message::FindOptions::default())
    });
    for event in state
        .handle_command(ProseCommand::Find(FindCommand::FindStart { query }))
        .display
    {
        ui.apply_event(&event);
    }
    ui.viewport.scroll_y = Px::<Doc>::new(2000.0);
    let before = ui.find_matches.clone();
    state.handle_command(ProseCommand::InsertText {
        block_id: first,
        pos: ambre_core::index::Pos::<crate::message::DocChar>::ZERO,
        text: "a ".to_owned(),
    });
    for event in state.handle_command(ProseCommand::CountWords).display {
        ui.apply_event(&event);
    }
    assert_ne!(ui.find_matches, before, "the match moved with its text");
    assert_eq!(ui.viewport.scroll_y, Px::<Doc>::new(2000.0));
}

/// `PROSE-UI-205`: the view takes the layout the Logic thread handed by
/// its pointer, with the indices built beside it, and copies nothing.
#[test]
fn a_layout_is_taken_by_its_pointer() {
    let (mut state, _) = laid_out(3, 5);
    let Some(event) = state.layout_event() else {
        panic!("a layout is handed over");
    };
    let crate::message::ProseEvent::LayoutShaped { layout } = &event else {
        panic!("the event carries a layout");
    };
    let handed = layout.shared::<ShapedLayout>().expect("a shaped layout");
    let mut ui = a_view();
    ui.apply_event(&event);
    assert!(
        Arc::ptr_eq(&ui.shaped, &handed),
        "the view holds the value sent"
    );
    let last = *state.root_blocks().last().expect("a block");
    assert_eq!(
        ui.flow_index(&crate::logic::outcome::tree_id(last)),
        Some(Pos::<crate::logic::layout::run::Flow>::new(3))
    );
    assert_eq!(
        ui.blocks_on(Pos::<crate::message::Page>::new(0)).len(),
        4,
        "the page index came with it"
    );
}

/// `PROSE-UI-205`: a layout the view lets go of is freed on the Logic
/// thread, never by the view.
#[test]
fn a_layout_the_view_drops_is_freed_by_the_logic_thread() {
    let (mut state, _) = laid_out(1, 5);
    let block = *state.root_blocks().last().expect("a block");
    let mut ui = a_view();
    let hand = |state: &mut ProseState, ui: &mut ProseUiState| {
        let event = state.layout_event().expect("a layout is handed over");
        ui.apply_event(&event);
    };
    hand(&mut state, &mut ui);
    let first = Arc::downgrade(&ui.shaped);
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "a".to_owned(),
    });
    hand(&mut state, &mut ui);
    assert!(
        first.upgrade().is_some(),
        "the view let go without freeing it"
    );
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "b".to_owned(),
    });
    hand(&mut state, &mut ui);
    assert!(first.upgrade().is_none(), "the Logic thread freed it");
}

fn a_layout(version: u64, pages: u32) -> ShapedLayout {
    ShapedLayout::new(
        ambre_core::Seq::nth(version),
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

fn a_view() -> ProseUiState {
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui
}

#[test]
fn a_newer_layout_replaces_the_one_in_force_and_rebuilds_the_column() {
    let mut ui = a_view();
    assert!(ui.apply_layout(a_layout(1, 3)));
    assert!(ui.apply_layout(a_layout(2, 7)));
    assert_eq!(ui.layout_version, ambre_core::Seq::nth(2));
    assert_eq!(
        ui.shaped.layout.page_count,
        Len::<crate::message::Page>::new(7)
    );
    assert_eq!(ui.column, column::PageColumn::of(&ui.shaped.layout));
    assert_eq!(ui.column.page_count, Len::<crate::message::Page>::new(7));
}

#[test]
fn a_late_layout_is_dropped_and_the_newer_one_stays() {
    let mut ui = a_view();
    assert!(ui.apply_layout(a_layout(5, 9)));
    assert!(!ui.apply_layout(a_layout(4, 2)));
    assert!(!ui.apply_layout(a_layout(5, 2)));
    assert_eq!(ui.layout_version, ambre_core::Seq::nth(5));
    assert_eq!(
        ui.shaped.layout.page_count,
        Len::<crate::message::Page>::new(9)
    );
}

/// `PROSE-UI-122`, `PROSE-UI-132`: a layout after the first keeps the
/// zoom, and no layout shapes or writes. The first layout may still fit
/// a narrow canvas. So it lands at a hundred per cent, where this canvas
/// holds the page.
#[test]
fn applying_a_layout_keeps_the_zoom_shapes_nothing_and_writes_nothing() {
    let (logic, shaped) = laid_out(40, 60);
    let before = logic.export_snapshot();
    let shaped_before = logic.shaped_count();
    let mut ui = a_view();
    let mut later = shaped.clone();
    later.version = later.version.next();
    assert!(ui.apply_layout(shaped));
    assert_eq!(ui.viewport.zoom.get(), 1.0, "the canvas holds the page");
    ui.viewport.zoom = ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(1.5);
    assert!(ui.apply_layout(later));
    assert_eq!(ui.viewport.zoom.get(), 1.5, "a later layout keeps the zoom");
    assert_eq!(logic.shaped_count(), shaped_before);
    assert_eq!(logic.export_snapshot(), before);
    // The view holds the runs it was handed and built none of them.
    assert_eq!(
        ui.runs.built(),
        ambre_core::Count::<crate::ui::cache::Builds>::ZERO
    );
}

#[test]
fn a_shorter_layout_brings_the_offset_back_inside_the_column() {
    let mut ui = a_view();
    ui.apply_layout(a_layout(1, 30));
    ui.scroll_by(down(1.0e9));
    assert_eq!(ui.viewport.scroll_y, ui.column.max_scroll(&ui.viewport));
    ui.apply_layout(a_layout(2, 2));
    assert_eq!(ui.viewport.scroll_y, ui.column.max_scroll(&ui.viewport));
    ui.apply_layout(a_layout(3, 0));
    assert_eq!(ui.viewport.scroll_y, Px::<Doc>::new(0.0));
}

#[test]
fn a_scroll_moves_by_the_gesture_up_to_the_ends_and_nothing_else() {
    let mut ui = a_view();
    ui.apply_layout(a_layout(1, 10));
    ui.viewport.zoom = ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(2.0);
    let (column, version) = (ui.column, ui.layout_version);
    ui.scroll_by(down(300.0));
    assert_eq!(ui.viewport.scroll_y, Px::<Doc>::new(150.0));
    ui.scroll_by(down(-100.0));
    assert_eq!(ui.viewport.scroll_y, Px::<Doc>::new(100.0));
    ui.scroll_by(down(-1.0e6));
    assert_eq!(ui.viewport.scroll_y, Px::<Doc>::new(0.0));
    assert_eq!(ui.viewport.zoom.get(), 2.0);
    assert_eq!(ui.column, column);
    assert_eq!(ui.layout_version, version);
}

#[test]
fn a_resize_keeps_the_offset_and_the_zoom() {
    let mut ui = a_view();
    ui.apply_layout(a_layout(1, 10));
    ui.viewport.zoom = ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(0.8);
    ui.scroll_by(down(2000.0));
    let scroll_y = ui.viewport.scroll_y;
    ui.resize(Px::<View>::new(300.0), Px::<View>::new(4000.0));
    assert_eq!(ui.viewport.scroll_y, scroll_y);
    assert_eq!(ui.viewport.zoom.get(), 0.8);
}

#[test]
fn following_an_entry_brings_its_heading_to_the_top_and_sends_nothing() {
    let (logic, shaped) = laid_out(60, 60);
    let before = logic.export_snapshot();
    let mut ui = a_view();
    ui.apply_layout(shaped);
    let far = ui.shaped.layout.blocks.last().expect("a block").clone();
    assert!(far.page_start > Pos::<Page>::ZERO);
    let entry = TocEntry {
        block_id: block_id(far.block_id),
        level: crate::message::HeadingLevel::H1,
        text: String::new(),
        heading_number: None,
        page: Some(far.page_start.number()),
    };
    ui.follow_toc_entry(&entry);
    let top = ui.column.page_top_y(far.page_start) + ui.shaped.layout.body_top() + far.y_in_page;
    assert_eq!(
        ui.viewport.scroll_y,
        ui.column.clamp_scroll(&ui.viewport, top)
    );
    let visible = ui.column.visible_pages(&ui.viewport).expect("pages");
    assert!(visible.contains(far.page_start));
    assert_eq!(logic.export_snapshot(), before);
}

#[test]
fn a_block_not_edited_hands_the_view_the_run_it_was_measured_into() {
    let (mut state, first) = laid_out(4, 30);
    let edited = *state.root_blocks().last().expect("a block");
    state.handle_command(ProseCommand::InsertText {
        block_id: edited,
        pos: Pos::<DocChar>::ZERO,
        text: "more ".to_owned(),
    });
    // No caller names the block: the document reports what it was written.
    let second = state.shaped_layout();
    let edited = crate::logic::outcome::tree_id(edited);
    for (id, run) in &first.blocks {
        let same = second.blocks.get(id) == Some(run);
        assert_eq!(same, *id != edited, "block {id:?}");
    }
}

#[test]
fn an_edit_from_another_peer_reshapes_the_block_it_wrote() {
    let (mut alice, _) = laid_out(4, 30);
    let mut bob = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document is built");
    bob.load_faces(&crate::logic::layout::fonts::shipped_faces());
    bob.import_snapshot(&alice.export_snapshot())
        .expect("the seed imports");
    let edited = *alice.root_blocks().last().expect("a block");
    let type_one = |alice: &mut ProseState, bob: &mut ProseState, pos: Pos<DocChar>| {
        let delta = alice
            .handle_command(ProseCommand::InsertText {
                block_id: edited,
                pos,
                text: "x".to_owned(),
            })
            .update
            .expect("the edit exports");
        bob.apply_remote(&delta);
    };
    // Each peer grew a paragraph on opening. Until Alice holds Bob's
    // removal of his, every import rewinds the tree and names each block.
    type_one(&mut alice, &mut bob, Pos::<DocChar>::new(1));
    let back = bob
        .handle_command(ProseCommand::InsertText {
            block_id: edited,
            pos: Pos::<DocChar>::ZERO,
            text: "y".to_owned(),
        })
        .update
        .expect("the edit exports");
    alice.apply_remote(&back);
    type_one(&mut alice, &mut bob, Pos::<DocChar>::new(2));
    let before = bob.shaped_layout();
    type_one(&mut alice, &mut bob, Pos::<DocChar>::new(3));
    let after = bob.shaped_layout();
    let edited = crate::logic::outcome::tree_id(edited);
    let old = before.blocks[&edited].data().len();
    assert_eq!(
        after.blocks[&edited].data().len(),
        old + Len::<RunChar>::new(1)
    );
    for (id, run) in &before.blocks {
        if *id != edited {
            assert!(after.blocks.get(id) == Some(run), "block {id:?}");
        }
    }
}
