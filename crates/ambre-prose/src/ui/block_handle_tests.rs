use ambre_bus::app::grid::{Col, Row};
use ambre_core::index::Len;
use ambre_core::{PeerId, Point, Px, View};

use super::{HANDLE, HandleStep, ShownHandle};
use crate::logic::ProseState;
use crate::message::{BlockId, BlockInit, ListStyle, ProseCommand};
use crate::ui::state::ProseUiState;
use crate::ui::tests::append;

fn at(x: f32, y: f32) -> Point<Px<View>> {
    Point::new(Px::<View>::new(x), Px::<View>::new(y))
}

/// The page of `fill`, laid out at its real size and in view, with its top
/// blocks after the empty first one.
fn page(fill: impl FnOnce(&mut ProseState)) -> (ProseState, ProseUiState, Vec<BlockId>) {
    let mut logic = ProseState::with_peer(PeerId::new(1)).expect("a document");
    logic.load_faces(&crate::logic::layout::fonts::shipped_faces());
    fill(&mut logic);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(logic.shaped_layout());
    let blocks = logic.root_blocks().split_off(1);
    (logic, ui, blocks)
}

fn three() -> (ProseState, ProseUiState, Vec<BlockId>) {
    page(|state| {
        for text in ["one", "two", "three"] {
            append(state, BlockInit::Paragraph, text);
        }
    })
}

/// The height of the middle of the handle of `block`.
fn middle(ui: &ProseUiState, block: BlockId) -> f32 {
    let handle = ui.handle_of(block).expect("the block is in view");
    (handle.at.y + HANDLE.1 / 2.0).get()
}

/// Drag `block` to a height of the canvas and let it go.
fn drag(ui: &mut ProseUiState, block: BlockId, y: f32) -> Option<ProseCommand> {
    assert_eq!(ui.take_handle(HandleStep::Grab(block)), None);
    assert_eq!(ui.take_handle(HandleStep::Over(at(600.0, y))), None);
    ui.take_handle(HandleStep::Drop)
}

fn moved(block_id: BlockId, after_id: Option<BlockId>) -> Option<ProseCommand> {
    Some(ProseCommand::MoveBlock {
        block_id,
        new_parent: None,
        after_id,
    })
}

/// `PROSE-UI-724`: the handle stands in the left margin, beside the block at
/// the height of the pointer. The margins of the page answer too. Under the
/// text and beside the page there is none.
#[test]
fn the_handle_stands_beside_the_block_under_the_pointer() {
    let (_, ui, blocks) = three();
    let y = middle(&ui, blocks[1]);
    let left = ui.column.left(&ui.viewport).get();
    for x in [left + 5.0, 600.0, 1200.0 - left - 5.0] {
        let shown = ui.shown_handle(Some(at(x, y))).expect("a handle");
        assert_eq!(shown.block, blocks[1]);
        let text = left + ui.shaped.layout.first_part.sheet.margin_left.get() * ui.viewport.scale();
        assert!(shown.at.x.get() > left && (shown.at.x + HANDLE.0).get() < text);
    }
    for gone in [Some(at(left - 5.0, y)), Some(at(600.0, 890.0)), None] {
        assert_eq!(ui.shown_handle(gone), None, "{gone:?}");
    }
}

/// `PROSE-UI-702`: a reader and a user who suggests changes see no handle.
#[test]
fn no_handle_shows_where_no_block_moves() {
    let (_, mut ui, blocks) = three();
    let pointer = Some(at(600.0, middle(&ui, blocks[1])));
    assert!(ui.shown_handle(pointer).is_some());
    ui.edit_mode = crate::message::EditMode::Suggesting;
    assert_eq!(ui.shown_handle(pointer), None);
    ui.edit_mode = crate::message::EditMode::Editing;
    ui.set_access(crate::ui::band::ReadsOnly::Reads);
    assert_eq!(ui.shown_handle(pointer), None);
}

/// `PROSE-UI-725`: the release moves the block to the gap nearest to the
/// pointer. The gaps on its two sides write nothing.
#[test]
fn a_dropped_block_goes_to_the_nearest_gap() {
    let (logic, mut ui, blocks) = three();
    let first = logic.root_blocks()[0];
    let heights: Vec<f32> = blocks.iter().map(|block| middle(&ui, *block)).collect();
    let cases = [
        (0.0, moved(blocks[1], None)),
        (heights[0] - 4.0, moved(blocks[1], Some(first))),
        (heights[0] + 4.0, None),
        (heights[1], None),
        (heights[2] - 4.0, None),
        (heights[2] + 4.0, moved(blocks[1], Some(blocks[2]))),
        (890.0, moved(blocks[1], Some(blocks[2]))),
    ];
    for (y, sent) in cases {
        assert_eq!(drag(&mut ui, blocks[1], y), sent, "the pointer at {y}");
        assert_eq!(ui.dragged_place(), None, "the line leaves");
    }
}

/// `PROSE-UI-726`: from the first move, the pointer carries the first words of
/// the block, or the name of a block with no text. It carries nothing after.
#[test]
fn the_pointer_carries_a_picture_of_the_block() {
    let (_, mut ui, blocks) = page(|state| {
        append(state, BlockInit::Paragraph, &"word ".repeat(40));
        append(state, BlockInit::Paragraph, "");
        append(state, BlockInit::PageBreak, "");
    });
    let mut carried = Vec::new();
    for block in blocks {
        ui.take_handle(HandleStep::Grab(block));
        assert_eq!(ui.block_ghost(), None, "no move yet");
        ui.take_handle(HandleStep::Over(at(600.0, 400.0)));
        let ghost = ui.block_ghost().expect("a drag in progress");
        assert_eq!(ghost.at, at(600.0, 400.0));
        let [(place, (_, height))] = ghost.from.as_slice() else {
            panic!("one veil over the block, {:?}", ghost.from);
        };
        let middle = middle(&ui, block);
        assert!(place.y.get() <= middle && middle <= (place.y + *height).get());
        carried.push(ghost.words);
        ui.take_handle(HandleStep::Cancel);
        assert_eq!(ui.block_ghost(), None);
    }
    let long = "word ".repeat(16);
    assert_eq!(carried, [long.as_str(), "Paragraph", "Page break"]);
}

/// `PROSE-UI-715`: Escape, or a pointer the browser takes away, ends the drag.
/// The release that follows writes nothing.
#[test]
fn a_drag_given_up_writes_nothing() {
    let (_, mut ui, blocks) = three();
    let give_up: [fn(&mut ProseUiState); 2] = [
        |ui| assert!(ui.gives_up().is_yes()),
        |ui| assert_eq!(ui.take_handle(HandleStep::Cancel), None),
    ];
    for end in give_up {
        ui.take_handle(HandleStep::Grab(blocks[0]));
        ui.take_handle(HandleStep::Over(at(600.0, 890.0)));
        assert!(ui.dragged_place().is_some());
        end(&mut ui);
        ui.take_handle(HandleStep::Over(at(600.0, 890.0)));
        assert_eq!(ui.dragged_place(), None);
        assert_eq!(ui.take_handle(HandleStep::Drop), None);
    }
}

/// `PROSE-UI-724`, `PROSE-UI-725`: a nested item shows the handle of the item
/// at the top, whose drag takes them all. No block lands inside a list item.
#[test]
fn a_nested_item_goes_with_its_top_item() {
    let mut nested = Vec::new();
    let (_, mut ui, blocks) = page(|state| {
        let style = ListStyle::Bullet;
        for text in ["top", "nested", "deep"] {
            append(state, BlockInit::ListItem { style }, text);
        }
        nested = state.root_blocks().split_off(2);
        for block in &nested {
            state.handle_command(ProseCommand::IndentList { block_id: *block });
        }
        append(state, BlockInit::Paragraph, "after");
    });
    let [top, after] = blocks[..] else {
        panic!("one item and one paragraph: {blocks:?}");
    };
    let end = middle(&ui, after);
    let beside = ui.shown_handle(Some(at(600.0, end - 25.0)));
    assert_eq!(beside.map(|shown| shown.block), Some(top));
    assert_eq!(drag(&mut ui, top, 890.0), moved(top, Some(after)));
    let start = middle(&ui, top);
    assert_eq!(drag(&mut ui, after, (start + end) / 2.0), None);
}

/// `PROSE-UI-714`: a press selects the block whole, with its nested items or
/// its cells, so the commands of the menu act on it. No bar covers the menu.
#[test]
fn the_menu_acts_on_the_whole_block() {
    let (_, mut ui, blocks) = page(|state| {
        append(state, BlockInit::Paragraph, "one");
        state.handle_command(ProseCommand::InsertTable {
            parent_id: None,
            after_id: state.root_blocks().last().copied(),
            rows: Len::<Row>::of(2),
            cols: Len::<Col>::of(2),
        });
    });
    let here = at(200.0, 300.0);
    assert_eq!(ui.take_handle(HandleStep::Menu(blocks[0], here)), None);
    assert_eq!(ui.menu_at.take(), Some(here));
    let (start, end) = ui.selection().expect("the paragraph is selected");
    assert_eq!((start.0, end.0), (blocks[0], blocks[0]));
    assert_eq!(end.1, start.1 + Len::of(3));
    assert_eq!(ui.toolbar().anchor, None);
    ui.take_handle(HandleStep::Menu(blocks[1], here));
    let cells = ui.cell_range().expect("the cells are selected");
    assert_eq!(cells.table, blocks[1]);
}

/// `PROSE-UI-724`: a block taller than the window keeps its handle in sight.
#[test]
fn a_tall_block_keeps_its_handle_in_view() {
    let long = "a paragraph longer than the window. ".repeat(300);
    let (_, mut ui, blocks) = page(|state| {
        append(state, BlockInit::Paragraph, &long);
    });
    ui.scroll_by(crate::ui::tests::down(400.0));
    let shown = ui.shown_handle(Some(at(600.0, 200.0)));
    let top = at(shown.expect("a handle").at.x.get(), 0.0);
    assert_eq!(
        shown,
        Some(ShownHandle {
            block: blocks[0],
            at: top
        })
    );
}

/// `PROSE-UI-716`: a block held at the foot of the window scrolls the page,
/// and the line follows the text that comes into view.
#[test]
fn a_block_held_at_an_edge_scrolls_the_page() {
    let long = "a paragraph of several lines. ".repeat(40);
    let (_, mut ui, blocks) = page(|state| {
        for _ in 0..12 {
            append(state, BlockInit::Paragraph, &long);
        }
    });
    ui.take_handle(HandleStep::Grab(blocks[0]));
    ui.take_handle(HandleStep::Over(at(600.0, 895.0)));
    let first = ui.dragged_place();
    let mut now = 0.0;
    for _ in 0..60 {
        now += 16.0;
        ui.tick_autoscroll(ambre_core::Instant::new(now));
    }
    assert!(ui.viewport.scroll_y.get() > 100.0);
    assert!(first.is_some() && ui.dragged_place() != first);
    ui.take_handle(HandleStep::Cancel);
    let still = ui.viewport.scroll_y;
    ui.tick_autoscroll(ambre_core::Instant::new(now + 16.0));
    assert_eq!(ui.viewport.scroll_y, still);
}
