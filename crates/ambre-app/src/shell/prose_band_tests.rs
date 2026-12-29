//! The headers, the footers and the page number of a text document, from the
//! press, the menu row or the key to the document.

use super::prose_page::{Page, append};
use ambre_canvas::PointerButton;
use ambre_chrome::commands::ModifierKeys;
use ambre_core::index::Pos;
use ambre_core::{Doc, Point, Px, View};
use ambre_prose::logic::document::CARRIER;
use ambre_prose::message::{Align, BlockId, BlockInit, HeaderField, HfTarget, ProseCommand};
use ambre_prose::ui::column::DocPos;
use leptos::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const FRAME: &str = ".ambre-prose-band-label";
const MENU: &str = ".ambre-creation-bar [aria-label='Header and footer']";
const ROW: &str = ".ambre-creation-menu-list .ambre-menu-item";

fn header(page: &Page) -> BlockId {
    page.state.bands().header.expect("a header")
}

fn footer(page: &Page) -> BlockId {
    page.state.bands().footer.expect("a footer")
}

/// A point of the first sheet, one inch in and `down` from its top.
fn on_sheet(page: &Page, down: f32) -> Point<Px<View>> {
    page.view(|view| {
        let state = view.state();
        let (x, y) = (Px::<Doc>::new(96.0), Px::<Doc>::new(down));
        let at = state.column.doc_to_screen(&state.viewport, Pos::ZERO, x, y);
        assert!(matches!(
            state.column.screen_to_doc(&state.viewport, at),
            DocPos::OnPage { .. }
        ));
        at
    })
}

async fn double_press(page: &mut Page, down: f32) {
    let at = on_sheet(page, down);
    page.press_at(at, PointerButton::Primary).await;
    page.press_at(at, PointerButton::Primary).await;
}

async fn enter(page: &mut Page, row: &str) {
    page.press_on(MENU).await;
    page.press_labelled(ROW, row).await;
}

/// `PROSE-UI-620`, `PROSE-UI-604`, `PROSE-UI-605`: a double press in the
/// margin writes a header, the frame names it, and Escape gives the caret
/// back to the body.
#[wasm_bindgen_test]
async fn a_double_press_in_the_margin_writes_a_header() {
    let mut page = Page::with(&["Hello"]).await;
    page.press_key("End", PRIMARY).await;
    double_press(&mut page, 20.0).await;
    assert_eq!(page.texts(FRAME), ["Header"]);
    page.write("Handbook").await;
    page.press_key("Escape", NONE).await;
    assert_eq!(page.count(FRAME), 0);
    page.write("!").await;
    assert_eq!(
        page.state.text_of(&header(&page)).as_deref(),
        Some("Handbook")
    );
    let body = page.state.root_blocks()[1];
    assert_eq!(page.state.text_of(&body).as_deref(), Some("Hello!"));
}

/// `PROSE-UI-723`: the panel offers the date in its three formats, and each
/// lands at the caret.
#[wasm_bindgen_test]
async fn the_panel_inserts_a_date_in_each_format() {
    use ambre_prose::message::DateFieldFormat::{Iso, Long, Short};
    let mut page = Page::with(&["Hello"]).await;
    enter(&mut page, "Header").await;
    page.sent.clear();
    for label in ["Long date", "Short date", "YYYY-MM-DD"] {
        page.press_labelled(".ambre-ctx-panel button", label).await;
    }
    let fields = page.sent.iter().filter_map(|command| match command {
        ProseCommand::InsertHeaderField {
            part: None, field, ..
        } => Some(*field),
        _ => None,
    });
    let dates = [Long, Short, Iso].map(HeaderField::Date);
    assert_eq!(fields.collect::<Vec<_>>(), dates);
    let text = page.state.text_of(&header(&page));
    assert_eq!(text, Some(CARRIER.to_string().repeat(3)));
}

/// `PROSE-UI-605`: the veil over the body has the colour of the sheet the
/// canvas paints, on the light ground and on the dark one.
#[wasm_bindgen_test]
async fn the_veil_has_the_colour_of_the_sheet_in_both_themes() {
    use ambre_prose::ui::paint::{DARK_GROUND_SHEET, PAPER};
    let sheet = document().create_element("style").expect("a style element");
    sheet.set_text_content(Some(include_str!("../../styles.css")));
    let head = document().head().expect("a head");
    head.append_child(&sheet).expect("the sheet attaches");
    let root = document().document_element().expect("a root");
    let mut page = Page::with(&["Hello"]).await;
    enter(&mut page, "Header").await;
    for (name, painted) in [("light", PAPER.sheet), ("dark", DARK_GROUND_SHEET)] {
        root.set_attribute("data-theme", name).expect("a theme");
        let veil = document()
            .query_selector(".ambre-prose-band-veil")
            .ok()
            .flatten()
            .expect("a veil");
        let style = window().get_computed_style(&veil).ok().flatten();
        let ground = style.and_then(|style| style.get_property_value("background-color").ok());
        let [r, g, b, _] = painted.to_rgba8().to_u8_array();
        assert_eq!(ground, Some(format!("rgb({r}, {g}, {b})")), "{name}");
    }
    root.remove_attribute("data-theme").expect("no theme");
    sheet.remove();
}

/// `PROSE-UI-602`, `CHROME-707`: the rows of the creation bar enter the
/// header and the footer of the page in view, and close the menu.
#[wasm_bindgen_test]
async fn the_menu_of_the_creation_bar_enters_the_header_and_the_footer() {
    let mut page = Page::with(&["Hello"]).await;
    for (row, text) in [("Header", "up"), ("Footer", "down")] {
        enter(&mut page, row).await;
        assert_eq!(page.texts(FRAME), [row]);
        assert_eq!(page.count(".ambre-creation-menu-list"), 0);
        page.write(text).await;
    }
    assert_eq!(page.state.text_of(&header(&page)).as_deref(), Some("up"));
    assert_eq!(page.state.text_of(&footer(&page)).as_deref(), Some("down"));
}

/// `PROSE-UI-613`: the Page number row puts the number in the footer,
/// centred, and the text typed next follows it.
#[wasm_bindgen_test]
async fn the_page_number_row_numbers_the_footer() {
    let mut page = Page::with(&["Hello"]).await;
    enter(&mut page, "Page number").await;
    assert_eq!(page.texts(FRAME), ["Footer"]);
    page.write(" -").await;
    let text = page.state.text_of(&footer(&page));
    assert_eq!(text, Some(format!("{CARRIER} -")));
    let align = page.view(|view| view.state().band_focus().map(|band| band.align));
    assert_eq!(align, Some(Align::Center));
}

/// `PROSE-UI-610`, `CHROME-709`: in a header the five entries that insert a
/// block are off, and each name says why.
#[wasm_bindgen_test]
async fn the_entries_of_a_block_are_off_in_a_header() {
    let off = ".ambre-creation-bar button:disabled:not([aria-label='Select some text first'])";
    let mut page = Page::with(&["Hello"]).await;
    page.press_key("End", PRIMARY).await;
    assert_eq!(page.count(off), 0);
    enter(&mut page, "Header").await;
    let names: Vec<_> = page
        .all(off)
        .iter()
        .filter_map(|el| el.get_attribute("aria-label"))
        .collect();
    assert_eq!(names, ["A header, a footer and a note hold text only"; 5]);
    page.press_key("Escape", NONE).await;
    assert_eq!(page.count(off), 0);
}

/// `PROSE-UI-706`: in a header, Justify writes nothing and says why, from its
/// chord and from the palette.
#[wasm_bindgen_test]
async fn justify_says_why_it_is_off_in_a_header() {
    const WHY: &str = "A header and a footer stand left, centred or right";
    let mut page = Page::with(&["Hello"]).await;
    enter(&mut page, "Header").await;
    page.sent.clear();
    page.told.clear();
    page.press_key("j", PRIMARY.with(ModifierKeys::SHIFT)).await;
    assert_eq!(page.told, [WHY]);
    page.choose_in_palette("Justify").await;
    assert_eq!(page.texts(".ambre-palette-said"), [WHY]);
    assert!(page.sent.iter().all(|command| !command.is_mutating()));
}

/// `PROSE-UI-608`, `PROSE-UI-612`: the panel names the header and its pages.
/// Its buttons insert a field at the caret and align the line.
#[wasm_bindgen_test]
async fn the_panel_of_a_header_inserts_a_field_and_aligns_it() {
    let mut page = Page::with(&["Hello"]).await;
    enter(&mut page, "Header").await;
    let panel = page.texts(".ambre-ctx-panel").join(" ");
    assert!(
        panel.contains("Header") && panel.contains("every page"),
        "{panel}"
    );
    page.press_labelled(".ambre-ctx-panel button", "Page count")
        .await;
    page.write("p").await;
    let text = page.state.text_of(&header(&page));
    assert_eq!(text, Some(format!("{CARRIER}p")));
    page.press_labelled(".ambre-ctx-panel button", "Right")
        .await;
    let align = page.view(|view| view.state().band_focus().map(|band| band.align));
    assert_eq!(align, Some(Align::Right));
}

/// `PROSE-UI-616`: the switches of the Page section show and hide the bands,
/// and give the first page its own.
#[wasm_bindgen_test]
async fn the_switches_of_the_page_section_show_the_bands() {
    let mut page = Page::with(&["Hello"]).await;
    enter(&mut page, "Header").await;
    let on = |page: &Page| -> Vec<bool> {
        page.all(".ambre-switch")
            .iter()
            .map(|el| el.get_attribute("aria-checked").as_deref() == Some("true"))
            .collect()
    };
    assert_eq!(on(&page), [true, false, false]);
    page.press_labelled(".ambre-switch", "Footer").await;
    page.press_labelled(".ambre-switch", "Different first page")
        .await;
    assert_eq!(on(&page), [true, true, true]);
    assert_eq!(page.texts(FRAME), ["Header, first page"]);
    page.press_labelled(".ambre-switch", "Header").await;
    assert_eq!(page.count(FRAME), 0);
    assert!(!page.state.bands().header_shown.is_on());
}

/// `PROSE-UI-611`: a double press by a reader writes nothing and draws no
/// frame, and the page offers no control of a band.
#[wasm_bindgen_test]
async fn a_reader_is_offered_no_band() {
    let mut page = Page::with(&["Hello"]).await;
    page.give_role(ambre_bus::Role::Viewer).await;
    double_press(&mut page, 20.0).await;
    assert_eq!(page.state.bands().header, None);
    assert_eq!((page.count(FRAME), page.count(MENU)), (0, 0));
    assert_eq!(page.count(".ambre-switch"), 0);
    let writes = page
        .sent
        .iter()
        .filter(|c| ambre_bus::Mutation::is_mutating(*c));
    assert_eq!(writes.count(), 0);
}

/// `PROSE-FEAT-495`: a page that writes dates the document once its text
/// rests. A page that only opens it dates nothing.
#[wasm_bindgen_test]
async fn a_page_that_writes_dates_the_document_once() {
    let stamps = |page: &Page| {
        let stamp = |c: &&ProseCommand| matches!(c, ProseCommand::StampModified { .. });
        page.sent.iter().filter(stamp).count()
    };
    let mut page = Page::with(&["Hello"]).await;
    super::page::wait(700).await;
    page.settle().await;
    assert_eq!(stamps(&page), 0);
    page.write("a").await;
    super::page::wait(700).await;
    page.settle_later().await;
    assert_eq!(stamps(&page), 1);
}

/// `PROSE-FEAT-487`: the title field draws the name of the document, and a
/// rename shows on the page with no edit of the document.
#[wasm_bindgen_test]
async fn a_rename_reaches_the_title_field() {
    let mut page = Page::of(|state| {
        let _ = append(state, BlockInit::Paragraph, "Hello");
        let _ = state.handle_command(ProseCommand::SetHeaderEnabled {
            shown: ambre_prose::message::BandState::On,
        });
        let _ = state.handle_command(ProseCommand::InsertHeaderField {
            part: None,
            field: HeaderField::Title,
            target: HfTarget::Regular,
            pos: Pos::ZERO,
        });
    })
    .await;
    let name = ambre_core::Validated::parse("Workshop").ok();
    page.prose.name.set(name.clone());
    page.settle().await;
    let told = page.sent.iter().any(
        |command| matches!(command, ProseCommand::SetDocumentName { name: told } if *told == name),
    );
    assert!(told, "{:?}", page.sent);
    let drawn = page.view(|view| {
        let id = ambre_prose::logic::outcome::tree_id(header(&page));
        let shaped = &view.state().shaped;
        shaped.band_pages[&(id, Pos::ZERO)].run.data().len()
    });
    assert_eq!(drawn.get(), 8);
}

/// `PROSE-IO-191`: the title of a file read into a document with no name is
/// asked as its name, once.
#[wasm_bindgen_test]
async fn the_title_of_a_file_names_a_document_with_no_name() {
    let mut page = Page::with(&["Hello"]).await;
    let title: ambre_core::Validated<ambre_core::Name> =
        ambre_core::Validated::parse("Handbook").unwrap();
    page.answer(vec![ambre_prose::ProseEvent::FileTitled {
        title: title.clone(),
    }]);
    page.settle().await;
    assert_eq!(page.names, [title]);
}

/// `PROSE-UI-617`: the bar of a phone inserts a field, turns the alignment
/// and goes back to the text.
#[wasm_bindgen_test]
async fn the_phone_bar_writes_the_fields_of_a_band() {
    const BAR: &str = ".ambre-prose-text-bar button";
    let mut page = Page::with(&["Hello"]).await;
    page.press_key("End", PRIMARY).await;
    enter(&mut page, "Footer").await;
    assert_eq!(
        page.texts(BAR),
        ["Page number", "Page count", "Date", "Alignment", "Done"]
    );
    page.press_labelled(BAR, "Page count").await;
    assert_eq!(
        page.state.text_of(&footer(&page)),
        Some(CARRIER.to_string())
    );
    page.press_labelled(BAR, "Alignment").await;
    let align = page.view(|view| view.state().band_focus().map(|band| band.align));
    assert_eq!(align, Some(Align::Center));
    page.press_labelled(BAR, "Done").await;
    assert_eq!(page.count(FRAME), 0);
}
