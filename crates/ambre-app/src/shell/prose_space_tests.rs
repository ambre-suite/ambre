//! The space of a paragraph and the width of a column, from the field or the
//! drag to the document.

use super::page::el;
use super::prose_page::{Page, append};
use ambre_canvas::{InputEvent, PointerButton};
use ambre_chrome::commands::ModifierKeys;
use ambre_core::index::Len;
use ambre_core::{Point, PrintLength, Pt, Px, View};
use ambre_prose::message::{BlockInit, BlockType, ProseCommand};
use ambre_prose::ui::annotate::PageCursor;
use leptos::prelude::GetUntracked as _;
use leptos::wasm_bindgen::JsCast as _;
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const TIP: &str = ".ambre-prose-note-tip";

/// `PROSE-UI-668`, `PROSE-UI-259`: the two fields write the space above and
/// under the paragraph of the caret. The page moves the text, and one undo
/// takes the last field back.
#[wasm_bindgen_test]
async fn the_two_fields_set_the_space_of_a_paragraph() {
    let mut page = Page::with(&["One", "Two", "Three"]).await;
    page.press_key("Home", PRIMARY).await;
    page.press_key("ArrowDown", NONE).await;
    let [first, second] = [1, 2].map(|at| page.state.root_blocks()[at]);
    let space = |page: &Page| {
        let style = page.state.paragraph_style_of(&first);
        (style.space_before, style.space_after)
    };
    let points = |n: f32| Some(PrintLength::<Pt>::new(n));
    // The last paragraph takes every press under it, so the test reads the one
    // before.
    let before = page.point_of(second, 0).y;
    page.type_in(".ambre-ctx-panel [aria-label='Space before']", "12")
        .await;
    page.type_in(".ambre-ctx-panel [aria-label='Space after']", "30")
        .await;
    assert_eq!(space(&page), (points(12.0), points(30.0)));
    let after = page.point_of(second, 0).y;
    assert!(after > before, "the text moves down: {before:?} {after:?}");
    page.press_key("z", PRIMARY).await;
    assert_eq!(space(&page).0, points(12.0));
    assert_ne!(space(&page).1, points(30.0));
}

/// `PROSE-UI-737`: in a new document the field shows the 9 points the style
/// Body gives, and a step starts from them. The step stays on its paragraph.
#[wasm_bindgen_test]
async fn the_space_a_style_gives_shows_in_the_field_and_a_step_starts_from_it() {
    const AFTER: &str = ".ambre-ctx-panel [aria-label='Space after']";
    let mut page = Page::of(|state| {
        let _ = state.handle_command(ProseCommand::SeedNewDocument);
        for text in ["One", "Two"] {
            append(state, BlockInit::Paragraph, text);
        }
    })
    .await;
    page.press_key("Home", PRIMARY).await;
    page.press_key("ArrowDown", NONE).await;
    let field = || el(AFTER).unchecked_into::<web_sys::HtmlInputElement>();
    assert_eq!(field().value(), "9");
    page.press_control("Space after: more").await;
    assert_eq!(field().value(), "10");
    let stored = |page: &Page, at: usize| {
        let block = page.state.root_blocks()[at];
        page.state.paragraph_style_of(&block).space_after
    };
    let ten = Some(PrintLength::<Pt>::new(10.0));
    assert_eq!((stored(&page, 1), stored(&page, 2)), (ten, None));
    page.press_key("ArrowDown", NONE).await;
    assert_eq!(field().value(), "9");
}

/// `PROSE-UI-580`, `PROSE-UI-670`, `PROSE-UI-675`: the pointer changes over
/// the edge of a column. The drag shows the width, and the release sets it.
#[wasm_bindgen_test]
async fn a_drag_of_an_edge_shows_the_width_and_sets_it() {
    let mut page = Page::of(|state| {
        let after_id = state.root_blocks().last().copied();
        let _ = state.handle_command(ProseCommand::InsertTable {
            parent_id: None,
            after_id,
            rows: Len::new(1),
            cols: Len::new(2),
        });
    })
    .await;
    let blocks = page.state.root_blocks();
    let table = blocks
        .into_iter()
        .find(|block| page.state.block_type_of(block) == Some(BlockType::Table))
        .expect("a table");
    let row = page.state.child_blocks(&table)[0];
    let cell = page.state.child_blocks(&row)[1];
    let text = page.state.child_blocks(&cell)[0];
    // The text of the second cell starts a padding after the edge.
    let text = page.point_of(text, 0);
    let mut edge = None;
    for left in 0..30 {
        let at = Point::new(text.x - Px::<View>::new(left as f32), text.y);
        page.raise(InputEvent::PointerMove { at }).await;
        if page.prose.cursor.get_untracked() == PageCursor::ColumnEdge {
            edge = Some(at);
            break;
        }
    }
    let at = edge.expect("the pointer meets the edge");
    page.sent.clear();
    let (button, mods) = (PointerButton::Primary, NONE);
    page.raise(InputEvent::PointerDown { at, button, mods })
        .await;
    assert_eq!(page.texts(TIP).len(), 1, "the width shows at the press");
    let start = el(TIP).text_content().unwrap();
    let to = Point::new(at.x - Px::<View>::new(30.0), at.y);
    page.raise(InputEvent::PointerMove { at: to }).await;
    let shown = el(TIP).text_content().unwrap();
    assert_ne!(shown, start);
    assert!(shown.ends_with(" cm"), "{shown}");
    let resizes = |page: &Page| -> Vec<PrintLength<Pt>> {
        let sent = page.sent.iter();
        sent.filter_map(|sent| match sent {
            ProseCommand::ResizeTableCol { width, .. } => Some(*width),
            _ => None,
        })
        .collect()
    };
    assert!(resizes(&page).is_empty(), "the drag writes nothing");
    page.raise(InputEvent::PointerUp {
        at: to,
        button,
        mods,
    })
    .await;
    assert_eq!(page.count(TIP), 0);
    let widths = resizes(&page);
    assert_eq!(widths.len(), 1, "one write");
    let centimetres = widths[0].in_unit::<ambre_core::Mm>().get() / 10.0;
    assert_eq!(shown, format!("{centimetres:.1} cm").replace(".0 ", " "));
}
