//! What the lists and the panel of Prose keep in view, under the stylesheet
//! of the shell and in each locale.

use super::prose_page::{Page, append};
use super::prose_phone::styled_frame;
use super::walk::{Styled, Width};
use ambre_bus::app::grid::{Col, Row};
use ambre_chrome::PanelWidth;
use ambre_chrome::commands::{Locale, ModifierKeys};
use ambre_core::index::Len;
use ambre_core::{OpCounter, PeerId, Point, Px};
use ambre_prose::chrome::{self, CodeList, ProseSignals};
use ambre_prose::message::{BlockId, BlockInit, CodeName, ProseCommand};
use leptos::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

const TALL: f64 = 640.0;

/// The box of an element: its left, its top, its right and its bottom.
fn sides(el: &web_sys::Element) -> [f64; 4] {
    let at = el.get_bounding_client_rect();
    [at.left(), at.top(), at.right(), at.bottom()]
}

/// Whether `inner` stands in `outer`, to half a pixel.
fn within(inner: [f64; 4], outer: [f64; 4]) -> bool {
    let [left, top, right, bottom] = inner;
    let [x0, y0, x1, y1] = outer;
    left >= x0 - 0.5 && top >= y0 - 0.5 && right <= x1 + 0.5 && bottom <= y1 + 0.5
}

/// Every element `selector` finds in `page`.
fn all(page: &web_sys::Document, selector: &str) -> Vec<web_sys::Element> {
    let found = page.query_selector_all(selector).unwrap();
    (0..found.length())
        .filter_map(|at| wasm_bindgen::JsCast::dyn_into(found.get(at)?).ok())
        .collect()
}

/// Draw a list at the bottom right corner of a window of each width, in each
/// locale, and hand each page to `check`. No box of the list leaves the window.
async fn at_the_corner(
    draw: fn(Point<f32>) -> AnyView,
    list: &str,
    check: fn(&web_sys::Document, &str),
) {
    for locale in Locale::ALL {
        ambre_chrome::set_language(locale);
        for width in [370_u16, 1000] {
            let (frame, page) = styled_frame(u32::from(width));
            let style = format!("width:{width}px;height:{TALL}px;border:0");
            frame.set_attribute("style", &style).unwrap();
            let body = page.body().unwrap();
            let handle = leptos::mount::mount_to(body, move || {
                draw(Point::new(f32::from(width) - 8.0, 632.0))
            });
            leptos::task::tick().await;
            let what = format!("{locale:?} at {width}");
            let boxes = all(&page, &format!("{list}, {list} button, {list} input"));
            assert!(boxes.len() > 1, "{what}");
            for el in boxes {
                let at = sides(&el);
                let window = [0.0, 0.0, f64::from(width), TALL];
                // The grid takes no box on a phone.
                let seen = at[2] > at[0];
                assert!(!seen || within(at, window), "{what}: {at:?}");
            }
            check(&page, &what);
            drop(handle);
            frame.remove();
        }
    }
    ambre_chrome::set_language(Locale::En);
}

/// `PROSE-UI-756`: the size picker under a caret near the edge stays in the
/// window, and a stepper holds its two buttons.
#[wasm_bindgen_test]
async fn the_size_picker_stays_in_the_window() {
    let draw = |at: Point<f32>| {
        let signals = ProseSignals::default();
        let at = Point::new(Px::new(at.x), Px::new(at.y));
        signals.table_picker.set(Some(at));
        view! { <chrome::ProseTablePicker signals=signals /> }.into_any()
    };
    at_the_corner(draw, ".ambre-prose-table-float", |page, what| {
        let steps = all(page, ".ambre-stepper-step");
        assert_eq!(steps.len(), 4, "{what}");
        for step in steps {
            let stepper = step.closest(".ambre-stepper").unwrap().unwrap();
            assert!(within(sides(&step), sides(&stepper)), "{what}");
        }
    })
    .await;
}

/// `PROSE-UI-757`: the list of the languages of a code, opened from a button
/// at the edge, stays in the window.
#[wasm_bindgen_test]
async fn the_list_of_languages_stays_in_the_window() {
    let draw = |at: Point<f32>| {
        let signals = ProseSignals::default();
        signals.code_list.set(Some(CodeList {
            block: BlockId::new(PeerId::new(1), OpCounter::new(7)),
            name: CodeName::Plain,
            at: Point::new(Px::new(at.x), Px::new(at.y)),
        }));
        view! { <chrome::ProseCodeList signals=signals /> }.into_any()
    };
    at_the_corner(draw, ".ambre-code-list", |_, _| {}).await;
}

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const SHIFT: ambre_core::Flags<ModifierKeys> = ModifierKeys::SHIFT;
const CELL_BAR: &str = ".ambre-prose-cell-bar .ambre-format-bar";

fn style(el: &web_sys::Element, part: Option<&str>, name: &str) -> String {
    let window = el.owner_document().unwrap().default_view().unwrap();
    let style = match part {
        Some(part) => window.get_computed_style_with_pseudo_elt(el, part),
        None => window.get_computed_style(el),
    };
    style.unwrap().unwrap().get_property_value(name).unwrap()
}

/// The texts under `selector` a box cuts, and what a button does not hold. A
/// field scrolls the text a user types, and a tooltip stands over its button.
fn cut(page: &web_sys::Document, selector: &str) -> Vec<String> {
    let mut found = Vec::new();
    for el in all(page, &format!("{selector} :not(input)")) {
        if el.closest(".ambre-tip").unwrap().is_some() || el.client_width() == 0 {
            continue;
        }
        let words = el.text_content().unwrap_or_default();
        let hides = matches!(style(&el, None, "overflow-x").as_str(), "hidden" | "clip");
        if hides && el.scroll_width() > el.client_width() {
            found.push(format!("cut: {words}"));
        }
        if let Some(button) = el.closest("button").unwrap()
            && !within(sides(&el), sides(&button))
        {
            let name = button.get_attribute("aria-label").unwrap_or(words);
            let (at, held) = (sides(&el), sides(&button));
            found.push(format!("past its button: {name} {at:?} of {held:?}"));
        }
    }
    found
}

/// Each control of a section of the panel past the room of its content, and each value of
/// Format source its row writes over.
fn past_its_section(page: &web_sys::Document) -> Vec<String> {
    let mut found = Vec::new();
    for section in all(page, ".ambre-ctx-section-body") {
        let pad = |name| -> f64 {
            let size = style(&section, None, name);
            size.trim_end_matches("px").parse().unwrap()
        };
        let [left, _, right, _] = sides(&section);
        let (x0, x1) = (left + pad("padding-left"), right - pad("padding-right"));
        for el in all(
            page,
            ".ambre-ctx-section-body :is(button, input, .ambre-prose-source *)",
        ) {
            let [left, _, right, _] = sides(&el);
            let seen = right > left && el.closest(".ambre-tip").unwrap().is_none();
            if seen && section.contains(Some(&el)) && (left < x0 - 0.5 || right > x1 + 0.5) {
                let words = el.text_content().unwrap_or_default();
                found.push(format!(
                    "past its section: {words} {left} {right} of {x0} {x1}"
                ));
            }
        }
    }
    for value in all(page, ".ambre-prose-source-value") {
        let Some(next) = value.next_element_sibling() else {
            continue;
        };
        let text = f64::from(value.scroll_width());
        let [left, top, _, _] = sides(&value);
        let beside = (sides(&next)[1] - top).abs() < 12.0;
        if beside && left + text > sides(&next)[0] + 0.5 {
            let words = value.text_content().unwrap_or_default();
            found.push(format!("under its level: {words}"));
        }
    }
    found
}

/// Open every fold of the panel.
fn unfold(page: &Page) {
    for head in page.all(".ambre-ctx-section[data-folded='true'] .ambre-ctx-section-head") {
        head.click();
    }
    for more in page.all(".ambre-ctx-panel details:not([open]) > summary") {
        more.click();
    }
}

/// A paragraph, then a table of three by three, the caret in the paragraph.
async fn page_with_a_table() -> Page {
    let mut page = Page::of(|state| {
        let _ = state.handle_command(ProseCommand::SeedNewDocument);
        append(state, BlockInit::Paragraph, "one two three");
        let _ = state.handle_command(ProseCommand::InsertTable {
            parent_id: None,
            after_id: state.root_blocks().last().copied(),
            rows: Len::<Row>::new(3),
            cols: Len::<Col>::new(3),
        });
    })
    .await;
    page.press_key("ArrowDown", NONE).await;
    page
}

/// Press the button of the panel that edits the style of the caret.
async fn edit_style(page: &mut Page) {
    let name = match ambre_chrome::language() {
        Locale::En => "Edit style",
        Locale::Fr => "Modifier le style",
    };
    page.press_on(&format!(".ambre-ctx-panel button[aria-label='{name}']"))
        .await;
}

/// `PROSE-UI-758`: the panel cuts no text, at the width it opens with and at
/// the least. It shows a caret, a style under edit, the name of a new style,
/// then cells. The bar over the cells shows its six entries, each in its
/// button.
#[wasm_bindgen_test]
async fn the_panel_and_the_bar_over_cells_cut_no_text() {
    let mut found = Vec::new();
    for locale in Locale::ALL {
        ambre_chrome::set_language(locale);
        let _styled = Styled::whole(Width::Desktop).await;
        for case in ["caret", "style", "new style", "cells"] {
            let mut page = page_with_a_table().await;
            match case {
                "style" => edit_style(&mut page).await,
                "new style" => {
                    let name = match locale {
                        Locale::En => "New style from selection",
                        Locale::Fr => "Nouveau style à partir de la sélection",
                    };
                    page.press_on(&format!(".ambre-ctx-panel button[aria-label='{name}']"))
                        .await;
                }
                "cells" => {
                    page.press_key("ArrowDown", NONE).await;
                    page.press_key("ArrowRight", SHIFT).await;
                    page.press_key("ArrowDown", SHIFT).await;
                    page.settle_later().await;
                    let bar = page.el(CELL_BAR).children();
                    let shown = (0..bar.length()).filter_map(|at| bar.item(at));
                    let shown = shown.filter(|el| el.client_width() > 0).count();
                    assert_eq!(shown, 7, "six entries and their separator");
                }
                _ => {}
            }
            unfold(&page);
            page.settle().await;
            let document = super::page::document();
            // The width it opens with, then the least a user drags it to.
            for width in [PanelWidth::default(), PanelWidth::MIN] {
                let panel = page.el(".ambre-ctx-panel");
                let at = format!("--ctx-panel-w: {}px", width.get().get());
                panel.set_attribute("style", &at).unwrap();
                for part in [".ambre-ctx-panel", CELL_BAR] {
                    let mut cuts = cut(&document, part);
                    if width == PanelWidth::MIN {
                        // The list that opens holds the value whole.
                        let lists = all(&document, ".ambre-ctx-panel .ambre-select-value");
                        let values = lists.iter().filter_map(|el| el.text_content());
                        let values: Vec<_> = values.map(|value| format!("cut: {value}")).collect();
                        cuts.retain(|cut| !values.contains(cut));
                    }
                    cuts.extend(past_its_section(&document));
                    found.extend(
                        cuts.into_iter()
                            .map(|cut| format!("{locale:?} {case} {at} {cut}")),
                    );
                }
            }
        }
    }
    ambre_chrome::set_language(Locale::En);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// `PROSE-UI-758`: on a phone, the options of a PDF show the whole name of the
/// language of the file.
#[wasm_bindgen_test]
async fn the_options_of_a_pdf_cut_no_text() {
    for locale in Locale::ALL {
        ambre_chrome::set_language(locale);
        let (frame, page) = styled_frame(390);
        let ask = RwSignal::new_local(Some(ambre_prose::ui::commands::pdf_options()));
        let handle = leptos::mount::mount_to(page.body().unwrap(), move || {
            let on_answer = Callback::new(|_| {});
            view! { <ambre_chrome::OptionsDialog ask=ask on_answer=on_answer /> }
        });
        leptos::task::tick().await;
        let list = all(&page, ".ambre-options .ambre-select-value");
        assert!(list[0].client_width() > 0, "{locale:?}");
        let cuts = cut(&page, ".ambre-options");
        assert!(cuts.is_empty(), "{locale:?} {cuts:?}");
        drop(handle);
        frame.remove();
    }
    ambre_chrome::set_language(Locale::En);
}

/// The light a colour gives, as WCAG 2 counts it.
fn light(colour: &str) -> f64 {
    let parts = colour.trim_start_matches("rgb(").trim_end_matches(')');
    let parts: Vec<f64> = parts
        .split(',')
        .map(|part| part.trim().parse::<f64>().expect("a colour with no alpha") / 255.0)
        .map(|part| {
            if part <= 0.040_45 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        })
        .collect();
    0.2126 * parts[0] + 0.7152 * parts[1] + 0.0722 * parts[2]
}

fn contrast(ink: &str, ground: &str) -> f64 {
    let (ink, ground) = (light(ink), light(ground));
    (ink.max(ground) + 0.05) / (ink.min(ground) + 0.05)
}

/// `PROSE-UI-759`: in each theme, the label of a field a style inherits reads,
/// and so does the hint of an empty field.
#[wasm_bindgen_test]
async fn a_label_and_an_empty_field_read_in_each_theme() {
    let root = super::page::document().document_element().unwrap();
    let _styled = Styled::whole(Width::Desktop).await;
    for theme in ["light", "dark"] {
        root.set_attribute("data-theme", theme).unwrap();
        let mut page = page_with_a_table().await;
        page.press_key("Home", NONE).await;
        page.press_key("End", SHIFT).await;
        page.settle_later().await;
        for (command, words) in [
            ("Comment", "Write a comment"),
            ("Link", "Paste or type an address"),
        ] {
            page.choose_in_palette(command).await;
            let field = page.el(".ambre-format-prompt");
            assert_eq!(field.get_attribute("placeholder").unwrap(), words);
            let ink = style(&field, Some("::placeholder"), "color");
            let at = contrast(&ink, &style(&field, None, "background-color"));
            assert!(at >= 4.5, "{theme}, {words}: {at}");
            page.press_key_in(".ambre-format-prompt", "Escape", NONE)
                .await;
        }
        edit_style(&mut page).await;
        let ground = style(
            &page.el(".ambre-body > .ambre-ctx-panel"),
            None,
            "background-color",
        );
        let labels = page.all(".ambre-kit-field[data-inherited] .ambre-prose-mini");
        assert!(!labels.is_empty(), "a small field the style inherits");
        for label in labels {
            let mut at: Option<web_sys::Element> = Some(label.clone().into());
            while let Some(el) = at {
                assert_eq!(style(&el, None, "opacity"), "1", "{theme}");
                at = el.parent_element();
            }
            let at = contrast(&style(&label, None, "color"), &ground);
            assert!(at >= 4.5, "{theme}: {at}");
        }
    }
    root.remove_attribute("data-theme").unwrap();
}
