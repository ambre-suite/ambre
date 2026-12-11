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
