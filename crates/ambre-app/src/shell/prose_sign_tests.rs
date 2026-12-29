//! The picker of a special character, from the press or the key to the text
//! of the document.

use super::prose_page::{Page, pointer_down};
use super::prose_phone::styled_frame;
use ambre_chrome::commands::ModifierKeys;
use ambre_client_core::{LastSigns, Sign};
use ambre_core::{Point, Px, View};
use leptos::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const ENTRY: &str = ".ambre-creation-bar [aria-label='Special characters']";
const PICKER: &str = ".ambre-sign-picker";
const FIELD: &str = ".ambre-sign-picker input";
const SIGN: &str = ".ambre-sign-picker [role='option']";
const ON: &str = ".ambre-sign-picker [role='option'][aria-selected='true']";
const TAB: &str = ".ambre-sign-tab";
const NAME: &str = ".ambre-sign-name";

fn text(page: &Page) -> Option<String> {
    page.state.text_of(&page.state.root_blocks()[1])
}

async fn oven() -> Page {
    let mut page = Page::with(&["180"]).await;
    page.press_key("End", PRIMARY).await;
    page
}

/// `PROSE-UI-708`, `PROSE-UI-731`: the entry of the creation bar opens the
/// picker. A press inserts and leaves the list open for the next one, and Escape
/// gives the keys back to the page.
#[wasm_bindgen_test]
async fn a_press_inserts_and_the_list_stays_open() {
    let mut page = oven().await;
    page.press_on(ENTRY).await;
    assert_eq!(page.count(PICKER), 1);
    page.press_labelled(TAB, "Maths").await;
    page.press_on("[role='option'][aria-label='Multiplication sign']")
        .await;
    page.press_labelled(TAB, "Money").await;
    page.press_on("[role='option'][aria-label='Euro sign']")
        .await;
    assert_eq!(text(&page).as_deref(), Some("180\u{d7}\u{20ac}"));
    assert_eq!(page.texts(NAME), ["Euro sign, inserted"]);
    assert_eq!(page.count(PICKER), 1);
    page.press_key_in(FIELD, "Escape", NONE).await;
    assert_eq!(page.count(PICKER), 0);
    page.write("!").await;
    assert_eq!(text(&page).as_deref(), Some("180\u{d7}\u{20ac}!"));
}

/// `PROSE-UI-707`: a press on a group, on a sign or on Insert leaves the focus
/// in the field.
#[wasm_bindgen_test]
async fn a_press_in_the_picker_leaves_the_keys_to_the_field() {
    let mut page = oven().await;
    page.press_on(ENTRY).await;
    for pressed in [TAB, SIGN, ".ambre-sign-foot button"] {
        let init = web_sys::MouseEventInit::new();
        init.set_bubbles(true);
        init.set_cancelable(true);
        let press = web_sys::MouseEvent::new_with_mouse_event_init_dict("mousedown", &init);
        let kept = !page.all(pressed)[0]
            .dispatch_event(&press.expect("a press"))
            .expect("dispatched");
        assert!(kept, "{pressed} takes the focus");
    }
    let field = page.el(FIELD);
    assert_eq!(document().active_element().as_ref(), Some(field.as_ref()));
}

/// `PROSE-UI-708`: `/` then the word sign opens the picker, and its text leaves
/// the document. A name typed there finds the sign, and Enter inserts it.
#[wasm_bindgen_test]
async fn the_slash_menu_opens_the_picker_and_enter_inserts() {
    let mut page = oven().await;
    page.press_key("Home", NONE).await;
    page.write("/sign").await;
    page.press_key("Enter", NONE).await;
    assert_eq!((page.count(PICKER), text(&page)), (1, Some("180".into())));
    page.type_in(FIELD, "degree").await;
    assert_eq!(page.count(TAB), 0, "a search covers every group");
    page.press_key_in(FIELD, "Enter", NONE).await;
    page.press_key_in(FIELD, "Enter", NONE).await;
    assert_eq!(text(&page).as_deref(), Some("\u{b0}\u{b0}180"));
}

/// `PROSE-UI-708`, `PROSE-UI-735`: the palette opens the picker. A code finds a
/// sign the list does not hold, and a name that no sign has finds none.
#[wasm_bindgen_test]
async fn a_code_finds_any_sign() {
    let mut page = oven().await;
    page.choose_in_palette("Special characters").await;
    page.type_in(FIELD, "walrus").await;
    assert_eq!(page.count(SIGN), 0);
    assert_eq!(
        page.texts(".ambre-sign-picker .ambre-code-none"),
        ["No sign has this name. Its code works as well, such as 00B0."]
    );
    page.press_key_in(FIELD, "Enter", NONE).await;
    assert_eq!(text(&page).as_deref(), Some("180"));
    page.type_in(FIELD, "1d11e").await;
    assert_eq!(page.texts(NAME), ["U+1D11E"]);
    page.press_on(".ambre-sign-foot button").await;
    assert_eq!(text(&page).as_deref(), Some("180\u{1d11e}"));
}

/// `PROSE-UI-732`, `PROSE-UI-736`: the arrows go from sign to sign, and the
/// line names the one they reach. Ctrl+Z in the empty field undoes the document.
#[wasm_bindgen_test]
async fn the_arrows_move_and_undo_reaches_the_document() {
    let mut page = oven().await;
    page.press_on(ENTRY).await;
    page.press_labelled(TAB, "Money").await;
    let names = page.all(SIGN);
    let names: Vec<_> = names
        .iter()
        .map(|el| el.get_attribute("aria-label"))
        .collect();
    let on = |page: &Page| page.el(ON).get_attribute("aria-label");
    page.press_key_in(FIELD, "ArrowRight", NONE).await;
    assert_eq!(on(&page), names[1]);
    page.press_key_in(FIELD, "ArrowDown", NONE).await;
    assert_eq!(on(&page), names[9]);
    page.press_key_in(FIELD, "ArrowUp", NONE).await;
    page.press_key_in(FIELD, "ArrowLeft", NONE).await;
    assert_eq!(on(&page), names[0]);
    page.press_key_in(FIELD, "Enter", NONE).await;
    assert_ne!(text(&page).as_deref(), Some("180"));
    page.press_key_in(FIELD, "z", PRIMARY).await;
    assert_eq!(text(&page).as_deref(), Some("180"));
    assert_eq!(page.count(PICKER), 1);
}

/// `PROSE-UI-731`, `SETTINGS-085`: a press on the page closes the picker, and
/// the next one opens on the signs just used.
#[wasm_bindgen_test]
async fn the_picker_opens_again_on_the_signs_just_used() {
    let mut page = oven().await;
    page.press_on(ENTRY).await;
    for name in ["euro", "degree"] {
        page.type_in(FIELD, name).await;
        page.press_key_in(FIELD, "Enter", NONE).await;
    }
    pointer_down(&document().body().unwrap());
    page.settle().await;
    assert_eq!(page.count(PICKER), 0);
    page.press_on(ENTRY).await;
    let signs = page.texts(SIGN);
    assert_eq!(signs.first().map(String::as_str), Some("\u{b0}"));
    assert_eq!(signs.len(), 2);
}

/// `PROSE-UI-733`: a reader has no entry and no picker.
#[wasm_bindgen_test]
async fn a_reader_inserts_no_sign() {
    let mut page = oven().await;
    page.press_on(ENTRY).await;
    assert_eq!(page.count(PICKER), 1);
    page.give_role(ambre_bus::Role::Viewer).await;
    assert_eq!((page.count(ENTRY), page.count(PICKER)), (0, 0));
}

/// `PROSE-UI-734`: the list is a sheet of six columns on a phone, and floats
/// with eight on a desk. A space takes half a row. The field of a phone takes
/// no focus, so no keyboard covers the signs.
#[wasm_bindgen_test]
async fn the_list_is_a_sheet_on_a_phone() {
    for (width, columns, across) in [(370, 6, "span 3"), (1000, 8, "span 4")] {
        let (frame, inner) = styled_frame(width);
        let body = inner.body().unwrap();
        let handle = mount_to(body, move || {
            let signals = ambre_prose::chrome::ProseSignals::default();
            let signs = ['\u{b0}', '\u{a0}'].into_iter().filter_map(Sign::new);
            signals.last_signs.set(signs.collect::<LastSigns>());
            let at = Point::new(Px::<View>::new(20.0), Px::<View>::new(20.0));
            signals.sign_picker.set(Some(at));
            view! { <ambre_prose::chrome::ProseSignPicker signals=signals /> }
        });
        leptos::task::tick().await;
        let view = frame.content_window().unwrap();
        let read = |selector: &str, name: &str| {
            let el = inner.query_selector(selector).unwrap().unwrap();
            let style = view.get_computed_style(&el).unwrap().unwrap();
            style.get_property_value(name).unwrap()
        };
        let tracks = read(".ambre-signs", "grid-template-columns");
        assert_eq!(tracks.split_whitespace().count(), columns);
        assert!(read(".ambre-sign-blank", "grid-column").contains(across));
        let picker = inner.query_selector(PICKER).unwrap().unwrap();
        let sheet = picker.get_bounding_client_rect().width() >= f64::from(width);
        assert_eq!(sheet, columns == 6);
        let focused = inner.active_element().unwrap().tag_name();
        assert_eq!(focused == "INPUT", columns == 8, "{focused}");
        drop(handle);
        frame.remove();
    }
}

/// `PROSE-UI-708`: with the caret in a header, a footer or a footnote, the
/// entry and the palette open the picker, and its sign lands there.
#[wasm_bindgen_test]
async fn a_band_and_a_note_take_a_sign() {
    const MENU: &str = ".ambre-creation-bar [aria-label='Header and footer']";
    const ROW: &str = ".ambre-creation-menu-list .ambre-menu-item";
    for place in ["Header", "Footer", "Footnote"] {
        let mut page = oven().await;
        if place == "Footnote" {
            page.press_on(".ambre-creation-bar [aria-label='Footnote']")
                .await;
        } else {
            page.press_on(MENU).await;
            page.press_labelled(ROW, place).await;
        }
        super::page::wait(700).await;
        page.settle_later().await;
        for from_palette in [false, true] {
            if from_palette {
                page.choose_in_palette("Special characters").await;
            } else {
                page.press_on(ENTRY).await;
            }
            assert_eq!(page.count(PICKER), 1, "{place}, palette {from_palette}");
            page.type_in(FIELD, "degree").await;
            page.press_key_in(FIELD, "Enter", NONE).await;
            page.press_key_in(FIELD, "Escape", NONE).await;
            assert_eq!(page.count(PICKER), 0, "{place}");
        }
        let written = match place {
            "Header" => page.state.bands().header,
            "Footer" => page.state.bands().footer,
            _ => page.view(|view| view.state().cursor.map(|cursor| cursor.block_id)),
        };
        let written = page.state.text_of(&written.expect("a line of its own"));
        assert_eq!(written.as_deref(), Some("\u{b0}\u{b0}"), "{place}");
    }
}
