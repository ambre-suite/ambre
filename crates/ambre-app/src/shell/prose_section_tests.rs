//! What a user does in a text document of several parts, from the gesture to
//! the document.

use super::prose_page::{Page, append};
use ambre_canvas::InputEvent;
use ambre_core::index::Pos;
use ambre_core::{Mm, PrintLength};
use ambre_prose::message::{BlockId, BlockInit, DocChar, ProseCommand, SectionEdit};
use wasm_bindgen_test::wasm_bindgen_test;

/// A page that stands, then one on its side: the paragraph of each.
async fn two_parts() -> (Page, [BlockId; 2]) {
    let mut ids = None;
    let page = Page::of(|state| {
        let first = append(state, BlockInit::Paragraph, "the first part");
        let opened = append(state, BlockInit::SectionBreak, "");
        let second = append(state, BlockInit::Paragraph, "the second part");
        state.handle_command(ProseCommand::SetSection {
            block_id: opened,
            edit: SectionEdit::Sheet {
                width: PrintLength::<Mm>::new(297.0),
                height: PrintLength::<Mm>::new(210.0),
            },
        });
        ids = Some([first, second]);
    })
    .await;
    (page, ids.expect("the document is written"))
}

/// Turn the wheel past the first page, and press in the text of the second.
async fn press_in(page: &mut Page, block: BlockId) {
    // The height of an A4 page that stands, in pixels.
    let down = 1_100.0;
    page.raise(InputEvent::Wheel {
        delta: ambre_draw::WheelDelta::pixels(ambre_core::Vector::new(
            ambre_draw::WheelAmount::new(0.0),
            ambre_draw::WheelAmount::new(down),
        )),
        mods: ambre_chrome::commands::ModifierKeys::NONE,
    })
    .await;
    let at = page.point_of(block, 4);
    page.press_at(at, ambre_canvas::PointerButton::Primary)
        .await;
}

/// `PROSE-UI-755`: the wheel brings the page of the second part, and a press
/// on its text puts the caret there.
#[wasm_bindgen_test]
async fn a_wheel_and_a_press_reach_the_page_of_the_second_part() {
    let (mut page, [_, second]) = two_parts().await;
    press_in(&mut page, second).await;
    let caret = page.view(|view| view.state().cursor).expect("a caret");
    assert_eq!(caret.block_id, second);
    assert_eq!(caret.offset, Pos::<DocChar>::new(4));
}

/// `PROSE-UI-750`, `PROSE-UI-751`: the left margin dragged on the ruler, the
/// caret in the second part, moves the margin of that part. The first part
/// keeps its own.
#[wasm_bindgen_test]
async fn a_margin_dragged_on_the_second_part_is_written_there() {
    let (mut page, [_, second]) = two_parts().await;
    page.press_labelled(".statusbar-toggle", "Ruler").await;
    press_in(&mut page, second).await;
    let before = page.state.sections();
    let edge = page.el(".ambre-ruler-edge[data-edge=\"left\"]");
    let start = edge.get_bounding_client_rect().left();
    for (kind, by) in [
        ("pointerdown", 0.0),
        ("pointermove", 40.0),
        ("pointerup", 40.0),
    ] {
        let init = web_sys::PointerEventInit::new();
        init.set_bubbles(true);
        init.set_cancelable(true);
        init.set_pointer_id(1);
        init.set_is_primary(true);
        init.set_client_x((start + by) as i32);
        let event = web_sys::PointerEvent::new_with_event_init_dict(kind, &init).unwrap();
        edge.dispatch_event(&event).unwrap();
        page.settle().await;
    }
    let after = page.state.sections();
    assert_eq!(after[0].page, before[0].page);
    assert!(after[1].page.margin_left > before[1].page.margin_left);
    assert_eq!(after[1].page.width, before[1].page.width);
}
