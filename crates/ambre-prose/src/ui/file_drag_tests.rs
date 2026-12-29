use ambre_core::index::Pos;
use ambre_core::{Payload, PeerId, Point, Px, View};

use super::FileDrag;
use crate::logic::ProseState;
use crate::logic::tests::png;
use crate::message::{BlockId, BlockInit, DocChar, DropPlace, ListStyle, ProseCommand};
use crate::ui::state::ProseUiState;
use crate::ui::tests::append;

/// The page of `fill`, laid out at its real size and in view.
fn page(fill: impl FnOnce(&mut ProseState)) -> (ProseState, ProseUiState) {
    let mut logic = ProseState::with_peer(PeerId::new(1)).expect("a document");
    logic.load_faces(&crate::logic::layout::fonts::shipped_faces());
    fill(&mut logic);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(logic.shaped_layout());
    (logic, ui)
}

/// The top and the bottom of a block on the canvas.
fn span(ui: &ProseUiState, block: BlockId) -> (f32, f32) {
    let affinity = crate::logic::layout::run::Affinity::Downstream;
    let (top, bottom) = ui
        .flow_span(block, Pos::<DocChar>::ZERO, affinity)
        .expect("the block is laid out");
    let on_canvas = |y: Px<ambre_core::Doc>| (y - ui.viewport.scroll_y).get() * ui.viewport.scale();
    (on_canvas(top), on_canvas(bottom))
}

fn over(ui: &mut ProseUiState, y: f32) -> Option<DropPlace> {
    let at = Point::new(Px::<View>::new(600.0), Px::<View>::new(y));
    assert_eq!(ui.take_file_drag(FileDrag::Over(at)), None);
    ui.file_place.map(|at| at.place)
}

/// `PROSE-UI-599`: the place is the gap nearest to the pointer. That is the
/// top of the block while the pointer is on its upper half, and its bottom
/// after. Above the text and under it, the place is beside the first and the
/// last block.
#[test]
fn a_dragged_picture_takes_the_nearest_gap_between_two_blocks() {
    let (logic, mut ui) = page(|state| {
        for text in ["one", "two"] {
            append(state, BlockInit::Paragraph, text);
        }
    });
    let blocks = logic.root_blocks();
    let (top, bottom) = span(&ui, blocks[1]);
    let cases = [
        (0.0, DropPlace::Before(blocks[0])),
        (top + 1.0, DropPlace::Before(blocks[1])),
        (bottom - 1.0, DropPlace::After(blocks[1])),
        (890.0, DropPlace::After(blocks[2])),
    ];
    for (y, place) in cases {
        assert_eq!(over(&mut ui, y), Some(place), "the pointer at {y}");
    }
    assert_eq!(ui.take_file_drag(FileDrag::Left), None);
    assert_eq!(ui.file_place, None, "the drag that leaves takes the line");
}

/// `PROSE-UI-601`: a drop sends its pictures to the place the line showed,
/// and the line leaves. A drop the page saw no drag of names no place.
#[test]
fn a_drop_lands_its_pictures_where_the_line_stood() {
    let (logic, mut ui) = page(|state| {
        append(state, BlockInit::Paragraph, "one");
    });
    let last = logic.root_blocks()[1];
    let files = vec![Payload::new(png(3, 2)), Payload::new(png(2, 3))];
    let place = over(&mut ui, 890.0);
    assert_eq!(place, Some(DropPlace::After(last)));
    for place in [place, None] {
        let sent = ui.take_file_drag(FileDrag::Pictures(files.clone()));
        let files = files.clone();
        assert_eq!(sent, Some(ProseCommand::InsertPictures { place, files }));
        assert_eq!(ui.file_place, None);
    }
}

/// `PROSE-UI-599`: a picture never parts a list item from those nested in it,
/// and neither does the line.
#[test]
fn a_picture_over_a_nested_item_lands_after_the_whole_item() {
    let mut nested = Vec::new();
    let (logic, mut ui) = page(|state| {
        let style = ListStyle::Bullet;
        for text in ["top", "nested", "deep"] {
            append(state, BlockInit::ListItem { style }, text);
        }
        nested = state.root_blocks().split_off(2);
        for nested in &nested {
            state.handle_command(ProseCommand::IndentList { block_id: *nested });
        }
        append(state, BlockInit::Paragraph, "after");
    });
    assert_eq!(logic.root_blocks().len(), 3, "two items nest");
    let (_, end) = span(&ui, nested[1]);
    for block in [nested[0], nested[1]] {
        let (above, below) = span(&ui, block);
        for y in [above + 1.0, below - 1.0] {
            assert_eq!(over(&mut ui, y), Some(DropPlace::After(nested[1])));
        }
    }
    let line = ui.file_place.expect("a line");
    let y = (ui.column.page_top_y(line.page) + ui.shaped.layout.first_part.body_top() + line.y)
        - ui.viewport.scroll_y;
    assert!((y.get() * ui.viewport.scale() - end).abs() < 1.0);
}

/// `PROSE-UI-599`: the line is drawn across the text, on the gap the picture
/// takes, two screen pixels thick at every zoom.
#[test]
fn the_line_crosses_the_text_at_the_gap() {
    let (logic, mut ui) = page(|state| {
        append(state, BlockInit::Paragraph, "one");
    });
    let block = logic.root_blocks()[1];
    assert!(lines(&mut ui).is_empty(), "no drag, no line");
    for zoom in [1.0, 2.0] {
        ui.viewport.zoom = ambre_core::Scale::new(zoom).expect("a scale");
        let (top, _) = span(&ui, block);
        assert_eq!(
            over(&mut ui, top + 1.0),
            Some(DropPlace::Before(block)),
            "zoom {zoom}"
        );
        let [line] = lines(&mut ui)[..] else {
            panic!("one line");
        };
        let scale = f64::from(ui.viewport.scale());
        assert!((line.height() * scale - 2.0).abs() < 1e-3);
        let width = f64::from(ui.shaped.layout.first_part.sheet.content_width.get());
        assert!((line.width() - width).abs() < 1e-3);
        let y = line.center().y - f64::from(ui.viewport.scroll_y.get());
        assert!((y * scale - f64::from(top)).abs() < 1.0);
    }
}

/// The accent rectangles a paint of the page draws, with no caret on it.
fn lines(ui: &mut ProseUiState) -> Vec<ambre_draw::Rect> {
    use ambre_draw::testing::{DrawOp, RecordingSurface};
    let palette = crate::ui::flow::tests::palette();
    let mut surface = RecordingSurface::new();
    ui.paint(&mut surface, &palette);
    let ops = surface.ops().iter();
    ops.filter_map(|op| match op {
        DrawOp::FillRect { rect, color } if *color == palette.accent => Some(*rect),
        _ => None,
    })
    .collect()
}
