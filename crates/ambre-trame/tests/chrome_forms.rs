//! The forms of the sheet's chrome in a real page: the wiring of each view to
//! its form state. The rules of each form are host tests beside its state
//! (`CHROME-693`).
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_bus::{Col, Row};
use ambre_core::index::Pos;
use ambre_trame::chrome::{
    FilterPopover, FilterPopoverState, SortApply, SortDialog, SortDialogState,
};
use ambre_trame::{FilterKind, FilterOp, HeaderRow, SortOrder};
use leptos::mount::mount_to;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// Waits until the effects a press or a signal started have run.
async fn settle() {
    // An effect may set a signal another effect reads, one task later.
    for _ in 0..2 {
        let tick = js_sys::Promise::new(&mut |resolve, _| {
            web_sys::window()
                .unwrap()
                .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 0)
                .unwrap();
        });
        wasm_bindgen_futures::JsFuture::from(tick).await.unwrap();
    }
}

/// The element `selector` names under `root`, as a `T`.
fn find<T: JsCast>(root: &web_sys::Element, selector: &str) -> T {
    root.query_selector(selector)
        .unwrap()
        .unwrap_or_else(|| panic!("{selector}"))
        .dyn_into()
        .unwrap()
}

/// Presses the row `name` of the list that `scope` holds.
fn pick(root: &web_sys::Element, scope: &str, name: &str) {
    let rows = root.query_selector_all(&format!("{scope} [role=option]"));
    let rows = rows.unwrap();
    (0..rows.length())
        .filter_map(|at| rows.item(at)?.dyn_into::<web_sys::HtmlElement>().ok())
        .find(|row| row.text_content().as_deref() == Some(name))
        .unwrap_or_else(|| panic!("no row {name}"))
        .click();
}

/// Sends `event` from `target`, as the browser does after an input.
fn dispatch(target: &web_sys::EventTarget, event: &str) {
    target
        .dispatch_event(&web_sys::Event::new(event).unwrap())
        .unwrap();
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
                    on_own=Callback::new(|_| {})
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

    async fn pick_operator(&self, name: &str) {
        pick(&self.root, ".ambre-filter-cond", name);
        settle().await;
    }

    fn operator(&self) -> String {
        let shown: web_sys::Element = find(&self.root, ".ambre-filter-cond .ambre-select-value");
        shown.text_content().unwrap()
    }
}

impl Drop for Filter {
    fn drop(&mut self) {
        self.root.remove();
        self.owner.clone().unset();
    }
}

/// `CHROME-695`: a peer inserts a column while the user types a condition.
/// The popover names the column at its new place, and the field keeps its
/// element, its text and the focus.
#[wasm_bindgen_test]
async fn a_column_a_peer_moves_leaves_the_typed_condition_and_its_focus() {
    let filter = Filter::mount();
    filter.open(1, &["a", "b"]).await;
    filter.press("By condition").await;
    filter.pick_operator("greater than").await;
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
    assert_eq!(filter.operator(), "greater than");
    assert!(filter.operand().is_same_node(Some(&field)));
    let focused = web_sys::window().unwrap().document().unwrap();
    let focused = focused.active_element().expect("a focused element");
    assert!(focused.is_same_node(Some(&field)));
}

/// `TRAME-UI-356`: the operators of a condition speak the language of the
/// page.
#[wasm_bindgen_test]
async fn the_operators_of_a_condition_speak_the_language_of_the_page() {
    use ambre_chrome::commands::Locale;
    ambre_chrome::set_language(Locale::Fr);
    let filter = Filter::mount();
    filter.open(1, &["a"]).await;
    filter.press(ambre_commands::tr!("By condition")).await;
    let options = filter.root.query_selector_all("[role=option]").unwrap();
    let read: Vec<String> = (0..options.length())
        .filter_map(|i| options.item(i)?.text_content())
        .collect();
    ambre_chrome::set_language(Locale::En);
    assert_eq!(read.len(), 11);
    assert_eq!(read.first().map(String::as_str), Some("est égal à"));
    assert_eq!(read.last().map(String::as_str), Some("n'est pas vide"));
}

/// `TRAME-UI-304`: a popover opened again shows an empty condition, and
/// Apply sends the condition it shows, never the one of the last opening.
#[wasm_bindgen_test]
async fn a_reopened_filter_applies_the_condition_it_shows() {
    let filter = Filter::mount();
    filter.open(1, &["a", "b"]).await;
    filter.press("By condition").await;
    filter.pick_operator("greater than").await;
    filter.type_operand("12").await;
    filter.press("Cancel").await;
    filter.open(3, &["c"]).await;
    assert_eq!(filter.operand().value(), "");
    assert_eq!(filter.operator(), "equals");
    filter.press("For everyone").await;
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

/// `TRAME-UI-304`: a look at the values and back keeps the condition on the
/// screen, since Apply would send it.
#[wasm_bindgen_test]
async fn a_change_of_mode_and_back_shows_the_kept_condition() {
    let filter = Filter::mount();
    filter.open(1, &["a", "b"]).await;
    filter.press("By condition").await;
    filter.pick_operator("contains").await;
    filter.type_operand("ab").await;
    filter.press("By values").await;
    filter.press("By condition").await;
    assert_eq!(filter.operand().value(), "ab");
    assert_eq!(filter.operator(), "contains");
}

/// The range of columns `left` to `left + 2`, over ten rows.
fn sort_range(left: u32) -> SortDialogState {
    SortDialogState {
        r1: Pos::<Row>::new(0),
        c1: Pos::<Col>::new(left),
        r2: Pos::<Row>::new(9),
        c2: Pos::<Col>::new(left + 2),
    }
}

/// `CHROME-695`: a peer inserts a column while the user orders the levels. The
/// dialog names the columns at their new place, and keeps the levels, the
/// header row, the element of each field and the focus.
#[wasm_bindgen_test]
async fn a_range_a_peer_moves_leaves_the_levels_and_the_focus() {
    let owner = Owner::new();
    owner.set();
    let state = RwSignal::new(Some(sort_range(3)));
    let applied = RwSignal::new(None::<SortApply>);
    let doc = web_sys::window().unwrap().document().unwrap();
    let root = doc.create_element("div").unwrap();
    doc.body().unwrap().append_child(&root).unwrap();
    StoredValue::new_local(mount_to(root.clone().unchecked_into(), move || {
        let on_apply = Callback::new(move |request| applied.set(Some(request)));
        view! { <SortDialog state=state on_apply=on_apply /> }
    }));
    settle().await;
    let click = |selector: &str| find::<web_sys::HtmlElement>(&root, selector).click();
    click(".ambre-sort-header-toggle input");
    click(".ambre-sort-add");
    settle().await;
    let order = ".ambre-sort-level:nth-child(2) .ambre-sort-dir";
    let trigger = format!("{order} .ambre-select-trigger");
    let field: web_sys::HtmlElement = find(&root, &trigger);
    field.focus().unwrap();
    pick(&root, order, "Descending");
    settle().await;
    let same = |step: &str| {
        let now: web_sys::HtmlElement = find(&root, &trigger);
        assert!(now.is_same_node(Some(&field)), "{step}: the same field");
        assert_eq!(now.text_content().as_deref(), Some("Descending"), "{step}");
        let focused = doc.active_element().expect("a focused element");
        assert!(focused.is_same_node(Some(&field)), "{step}: the focus");
    };
    same("a pick");
    state.set(Some(sort_range(4)));
    settle().await;
    same("a move");
    let options = root
        .query_selector_all(".ambre-sort-level:first-child .ambre-sort-col [role=option]")
        .unwrap();
    let labels: Vec<String> = (0..options.length())
        .filter_map(|i| options.item(i)?.text_content())
        .collect();
    assert_eq!(labels, ["Column E", "Column F", "Column G"]);
    click(".ambre-sort-apply");
    let request = applied.get_untracked().expect("a sort");
    let orders: Vec<SortOrder> = request.sort_keys.iter().map(|key| key.order).collect();
    assert_eq!(orders, [SortOrder::Ascending, SortOrder::Descending]);
    assert_eq!(request.header, HeaderRow::Present);
    settle().await;
    root.remove();
    owner.unset();
}

/// `TRAME-UI-308`, `TRAME-UI-309`: the button takes the selection, the fields
/// and the box of a member fill the form, and the save sends one protection.
#[wasm_bindgen_test]
async fn a_protection_is_made_from_the_selection() {
    use ambre_bus::{CellPos, CellRect};
    use ambre_core::{DisplayName, Id, Role, Validated};
    use ambre_trame::message::{DocumentMember, ProtectionWrite, SheetProtections, TrameCommand};
    let owner = Owner::new();
    owner.set();
    let lea = Id::from_bytes([1; 16]);
    let at = |row, col| CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col));
    let data = ambre_trame::chrome::DataSignals::new();
    let sent = RwSignal::new(Vec::<TrameCommand>::new());
    let doc = web_sys::window().unwrap().document().unwrap();
    let root = doc.create_element("div").unwrap();
    doc.body().unwrap().append_child(&root).unwrap();
    StoredValue::new_local(mount_to(root.clone().unchecked_into(), move || {
        ambre_trame::chrome::protection_section(
            data,
            Callback::new(move |c| sent.update(|all| all.push(c))),
        )
    }));
    data.rules.update(|r| {
        r.sheet_id = Some(Id::from_text("s0".to_owned()));
        r.selection = Some(CellRect::spanning(at(1, 2), at(7, 2)));
        r.protections = SheetProtections {
            members: vec![DocumentMember {
                user_id: lea,
                name: Validated::<DisplayName>::parse("Lea").unwrap(),
                role: Role::Editor,
            }]
            .into(),
            ..SheetProtections::default()
        };
    });
    settle().await;
    find::<web_sys::HtmlElement>(&root, ".ambre-trame-protect-add").click();
    settle().await;
    let cells: web_sys::HtmlInputElement = find(&root, "input[aria-label=\"Cells\"]");
    assert_eq!(cells.value(), "C2:C8");
    let reason: web_sys::HtmlInputElement =
        find(&root, "input[aria-label=\"Reason, shown to the others\"]");
    reason.set_value("Agreed");
    dispatch(&reason, "input");
    find::<web_sys::HtmlElement>(&root, "input[type=\"checkbox\"]").click();
    settle().await;
    find::<web_sys::HtmlElement>(&root, "button[aria-label=\"Save the protection\"]").click();
    settle().await;
    sent.with_untracked(|all| {
        let [TrameCommand::Protection(ProtectionWrite::Add { range, terms, .. })] = all.as_slice()
        else {
            panic!("one protection leaves");
        };
        assert_eq!(*range, CellRect::spanning(at(1, 2), at(7, 2)));
        assert_eq!(terms.allowed, [lea]);
        assert_eq!(terms.description, "Agreed");
    });
    assert!(root.query_selector("input").unwrap().is_none());
    root.remove();
}

/// An empty box at the foot of the page.
fn foot() -> web_sys::Element {
    let doc = web_sys::window().unwrap().document().unwrap();
    let root = doc.create_element("div").unwrap();
    doc.body().unwrap().append_child(&root).unwrap();
    root
}

/// `TRAME-UI-313`, `TRAME-UI-314`: the button takes the selection, a name no
/// formula reads is told in words, and the save sends one definition.
#[wasm_bindgen_test]
async fn a_name_is_made_from_the_selection() {
    use ambre_bus::{CellPos, CellRect};
    use ambre_core::Id;
    use ambre_trame::message::TrameCommand;
    let owner = Owner::new();
    owner.set();
    let at = |row, col| CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col));
    let data = ambre_trame::chrome::DataSignals::new();
    let sent = RwSignal::new(Vec::<TrameCommand>::new());
    let root = foot();
    StoredValue::new_local(mount_to(root.clone().unchecked_into(), move || {
        ambre_trame::chrome::names_section(
            data,
            Callback::new(move |c| sent.update(|all| all.push(c))),
        )
    }));
    data.rules.update(|r| {
        r.sheet_id = Some(Id::from_text("s0".to_owned()));
        r.selection = Some(CellRect::spanning(at(1, 2), at(7, 2)));
    });
    settle().await;
    find::<web_sys::HtmlElement>(&root, ".ambre-trame-protect-add").click();
    settle().await;
    let cells: web_sys::HtmlInputElement = find(&root, "input[aria-label=\"Cells\"]");
    assert_eq!(cells.value(), "C2:C8");
    let name: web_sys::HtmlInputElement = find(&root, "input[aria-label=\"Name\"]");
    for (typed, refused) in [("two words", true), ("TOTAL", false)] {
        name.set_value(typed);
        dispatch(&name, "input");
        find::<web_sys::HtmlElement>(&root, "button[aria-label=\"Save the name\"]").click();
        settle().await;
        let told = root.query_selector("[role=\"alert\"]").unwrap();
        assert_eq!(told.is_some(), refused, "{typed}");
    }
    sent.with_untracked(|all| {
        let [TrameCommand::DefineName { name, reference }] = all.as_slice() else {
            panic!("one definition leaves");
        };
        assert_eq!((name.as_str(), reference.as_str()), ("TOTAL", "C2:C8"));
    });
    assert!(root.query_selector("input").unwrap().is_none());
    root.remove();
}

/// `TRAME-UI-312`: `Enter` goes to the cell typed and leaves the box, and a
/// text that is no cell and no name stays, marked.
#[wasm_bindgen_test]
async fn the_name_box_goes_to_cells_and_marks_a_text_it_cannot_read() {
    use ambre_core::{Id, id::Sheet};
    use ambre_trame::message::{GoTo, TrameCommand};
    let owner = Owner::new();
    owner.set();
    let sent = RwSignal::new(Vec::<TrameCommand>::new());
    let left = RwSignal::new(false);
    let root = foot();
    StoredValue::new_local(mount_to(root.clone().unchecked_into(), move || {
        view! {
            <ambre_trame::chrome::NameBox
                cell_ref=RwSignal::new("B2".to_owned())
                names=RwSignal::new(ambre_trame::ui::names::NameList::default())
                sheet=RwSignal::new(Id::<Sheet>::from_text("s0".to_owned()))
                on_command=Callback::new(move |c| sent.update(|all| all.push(c)))
                on_leave=Callback::new(move |()| left.set(true))
            />
        }
    }));
    settle().await;
    let field: web_sys::HtmlInputElement = find(&root, "input.name-box");
    assert_eq!(field.value(), "B2");
    let enter = async |text: &str| {
        field.set_value(text);
        dispatch(&field, "input");
        let init = web_sys::KeyboardEventInit::new();
        init.set_key("Enter");
        init.set_bubbles(true);
        let press =
            web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
        field.dispatch_event(&press).unwrap();
        settle().await;
    };
    enter("two words").await;
    assert_eq!(field.value(), "two words");
    assert_eq!(field.get_attribute("aria-invalid").as_deref(), Some("true"));
    assert!(!left.get_untracked() && sent.with_untracked(Vec::is_empty));
    enter("d10").await;
    assert_eq!(
        field.get_attribute("aria-invalid").as_deref(),
        Some("false")
    );
    assert!(left.get_untracked());
    sent.with_untracked(|all| {
        assert!(matches!(
            all.as_slice(),
            [TrameCommand::GoTo(GoTo::Cells(_))]
        ));
    });
    root.remove();
}
