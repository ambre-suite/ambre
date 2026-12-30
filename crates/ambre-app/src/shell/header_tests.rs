use wasm_bindgen_test::wasm_bindgen_test;

/// Each page of the chrome mockup declares its file entries. Each command
/// on the file of its table takes one place: the import, a row of Export,
/// or the palette alone (`CHROME-154`, `CHROME-307`). A Murmure page
/// keeps the menu of its own mockup.
#[wasm_bindgen_test]
fn each_page_of_the_mockup_places_each_command_on_the_file() {
    use super::super::app_root::{file_menu, palette_table};
    use ambre_bus::DocType;
    for kind in [DocType::Prose, DocType::Trame, DocType::Toile] {
        let menu = file_menu(kind).expect("a page of the mockup");
        assert_eq!(
            ambre_chrome::commands::file_menu_defects(menu, palette_table(kind)),
            [],
            "{kind:?}"
        );
    }
    assert!(file_menu(DocType::Murmure).is_none());
}

/// `CHROME-305`: a command still to build shows as unavailable, and a press on
/// its entry runs nothing.
#[wasm_bindgen_test]
async fn an_entry_still_to_build_is_unavailable() {
    use crate::shell::page::document;
    use wasm_bindgen::JsCast;
    let place: web_sys::HtmlElement = document().create_element("div").unwrap().unchecked_into();
    document().body().unwrap().append_child(&place).unwrap();
    let _mounted = leptos::mount::mount_to(place.clone(), || {
        super::unavailable(
            icondata::LuPrinter,
            ambre_chrome::commands::words!("Print"),
            ambre_core::StaticKey::new("ambre-menu-print"),
            None,
        )
    });
    let entry = place.query_selector(".ambre-menu-print").unwrap().unwrap();
    let entry: web_sys::HtmlElement = entry.unchecked_into();
    assert_eq!(
        entry.get_attribute("aria-disabled").as_deref(),
        Some("true")
    );
    entry.click();
    leptos::task::tick().await;
    assert!(entry.is_connected());
}
