//! The forms of the sheet's chrome in a real page: the wiring of each view to
//! its form state. The rules of each form are host tests beside its state
//! (`CHROME-693`).
#![cfg(target_arch = "wasm32")]

use ambre_bus::Col;
use ambre_core::index::Pos;
use ambre_trame::chrome::{FilterPopover, FilterPopoverState};
use ambre_trame::{FilterKind, FilterOp};
use leptos::mount::mount_to;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// Waits until the effects a press or a signal started have run.
async fn settle() {
    let tick = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 0)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(tick).await.unwrap();
}

/// The element `selector` names under `root`, as a `T`.
fn find<T: JsCast>(root: &web_sys::Element, selector: &str) -> T {
    root.query_selector(selector)
        .unwrap()
        .unwrap_or_else(|| panic!("{selector}"))
        .dyn_into()
        .unwrap()
}

/// Sends `event` from `target`, as the browser does after an input.
fn dispatch(target: &web_sys::EventTarget, event: &str) {
    let init = web_sys::EventInit::new();
    init.set_bubbles(true);
    let event = web_sys::Event::new_with_event_init_dict(event, &init).unwrap();
    target.dispatch_event(&event).unwrap();
}

/// A mounted filter popover, the signals the relay writes, and what it applied.
struct Filter {
    owner: Owner,
    root: web_sys::Element,
    state: RwSignal<Option<FilterPopoverState>>,
    values: RwSignal<Vec<String>>,
    applied: RwSignal<Option<FilterKind>>,
}

impl Filter {
    fn mount() -> Self {
        let owner = Owner::new();
        owner.set();
        let state = RwSignal::new(None);
        let values = RwSignal::new(Vec::new());
        let applied = RwSignal::new(None);
        let doc = web_sys::window().unwrap().document().unwrap();
        let root = doc.create_element("div").unwrap();
        doc.body().unwrap().append_child(&root).unwrap();
        StoredValue::new_local(mount_to(root.clone().unchecked_into(), move || {
            view! {
                <FilterPopover
                    state=state
                    values=values
                    on_apply=Callback::new(move |kind| applied.set(Some(kind)))
                    on_command=Callback::new(|_| {})
                />
            }
        }));
        Self {
            owner,
            root,
            state,
            values,
            applied,
        }
    }

    /// What the relay writes when the user asks the filter of `col`.
    async fn open(&self, col: u32, values: &[&str]) {
        self.state.set(Some(FilterPopoverState {
            col: Pos::<Col>::new(col),
            at: ambre_core::Point::new(ambre_core::Px::ZERO, ambre_core::Px::ZERO),
        }));
        self.values.set(Vec::new());
        settle().await;
        self.values
            .set(values.iter().map(ToString::to_string).collect());
        settle().await;
    }

    async fn press(&self, label: &str) {
        let buttons = self.root.query_selector_all("button").unwrap();
        (0..buttons.length())
            .filter_map(|i| buttons.item(i)?.dyn_into::<web_sys::HtmlElement>().ok())
            .find(|b| b.text_content().as_deref().map(str::trim) == Some(label))
            .unwrap_or_else(|| panic!("no button {label}"))
            .click();
        settle().await;
    }

    fn operand(&self) -> web_sys::HtmlInputElement {
        find(&self.root, ".ambre-filter-cond input")
    }

    /// Types `text` in the operand, in one input event.
    async fn type_operand(&self, text: &str) {
        self.operand().set_value(text);
        dispatch(&self.operand(), "input");
        settle().await;
    }

    async fn pick_operator(&self, value: &str) {
        let select: web_sys::HtmlSelectElement = find(&self.root, ".ambre-filter-cond select");
        select.set_value(value);
        dispatch(&select, "change");
        settle().await;
    }

    fn operator(&self) -> String {
        find::<web_sys::HtmlSelectElement>(&self.root, ".ambre-filter-cond select").value()
    }
}

impl Drop for Filter {
    fn drop(&mut self) {
        self.root.remove();
        self.owner.unset();
    }
}

/// `CHROME-694`: a peer inserts a column while the user types a condition.
/// The popover names the column at its new place, and the field keeps its
/// element, its text and the focus.
#[wasm_bindgen_test]
async fn a_column_a_peer_moves_leaves_the_typed_condition_and_its_focus() {
    let filter = Filter::mount();
    filter.open(1, &["a", "b"]).await;
    filter.press("By condition").await;
    filter.pick_operator("2").await;
    filter.operand().focus().unwrap();
    filter.type_operand("12").await;
    let field = filter.operand();
    filter.state.update(|st| {
        if let Some(st) = st {
            st.col = Pos::<Col>::new(2);
        }
    });
    settle().await;
    let head = filter.root.query_selector(".ambre-filter-head").unwrap();
    let head = head.unwrap().text_content().unwrap();
    assert!(head.contains("column C"), "{head}");
    assert_eq!(filter.operand().value(), "12");
    assert_eq!(filter.operator(), "2");
    assert!(filter.operand().is_same_node(Some(&field)));
    let focused = web_sys::window().unwrap().document().unwrap();
    let focused = focused.active_element().expect("a focused element");
    assert!(focused.is_same_node(Some(&field)));
}

/// `TRAME-FEAT-045`: a popover opened again shows an empty condition, and
/// Apply sends the condition it shows, never the one of the last opening.
#[wasm_bindgen_test]
async fn a_reopened_filter_applies_the_condition_it_shows() {
    let filter = Filter::mount();
    filter.open(1, &["a", "b"]).await;
    filter.press("By condition").await;
    filter.pick_operator("2").await;
    filter.type_operand("12").await;
    filter.press("Cancel").await;
    filter.open(3, &["c"]).await;
    assert_eq!(filter.operand().value(), "");
    assert_eq!(filter.operator(), "0");
    filter.press("Apply").await;
    let applied = filter.applied.get_untracked().expect("a filter");
    assert!(
        applied
            == FilterKind::Condition {
                op: FilterOp::Eq,
                value: String::new(),
            },
        "{applied:?}"
    );
}

/// `TRAME-FEAT-045`: a look at the values and back keeps the condition on the
/// screen, since Apply would send it.
#[wasm_bindgen_test]
async fn a_change_of_mode_and_back_shows_the_kept_condition() {
    let filter = Filter::mount();
    filter.open(1, &["a", "b"]).await;
    filter.press("By condition").await;
    filter.pick_operator("6").await;
    filter.type_operand("ab").await;
    filter.press("By values").await;
    filter.press("By condition").await;
    assert_eq!(filter.operand().value(), "ab");
    assert_eq!(filter.operator(), "6");
}
