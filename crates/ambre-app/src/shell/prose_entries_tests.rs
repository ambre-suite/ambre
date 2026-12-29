//! What each entry of a text document does, from the press to the document.
//!
//! Each test starts from the real control, menu entry, key or wheel. It ends
//! on what the document holds or on what the page shows.

use super::page::wait;
use super::prose_page::{Page, append};
use ambre_bus::interop::InteropRequest;
use ambre_canvas::InputEvent;
use ambre_chrome::commands::ModifierKeys;
use ambre_client_core::dictionary::SpellWord;
use ambre_core::index::Len;
use ambre_core::{TimeSpan, Validated};
use ambre_prose::logic::gestures;
use ambre_prose::message::{
    BlockId, BlockInit, BlockType, DropCapPosition, ProseCommand, SpellingCommand,
};
use leptos::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;

/// The blocks of the document after the empty one it opens on.
fn blocks(page: &Page) -> Vec<BlockId> {
    page.state.root_blocks().into_iter().skip(1).collect()
}

/// A delta of a trackpad, in pixels.
fn pixels(dx: f64, dy: f64) -> ambre_draw::WheelDelta {
    use ambre_draw::{WheelAmount, WheelDelta, WheelDeltaMode};
    let by = ambre_core::Vector::new(WheelAmount::new(dx), WheelAmount::new(dy));
    WheelDelta::new(by, WheelDeltaMode::Pixel)
}

/// The marks of `block`, as the document writes them.
fn marks(page: &Page, block: &BlockId) -> String {
    format!("{:?}", page.state.marks_of(block))
}

/// `PROSE-UI-449`, `PROSE-FEAT-390`: the controls of the drop cap set its
/// place, its lines and its font on the paragraph of the caret. None takes the
/// letter off.
#[wasm_bindgen_test]
async fn the_drop_cap_controls_write_the_place_the_lines_and_the_font() {
    let mut page = Page::with(&["Hello world"]).await;
    page.press_key("End", PRIMARY).await;
    let block = blocks(&page)[0];
    page.press_control("Dropped").await;
    let cap = page.state.drop_cap_of(&block).expect("a drop cap");
    assert_eq!(cap.position, DropCapPosition::Dropped);
    page.choose("Drop cap lines", "4").await;
    page.choose("Drop cap font", "Monospace").await;
    let cap = page.state.drop_cap_of(&block).expect("a drop cap");
    assert_eq!(cap.lines.get(), 4);
    assert!(cap.font.is_some(), "{cap:?}");
    page.press_control("In margin").await;
    let cap = page.state.drop_cap_of(&block).expect("a drop cap");
    assert_eq!(cap.position, DropCapPosition::InMargin);
    page.press_control("None").await;
    assert_eq!(page.state.drop_cap_of(&block), None);
}

/// `CHROME-713`: Undo and Redo of the header walk the edits of the text. Each
/// is off while the history holds no step for it, and a reader has none.
#[wasm_bindgen_test]
async fn undo_and_redo_of_the_header_walk_the_text() {
    const UNDO: &str = ".ambre-header-history [aria-label='Undo']";
    const REDO: &str = ".ambre-header-history [aria-label='Redo']";
    let mut page = Page::with(&["Hello"]).await;
    let off = |page: &Page, selector: &str| page.el(selector).has_attribute("disabled");
    page.press_key("End", PRIMARY).await;
    page.write(" all").await;
    let (before, after) = ("Hello", "Hello all");
    let shows = |page: &Page, text: &str| page.text().trim() == text;
    assert!(shows(&page, after), "{}", page.text());
    assert!(!off(&page, UNDO) && off(&page, REDO));
    page.press_on(UNDO).await;
    assert!(shows(&page, before), "{}", page.text());
    assert!(!off(&page, REDO));
    page.press_on(REDO).await;
    assert!(shows(&page, after), "{}", page.text());
    page.give_role(ambre_bus::Role::Viewer).await;
    assert!(page.all(".ambre-header-history").is_empty(), "a reader");
}

/// `PROSE-UI-190`: the size and the colour picked in the panel land on the
/// whole selection, over two paragraphs.
#[wasm_bindgen_test]
async fn the_size_and_the_colour_controls_mark_the_whole_selection() {
    let mut page = Page::with(&["Hello", "world"]).await;
    page.press_key("a", PRIMARY).await;
    page.choose("Font size", "24").await;
    page.press_control("Text colour").await;
    page.press_on(".ambre-color-popover [aria-label='#4472c4']")
        .await;
    for block in blocks(&page) {
        let marks = marks(&page, &block);
        assert!(marks.contains("24") && marks.contains("4472c4"), "{marks}");
    }
}

/// `PROSE-UI-588`, `PROSE-UI-589`: each heading chord sets its level on both
/// paragraphs selected, and the same chord gives the body back. One undo takes
/// it back. The style list of the bar and the palette show the chord.
#[wasm_bindgen_test]
async fn the_heading_chords_set_a_level_and_give_the_body_back() {
    use ambre_prose::message::HeadingLevel::{H1, H2, H3, H4, H5, H6};
    use ambre_prose::message::ParagraphKind;
    let mut page = Page::with(&["Hello", "world"]).await;
    let blocks = blocks(&page);
    page.press_key("a", PRIMARY).await;
    let kinds = |page: &Page| -> Vec<_> {
        let of = |block| page.state.paragraph_kind_of(block);
        blocks.iter().filter_map(of).collect()
    };
    let levels = [
        ("1", H1),
        ("2", H2),
        ("3", H3),
        ("4", H4),
        ("5", H5),
        ("6", H6),
    ];
    for (digit, level) in levels {
        let heading = ParagraphKind::Heading(level);
        page.press_key(digit, ModifierKeys::PRIMARY_ALT).await;
        assert_eq!(kinds(&page), [heading; 2], "Ctrl+Alt+{digit}");
        page.press_key(digit, ModifierKeys::PRIMARY_ALT).await;
        assert_eq!(kinds(&page), [ParagraphKind::Body; 2], "{digit} again");
        page.press_key("z", PRIMARY).await;
        assert_eq!(kinds(&page), [heading; 2], "one undo of {digit}");
    }
    let rows = page.texts(".ambre-select-option");
    for digit in ["1", "2", "3"] {
        let row = format!("Heading {digit}");
        let shown = rows.iter().find(|text| text.starts_with(&row));
        let shown = shown.expect("a row of the style list");
        assert!(shown.contains(&format!("Ctrl+Alt+{digit}")), "{shown}");
    }
    page.choose_in_palette("Heading 5").await;
    assert_eq!(kinds(&page), [ParagraphKind::Heading(H5); 2], "the palette");
}

/// `PROSE-FEAT-461`: the copy chord takes the format of the first text, and a
/// second selection made with the keys takes it.
#[wasm_bindgen_test]
async fn a_format_copied_with_its_chord_lands_on_a_second_text() {
    let mut page = Page::with(&["Hello", "world"]).await;
    page.press_key("End", PRIMARY).await;
    page.press_key("ArrowUp", NONE).await;
    page.press_key("Home", NONE).await;
    page.press_key("End", ModifierKeys::SHIFT).await;
    page.press_key("b", PRIMARY).await;
    page.press_key("c", ModifierKeys::PRIMARY_ALT).await;
    page.press_key("End", PRIMARY).await;
    page.press_key("Home", ModifierKeys::SHIFT).await;
    page.press_key("v", ModifierKeys::PRIMARY_ALT).await;
    let [first, second] = blocks(&page)[..] else {
        panic!("two paragraphs");
    };
    assert_eq!(
        marks(&page, &second).replace("world", "Hello"),
        marks(&page, &first)
    );
    assert!(marks(&page, &second).contains("\"b\""));
}

/// Put the caret in the first cell of a table of two rows and two columns
/// that holds `a`, `b`, `c` and `d`.
async fn table_page() -> (Page, BlockId) {
    let mut page = Page::of(|state| {
        let after_id = state.root_blocks().last().copied();
        let _ = state.handle_command(ProseCommand::InsertTable {
            parent_id: None,
            after_id,
            rows: Len::new(2),
            cols: Len::new(2),
        });
    })
    .await;
    let table = blocks(&page)
        .into_iter()
        .find(|block| page.state.block_type_of(block) == Some(BlockType::Table))
        .expect("a table");
    page.press_key("ArrowDown", NONE).await;
    for (at, letter) in ["a", "b", "c", "d"].into_iter().enumerate() {
        if at > 0 {
            page.press_key("Tab", NONE).await;
        }
        page.raise(InputEvent::Text {
            text: letter.into(),
        })
        .await;
    }
    for _ in 0..3 {
        page.press_key("Tab", ModifierKeys::SHIFT).await;
    }
    page.press_key("ArrowLeft", NONE).await;
    page.sent.clear();
    (page, table)
}

/// The texts of the cells of `table`, row by row.
fn grid(page: &Page, table: &BlockId) -> Vec<Vec<String>> {
    let text = |cell: &BlockId| {
        let texts = page.state.child_blocks(cell);
        let texts = texts.iter().filter_map(|block| page.state.text_of(block));
        texts.collect::<Vec<_>>().join("|")
    };
    let rows = page.state.child_blocks(table);
    rows.iter()
        .map(|row| page.state.child_blocks(row).iter().map(text).collect())
        .collect()
}

/// `PROSE-FEAT-412`, `PROSE-FEAT-413`, `PROSE-UI-479`: the insert entries of the
/// menu add a row and a column at the caret.
#[wasm_bindgen_test]
async fn the_insert_entries_of_the_table_menu_act_at_the_caret() {
    let (mut page, table) = table_page().await;
    assert_eq!(grid(&page, &table), [["a", "b"], ["c", "d"]]);
    page.choose_in_menu("Insert a row below").await;
    assert_eq!(grid(&page, &table), [["a", "b"], ["", ""], ["c", "d"]]);
    page.choose_in_menu("Insert a column to the right").await;
    assert_eq!(
        grid(&page, &table),
        [["a", "", "b"], ["", "", ""], ["c", "", "d"]]
    );
}

/// `PROSE-FEAT-414`, `PROSE-FEAT-415`, `PROSE-FEAT-489`: the delete entries of
/// the menu take out the line of the caret. The next letter lands in the cell
/// that took its place.
#[wasm_bindgen_test]
async fn a_letter_typed_after_a_row_or_a_column_is_deleted_stays_in_the_table() {
    let typed = |text: &str| InputEvent::Text { text: text.into() };
    let (mut page, table) = table_page().await;
    page.choose_in_menu("Delete row").await;
    page.raise(typed("x")).await;
    assert_eq!(grid(&page, &table), [["xc", "d"]]);
    page.press_key("Tab", NONE).await;
    // Tab selected the text of the cell, and a selection has its own menu.
    page.press_key("ArrowLeft", NONE).await;
    page.press_key("Tab", ModifierKeys::SHIFT).await;
    page.press_key("ArrowLeft", NONE).await;
    page.choose_in_menu("Delete column").await;
    page.raise(typed("y")).await;
    assert_eq!(grid(&page, &table), [["yd"]]);
}

/// `PROSE-FEAT-046`, `PROSE-FEAT-245`: the merge entry joins
/// the selected cells and the split entry of the menu gives them back.
#[wasm_bindgen_test]
async fn the_merge_entry_joins_the_selected_cells_and_the_split_entry_parts_them() {
    let (mut page, table) = table_page().await;
    page.press_key("ArrowRight", ModifierKeys::SHIFT).await;
    page.press_key("ArrowRight", ModifierKeys::SHIFT).await;
    page.choose_in_menu("Merge cells").await;
    let merged = grid(&page, &table);
    assert_eq!(merged[0][0], "a|b", "{merged:?} after {:?}", page.sent);
    page.press_key("ArrowLeft", NONE).await;
    page.press_key("ContextMenu", NONE).await;
    page.press_labelled(".ambre-ctx-item", "Unmerge").await;
    page.press_key("ContextMenu", NONE).await;
    page.press_labelled(".ambre-ctx-item", "Insert a column to the right")
        .await;
    let widened = grid(&page, &table);
    assert_eq!(widened, [["a|b", "", ""], ["c", "", "d"]], "one cell again");
}

/// `PROSE-UI-479`: the menu over a cell lists the table entries with text
/// selected in it, and right after a merge, whose cells are still selected.
/// The entries of the text stay with a text.
#[wasm_bindgen_test]
async fn the_menu_of_a_cell_lists_the_table_whatever_is_selected_in_it() {
    let (mut page, table) = table_page().await;
    page.press_key("ArrowRight", ModifierKeys::SHIFT).await;
    page.press_key("ContextMenu", NONE).await;
    let shown = page.menu().join(" ");
    for entry in [
        "Cut",
        "Bold",
        "Insert a row below",
        "Unmerge",
        "Delete table",
    ] {
        assert!(shown.contains(entry), "no {entry} in {shown}");
    }
    page.press_labelled(".ambre-ctx-item", "Insert a row below")
        .await;
    assert_eq!(grid(&page, &table), [["a", "b"], ["", ""], ["c", "d"]]);

    let (mut page, _) = table_page().await;
    page.press_key("ArrowRight", ModifierKeys::SHIFT).await;
    page.press_key("ArrowRight", ModifierKeys::SHIFT).await;
    page.choose_in_menu("Merge cells").await;
    page.sent.clear();
    page.choose_in_menu("Unmerge").await;
    let unmerges = |sent: &&ProseCommand| matches!(sent, ProseCommand::UnmergeTableCell { .. });
    assert_eq!(page.sent.iter().filter(unmerges).count(), 1);
}

/// `PROSE-UI-597`: a peer types in an empty cell as the user merges it. The
/// page says that text is hidden, and the entry it names shows the text.
#[wasm_bindgen_test]
async fn a_text_hidden_under_a_merge_is_told_and_the_split_entry_shows_it() {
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
    let table = blocks(&page)
        .into_iter()
        .find(|block| page.state.block_type_of(block) == Some(BlockType::Table))
        .expect("a table");
    let mut peer = ambre_prose::logic::ProseState::with_peer(ambre_core::PeerId::new(3)).unwrap();
    let _ = peer.import_snapshot(&page.state.export_snapshot()).unwrap();
    page.press_key("ArrowDown", NONE).await;
    page.press_key("ArrowRight", ModifierKeys::SHIFT).await;
    page.choose_in_menu("Merge cells").await;

    let row = peer.child_blocks(&table)[0];
    let cell = peer.child_blocks(&row)[1];
    let typed = peer.handle_command(ProseCommand::InsertText {
        block_id: peer.child_blocks(&cell)[0],
        pos: ambre_core::index::Pos::new(0),
        text: "late".to_owned(),
    });
    let told = page.state.apply_remote(&typed.update.expect("a delta"));
    page.answer(told);
    page.settle().await;
    let toasts = page.texts(".ambre-toast").join(" ");
    assert!(
        toasts.contains("hidden under a merged cell"),
        "{toasts} {:?}",
        page.sent
    );

    // The caret goes into the second cell, which shows its text again.
    page.choose_in_menu("Unmerge").await;
    page.press_key("ArrowRight", NONE).await;
    page.raise(InputEvent::Text { text: "!".into() }).await;
    assert_eq!(grid(&page, &table), [["", "late!"]]);
}

/// `PROSE-FEAT-119`, `PROSE-FEAT-124`, `PROSE-FEAT-126`: the status bar counts
/// the words of the document opened. It counts those typed once, after the
/// typing stops. The pages are those of the new layout.
#[wasm_bindgen_test]
async fn the_status_bar_counts_the_document_opened_then_what_is_typed() {
    let typed = |text: &str| InputEvent::Text { text: text.into() };
    let bar = |page: &Page| page.texts(".ambre-statusbar").join(" ");
    let mut page = Page::with(&["Hello world"]).await;
    wait(600).await;
    page.settle().await;
    assert!(bar(&page).contains("2 words"), "{}", bar(&page));
    page.press_key("End", PRIMARY).await;
    page.sent.clear();
    page.hold_clock();
    page.raise(typed(" again")).await;
    page.raise(typed(&" word".repeat(900))).await;
    let shown = bar(&page);
    assert!(shown.contains("2 words"), "{shown}");
    page.pass(TimeSpan::new(600.0)).await;
    let shown = bar(&page);
    assert!(shown.contains("903 words"), "{shown}");
    assert!(!shown.contains("of 1"), "{shown}");
    let recounts = page
        .sent
        .iter()
        .filter(|c| matches!(c, ProseCommand::CountWords));
    assert_eq!(recounts.count(), 1);
}

/// `CHROME-241`, `PROSE-FEAT-508`, `PROSE-FEAT-516`: the head of the panel
/// counts every word Ctrl with A selects, past the pages the view holds. One
/// question leaves for it.
#[wasm_bindgen_test]
async fn the_panel_counts_a_selection_past_the_pages_in_view() {
    let mut page = Page::with(&["three small words"; 600]).await;
    let head = |page: &Page| page.texts(".ambre-ctx-subtitle").join(" ");
    page.press_key("Home", PRIMARY).await;
    page.sent.clear();
    page.hold_clock();
    page.press_key("a", PRIMARY).await;
    assert_eq!(head(&page), "\u{2026}", "the count is on its way");
    page.pass(TimeSpan::new(300.0)).await;
    assert_eq!(head(&page), "1,800 words");
    let asked = page
        .sent
        .iter()
        .filter(|c| matches!(c, ProseCommand::CountSelection { .. }));
    assert_eq!(asked.count(), 1);
}

/// `PROSE-FEAT-518`, `PROSE-FEAT-519`, `PROSE-FEAT-520`, `PROSE-FEAT-521`.
/// Ctrl with A counts the selection in the status bar and in the live region.
/// The head of the menu a phone shows as a sheet has it too. A reader gets
/// them all.
#[wasm_bindgen_test]
async fn a_selection_shows_its_count_in_every_place_to_a_reader_too() {
    let mut page = Page::with(&["Hello wide world"]).await;
    wait(600).await;
    page.settle().await;
    page.give_role(ambre_bus::Role::Viewer).await;
    let head = |page: &Page| {
        let of = |part: &str| page.texts(part).join(" ");
        (of(".ambre-ctx-title"), of(".ambre-ctx-subtitle"))
    };
    let read = ("Document".to_owned(), "read only".to_owned());
    assert_eq!(head(&page), read);
    page.press_key("a", PRIMARY).await;
    wait(300).await;
    page.settle().await;
    let bar = page.texts(".ambre-statusbar").join(" ");
    assert!(bar.contains("3 of 3 words"), "{bar}");
    assert!(bar.contains("16 of 16 characters"), "{bar}");
    let counted = ("Selection".to_owned(), "3 words".to_owned());
    assert_eq!(head(&page), counted);
    let said = page.texts(".ambre-a11y-live").join(" ");
    assert!(said.contains("Selection: 3 words, 16 characters"), "{said}");
    let block = *page.state.root_blocks().last().expect("the text");
    page.right_press(page.point_of(block, 3)).await;
    let sheet = page.texts(".ambre-ctx-sheet-count").join(" ");
    assert_eq!(sheet, "3 words, 16 characters");
    page.press_key("Escape", NONE).await;
    page.press_key("ArrowRight", NONE).await;
    page.settle().await;
    let bar = page.texts(".ambre-statusbar").join(" ");
    assert!(bar.contains("3 words") && !bar.contains(" of 3 "), "{bar}");
    assert_eq!(head(&page), read);
}

/// `PROSE-082`: a new orientation picked in the panel lays the whole document
/// out again on the new page.
#[wasm_bindgen_test]
async fn an_orientation_picked_in_the_panel_lays_the_document_out_again() {
    let mut page = Page::with(&["Hello world"]).await;
    let width = |page: &Page| page.prose.page.get_untracked().map(|p| p.width);
    let portrait = width(&page);
    page.press_control("Landscape").await;
    assert!(width(&page) > portrait, "{:?}", width(&page));
}

/// `PROSE-UI-064`, `PROSE-UI-065`, `PROSE-UI-458`: the ruler
/// shows the paragraph the arrows reach, and follows a zoom key and the wheel.
#[wasm_bindgen_test]
async fn the_ruler_follows_the_caret_a_zoom_key_and_the_wheel() {
    let text = "Hello world ".repeat(600);
    let mut page = Page::with(&["one", "two", &text]).await;
    page.press_labelled(".statusbar-toggle", "Ruler").await;
    page.press_key("Home", PRIMARY).await;
    page.press_key("ArrowDown", NONE).await;
    page.press_control("Left indent: more").await;
    let ruler = |page: &Page| page.prose.ruler.get_untracked();
    let indented = ruler(&page).indent_left;
    page.press_key("ArrowDown", NONE).await;
    assert!(ruler(&page).indent_left < indented);
    page.press_key("ArrowUp", NONE).await;
    assert_eq!(ruler(&page).indent_left, indented);
    let before = ruler(&page);
    page.press_key("=", PRIMARY).await;
    let zoomed = ruler(&page);
    assert!(zoomed.point_width > before.point_width);
    assert!(zoomed.content_width > before.content_width);
    page.raise(InputEvent::Wheel {
        delta: pixels(0.0, 400.0),
        mods: NONE,
    })
    .await;
    assert!(ruler(&page).sheet_top < zoomed.sheet_top);
}

/// `PROSE-UI-428`, `PROSE-UI-297`, `PROSE-FEAT-339`: the label and the status
/// bar name the page the caret reaches,
/// and leaves with the page breaks.
#[wasm_bindgen_test]
async fn the_page_label_follows_the_caret_and_leaves_with_the_page_breaks() {
    let text = "Hello world ".repeat(900);
    let mut page = Page::with(&[&text]).await;
    let label = |page: &Page| page.prose.page_label.get_untracked().map(|l| l.page.get());
    page.press_key("Home", PRIMARY).await;
    let bar = |page: &Page| page.texts(".ambre-statusbar").join(" ");
    assert_eq!(label(&page), Some(0));
    assert!(bar(&page).contains("page 1 of"), "{}", bar(&page));
    page.press_key("End", PRIMARY).await;
    assert!(label(&page) > Some(0), "{:?}", label(&page));
    page.press_labelled(".statusbar-toggle", "Page breaks")
        .await;
    assert_eq!(label(&page), None);
}

/// Give the canvas `width` by `height` pixels, as a window that changes does.
async fn resize(page: &mut Page, width: u32, height: u32) {
    let size = ambre_core::Size::new(ambre_core::Px::new(width), ambre_core::Px::new(height));
    page.view(|view| view.resize(size));
    page.settle().await;
}

/// `PROSE-UI-251`: a wheel tilted sideways reaches the right edge of a page
/// zoomed wider than the canvas, and stops there.
#[wasm_bindgen_test]
async fn a_sideways_wheel_reaches_the_edge_of_a_page_wider_than_the_canvas() {
    let mut page = Page::with(&["Hello world"]).await;
    let left = |page: &Page| page.prose.ruler.get_untracked().sheet_left;
    for _ in 0..8 {
        page.press_key("=", PRIMARY).await;
    }
    let mut edges = vec![left(&page)];
    for _ in 0..3 {
        page.raise(InputEvent::Wheel {
            delta: pixels(5_000.0, 0.0),
            mods: NONE,
        })
        .await;
        edges.push(left(&page));
    }
    assert!(edges[1] < edges[0], "{edges:?}");
    assert_eq!(edges[2], edges[3], "it stops at the edge");
    let ruler = page.prose.ruler.get_untracked();
    assert!(
        ruler.sheet_left + ruler.sheet_width <= ruler.canvas_width,
        "{ruler:?}"
    );
}

/// `PROSE-UI-299`, `PROSE-UI-356`, `PROSE-UI-357`, `PROSE-UI-359`,
/// `PROSE-UI-360`: on a canvas narrower than the page, a letter typed keeps the
/// zoom and the text reads as one flow. A press lands in its text, and a zoom
/// key breaks the lines again. A new width keeps the line the wheel brought to
/// the top. A wide canvas shows the pages again. No gesture writes.
#[wasm_bindgen_test]
async fn a_narrow_canvas_reads_a_flow_through_each_gesture() {
    let text = "Hello world ".repeat(20);
    let texts = vec![text.as_str(); 60];
    let mut page = Page::with(&texts).await;
    resize(&mut page, 370, 700).await;
    page.raise(InputEvent::Text { text: "x".into() }).await;
    page.sent.clear();
    let flow = |page: &Page| page.view(|view| view.state().shown_flow());
    let first = flow(&page).expect("a flow");
    assert_eq!(page.zoom.get_untracked(), ambre_core::Scale::ONE);
    page.press_at(
        ambre_core::Point::new(ambre_core::Px::new(185.0), ambre_core::Px::new(300.0)),
        ambre_canvas::PointerButton::Primary,
    )
    .await;
    let caret = page.view(|view| view.state().cursor).expect("a caret");
    assert!(caret.offset.get() > 0, "{caret:?}");
    page.press_key("=", PRIMARY).await;
    let zoomed = flow(&page).expect("a flow");
    assert!(zoomed < first, "{zoomed:?} {first:?}");
    page.press_key("0", PRIMARY).await;
    page.raise(InputEvent::Wheel {
        delta: pixels(0.0, 4_000.0),
        mods: NONE,
    })
    .await;
    use ambre_draw::HitTest;
    let top_left = ambre_core::Point::new(ambre_core::Px::new(60.0), ambre_core::Px::new(2.0));
    let top = |page: &Page| page.view(|view| view.state().hit_test(top_left).map(|hit| hit.0));
    let before = top(&page);
    resize(&mut page, 700, 370).await;
    assert!(flow(&page) > Some(first));
    assert_eq!(top(&page), before);
    resize(&mut page, 1200, 800).await;
    assert_eq!(flow(&page), None);
    assert_eq!(top(&page), before);
    let writes = page
        .sent
        .iter()
        .filter(|c| format!("{c:?}").contains("Insert"));
    assert_eq!(writes.count(), 0, "{:?}", page.sent);
}

/// `PROSE-UI-464` to `PROSE-UI-466`, `PROSE-UI-248`: a primary press on
/// an underlined word opens nothing, and a secondary one opens the menu on its
/// group. The group names the suggestions that arrive, and each row sends its
/// command.
#[wasm_bindgen_test]
async fn the_spelling_menu_shows_its_suggestions_and_sends_the_row_pressed() {
    use ambre_prose::message::ProseEvent;
    let mut page = Page::with(&["teh cat", "after"]).await;
    let block = blocks(&page)[0];
    let range = ambre_core::index::Span::from_usize_range(0..3);
    let mark = ProseEvent::Misspelled {
        block_id: block,
        ranges: vec![range],
    };
    page.answer(vec![mark]);
    page.settle().await;
    let at = page.point_of(block, 1);
    let at = ambre_core::Point::new(at.x, at.y - ambre_core::Px::new(4.0));
    page.press_at(at, ambre_canvas::PointerButton::Primary)
        .await;
    assert!(page.menu().is_empty(), "a primary press opens nothing");
    page.right_press(at).await;
    // This document has checked no word, so its first answer holds nothing.
    assert_eq!(page.menu()[0], "No suggestions");
    let answer = |words: &[&str]| ProseEvent::SpellingSuggestions {
        block_id: block,
        range,
        suggestions: words
            .iter()
            .map(|word| Validated::<SpellWord>::parse(*word).unwrap())
            .collect(),
    };
    page.answer(vec![answer(&["the", "ten"])]);
    page.settle().await;
    assert_eq!(
        page.menu()[..5],
        ["the", "ten", "Ignore all", "Add to dictionary", "Cut"]
    );
    page.press_labelled(".ambre-ctx-item", "the").await;
    for row in ["Ignore all", "Add to dictionary"] {
        page.right_press(at).await;
        page.press_labelled(".ambre-ctx-item", row).await;
    }
    let picks = page.sent.iter().filter_map(|command| match command {
        ProseCommand::Spelling(SpellingCommand::CorrectSpelling {
            range: at,
            replacement,
            ..
        }) => Some((replacement.as_str().to_owned(), *at)),
        ProseCommand::Spelling(SpellingCommand::IgnoreSpelling { range: at, .. }) => {
            Some(("ignore".to_owned(), *at))
        }
        ProseCommand::Spelling(SpellingCommand::AddToDictionary { range: at, .. }) => {
            Some(("add".to_owned(), *at))
        }
        _ => None,
    });
    let expected = ["the", "ignore", "add"].map(|pick| (pick.to_owned(), range));
    assert_eq!(picks.collect::<Vec<_>>(), expected);
}

/// `PROSE-IO-027`: the import entry of the palette opens the picker, and the
/// file picked leaves as one import.
#[wasm_bindgen_test]
async fn the_import_entry_sends_the_file_picked() {
    let mut page = Page::with(&["Hello world"]).await;
    let picker = super::page::Picker::answering(b"# Title\n\nText\n");
    page.choose_in_palette("Import a file...").await;
    page.settle_later().await;
    assert!(picker.accept().contains(".md"));
    let imports = page.sent.iter().filter_map(|command| match command {
        ProseCommand::Interop(InteropRequest::Import(import)) => Some(import.data.as_bytes()),
        _ => None,
    });
    assert_eq!(imports.collect::<Vec<_>>(), [b"# Title\n\nText\n"]);
}

/// `PROSE-IO-028`, `PROSE-IO-017`: the save entry and the export entry of the
/// palette each ask for their file, and the document stays as it is.
#[wasm_bindgen_test]
async fn the_save_and_the_export_entries_ask_for_their_file() {
    use ambre_prose::message::ExportFormat;
    let mut page = Page::with(&["Hello world"]).await;
    let before = page.state.export_snapshot();
    page.choose_in_palette("Save to a file (.ambre").await;
    page.choose_in_palette("Export to Markdown").await;
    let asked = page.sent.iter().filter_map(|command| match command {
        ProseCommand::Interop(InteropRequest::Export(format)) => Some(format),
        _ => None,
    });
    assert!(matches!(
        asked.collect::<Vec<_>>()[..],
        [ExportFormat::Ambre, ExportFormat::Markdown]
    ));
    assert_eq!(page.state.export_snapshot().as_bytes(), before.as_bytes());
}

/// `PROSE-FEAT-007`: a letter typed at the end of bold text is bold. One typed
/// at the end of a link is no part of it.
#[wasm_bindgen_test]
async fn a_letter_typed_at_the_end_of_a_mark_follows_the_registry() {
    let typed = || InputEvent::Text { text: "x".into() };
    let mut page = Page::with(&["Hello"]).await;
    page.press_key("a", PRIMARY).await;
    page.press_key("b", PRIMARY).await;
    page.press_key("End", PRIMARY).await;
    page.raise(typed()).await;
    let bold = marks(&page, &blocks(&page)[0]);
    assert!(bold.contains("Hellox") && bold.contains("\"b\""), "{bold}");

    let mut page = Page::of(|state| {
        let block_id = append(state, BlockInit::Paragraph, "Hello");
        let _ = state.handle_command(gestures::mark(
            block_id,
            ambre_core::index::Span::from_usize_range(0..5),
            "a".into(),
            ambre_prose::message::mark::validate_value(&"a".into(), Some("https://example.com"))
                .ok(),
        ));
    })
    .await;
    page.press_key("End", PRIMARY).await;
    page.raise(typed()).await;
    let linked = marks(&page, &blocks(&page)[0]);
    assert!(linked.contains("example.com"), "{linked}");
    assert!(!linked.contains("Hellox"), "{linked}");
}

/// `PROSE-UI-334`: over a selection made with the keys, the text bar of a
/// phone holds its seven controls, and its Bold acts on the selection.
#[wasm_bindgen_test]
async fn the_phone_text_bar_acts_on_the_selection() {
    let mut page = Page::with(&["Hello"]).await;
    page.press_key("a", PRIMARY).await;
    let bar = ".ambre-prose-text-bar button";
    assert_eq!(page.all(bar).len(), 7, "{:?}", page.texts(bar));
    page.press_on(".ambre-prose-text-bar [aria-label='Bold']")
        .await;
    assert!(marks(&page, &blocks(&page)[0]).contains("\"b\""));
}

/// `PROSE-UI-579`: a key the page has no use for stays the browser's.
#[wasm_bindgen_test]
async fn a_key_the_page_has_no_use_for_stays_the_browsers() {
    let mut page = Page::with(&["Hello world"]).await;
    let pipe = page.el(".ambre-input");
    assert!(!page.press_key_on(&pipe, "F5", NONE).await);
    assert!(!page.press_key_on(&pipe, "l", PRIMARY).await);
    assert!(page.press_key_on(&pipe, "ArrowRight", NONE).await);
}

/// `PROSE-UI-740`, `PROSE-UI-741`: Ctrl with Backspace takes the word before
/// the caret, and Ctrl with Delete the one after it. Option does the same on
/// a Mac. One undo brings each back.
#[wasm_bindgen_test]
async fn ctrl_or_option_with_backspace_or_delete_takes_a_word() {
    for held in [PRIMARY, ModifierKeys::ALT] {
        let mut page = Page::with(&["one two three"]).await;
        page.press_key("End", PRIMARY).await;
        page.press_key("Backspace", held).await;
        assert_eq!(page.text(), "one two ");
        page.press_key("z", PRIMARY).await;
        assert_eq!(page.text(), "one two three");
        page.press_key("Home", NONE).await;
        page.press_key("Delete", held).await;
        assert_eq!(page.text(), " two three");
        page.press_key("z", PRIMARY).await;
        assert_eq!(page.text(), "one two three");
    }
}
