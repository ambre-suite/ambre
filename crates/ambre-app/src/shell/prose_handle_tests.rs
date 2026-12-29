//! The handle beside a block, from the pointer to the document.

use super::prose_page::Page;
use ambre_canvas::InputEvent;
use ambre_chrome::commands::ModifierKeys;
use ambre_core::{Point, Px, View};
use ambre_prose::message::{BlockId, ProseCommand};
use leptos::prelude::GetUntracked as _;
use wasm_bindgen_test::wasm_bindgen_test;

const HANDLE: &str = ".ambre-block-handle";

/// Raise a pointer event on the handle, at a point of the canvas.
async fn pointer(page: &mut Page, kind: &str, at: Point<Px<View>>) {
    let origin = page.prose.canvas_origin.get_untracked();
    let init = web_sys::PointerEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_client_x((origin.x.get() + at.x.get()) as i32);
    init.set_client_y((origin.y.get() + at.y.get()) as i32);
    let event = web_sys::PointerEvent::new_with_event_init_dict(kind, &init).unwrap();
    page.el(HANDLE).dispatch_event(&event).unwrap();
    page.settle().await;
}

/// Rest the pointer on the `at`th block, after the empty first one, and answer the block and its place.
async fn rest(page: &mut Page, at: usize) -> (BlockId, Point<Px<View>>) {
    let block = page.state.root_blocks()[at];
    let point = page.point_of(block, 1);
    page.raise(InputEvent::PointerMove { at: point }).await;
    page.sent.clear();
    (block, point)
}

/// Whether the page shows the handle.
fn shown(page: &Page) -> bool {
    page.all(HANDLE).iter().any(|el| {
        let style = web_sys::window().unwrap().get_computed_style(el);
        let style = style.unwrap().unwrap();
        style.get_property_value("visibility").unwrap() == "visible"
    })
}

/// The height the page gives the handle.
fn top(page: &Page) -> f32 {
    let top = page.el(HANDLE).style().get_property_value("top").unwrap();
    top.trim_end_matches("px").parse().unwrap()
}

/// How many moves the page asked for.
fn moves(page: &Page) -> usize {
    let asked = |command: &&ProseCommand| matches!(command, ProseCommand::MoveBlock { .. });
    page.sent.iter().filter(asked).count()
}

async fn four() -> Page {
    Page::with(&["one", "two", "three", "four"]).await
}

/// `PROSE-UI-724`: the handle follows the pointer from block to block, and
/// typing hides it until the pointer moves.
#[wasm_bindgen_test]
async fn the_handle_follows_the_pointer() {
    let mut page = four().await;
    assert!(!shown(&page));
    rest(&mut page, 1).await;
    assert!(shown(&page));
    let first = top(&page);
    let (_, point) = rest(&mut page, 3).await;
    let now = top(&page);
    assert!(now > first);
    let origin = page.prose.canvas_origin.get_untracked();
    let y = origin.y.get() + point.y.get();
    assert!(now < y && y < now + ambre_prose::ui::block_handle::HANDLE.1.get());
    page.write("x").await;
    assert!(!shown(&page));
}

/// `PROSE-UI-725`, `PROSE-UI-726`: a drag of the handle moves the block where
/// the line stands, and a picture of it follows the pointer. One undo takes
/// the move back. The caret goes with the block.
#[wasm_bindgen_test]
async fn a_drag_moves_the_block() {
    let mut page = four().await;
    let (_, from) = rest(&mut page, 3).await;
    let to = page.point_of(page.state.root_blocks()[1], 1);
    let to = Point::new(to.x, to.y - Px::<View>::new(6.0));
    pointer(&mut page, "pointerdown", from).await;
    pointer(&mut page, "pointermove", to).await;
    assert!(page.view(|view| view.state().dragged_place().is_some()));
    page.settle().await;
    assert_eq!(page.texts(".ambre-block-ghost"), ["three"]);
    assert_eq!(page.count(".ambre-prose-band-veil"), 1, "the block fades");
    // Both lie on the paper, so they take its ink and not the one of the theme.
    for on_paper in [".ambre-block-handle", ".ambre-prose-band"] {
        let style = page.el(on_paper).get_attribute("style");
        assert!(style.is_some_and(|style| style.contains("--prose-ink")));
    }
    assert_eq!(moves(&page), 0, "a drag writes at its end alone");
    pointer(&mut page, "pointerup", to).await;
    let (moved, was) = (page.text(), "one\ntwo\nthree\nfour");
    page.write("-").await;
    assert_eq!(page.count(".ambre-block-ghost"), 0);
    let typed = page.text();
    page.press_key("z", ModifierKeys::PRIMARY).await;
    page.press_key("z", ModifierKeys::PRIMARY).await;
    assert_eq!(
        (moved.as_str(), page.text().as_str()),
        ("one\nthree\ntwo\nfour", was)
    );
    assert_eq!(typed, "one\n-three\ntwo\nfour");
}

/// `PROSE-UI-715`: Escape ends the drag, and the release writes nothing.
#[wasm_bindgen_test]
async fn escape_ends_a_drag() {
    let mut page = four().await;
    let (_, from) = rest(&mut page, 1).await;
    let to = page.point_of(page.state.root_blocks()[3], 1);
    let to = Point::new(to.x, to.y + Px::<View>::new(6.0));
    pointer(&mut page, "pointerdown", from).await;
    pointer(&mut page, "pointermove", to).await;
    page.press_key("Escape", ModifierKeys::NONE).await;
    pointer(&mut page, "pointermove", to).await;
    pointer(&mut page, "pointerup", to).await;
    assert_eq!(moves(&page), 0);
    assert!(page.view(|view| view.state().dragged_place().is_none()));
    assert_eq!(page.text(), "one\ntwo\nthree\nfour");
}

/// `PROSE-UI-716`: a block held at the foot of the window scrolls the page,
/// frame after frame, with the pointer still.
#[wasm_bindgen_test]
async fn a_drag_at_the_edge_scrolls_the_page() {
    let long = "a paragraph that fills several lines of the page, ".repeat(30);
    let texts: Vec<&str> = std::iter::once("one")
        .chain(std::iter::repeat_n(long.as_str(), 6))
        .collect();
    let mut page = Page::with(&texts).await;
    page.press_key("Home", ModifierKeys::PRIMARY).await;
    let (_, from) = rest(&mut page, 1).await;
    let height = page.view(|view| view.state().viewport.height);
    let foot = Point::new(from.x, height - Px::<View>::new(2.0));
    let scrolled = |page: &Page| page.view(|view| view.state().viewport.scroll_y);
    let start = scrolled(&page);
    pointer(&mut page, "pointerdown", from).await;
    pointer(&mut page, "pointermove", foot).await;
    page.settle_later().await;
    assert!(scrolled(&page) > start);
    pointer(&mut page, "pointercancel", foot).await;
    assert_eq!(moves(&page), 0);
}

/// `PROSE-UI-714`: a press opens the menu of the block, and each entry acts
/// on that block, wherever the caret was. One undo gives a deleted block back.
#[wasm_bindgen_test]
async fn a_press_opens_the_menu_of_the_block() {
    let mut page = four().await;
    let (_, at) = rest(&mut page, 3).await;
    pointer(&mut page, "pointerdown", at).await;
    pointer(&mut page, "pointerup", at).await;
    assert_eq!(
        page.menu(),
        ["Move up", "Move down", "Copy", "Delete block"]
    );
    page.choose_in_menu("Move up").await;
    let up = page.text();
    rest(&mut page, 1).await;
    pointer(&mut page, "pointerdown", at).await;
    pointer(&mut page, "pointerup", at).await;
    page.choose_in_menu("Delete block").await;
    let gone = page.text();
    page.press_key("z", ModifierKeys::PRIMARY).await;
    assert_eq!((page.text(), up.lines().count()), (up.clone(), 4));
    assert_eq!(gone.lines().count(), 3);
}

/// `PROSE-UI-714`: the right button still opens the menu of the page.
#[wasm_bindgen_test]
async fn the_page_keeps_its_own_menu() {
    let mut page = four().await;
    let (_, at) = rest(&mut page, 1).await;
    pointer(&mut page, "pointerdown", at).await;
    pointer(&mut page, "pointerup", at).await;
    page.press_key("Escape", ModifierKeys::NONE).await;
    page.right_press(at).await;
    assert!(
        page.menu().contains(&"Paste".to_owned()),
        "{:?}",
        page.menu()
    );
    assert!(!page.menu().contains(&"Delete block".to_owned()));
}

/// `PROSE-UI-724`: a reader sees no handle.
#[wasm_bindgen_test]
async fn a_reader_sees_no_handle() {
    let mut page = four().await;
    page.give_role(ambre_bus::Role::Viewer).await;
    rest(&mut page, 1).await;
    assert!(!shown(&page));
}
