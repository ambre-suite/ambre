//! What a user does in a text document of several parts, from the gesture to
//! the document.

use super::prose_page::{Page, append};
use ambre_canvas::InputEvent;
use ambre_chrome::commands::ModifierKeys;
use ambre_core::index::Pos;
use ambre_core::{Bounded, Mm, PrintLength};
use ambre_prose::message::{
    BlockId, BlockInit, BlockType, DocChar, PageEdit, PageNumbering, PageStart, ProseCommand,
    SectionEdit,
};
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
            edit: SectionEdit::Page(PageEdit::Sheet {
                width: PrintLength::<Mm>::new(297.0),
                height: PrintLength::<Mm>::new(210.0),
            }),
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

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const BREAKS: &str = ".ambre-creation-bar [aria-label^='Breaks']";
const ROW: &str = ".ambre-creation-menu-list .ambre-menu-item";
const NAME: &str = ".ambre-prose-section-name";
const HEAD: &str = ".ambre-ctx-panel .ambre-ctx-subtitle";
const CHOICE: &str = ".ambre-ctx-panel [role='radio']";
const SWITCH: &str = ".ambre-switch";

/// The breaks of the document, in the order of the text.
fn breaks(page: &Page) -> Vec<BlockType> {
    let blocks = page.state.root_blocks();
    let types = blocks
        .iter()
        .filter_map(|block| page.state.block_type_of(block));
    types
        .filter(|kind| matches!(kind, BlockType::PageBreak | BlockType::SectionBreak))
        .collect()
}

/// The text of each block of the body that holds one.
fn texts(page: &Page) -> Vec<String> {
    let blocks = page.state.root_blocks();
    let held = blocks.iter().filter_map(|block| page.state.text_of(block));
    held.filter(|text| !text.is_empty()).collect()
}

/// `PROSE-UI-770`: the chord, the menu of the creation bar,
/// the slash menu and the palette each set a break at the caret. The text
/// typed next goes after it.
#[wasm_bindgen_test]
async fn each_way_in_sets_a_break_at_the_caret() {
    for (way, kind) in [
        ("chord", BlockType::PageBreak),
        ("page row", BlockType::PageBreak),
        ("section row", BlockType::SectionBreak),
        ("slash", BlockType::SectionBreak),
        ("palette", BlockType::SectionBreak),
    ] {
        let mut page = Page::with(&["one two"]).await;
        page.press_key("End", ModifierKeys::PRIMARY).await;
        page.press_key("Home", NONE).await;
        for _ in 0..4 {
            page.press_key("ArrowRight", NONE).await;
        }
        match way {
            "chord" => page.press_key("Enter", ModifierKeys::PRIMARY).await,
            "page row" | "section row" => {
                page.press_on(BREAKS).await;
                assert_eq!(page.texts(ROW), ["Page breakCtrl+Enter", "Section break"]);
                let row = if way == "page row" { "Page" } else { "Section" };
                page.press_labelled(ROW, row).await;
            }
            // The menu opens at the start of a block alone.
            "slash" => {
                page.press_key("Home", NONE).await;
                page.write("/section").await;
                page.press_key("Enter", NONE).await;
            }
            _ => page.choose_in_palette("Section break").await,
        }
        page.write("X").await;
        assert_eq!(breaks(&page), [kind], "{way}");
        let wanted: &[&str] = match way {
            "slash" => &["Xone two"],
            _ => &["one ", "Xtwo"],
        };
        assert_eq!(texts(&page), wanted, "{way}");
    }
}

/// `PROSE-UI-769`: Backspace at the start of the second section removes its
/// break, and the undo chord gives the section back with its page.
#[wasm_bindgen_test]
async fn backspace_at_the_start_of_a_section_removes_its_break() {
    let (mut page, [_, second]) = two_parts().await;
    press_in(&mut page, second).await;
    let before = page.state.sections();
    page.press_key("Home", NONE).await;
    page.press_key("Backspace", NONE).await;
    assert_eq!(page.state.sections().len(), 1);
    assert_eq!(texts(&page), ["the first part", "the second part"]);
    page.press_key("z", ModifierKeys::PRIMARY).await;
    assert_eq!(page.state.sections(), before);
}

/// `PROSE-UI-763`, `PROSE-UI-764`: the head of the panel names the section of
/// the caret. A press of Portrait turns its page, or every page once the user
/// asks for the whole document.
#[wasm_bindgen_test]
async fn the_page_section_of_the_panel_changes_the_section_of_the_caret() {
    let (mut page, [_, second]) = two_parts().await;
    press_in(&mut page, second).await;
    assert_eq!(page.texts(HEAD), ["section 2 of 2"]);
    page.press_labelled(".ambre-ctx-section-head", "Page").await;
    let widths = |page: &Page| -> Vec<f32> {
        let sections = page.state.sections();
        sections.iter().map(|part| part.page.width.get()).collect()
    };
    page.press_control("Portrait").await;
    assert_eq!(widths(&page), [210.0, 210.0]);
    page.press_control("Landscape").await;
    assert_eq!(widths(&page), [210.0, 297.0]);
    page.press_labelled(CHOICE, "Whole document").await;
    page.press_control("Portrait").await;
    assert_eq!(widths(&page), [210.0, 210.0]);
    page.press_control("Landscape").await;
    assert_eq!(widths(&page), [297.0, 297.0]);
    // The choice is of the caret here: it does not wait for its return.
    page.press_key("Home", ModifierKeys::PRIMARY).await;
    page.press_key("End", ModifierKeys::PRIMARY).await;
    page.press_control("Portrait").await;
    assert_eq!(widths(&page), [297.0, 210.0]);
}

/// `PROSE-UI-765`, `PROSE-UI-766`: a section repeats the
/// header of the one before until the user turns that off, and then has a copy
/// to change. Its page numbers start again at one, then at the number typed.
#[wasm_bindgen_test]
async fn a_section_takes_its_own_header_and_its_own_numbers() {
    let (mut page, [_, second]) = two_parts().await;
    press_in(&mut page, second).await;
    page.press_labelled(".ambre-ctx-section-head", "Page").await;
    let same = "Same as the section before";
    assert_eq!(page.texts(SWITCH), [same]);
    page.press_labelled(SWITCH, same).await;
    assert_eq!(
        page.texts(SWITCH),
        [same, "Header", "Footer", "Different first page"]
    );
    page.press_labelled(SWITCH, "Header").await;
    let shown = |page: &Page| -> Vec<bool> {
        let sections = page.state.sections();
        let of = |part: &ambre_prose::logic::document::section::Section| {
            part.bands.header_enabled.is_on()
        };
        sections.iter().map(of).collect()
    };
    assert_eq!(shown(&page), [false, true]);

    let numbers = |page: &Page| page.state.sections()[1].numbers;
    let from = |n| PageNumbering::From(Bounded::<PageStart>::saturating_from(n));
    page.press_labelled(CHOICE, "Start at").await;
    assert_eq!(numbers(&page), from(1));
    page.type_in("[aria-label='First page number']", "12").await;
    page.press_key_in("[aria-label='First page number']", "Enter", NONE)
        .await;
    assert_eq!(numbers(&page), from(12));
    page.press_labelled(CHOICE, "Continue").await;
    assert_eq!(numbers(&page), PageNumbering::Continue);
}

/// `PROSE-UI-768`, `PROSE-UI-767`: an editor reads the name of a section over
/// its first page, and a reader does not. Header names the section it enters.
#[wasm_bindgen_test]
async fn the_name_of_a_section_shows_for_who_writes() {
    let (mut page, [_, second]) = two_parts().await;
    press_in(&mut page, second).await;
    assert_eq!(page.texts(NAME), ["Section 2: A4, landscape"]);
    page.press_on(".ambre-creation-bar [aria-label='Header and footer']")
        .await;
    page.press_labelled(ROW, "Header").await;
    // The band is the one of the document, which the second section repeats.
    let frame = ".ambre-prose-band-label";
    assert_eq!(page.texts(frame), ["Header of section 1"]);
    page.press_key("Escape", NONE).await;
    page.give_role(ambre_bus::Role::Viewer).await;
    assert!(page.texts(NAME).is_empty());
}
