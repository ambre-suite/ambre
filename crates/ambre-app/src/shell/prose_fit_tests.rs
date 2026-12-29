//! What the lists and the panel of Prose keep in view, under the stylesheet
//! of the shell and in each locale.

use super::prose_phone::styled_frame;
use ambre_chrome::commands::Locale;
use ambre_core::{OpCounter, PeerId, Point, Px};
use ambre_prose::chrome::{self, CodeList, ProseSignals};
use ambre_prose::message::{BlockId, CodeName};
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
