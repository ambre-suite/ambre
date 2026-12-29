//! Leptos UI tests for the Trame chrome (Epic `ET`,
//! `ambre-spec-testing.md`, the "wasm" tier).
//!
//! The chrome (`ambre_trame::chrome`) is `cfg(target_arch = "wasm32")` -- leptos
//! CSR + DOM (`web-sys`/`wasm-bindgen`) that does not compile on the host. So its
//! tests run under the wasm target via the `wasm-bindgen-test-runner`, in
//! headless Chrome (`just test-wasm`).
//!
//! Two belts, per the story's DoD:
//!   - the **reactive / presentation belt** -- the pure inbound-event mirrors
//!     (`apply_style_event`, `mirror_event`) and the `StaticKey<Commands> -> AppCommand`
//!     mapping, exercised over real leptos signals but no DOM;
//!   - at least one **DOM `wasm-bindgen-test`** -- a component mounted into the
//!     real document, asserted through `web-sys`.
//!
//! On the host target the whole file is empty (the `cfg` gate below), so the
//! native tier (`just test-native`) skips it cleanly.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

/// The controls that leave the context panel, for the three applications.
#[path = "../../ambre-chrome/tests/support/panel_edge.rs"]
mod panel_edge;

use ambre_bus::{Col, Row, UiEvent};
use ambre_chrome::CommandStates;
use ambre_core::id::Sheet;
use ambre_core::id::{Document, Id};
use ambre_core::index::{Len, Pos};
use ambre_trame::chrome::{
    self, BOLD, FilterPopoverState, ITALIC, MERGE, REDO, ReorderSheet, SelStats, SheetTabs,
    SortApply, SortDialog, SortDialogState, StatusBar, StyleState, UNDO,
};
use ambre_trame::message::{
    BorderLine, CellFormat, CellHAlign, CellStyle, CellVAlign, LineMoves, LineRun, SheetName,
    SheetTab, SheetVisibility, Told, TrameCommand, TrameEvent,
};
use ambre_trame::ui::commands as registry;
use leptos::mount::mount_to;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

/// The events the chrome reads in these tests: TrameEvent documents, no channel.
type Event = UiEvent<TrameEvent>;

// Every test touches the DOM (or at least the leptos reactive graph backed by
// the browser), so run them inside headless Chrome rather than Node.
wasm_bindgen_test_configure!(run_in_browser);

/// Wrap a `StyleApplied` event the way the launcher relays it, so the mirror
/// under test sees exactly the shape it does in production.
fn style_applied(
    style: CellStyle,
    bold: ambre_core::Weight,
    italic: ambre_core::Slant,
    merged: ambre_trame::message::Merge,
    numeric: ambre_trame::message::CellValueKind,
) -> UiEvent<TrameEvent> {
    Event::Viewport {
        document_id: Id::<Document>::mint(),
        event: TrameEvent::StyleApplied {
            style,
            bold,
            italic,
            merged,
            numeric,
            link: None,
            list: ambre_trame::message::ListArrow::Hidden,
        },
    }
}

// -----------------------------------------------------------------------------
// Reactive / presentation belt
// -----------------------------------------------------------------------------

/// `apply_style_event` fans a `StyleApplied` out into every `StyleState` signal
/// the formatting toolbar subscribes to. This is the single style event, so
/// bold/italic/merged (reported beside the style) land here too.
#[wasm_bindgen_test]
fn style_applied_mirrors_into_style_state() {
    // A reactive owner is required to allocate signals outside a component.
    let _owner = OwnerScope::new();

    let state = StyleState::new();
    let style = CellStyle {
        underline: ambre_core::Underline::Underlined,
        wrap: ambre_core::Wrapping::Clip,
        h_align: CellHAlign::Right,
        v_align: CellVAlign::Bottom,
        format: CellFormat::Percent,
        ..CellStyle::default()
    };
    chrome::apply_style_event(
        &state,
        &style_applied(
            style,
            ambre_core::Weight::Bold,
            ambre_core::Slant::Upright,
            ambre_trame::message::Merge::Merged,
            ambre_trame::message::CellValueKind::Number,
        ),
    );

    assert_eq!(
        state.bold.get(),
        ambre_core::Weight::Bold,
        "bold reported separately must be mirrored"
    );
    assert_eq!(state.italic.get(), ambre_core::Slant::Upright);
    assert_eq!(
        state.merged.get(),
        ambre_trame::message::Merge::Merged,
        "merge pressed-state drives the merge toggle"
    );
    assert_eq!(state.underline.get(), ambre_core::Underline::Underlined);
    assert_eq!(state.wrap.get(), ambre_core::Wrapping::Clip);
    assert_eq!(
        state.numeric.get(),
        ambre_trame::message::CellValueKind::Number,
        "numeric gates Auto-alignment resolution"
    );
    assert_eq!(state.h_align.get(), CellHAlign::Right);
    assert_eq!(state.v_align.get(), CellVAlign::Bottom);
    assert_eq!(state.format.get(), CellFormat::Percent);
}

/// Any non-`StyleApplied` event leaves the `StyleState` untouched. The launcher
/// calls the mirror for every relayed event, so it must be a strict no-op for
/// the rest.
#[wasm_bindgen_test]
fn style_state_ignores_unrelated_events() {
    let _owner = OwnerScope::new();

    let state = StyleState::new();
    state.bold.set(ambre_core::Weight::Bold);
    let ev = Event::Viewport {
        document_id: Id::<Document>::mint(),
        event: TrameEvent::DataReset,
    };
    chrome::apply_style_event(&state, &ev);
    assert_eq!(
        state.bold.get(),
        ambre_core::Weight::Bold,
        "DataReset must not clobber the style state"
    );
}

/// `mirror_event` projects the authoritative Undo/Redo availability from
/// `TrameEvent::UndoState` into the command store the toolbar buttons read for
/// their `disabled` state.
#[wasm_bindgen_test]
fn undo_state_mirrors_into_command_store() {
    let _owner = OwnerScope::new();

    let store = CommandStates::new(chrome::COMMANDS.iter().map(|c| c.id));
    chrome::init_command_states(&store);
    // A fresh document starts with an empty history.
    assert_eq!(
        store.enabled_signal(UNDO).unwrap().get(),
        ambre_chrome::Availability::Disabled
    );
    assert_eq!(
        store.enabled_signal(REDO).unwrap().get(),
        ambre_chrome::Availability::Disabled
    );

    let ev = Event::Viewport {
        document_id: Id::<Document>::mint(),
        event: TrameEvent::UndoState {
            undo: ambre_core::Availability::Enabled,
            redo: ambre_core::Availability::Disabled,
        },
    };
    chrome::mirror_event(&store, &ev);
    assert_eq!(
        store.enabled_signal(UNDO).unwrap().get(),
        ambre_chrome::Availability::Enabled
    );
    assert_eq!(
        store.enabled_signal(REDO).unwrap().get(),
        ambre_chrome::Availability::Disabled
    );
}

/// The `StaticKey<Commands> -> AppCommand` mapping: structural intents become a concrete
/// `TrameCommand`, while UI-only intents (style toggles the launcher intercepts)
/// map to `None`.
#[wasm_bindgen_test]
fn command_to_app_maps_intents() {
    assert!(matches!(
        chrome::command_to_app(UNDO),
        Some(TrameCommand::Undo)
    ));
    assert!(matches!(
        chrome::command_to_app(REDO),
        Some(TrameCommand::Redo)
    ));
    // The Logic thread reads which way a toggle turns (`TRAME-440`).
    assert!(matches!(
        chrome::command_to_app(BOLD),
        Some(TrameCommand::ToggleCellStyle { .. })
    ));
    // "Sort range..." is a UI-only intent the launcher intercepts to open the
    // SortDialog (the dialog emits SortSelectionMulti itself); no direct mapping.
    assert!(chrome::command_to_app(chrome::SORT_RANGE_MULTI).is_none());
}

// -----------------------------------------------------------------------------
// DOM belt
// -----------------------------------------------------------------------------

fn document() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

/// Mount `view` into a fresh `<div>` appended to the body and return it.
///
/// DOM tests must clean up after themselves, but they must NOT wipe the whole
/// body. The `wasm-bindgen-test` browser harness keeps its own
/// `<pre id="output">` / `<pre id="console_output">` elements there. It routes
/// every `console.log` through them, including the final "test result: ..."
/// line the runner polls for.
///
/// Clearing the body (`set_inner_html("")`) deletes those elements. The next
/// log then throws `appendChild` on null, the summary is never written, and the
/// runner times out (SIGKILL). Scoping each test to its own container --
/// removed via `container.remove()` -- leaves the harness elements untouched.
/// The test's owner keeps the mount for the assertions, and the container
/// removal tears the page down.
/// A fresh reactive owner, current until the guard drops.
///
/// `Owner::set` alone leaves the thread-local pointing at the owner after the
/// test drops it, so the next test starts from a dead current owner. The
/// guard unsets it, then drops it, which cleans up every view mounted under it.
struct OwnerScope(Owner);

impl OwnerScope {
    fn new() -> Self {
        let owner = Owner::new();
        owner.set();
        Self(owner)
    }
}

impl Drop for OwnerScope {
    fn drop(&mut self) {
        self.0.clone().unset();
    }
}

fn mount_in_container<F, N>(f: F) -> web_sys::Element
where
    F: FnOnce() -> N + 'static,
    N: IntoView + 'static,
{
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    // The mount lives as long as the owner of the test, and leaves with the
    // signals it reads. A forgotten mount kept effects that could run in the
    // next test and read disposed signals.
    StoredValue::new_local(mount_to(target, f));
    container
}

/// The rule the owner replaced. The band shows the sum and the average of the numbers
/// selected, and no label and no other aggregate.
#[wasm_bindgen_test]
fn the_band_shows_the_sum_and_the_average_alone() {
    let container = mount_in_container(|| {
        let stats = RwSignal::new(Some(SelStats {
            count: ambre_core::Count::<ambre_trame::message::Cells>::new(3),
            numbers: totals(&[1.0, 2.0, 3.0]),
        }));
        let look = RwSignal::new(ambre_trame::ui::grid::GridLook::default());
        let zoom = RwSignal::new(ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE);
        let locale = RwSignal::new(None);
        view! { <StatusBar stats=stats look=look zoom=zoom locale=locale /> }
    });

    let stats: Vec<String> = (0..container.query_selector_all(".stat").unwrap().length())
        .filter_map(|i| container.query_selector_all(".stat").unwrap().item(i))
        .filter_map(|n| n.text_content())
        .collect();
    assert_eq!(stats, ["Sum 6", "Average 2"]);
    let text = container.text_content().unwrap_or_default();
    assert!(!text.contains("Trame"), "a label in {text}");

    container.remove();
}

/// `TRAME-UI-205`: a figure of the band groups the thousands of its whole
/// part as the locale groups them, and with no mark under no locale.
/// `TRAME-UI-206`: the band shows no frame rate, even in a development build.
#[wasm_bindgen_test]
fn the_band_groups_as_the_cells_and_shows_no_frame_rate() {
    let stats = || {
        Some(SelStats {
            count: ambre_core::Count::<ambre_trame::message::Cells>::new(2),
            numbers: totals(&[2400.0, 10180.0]),
        })
    };
    assert_eq!(
        status_text_in(stats(), Some("en")),
        "Sum 12,580Average 6,290",
        "en groups with a comma"
    );
    let text = status_text(stats());
    assert_eq!(text, "Sum 12580Average 6290", "no group under no locale");
    let text = status_text(Some(SelStats {
        count: ambre_core::Count::<ambre_trame::message::Cells>::new(2),
        numbers: totals(&[-1234.5, -1000.0]),
    }));
    assert_eq!(text, "Sum -2234.50Average -1117.25");
    let container = mount_in_container(|| {
        let stats = RwSignal::new(None);
        let look = RwSignal::new(ambre_trame::ui::grid::GridLook::default());
        let zoom = RwSignal::new(ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE);
        let locale = RwSignal::new(None);
        view! { <StatusBar stats=stats zoom=zoom look=look locale=locale /> }
    });
    assert!(
        container
            .query_selector(".statusbar-perf")
            .unwrap()
            .is_none(),
        "a frame chip in the band"
    );
    let text = container.text_content().unwrap_or_default();
    assert!(!text.contains("fps"), "a frame rate in {text}");
    container.remove();
}

/// `CHROME-276`: the band of the grid offers a Gridlines toggle and a
/// Headers toggle. Each shows its state, and a press writes the look of the
/// grid alone.
#[wasm_bindgen_test]
async fn the_gridlines_and_headers_toggles_show_their_state_and_write_the_look() {
    use ambre_trame::render::Gridlines;
    use ambre_trame::ui::grid::{GridLook, HeaderStrips};
    let look = RwSignal::new(GridLook::default());
    let container = mount_in_container(move || {
        let stats = RwSignal::new(None);
        let zoom = RwSignal::new(ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE);
        let locale = RwSignal::new(None);
        view! { <StatusBar stats=stats zoom=zoom look=look locale=locale /> }
    });
    let toggles = container.query_selector_all(".statusbar-toggle").unwrap();
    assert_eq!(toggles.length(), 2, "two toggles");
    let toggle = |i: u32| -> web_sys::HtmlElement { toggles.item(i).unwrap().dyn_into().unwrap() };
    // The icon's SVG carries whitespace text nodes, so the label is read
    // from its own element and from the accessible name, not the button.
    let labels: Vec<String> = (0..2)
        .filter_map(|i| toggle(i).query_selector(":scope > span").ok().flatten())
        .filter_map(|span| span.text_content())
        .collect();
    assert_eq!(labels, ["Gridlines", "Headers"]);
    let names: Vec<String> = (0..2)
        .filter_map(|i| toggle(i).get_attribute("aria-label"))
        .collect();
    assert_eq!(names, ["Gridlines", "Headers"]);
    for i in 0..2 {
        assert_eq!(
            toggle(i).get_attribute("aria-pressed").as_deref(),
            Some("true")
        );
    }
    toggle(0).click();
    assert_eq!(look.get_untracked().gridlines, Gridlines::Hidden);
    assert_eq!(look.get_untracked().headers, HeaderStrips::Shown);
    toggle(1).click();
    assert_eq!(look.get_untracked().headers, HeaderStrips::Hidden);
    // The pressed state is a reactive attribute: it follows the look once
    // the effects have run.
    leptos::task::tick().await;
    assert_eq!(
        toggle(0).get_attribute("aria-pressed").as_deref(),
        Some("false")
    );
    assert_eq!(
        toggle(1).get_attribute("aria-pressed").as_deref(),
        Some("false")
    );
    // The zoom still closes the band, after the two toggles.
    let last = container.last_element_child().expect("a status bar child");
    assert!(last.class_list().contains("statusbar-zoom"));
    container.remove();
}

/// The zoom chip closes the status bar, at its right end (`CHROME-206`).
#[wasm_bindgen_test]
fn the_zoom_chip_closes_the_status_bar() {
    let container = mount_in_container(|| {
        let stats = RwSignal::new(None);
        let look = RwSignal::new(ambre_trame::ui::grid::GridLook::default());
        let zoom = RwSignal::new(ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE);
        let locale = RwSignal::new(None);
        view! { <StatusBar stats=stats look=look zoom=zoom locale=locale /> }
    });
    let last = container.last_element_child().expect("a status bar child");
    assert!(
        last.class_list().contains("statusbar-zoom"),
        "the band ends on `{}`",
        last.class_name()
    );
    container.remove();
}

/// `CHROME-278`: the zoom menu of the grid ends on Fit to window, its chord
/// named. It adds the zoom to the selection while a range is selected, and
/// a row runs its command.
#[wasm_bindgen_test]
async fn the_zoom_menu_of_the_grid_offers_fit_to_window() {
    let ran = RwSignal::new(None);
    let stats = RwSignal::new(None);
    let container = mount_in_container(move || {
        let look = RwSignal::new(ambre_trame::ui::grid::GridLook::default());
        let zoom = RwSignal::new(ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE);
        let locale = RwSignal::new(None);
        view! {
            <StatusBar
                stats=stats
                look=look
                zoom=zoom
                locale=locale
                on_command=Callback::new(move |id| ran.set(Some(id)))
            />
        }
    });
    let chip: web_sys::HtmlElement = container
        .query_selector(".statusbar-zoom-btn")
        .unwrap()
        .expect("the chip")
        .dyn_into()
        .unwrap();
    let fits = |selector: &str| -> Vec<String> {
        let menu = container.query_selector(".statusbar-zoom-menu").unwrap();
        let Some(menu) = menu else {
            return Vec::new();
        };
        let rows = menu.query_selector_all(selector).unwrap();
        (0..rows.length())
            .filter_map(|i| rows.item(i))
            .filter_map(|n| n.text_content())
            .collect()
    };
    chip.click();
    settle().await;
    assert_eq!(fits(".statusbar-zoom-fit"), ["Fit to windowCtrl+Alt+0"]);
    let fit: web_sys::HtmlElement = container
        .query_selector(".statusbar-zoom-fit")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    fit.click();
    assert_eq!(ran.get_untracked(), Some(ambre_trame::chrome::FIT_WINDOW));
    settle().await;
    stats.set(Some(SelStats {
        count: ambre_core::Count::<ambre_trame::message::Cells>::new(4),
        numbers: None,
    }));
    if container
        .query_selector(".statusbar-zoom-menu")
        .unwrap()
        .is_none()
    {
        chip.click();
    }
    settle().await;
    assert_eq!(
        fits(".statusbar-zoom-fit"),
        ["Fit to windowCtrl+Alt+0", "Zoom to selection"]
    );
    container.remove();
}

/// The sheet tabs sit in the status bar, before its zoom (`CHROME-162`). A
/// tab in the band still activates its sheet, and the add button still adds
/// one.
#[wasm_bindgen_test]
fn the_sheet_tabs_sit_in_the_status_bar_before_the_zoom() {
    let activated = RwSignal::new(None::<Id<Sheet>>);
    let created = RwSignal::new(0_u32);
    let container = mount_in_container(move || {
        let tab = |id: &str, name: &str| SheetTab {
            id: Id::<Sheet>::from_text(id.to_owned()),
            name: SheetName::new(name).unwrap(),
        };
        let sheets = RwSignal::new(vec![tab("s0", "One"), tab("s1", "Two")]);
        let active = RwSignal::new(Id::<Sheet>::from_text("s0".to_owned()));
        let stats = RwSignal::new(None);
        let look = RwSignal::new(ambre_trame::ui::grid::GridLook::default());
        let zoom = RwSignal::new(ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE);
        let locale = RwSignal::new(None);
        view! {
            <StatusBar
                stats=stats
                look=look
                zoom=zoom
                locale=locale
                tabs=move || view! {
                    <SheetTabs
                        sheets=sheets
                        hidden=RwSignal::new(Vec::new())
                        active=active
                        on_activate=Callback::new(move |id| activated.set(Some(id)))
                        on_create=Callback::new(move |()| created.update(|n| *n += 1))
                        on_rename=Callback::new(move |_: (Id<Sheet>, SheetName)| {})
                        on_delete=Callback::new(move |_: Id<Sheet>| {})
                        on_visibility=Callback::new(move |_: (Id<Sheet>, SheetVisibility)| {})
                        on_reorder=Callback::new(move |_: ReorderSheet| {})
                    />
                }
            />
        }
    });

    let band = container
        .query_selector(".statusbar-tabs")
        .unwrap()
        .expect("the band holds the tabs");
    let zoom = container
        .query_selector(".statusbar-zoom")
        .unwrap()
        .expect("the band holds the zoom");
    assert_eq!(band.parent_element(), zoom.parent_element(), "one band");
    // The zoom follows the tabs in the band.
    let following = band.compare_document_position(&zoom);
    assert_ne!(following & web_sys::Node::DOCUMENT_POSITION_FOLLOWING, 0);
    assert_eq!(band.query_selector_all(".tab").unwrap().length(), 2);

    let second: web_sys::HtmlElement = band
        .query_selector_all(".tab")
        .unwrap()
        .item(1)
        .unwrap()
        .dyn_into()
        .unwrap();
    second.click();
    assert_eq!(
        activated.get_untracked(),
        Some(Id::<Sheet>::from_text("s1".to_owned()))
    );
    let add: web_sys::HtmlElement = band
        .query_selector(".tab-add")
        .unwrap()
        .expect("the add button")
        .dyn_into()
        .unwrap();
    add.click();
    assert_eq!(created.get_untracked(), 1);
    container.remove();
}

// Multi-column sort dialog (`trame-sort`): opens over a selection snapshot,
// offers one level per "Add sort level", and emits the chosen levels on Sort.
#[wasm_bindgen_test]
fn sort_dialog_adds_levels_and_emits_on_apply() {
    let doc = document();
    // Capture what the dialog emits when the user clicks "Sort". A signal (not an
    // Rc<RefCell>) so the callback stays Send + Sync as `Callback::new` requires.
    let emitted = RwSignal::new(None::<SortApply>);

    let container = mount_in_container(move || {
        let state = RwSignal::new(None::<SortDialogState>);
        let on_apply = Callback::new(move |req: SortApply| {
            emitted.set(Some(req));
        });
        // Open over a three-column selection (A..C), so the picker offers 3 cols.
        state.set(Some(SortDialogState {
            r1: Pos::<Row>::new(0),
            c1: Pos::<Col>::new(0),
            r2: Pos::<Row>::new(4),
            c2: Pos::<Col>::new(2),
        }));
        view! { <SortDialog state=state on_apply=on_apply /> }
    });

    // The dialog is mounted, with at least one sort level rendered.
    assert!(
        doc.query_selector(".ambre-sort-dialog").unwrap().is_some(),
        "sort dialog should be mounted when open"
    );
    assert!(
        doc.query_selector(".ambre-sort-level").unwrap().is_some(),
        "starts with a (primary) sort level"
    );

    // "Add sort level" appends a second level (asserted through the emitted
    // request below, which reads the levels signal directly).
    let add = doc
        .query_selector(".ambre-sort-add")
        .unwrap()
        .expect("add button present")
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap();
    add.click();

    // Toggle the header-row checkbox so the emitted request carries it.
    let header = doc
        .query_selector(".ambre-sort-header-toggle input")
        .unwrap()
        .expect("header toggle present")
        .dyn_into::<web_sys::HtmlInputElement>()
        .unwrap();
    header.click();

    // Click "Sort": the dialog emits the levels (distinct columns) + has_header.
    let apply = doc
        .query_selector(".ambre-sort-apply")
        .unwrap()
        .expect("sort button present")
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap();
    apply.click();

    let req = emitted.get_untracked().expect("Sort emitted a request");
    assert_eq!(
        req.header,
        ambre_trame::message::HeaderRow::Present,
        "header toggle carried into the request"
    );
    // Two distinct levels (the add-level default picks the next unused column).
    assert_eq!(req.sort_keys.len(), 2, "both levels emitted");
    assert_ne!(
        req.sort_keys[0].col, req.sort_keys[1].col,
        "distinct columns: a repeated column is dropped"
    );

    container.remove();
}

// -----------------------------------------------------------------------------
// Context-menu scope (`trame-context-menu`): the grouped/iconed entries and the
// header-scoped layout that drops the cell-only clipboard + merge groups.
// -----------------------------------------------------------------------------

/// Collect the command labels of an entry list, skipping separators.
fn item_commands(
    entries: &[ambre_chrome::MenuEntry],
) -> Vec<ambre_core::StaticKey<ambre_core::Commands>> {
    entries
        .iter()
        .filter_map(|e| match e {
            ambre_chrome::MenuEntry::Item(item) => Some(item.command()),
            ambre_chrome::MenuEntry::Separator
            | ambre_chrome::MenuEntry::Note(_)
            | ambre_chrome::MenuEntry::Row(_) => None,
        })
        .collect()
}

/// `CHROME-215`, `CHROME-353`, `CHROME-355`: the cell menu lists the rows of
/// the mockup in its three groups, each row with its icon. It ends on the
/// note of a selection. A row shows the chord its command declares, and none
/// for a command that declares none.
#[wasm_bindgen_test]
fn cell_menu_has_clipboard_and_merge() {
    use ambre_chrome::MenuEntry;
    let entries = chrome::context_entries_for(
        chrome::CtxScope::Cell,
        chrome::SheetFilter::Unfiltered,
        chrome::MenuLink::None,
        ambre_trame::message::Merge::Single,
        &|_| None,
    );
    let cmds = item_commands(&entries);
    for expected in [
        chrome::CUT,
        chrome::COPY,
        chrome::PASTE,
        chrome::PASTE_PLAIN,
        chrome::MERGE,
    ] {
        assert!(cmds.contains(&expected), "cell menu must list {expected:?}");
    }
    assert!(
        !cmds.contains(&chrome::UNMERGE),
        "the mockup lists no unmerge"
    );
    let seps = entries
        .iter()
        .filter(|e| matches!(e, MenuEntry::Separator))
        .count();
    assert_eq!(
        seps, 4,
        "clipboard | rows and columns | sort, filter and merge | data | comment"
    );
    for entry in &entries {
        if let MenuEntry::Item(item) = entry {
            assert!(item.icon().is_some(), "{:?} has an icon", item.command());
            let declared = ambre_chrome::commands::find(chrome::COMMANDS, item.command())
                .and_then(|c| c.chip());
            assert_eq!(item.shortcut(), declared, "{:?}", item.command());
        }
    }
    assert!(matches!(
        entries.last(),
        Some(MenuEntry::Note(ambre_chrome::MenuNote::AfterClipboard))
    ));
}

#[wasm_bindgen_test]
fn column_menu_keeps_column_ops_drops_cell_and_row_ops() {
    let entries = chrome::context_entries_for(
        chrome::CtxScope::Column,
        chrome::SheetFilter::Unfiltered,
        chrome::MenuLink::None,
        ambre_trame::message::Merge::Single,
        &|_| None,
    );
    let cmds = item_commands(&entries);
    // Column-axis structural + sort/filter survive...
    for expected in [
        chrome::INSERT_COL_LEFT,
        chrome::INSERT_COL_RIGHT,
        chrome::DELETE_COLS,
        chrome::SORT_RANGE_ASC,
        chrome::FILTER_COLUMN,
    ] {
        assert!(
            cmds.contains(&expected),
            "column menu must list {expected:?}"
        );
    }
    // ...the row-only inserts, the cell clipboard and merge do not.
    for absent in [
        chrome::INSERT_ROW_ABOVE,
        chrome::DELETE_ROWS,
        chrome::CUT,
        chrome::MERGE,
    ] {
        assert!(!cmds.contains(&absent), "column menu must drop {absent:?}");
    }
}

#[wasm_bindgen_test]
fn row_menu_keeps_row_ops_drops_column_inserts() {
    let entries = chrome::context_entries_for(
        chrome::CtxScope::Row,
        chrome::SheetFilter::Unfiltered,
        chrome::MenuLink::None,
        ambre_trame::message::Merge::Single,
        &|_| None,
    );
    let cmds = item_commands(&entries);
    for expected in [
        chrome::INSERT_ROW_ABOVE,
        chrome::INSERT_ROW_BELOW,
        chrome::DELETE_ROWS,
        chrome::SORT_RANGE_ASC,
    ] {
        assert!(cmds.contains(&expected), "row menu must list {expected:?}");
    }
    for absent in [chrome::INSERT_COL_LEFT, chrome::DELETE_COLS, chrome::CUT] {
        assert!(!cmds.contains(&absent), "row menu must drop {absent:?}");
    }
}

#[wasm_bindgen_test]
fn corner_menu_has_sheet_sort_only() {
    let entries = chrome::context_entries_for(
        chrome::CtxScope::Corner,
        chrome::SheetFilter::Unfiltered,
        chrome::MenuLink::None,
        ambre_trame::message::Merge::Single,
        &|_| None,
    );
    let cmds = item_commands(&entries);
    assert!(cmds.contains(&chrome::SORT_SHEET_ASC));
    // No per-row/column structural or clipboard ops on a whole-sheet selection.
    for absent in [
        chrome::INSERT_COL_LEFT,
        chrome::INSERT_ROW_ABOVE,
        chrome::CUT,
        chrome::MERGE,
    ] {
        assert!(!cmds.contains(&absent), "corner menu must drop {absent:?}");
    }
}

/// `TRAME-UI-271`: over three rows and two columns, the inserts of the menu
/// name the lines they add, and the deletes keep their name.
#[wasm_bindgen_test]
fn the_inserts_of_the_menu_name_the_lines_they_add() {
    use ambre_chrome::MenuEntry;
    let selection = ambre_trame::ui::panel::PanelSelection {
        insert_rows: ambre_core::index::Len::new(3),
        insert_cols: ambre_core::index::Len::new(2),
        ..Default::default()
    };
    let entries = chrome::context_entries_for(
        chrome::CtxScope::Cell,
        chrome::SheetFilter::Unfiltered,
        chrome::MenuLink::None,
        ambre_trame::message::Merge::Single,
        &|id| selection.counted_title(id),
    );
    let label = |command| {
        entries.iter().find_map(|entry| match entry {
            MenuEntry::Item(item) if item.command() == command => Some(item.label()),
            _ => None,
        })
    };
    assert_eq!(label(chrome::INSERT_ROW_ABOVE), Some("Insert 3 rows above"));
    assert_eq!(label(chrome::INSERT_ROW_BELOW), Some("Insert 3 rows below"));
    assert_eq!(
        label(chrome::INSERT_COL_LEFT),
        Some("Insert 2 columns to the left")
    );
    assert_eq!(label(chrome::DELETE_ROWS), Some("Delete row"));
}

#[wasm_bindgen_test]
fn filter_entry_toggles_with_filter_state() {
    // No active filter -> "Filter by column" offered, "Clear filter" absent.
    let none = item_commands(&chrome::context_entries_for(
        chrome::CtxScope::Cell,
        chrome::SheetFilter::Unfiltered,
        chrome::MenuLink::None,
        ambre_trame::message::Merge::Single,
        &|_| None,
    ));
    assert!(none.contains(&chrome::FILTER_COLUMN));
    assert!(!none.contains(&chrome::CLEAR_FILTER));
    // Active filter -> "Remove filter" offered, "Filter by column" absent.
    let active = item_commands(&chrome::context_entries_for(
        chrome::CtxScope::Cell,
        chrome::SheetFilter::Filtered,
        chrome::MenuLink::None,
        ambre_trame::message::Merge::Single,
        &|_| None,
    ));
    assert!(active.contains(&chrome::CLEAR_FILTER));
    assert!(!active.contains(&chrome::FILTER_COLUMN));
}

/// DOM test for the `SheetTabs` strip. It renders one `.tab` per sheet with the
/// active one flagged. A click on another tab emits `on_activate`, and the
/// trailing "+" emits `on_create`. Guards the canvas->DOM migration of the tab
/// strip.
#[wasm_bindgen_test]
fn sheet_tabs_render_active_and_emit_intents() {
    let activated = RwSignal::new(None::<Id<Sheet>>);
    let created = RwSignal::new(0_u32);

    let container = mount_in_container(move || {
        let tab = |id: &str, name: &str| SheetTab {
            id: Id::<Sheet>::from_text(id.to_owned()),
            name: SheetName::new(name).unwrap(),
        };
        let sheets = RwSignal::new(vec![tab("s0", "One"), tab("s1", "Two")]);
        let active = RwSignal::new(Id::<Sheet>::from_text("s1".to_owned()));
        view! {
            <SheetTabs
                sheets=sheets
                hidden=RwSignal::new(Vec::new())
                active=active
                on_activate=Callback::new(move |id| activated.set(Some(id)))
                on_create=Callback::new(move |()| created.update(|n| *n += 1))
                on_rename=Callback::new(move |_: (Id<Sheet>, SheetName)| {})
                on_delete=Callback::new(move |_: Id<Sheet>| {})
                on_visibility=Callback::new(move |_: (Id<Sheet>, SheetVisibility)| {})
                on_reorder=Callback::new(move |_: ReorderSheet| {})
            />
        }
    });

    let doc = document();
    // Two tabs, and exactly one carries the `.active` class (the second sheet).
    let tabs = container.query_selector_all(".tab").unwrap();
    assert_eq!(tabs.length(), 2, "expected one button per sheet");
    let active_tabs = container.query_selector_all(".tab.active").unwrap();
    assert_eq!(active_tabs.length(), 1, "exactly one active tab");
    let active_el: web_sys::Element = active_tabs.item(0).unwrap().dyn_into().unwrap();
    assert_eq!(active_el.text_content().unwrap_or_default(), "Two");

    // Clicking the first (inactive) tab emits `on_activate("s0")`.
    let first: web_sys::HtmlElement = tabs.item(0).unwrap().dyn_into().unwrap();
    first.click();
    assert_eq!(
        activated.get_untracked(),
        Some(Id::<Sheet>::from_text("s0".to_owned()))
    );

    // Clicking the trailing "+" emits `on_create`.
    let add: web_sys::HtmlElement = doc
        .query_selector(".tab-add")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    add.click();
    assert_eq!(created.get_untracked(), 1);

    container.remove();
}

/// The menu of a tab offers to hide its sheet, and to show each hidden sheet
/// by its name (`TRAME-UI-215`).
#[wasm_bindgen_test]
async fn the_tab_menu_hides_a_sheet_and_shows_a_hidden_one() {
    let asked = RwSignal::new(Vec::<(Id<Sheet>, SheetVisibility)>::new());
    let container = mount_in_container(move || {
        let tab = |id: &str, name: &str| SheetTab {
            id: Id::<Sheet>::from_text(id.to_owned()),
            name: SheetName::new(name).unwrap(),
        };
        let sheets = RwSignal::new(vec![tab("s0", "One"), tab("s1", "Two")]);
        let hidden = RwSignal::new(vec![tab("s2", "Secret")]);
        view! {
            <SheetTabs
                sheets=sheets
                hidden=hidden
                active=RwSignal::new(Id::<Sheet>::from_text("s0".to_owned()))
                on_activate=Callback::new(move |_: Id<Sheet>| {})
                on_create=Callback::new(move |()| {})
                on_rename=Callback::new(move |_: (Id<Sheet>, SheetName)| {})
                on_delete=Callback::new(move |_: Id<Sheet>| {})
                on_visibility=Callback::new(move |pair| asked.update(|a| a.push(pair)))
                on_reorder=Callback::new(move |_: ReorderSheet| {})
            />
        }
    });
    // Open the menu of the second tab, as a right-click does.
    let open_menu = || {
        let tabs = container.query_selector_all(".tab").unwrap();
        let second: web_sys::Element = tabs.item(1).unwrap().dyn_into().unwrap();
        // The listener sits on the tab itself, so the event needs no bubbling.
        let ev = web_sys::MouseEvent::new("contextmenu").unwrap();
        second.dispatch_event(&ev).unwrap();
    };
    let item = |selector: &str| -> web_sys::HtmlElement {
        document()
            .query_selector(selector)
            .unwrap()
            .expect("the menu holds the entry")
            .dyn_into()
            .unwrap()
    };

    open_menu();
    settle().await;
    let show = item(".ambre-tab-menu .ambre-tab-show");
    assert_eq!(show.text_content().unwrap_or_default(), "Show Secret");
    item(".ambre-tab-menu .ambre-tab-hide").click();
    settle().await;
    assert!(
        document()
            .query_selector(".ambre-tab-menu")
            .unwrap()
            .is_none(),
        "the menu stayed open"
    );
    open_menu();
    settle().await;
    item(".ambre-tab-menu .ambre-tab-show").click();
    assert_eq!(
        asked.get_untracked(),
        vec![
            (
                Id::<Sheet>::from_text("s1".to_owned()),
                SheetVisibility::Hidden
            ),
            (
                Id::<Sheet>::from_text("s2".to_owned()),
                SheetVisibility::Shown
            ),
        ]
    );
    container.remove();
}

/// A rename to a name the rule refuses keeps the editor open, its reason on
/// the field, and sends nothing. A valid name is sent (`TRAME-234`).
#[wasm_bindgen_test]
async fn sheet_tabs_refuse_a_name_the_rule_refuses() {
    let renamed = RwSignal::new(None::<(Id<Sheet>, SheetName)>);
    let container = mount_in_container(move || {
        let sheets = RwSignal::new(vec![SheetTab {
            id: Id::<Sheet>::from_text("s0".to_owned()),
            name: SheetName::new("One").unwrap(),
        }]);
        view! {
            <SheetTabs
                sheets=sheets
                hidden=RwSignal::new(Vec::new())
                active=RwSignal::new(Id::<Sheet>::from_text("s0".to_owned()))
                on_activate=Callback::new(move |_: Id<Sheet>| {})
                on_create=Callback::new(move |()| {})
                on_rename=Callback::new(move |pair| renamed.set(Some(pair)))
                on_delete=Callback::new(move |_: Id<Sheet>| {})
                on_visibility=Callback::new(move |_: (Id<Sheet>, SheetVisibility)| {})
                on_reorder=Callback::new(move |_: ReorderSheet| {})
            />
        }
    });
    let tab: web_sys::HtmlElement = container
        .query_selector(".tab")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    // The chrome delegates its listeners to the document, so each event
    // bubbles.
    let dbl = web_sys::Event::new("dblclick").unwrap();
    dbl.init_event_with_bubbles("dblclick", true);
    tab.dispatch_event(&dbl).unwrap();
    // The double click swaps the tab for the editor on a scheduled effect.
    settle().await;
    let field = || -> web_sys::HtmlInputElement {
        container
            .query_selector(".tab-rename")
            .unwrap()
            .expect("the rename editor is open")
            .dyn_into()
            .unwrap()
    };
    let enter = || {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key("Enter");
        init.set_bubbles(true);
        web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap()
    };

    field().set_value("Q1:Q2");
    field().dispatch_event(&enter()).unwrap();
    assert_eq!(renamed.get_untracked(), None, "a refused name is not sent");
    assert_eq!(
        field().get_attribute("aria-invalid").as_deref(),
        Some("true")
    );

    field().set_value("Data");
    field().dispatch_event(&enter()).unwrap();
    assert_eq!(
        renamed.get_untracked(),
        Some((
            Id::<Sheet>::from_text("s0".to_owned()),
            SheetName::new("Data").unwrap()
        ))
    );
    container.remove();
}

/// DOM test: every command button of the sheet's context panel announces the
/// label the registry declares (`ambre-spec-commands.md`, UI-THREAD-036).
///
/// It reads the rendered `aria-label` out of the DOM, so a literal written
/// back into the markup fails here rather than drifting in silence. Every
/// control names a declared command or property.
#[wasm_bindgen_test]
async fn the_panel_announces_the_registry_labels() {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    use ambre_trame::ui::panel;
    // A lone cell shows the sections of a range (`CHROME-436`).
    let selection = RwSignal::new(panel::PanelSelection {
        reference: ambre_core::Validated::new("B2"),
        cells: ambre_core::Count::new(1),
        ..Default::default()
    });
    let container = mount_in_container(move || {
        let content = chrome::trame_panel(chrome::TramePanelSignals {
            style: StyleState::new(),
            theme: RwSignal::new(ambre_canvas::Theme::Dark),
            on_command: Callback::new(|_| {}),
            on_style: Callback::new(|_| {}),
            on_link: Callback::new(|_| {}),
            selection,
            sheet: RwSignal::new(None),
            sheets: RwSignal::new(Vec::new()),
            active_sheet: RwSignal::new(Id::<Sheet>::from_text("s0".to_owned())),
            on_size: Callback::new(|_| {}),
            on_rename: Callback::new(|_| {}),
            threads: RwSignal::new(Vec::new()),
            on_comment: Callback::new(|_| {}),
            data: chrome::DataSignals::new(),
            on_data: Callback::new(|_| {}),
        });
        let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
        view! { <ContextPanel prefs=prefs title=content.title sections=content.sections cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    });
    leptos::task::tick().await;

    // Each choice of the freeze and print lists names the command it runs.
    let markers = ambre_chrome::reach_markers(&container);
    for &id in &panel::SHEET_COMMANDS {
        let reach = ambre_chrome::commands::Reach::Command(id);
        assert!(
            markers.iter().any(|m| reach.matches_marker(m)),
            "{id:?}: no choice reaches it"
        );
    }
    // A range shows the rows and columns, the sort and filter and the cell
    // controls, each unfolded.
    selection.set(panel::PanelSelection {
        reference: ambre_core::Validated::new("B2:D5"),
        cells: ambre_core::Count::new(12),
        ..Default::default()
    });
    leptos::task::tick().await;
    let shown = panel::ROW_COL_COMMANDS
        .iter()
        .chain(panel::RANGE_SORT_COMMANDS.iter())
        .chain([BOLD, ITALIC, MERGE].iter());
    let markers = ambre_chrome::reach_markers(&container);
    for &id in shown {
        let reach = ambre_chrome::commands::Reach::Command(id);
        assert!(
            markers.iter().any(|m| reach.matches_marker(m)),
            "{id:?}: no control reaches it"
        );
    }
    // `CHROME-249`: each command of the sort and filter is a text action
    // that leads with its icon, never a bare icon.
    for &id in &panel::RANGE_SORT_COMMANDS {
        let marker = ambre_chrome::commands::Reach::Command(id).marker();
        let action = container
            .query_selector(&format!(".ambre-action-text[data-reach=\"{marker}\"]"))
            .unwrap()
            .unwrap_or_else(|| panic!("{id:?} is a text action"));
        let first = action
            .first_element_child()
            .expect("an icon, then the label");
        assert_eq!(
            first.tag_name().to_lowercase(),
            "svg",
            "{id:?} leads with its icon"
        );
        let label = action
            .query_selector(".ambre-action-label")
            .unwrap()
            .and_then(|l| l.text_content())
            .unwrap_or_default();
        assert!(!label.trim().is_empty(), "{id:?} reads its label");
    }
    // `CHROME-420` to `CHROME-422`: a Row group, then a Column group, each
    // with its caption above its buttons. Each group holds two inserts that
    // read their direction, then a trash whose tooltip names the axis.
    let groups = container
        .query_selector_all(&format!(
            ".ambre-ctx-section[data-section=\"{}\"] .ambre-action-group",
            panel::ROWS_COLS.as_str()
        ))
        .unwrap();
    assert_eq!(groups.length(), 2);
    for (i, (caption, labels, trash)) in [
        ("Row", ["Above", "Below"], "Delete row"),
        ("Column", ["Left", "Right"], "Delete column"),
    ]
    .into_iter()
    .enumerate()
    {
        let group: web_sys::Element = groups
            .item(u32::try_from(i).unwrap())
            .unwrap()
            .dyn_into()
            .unwrap();
        let first = group.first_element_child().expect("the caption first");
        assert_eq!(first.class_name(), "ambre-action-caption");
        assert_eq!(first.text_content().as_deref(), Some(caption));
        let buttons = group.query_selector_all("button.ambre-action").unwrap();
        assert_eq!(buttons.length(), 3, "{caption}: two inserts and a trash");
        let read = |k: u32| -> web_sys::Element { buttons.item(k).unwrap().dyn_into().unwrap() };
        let label_of = |b: &web_sys::Element| {
            b.query_selector(".ambre-action-label")
                .unwrap()
                .and_then(|l| l.text_content())
        };
        for (k, label) in labels.into_iter().enumerate() {
            let button = read(u32::try_from(k).unwrap());
            assert_eq!(
                label_of(&button).as_deref(),
                Some(label),
                "{caption}: the insert reads its direction"
            );
            assert!(
                button.query_selector("svg").unwrap().is_some(),
                "{label} leads with its icon"
            );
        }
        let delete = read(2);
        assert!(
            delete.class_list().contains("ambre-action-icon"),
            "{caption}: the trash shows its icon alone"
        );
        // `CHROME-572`: the panel draws the trash of the mockup's panel, never
        // the band the menu draws.
        let glyph = delete
            .query_selector("svg")
            .unwrap()
            .map(|svg| svg.inner_html())
            .unwrap_or_default();
        assert!(
            !glyph.contains("M3 9h18v6H3z") && !glyph.contains("M9 3h6v18H9z"),
            "{caption}: {glyph}"
        );
        assert_eq!(
            label_of(&delete),
            None,
            "{caption}: the trash shows no label"
        );
        assert!(
            delete
                .query_selector(".ambre-tip-name")
                .unwrap()
                .and_then(|t| t.text_content())
                .is_some_and(|t| t == trash),
            "{caption}: the tooltip reads {trash}"
        );
    }
    assert_eq!(ambre_chrome::repeated_title(&container), None);
    assert_eq!(
        ambre_chrome::native_controls(&container),
        Vec::<String>::new()
    );
    // `CHROME-185`, `CHROME-186`: each icon names itself in a tooltip, with
    // the chord and the description its command declares.
    assert_eq!(
        ambre_chrome::untipped_icons(&container, chrome::COMMANDS),
        Vec::<String>::new()
    );
    // `CHROME-187`: the keyboard focus shows the tooltip of an icon.
    let bold = ambre_chrome::commands::Reach::Command(BOLD).marker();
    let icon: web_sys::HtmlElement = container
        .query_selector(&format!(".ambre-icon-button[data-reach=\"{bold}\"]"))
        .unwrap()
        .expect("the icon of bold")
        .dyn_into()
        .unwrap();
    let tip = icon.query_selector(".ambre-tip").unwrap().unwrap();
    assert_eq!(tip.get_attribute("data-shown").as_deref(), Some("false"));
    icon.focus().unwrap();
    leptos::task::tick().await;
    assert_eq!(tip.get_attribute("data-shown").as_deref(), Some("true"));
    assert_eq!(
        ambre_chrome::unreached_controls(&container),
        Vec::<String>::new(),
        "every control names its reach"
    );
    for marker in ambre_chrome::reach_markers(&container) {
        let declared = chrome::COMMANDS
            .iter()
            .any(|c| ambre_chrome::commands::Reach::Command(c.id).matches_marker(&marker))
            || panel::PROPERTIES
                .iter()
                .any(|p| ambre_chrome::commands::Reach::Property(p.id).matches_marker(&marker));
        assert!(declared, "{marker} is declared");
    }
    container.remove();
    // `TRAME-UI-271`: over three rows, the insert names the three it adds,
    // and its face still reads its direction alone.
    selection.update(|now| now.insert_rows = ambre_core::index::Len::new(3));
    leptos::task::tick().await;
    let above = container
        .query_selector("button.ambre-action[aria-label=\"Insert 3 rows above\"]")
        .unwrap()
        .expect("the insert names three rows");
    assert_eq!(
        above
            .query_selector(".ambre-action-label")
            .unwrap()
            .and_then(|l| l.text_content())
            .as_deref(),
        Some("Above")
    );
}

/// A cell with no stored alignment shows Bottom pressed in the Vertical
/// control of the panel (`TRAME-326`). A cell with no stored size reads `11`
/// in the size field (`TRAME-327`).
#[wasm_bindgen_test]
async fn a_cell_with_no_stored_alignment_shows_bottom_in_the_panel() {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    use ambre_trame::ui::panel;
    let style = StyleState::new();
    assert_eq!(style.v_align.get_untracked(), CellVAlign::Bottom);
    let selection = RwSignal::new(panel::PanelSelection {
        reference: ambre_core::Validated::new("B2"),
        cells: ambre_core::Count::new(1),
        ..Default::default()
    });
    let container = mount_in_container(move || {
        let content = chrome::trame_panel(chrome::TramePanelSignals {
            style,
            theme: RwSignal::new(ambre_canvas::Theme::Light),
            on_command: Callback::new(|_| {}),
            on_style: Callback::new(|_| {}),
            on_link: Callback::new(|_| {}),
            selection,
            sheet: RwSignal::new(None),
            sheets: RwSignal::new(Vec::new()),
            active_sheet: RwSignal::new(Id::<Sheet>::from_text("s0".to_owned())),
            on_size: Callback::new(|_| {}),
            on_rename: Callback::new(|_| {}),
            threads: RwSignal::new(Vec::new()),
            on_comment: Callback::new(|_| {}),
            data: chrome::DataSignals::new(),
            on_data: Callback::new(|_| {}),
        });
        let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
        view! { <ContextPanel prefs=prefs title=content.title sections=content.sections cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    });
    leptos::task::tick().await;
    let marker = ambre_chrome::commands::Reach::Property(panel::V_ALIGN).marker();
    let checked = container
        .query_selector(&format!(
            "[role=\"radiogroup\"][data-reach=\"{marker}\"] [aria-checked=\"true\"]"
        ))
        .unwrap()
        .expect("one vertical alignment is pressed");
    assert_eq!(
        checked.get_attribute("aria-label").as_deref(),
        Some("Align bottom")
    );
    let size = ambre_chrome::commands::Reach::Property(panel::SIZE).marker();
    let shown = container
        .query_selector(&format!("[data-reach=\"{size}\"] .ambre-select-value"))
        .unwrap()
        .and_then(|v| v.text_content());
    assert_eq!(shown.as_deref().map(str::trim), Some("11"));
}

/// `CHROME-246`: the range bar is the shared format bar. It shows each entry
/// `ui::panel::BAR` declares, save the unmerge of a merged cell. With no
/// anchor it draws nothing.
#[wasm_bindgen_test]
async fn the_range_bar_shows_the_declared_entries_over_a_range() {
    use ambre_trame::ui::panel;
    let anchor = RwSignal::new(None);
    let container = mount_in_container(move || {
        view! {
            <chrome::RangeBar
                anchor=anchor
                style=StyleState::new()
                theme=RwSignal::new(ambre_canvas::Theme::Light)
                on_command=Callback::new(|_| {})
                on_style=Callback::new(|_| {})
            />
        }
    });
    leptos::task::tick().await;
    assert!(
        container
            .query_selector(".ambre-format-bar")
            .unwrap()
            .is_none()
    );
    anchor.set(Some(panel::RangeBarAnchor {
        at: ambre_core::Point::new(
            ambre_core::Px::<ambre_core::View>::new(400.0),
            ambre_core::Px::<ambre_core::View>::new(80.0),
        ),
        right: ambre_core::Px::new(4000.0),
        over: panel::BarOver::Range,
    }));
    leptos::task::tick().await;
    assert!(
        container
            .query_selector(".ambre-format-bar")
            .unwrap()
            .is_some()
    );
    let markers = ambre_chrome::reach_markers(&container);
    for entry in panel::BAR
        .iter()
        .filter(|e| **e != ambre_chrome::commands::Reach::Command(chrome::UNMERGE))
    {
        assert!(markers.iter().any(|m| entry.matches_marker(m)), "{entry:?}");
    }
    // `CHROME-326`, `CHROME-327`: the bar of the mockup names its list
    // `Format` and sets a rule before merge. It holds one sort, and centres
    // on the top edge of the range.
    let bar = container
        .query_selector(".ambre-format-bar")
        .unwrap()
        .unwrap();
    assert_eq!(
        bar.query_selector(".ambre-select-value")
            .unwrap()
            .and_then(|v| v.text_content())
            .as_deref(),
        Some("Format")
    );
    assert!(bar.query_selector(".ambre-format-sep").unwrap().is_some());
    let descending = ambre_chrome::commands::Reach::Command(registry::SORT_RANGE_DESC);
    assert!(!markers.iter().any(|m| descending.matches_marker(m)));
    let rect = bar.get_bounding_client_rect();
    assert!(
        (f64::midpoint(rect.left(), rect.right()) - 400.0).abs() < 0.5,
        "centred on the anchor"
    );
    // It hangs 10 px clear of the range, as the mockup's `.near` does.
    let lift = f64::from(ambre_chrome::FORMAT_BAR_LIFT.get());
    assert!(
        (rect.top() - (80.0 - 10.0 - lift)).abs() < 0.5,
        "the bar starts at {}",
        rect.top()
    );
    container.remove();
}

/// The header names the selection, and the print group starts folded. Each
/// list shows the setup of the active sheet, and find has no control here.
#[wasm_bindgen_test]
async fn the_sheet_panel_names_the_selection_and_folds_its_print_group() {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    use ambre_trame::message::{FrozenPane, PageMargins, PageOrientation, PageSetup, PaperSize};
    use ambre_trame::ui::panel;
    let selection = RwSignal::new(panel::PanelSelection {
        reference: ambre_core::Validated::new("B2:D5"),
        cells: ambre_core::Count::new(12),
        ..Default::default()
    });
    let sheet = RwSignal::new(Some(panel::ActiveSheet {
        page: PageSetup {
            paper: PaperSize::Letter,
            orientation: PageOrientation::Landscape,
            margins: PageMargins::WIDE,
        },
        frozen: FrozenPane {
            rows: ambre_core::index::Len::new(1),
            ..FrozenPane::NONE
        },
    }));
    let container = mount_in_container(move || {
        let content = chrome::trame_panel(chrome::TramePanelSignals {
            style: StyleState::new(),
            theme: RwSignal::new(ambre_canvas::Theme::Dark),
            on_command: Callback::new(|_| {}),
            on_style: Callback::new(|_| {}),
            on_link: Callback::new(|_| {}),
            selection,
            sheet,
            sheets: RwSignal::new(vec![ambre_trame::message::SheetTab {
                id: Id::<Sheet>::from_text("s0".to_owned()),
                name: SheetName::new("Budget").unwrap(),
            }]),
            active_sheet: RwSignal::new(Id::<Sheet>::from_text("s0".to_owned())),
            on_size: Callback::new(|_| {}),
            on_rename: Callback::new(|_| {}),
            threads: RwSignal::new(Vec::new()),
            on_comment: Callback::new(|_| {}),
            data: chrome::DataSignals::new(),
            on_data: Callback::new(|_| {}),
        });
        let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
        view! {
            <ContextPanel
                prefs=prefs
                title=content.title
                subtitle=content.subtitle
                sections=content.sections
                cover=RwSignal::new(ambre_client_core::cover::Cover::default())
            />
        }
    });
    leptos::task::tick().await;
    let text = |selector: &str| {
        container
            .query_selector(selector)
            .unwrap()
            .unwrap_or_else(|| panic!("{selector}"))
            .text_content()
            .unwrap_or_default()
    };
    // `CHROME-317`, `CHROME-318`: a range reads `Cells`, then its reference and the cells
    // it spans (`CHROME-241`).
    assert_eq!(text(".ambre-ctx-title"), "Cells");
    assert_eq!(text(".ambre-ctx-subtitle"), "B2:D5 \u{b7} 12 cells");
    // `CHROME-436`: a range and a lone cell show one order of sections.
    let order = || {
        let list = container.query_selector_all(".ambre-ctx-section").unwrap();
        (0..list.length())
            .filter_map(|i| list.item(i))
            .filter_map(|n| leptos::wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(n).ok())
            .filter_map(|e| e.get_attribute("data-section"))
            .collect::<Vec<_>>()
    };
    // With no rule and no thread, the data sections and the comments stay
    // hidden behind the "+" row (`TRAME-UI-233`).
    let sections = ambre_trame::ui::data_tools::sections(
        &ambre_trame::ui::data_tools::SelectionRules::default(),
        &ambre_trame::ui::names::NameList::default(),
        ambre_trame::ui::data_tools::ThreadHere::Absent,
        &[],
    )
    .iter()
    .map(|k| k.as_str().to_owned())
    .collect::<Vec<_>>();
    assert_eq!(order(), sections);
    // `CHROME-321` to `CHROME-323`: the cell section lists the rows of the
    // mockup in its order, then the vertical alignment it does not draw. The
    // fill is the colour dropdown of the text colour, with no swatch inline.
    let labels = |key: ambre_core::StaticKey<ambre_core::PanelSections>| {
        let list = container
            .query_selector_all(&format!(
                ".ambre-ctx-section[data-section=\"{}\"] .ambre-kit-label",
                key.as_str()
            ))
            .unwrap();
        (0..list.length())
            .filter_map(|i| list.item(i))
            .filter_map(|n| n.text_content())
            .collect::<Vec<_>>()
    };
    // `CHROME-324`: the merge is the last row of the cell section. The link,
    // a row of the sheet alone, sits at the head (`CHROME-640`).
    assert_eq!(
        labels(panel::CELL),
        [
            "Font",
            "Style",
            "Link",
            "Fill",
            "Borders",
            "Alignment",
            "Vertical",
            "Merge"
        ]
    );
    // `CHROME-415`: the number section ends on the list of every format.
    assert_eq!(labels(panel::NUMBER), ["Format", "All formats"]);
    let in_cell = |selector: &str| {
        container
            .query_selector_all(&format!(
                ".ambre-ctx-section[data-section=\"{}\"] {selector}",
                panel::CELL.as_str()
            ))
            .unwrap()
            .length()
    };
    assert_eq!(in_cell(".ambre-swatch"), 0, "no swatch inline");
    assert_eq!(
        in_cell(".ambre-colour-strip"),
        2,
        "the fill and the border colour open the dropdown of the text colour"
    );
    let within = |key: ambre_core::StaticKey<ambre_core::PanelSections>, selector: &str| {
        container
            .query_selector_all(&format!(
                ".ambre-ctx-section[data-section=\"{}\"] {selector}",
                key.as_str()
            ))
            .unwrap()
            .length()
    };
    // `CHROME-413`: no actions section.
    assert!(!order().iter().any(|k| k == "trame.actions"));
    // `CHROME-324`, `CHROME-419`: the merge is a split button of its icon,
    // whose arrow opens merge horizontally, merge vertically and unmerge.
    let merge_marker = ambre_chrome::commands::Reach::Command(MERGE).marker();
    let split = container
        .query_selector(&format!(".ambre-split[data-reach=\"{merge_marker}\"]"))
        .unwrap()
        .expect("the split button of the merge");
    assert_eq!(split.query_selector_all("button").unwrap().length(), 2);
    let arrow: web_sys::HtmlElement = split
        .query_selector("[aria-label=\"Merge options\"]")
        .unwrap()
        .expect("the arrow of the merge")
        .dyn_into()
        .unwrap();
    arrow.click();
    leptos::task::tick().await;
    let items = split
        .query_selector_all("[role=\"menu\"] [role=\"menuitem\"]")
        .unwrap();
    let item = |k: u32| -> web_sys::Element { items.item(k).unwrap().dyn_into().unwrap() };
    let reaches: Vec<Option<String>> = (0..items.length())
        .map(|k| item(k).get_attribute("data-reach"))
        .collect();
    let marker = |id| {
        Some(
            ambre_chrome::commands::Reach::Command(id)
                .marker()
                .to_string(),
        )
    };
    assert_eq!(
        reaches,
        [
            marker(chrome::MERGE_ACROSS),
            marker(chrome::MERGE_DOWN),
            marker(chrome::UNMERGE)
        ],
        "the arrow opens the three variants in the order of the mockup"
    );
    let names: Vec<String> = (0..items.length())
        .map(|k| item(k).text_content().unwrap_or_default().trim().to_owned())
        .collect();
    assert_eq!(names, ["Merge horizontally", "Merge vertically", "Unmerge"]);
    for k in 0..items.length() {
        assert!(
            item(k).query_selector("svg").unwrap().is_some(),
            "each variant draws its icon"
        );
    }
    arrow.click();
    leptos::task::tick().await;
    // `CHROME-328`, `CHROME-414`: the format row holds the currency, the
    // percent, the two steps of the decimals and the grouping, five icons.
    let format_row = container
        .query_selector(&format!(
            ".ambre-ctx-section[data-section=\"{}\"] .ambre-kit-field",
            panel::NUMBER.as_str()
        ))
        .unwrap()
        .expect("the format row");
    let icons = format_row.query_selector_all("button").unwrap();
    let names = (0..icons.length())
        .filter_map(|i| icons.item(i))
        .filter_map(|n| leptos::wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(n).ok())
        .filter_map(|e| e.get_attribute("aria-label"))
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            "Currency format",
            "Percent format",
            "Fewer decimals",
            "More decimals",
            "Group thousands"
        ]
    );
    let reach_of = |id| ambre_chrome::commands::Reach::Property(id).marker();
    // `CHROME-329`, `CHROME-416`, `CHROME-417`: the borders row holds the
    // grid, then the list of the colour, then the list of the style. The grid
    // opens ten presets.
    let borders = container
        .query_selector(&format!(
            ".ambre-ctx-section[data-section=\"{}\"] [data-reach=\"{}\"]",
            panel::CELL.as_str(),
            reach_of(panel::BORDERS)
        ))
        .unwrap()
        .expect("the borders row");
    let triggers = borders.query_selector_all(":scope button").unwrap();
    let trigger_names = (0..triggers.length())
        .filter_map(|i| triggers.item(i))
        .filter_map(|n| leptos::wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(n).ok())
        .filter_map(|e| e.get_attribute("aria-label"))
        .collect::<Vec<_>>();
    assert_eq!(trigger_names.first().map(String::as_str), Some("Borders"));
    let colour = trigger_names
        .iter()
        .position(|n| n.starts_with("Border colour"))
        .expect("the list of the border colour");
    let line = trigger_names
        .iter()
        .position(|n| n == "Border style")
        .expect("the list of the border style");
    assert!(colour < line, "the colour, then the style");
    let grid_button: web_sys::HtmlElement = borders
        .query_selector("[aria-label=\"Borders\"]")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    grid_button.click();
    leptos::task::tick().await;
    assert_eq!(
        borders
            .query_selector_all(".ambre-borders-popover [role=\"menuitem\"]")
            .unwrap()
            .length(),
        10,
        "a grid of ten"
    );
    grid_button.click();
    leptos::task::tick().await;
    // `CHROME-330`: the alignment is one bar of exclusive choices.
    assert_eq!(
        within(
            panel::CELL,
            "[role=\"radiogroup\"][aria-label=\"Horizontal alignment\"]"
        ),
        1
    );
    // `CHROME-331`: the style row holds the underline, the strikethrough and
    // the text colour beside bold and italic.
    let style_row = container
        .query_selector_all(&format!(
            ".ambre-ctx-section[data-section=\"{}\"] .ambre-kit-field",
            panel::CELL.as_str()
        ))
        .unwrap()
        .item(1)
        .and_then(|n| leptos::wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(n).ok())
        .expect("the style row");
    for id in [panel::UNDERLINE, panel::STRIKETHROUGH, panel::TEXT_COLOUR] {
        assert!(
            style_row
                .query_selector(&format!("[data-reach=\"{}\"]", reach_of(id)))
                .unwrap()
                .is_some(),
            "{id:?} sits in the style row"
        );
    }
    selection.set(panel::PanelSelection {
        reference: ambre_core::Validated::new("C3"),
        cells: ambre_core::Count::new(1),
        ..Default::default()
    });
    leptos::task::tick().await;
    // `CHROME-437`, `CHROME-316`, `CHROME-315`: a lone cell reads the cell,
    // then its sheet in quotes.
    assert_eq!(text(".ambre-ctx-title"), "Cell C3");
    assert_eq!(text(".ambre-ctx-subtitle"), "sheet \u{201c}Budget\u{201d}");
    assert_eq!(order(), sections);
    // `CHROME-423`: a lone cell sorts the sheet by its column, filters and
    // clears; it offers no sort of a range.
    let markers = ambre_chrome::reach_markers(&container);
    for &id in &panel::CELL_SORT_COMMANDS {
        let reach = ambre_chrome::commands::Reach::Command(id);
        assert!(markers.iter().any(|m| reach.matches_marker(m)), "{id:?}");
    }
    let range_sort = ambre_chrome::commands::Reach::Command(registry::SORT_RANGE_ASC);
    assert!(!markers.iter().any(|m| range_sort.matches_marker(m)));
    // The field takes its value on the next tick of the new section.
    leptos::task::tick().await;
    let name = container
        .query_selector("[aria-label=\"Sheet name\"]")
        .unwrap()
        .expect("the sheet name field");
    let name = leptos::wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlInputElement>(name).unwrap();
    assert_eq!(name.value(), "Budget", "the field names the active sheet");

    let print = format!(
        ".ambre-ctx-section[data-section=\"{}\"]",
        panel::PRINT.as_str()
    );
    let folded = container
        .query_selector(&print)
        .unwrap()
        .expect("the print section")
        .get_attribute("data-folded");
    assert_eq!(folded.as_deref(), Some("true"), "print starts folded");
    // `CHROME-319`, `CHROME-412`: the number and the cell start open over a
    // lone cell. The rows and columns, the sort and filter and the sheet
    // start folded.
    let folded_of = |key: ambre_core::StaticKey<ambre_core::PanelSections>| {
        container
            .query_selector(&format!(
                ".ambre-ctx-section[data-section=\"{}\"]",
                key.as_str()
            ))
            .unwrap()
            .unwrap_or_else(|| panic!("{key:?}"))
            .get_attribute("data-folded")
    };
    for key in [panel::NUMBER, panel::CELL] {
        assert_eq!(folded_of(key).as_deref(), Some("false"), "{key:?} open");
    }
    for key in [panel::ROWS_COLS, panel::SORT_FILTER, panel::SHEET] {
        assert_eq!(folded_of(key).as_deref(), Some("true"), "{key:?} folded");
    }

    let value = |name: &str| text(&format!("[aria-label=\"{name}\"] .ambre-select-value"));
    // `CHROME-226`, `CHROME-425`: the name of the sheet, then one freeze
    // list per axis, each reading its own.
    assert_eq!(labels(panel::SHEET), ["Name", "Freeze"]);
    let freeze = container
        .query_selector_all(&format!(
            ".ambre-ctx-section[data-section=\"{}\"] .ambre-kit-field",
            panel::SHEET.as_str()
        ))
        .unwrap()
        .item(1)
        .and_then(|n| leptos::wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(n).ok())
        .expect("the freeze row");
    for name in ["Frozen rows", "Frozen columns"] {
        assert!(
            freeze
                .query_selector(&format!("[aria-label=\"{name}\"]"))
                .unwrap()
                .is_some(),
            "{name} sits in the freeze row"
        );
    }
    assert_eq!(value("Frozen rows"), "Up to this row");
    assert_eq!(value("Frozen columns"), "None");
    assert_eq!(value("Paper"), "Letter");
    assert_eq!(value("Margins"), "Wide");
    let landscape = container
        .query_selector(
            "[role=\"radiogroup\"][aria-label=\"Orientation\"] [aria-label=\"Page setup: landscape\"]",
        )
        .unwrap()
        .expect("a landscape segment")
        .get_attribute("aria-checked");
    assert_eq!(landscape.as_deref(), Some("true"));
    // Portrait and landscape draw two glyphs of distinct shapes.
    let glyph = |name: &str| {
        container
            .query_selector(&format!(
                "[role=\"radiogroup\"][aria-label=\"Orientation\"] [aria-label=\"{name}\"] svg"
            ))
            .unwrap()
            .unwrap_or_else(|| panic!("{name}"))
            .inner_html()
    };
    assert_ne!(
        glyph("Page setup: portrait"),
        glyph("Page setup: landscape")
    );

    let find = ambre_chrome::commands::Reach::Command(chrome::FIND);
    assert!(
        !ambre_chrome::reach_markers(&container)
            .iter()
            .any(|m| find.matches_marker(m)),
        "find has no control in the panel"
    );
    assert!(
        container
            .query_selector("[aria-label=\"Number format\"] .ambre-select-value")
            .unwrap()
            .is_some(),
        "the number format reads as a list of its names"
    );
    container.remove();
}

/// A peer's delete of the cell under an open session reaches the user as a
/// toast, not the log alone (`TRAME-UI-176`).
#[wasm_bindgen_test]
fn a_lost_edit_reaches_the_user() {
    let _owner = OwnerScope::new();
    let toasts = ambre_chrome::Toasts::new();
    chrome::notify_event(
        &toasts,
        &Event::Viewport {
            document_id: Id::<Document>::mint(),
            event: TrameEvent::EditTargetGone {
                session: ambre_bus::Token::FIRST,
                text: None,
            },
        },
    );
    let root = mount_in_container(move || view! { <ambre_chrome::ToastHost toasts=toasts /> });
    let text = root
        .query_selector(".ambre-toast")
        .unwrap()
        .expect("the loss is on screen, not in the log")
        .text_content()
        .unwrap_or_default();
    assert!(text.contains("deleted the cell you were editing"), "{text}");
    assert!(text.contains("still in the editor"), "{text}");
    root.remove();
}

/// `INTEROP-007`: what an import carried and left out reaches the user as the
/// shared sentence, on screen and not in the log alone.
#[wasm_bindgen_test]
fn an_interop_report_reaches_the_user() {
    use ambre_bus::interop::{Direction, FileFormat, InteropAnswer, Occurrences, Outcome};
    use ambre_trame::message::{TrameConstruct, TrameReport};
    let _owner = OwnerScope::new();
    let toasts = ambre_chrome::Toasts::new();
    let mut report = TrameReport::new(Direction::Import, FileFormat::Csv);
    report.record_count(
        TrameConstruct::Row,
        Outcome::Carried,
        ambre_core::Count::<Occurrences>::new(2),
    );
    report.record_count(
        TrameConstruct::Column,
        Outcome::Carried,
        ambre_core::Count::<Occurrences>::new(2),
    );
    report.record(TrameConstruct::UnreadableRecord, Outcome::Dropped);
    chrome::notify_event(
        &toasts,
        &Event::Viewport {
            document_id: Id::<Document>::mint(),
            event: TrameEvent::Interop(InteropAnswer::ImportCompleted { report }),
        },
    );
    let root = mount_in_container(move || view! { <ambre_chrome::ToastHost toasts=toasts /> });
    let text = root
        .query_selector(".ambre-toast")
        .unwrap()
        .expect("the report is on screen")
        .text_content()
        .unwrap_or_default();
    assert!(text.contains("Imported 2 rows and 2 columns"), "{text}");
    assert!(text.contains("unreadable record"), "{text}");
    root.remove();
}

/// The totals of `values`, each a finite cell number. Their plain sum stands
/// for the Logic thread's exact one: the band shows what it is given.
fn totals(values: &[f64]) -> Option<ambre_trame::message::NumericStats> {
    use ambre_core::Bounded;
    use ambre_trame::message::{CellFloat, NumericStats};
    let numbers: Vec<Bounded<CellFloat>> = values
        .iter()
        .map(|&v| Bounded::<CellFloat>::new(v).unwrap())
        .collect();
    NumericStats::of_all(&numbers, Bounded::<CellFloat>::new(values.iter().sum()))
}

/// `LOCALE-021`: a status band in another locale than the workbook's says
/// so, and one in the workbook's says nothing.
#[wasm_bindgen_test]
fn the_status_bar_says_when_it_shows_another_locale() {
    let notice = |convention| {
        let container = mount_in_container(move || {
            let stats = RwSignal::new(None);
            let look = RwSignal::new(ambre_trame::ui::grid::GridLook::default());
            let zoom = RwSignal::new(ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE);
            let locale = RwSignal::new(Some(ambre_trame::ui::locale::LocaleView {
                document: ambre_client_core::DocumentLocale::parse("en").unwrap(),
                reader: ambre_client_core::ReaderLocale {
                    own: ambre_client_core::DocumentLocale::parse("fr").unwrap(),
                    convention,
                },
            }));
            view! { <StatusBar stats=stats look=look zoom=zoom locale=locale /> }
        });
        let text = container
            .query_selector(".statusbar-locale")
            .unwrap()
            .and_then(|node| node.text_content());
        container.remove();
        text
    };
    assert_eq!(
        notice(ambre_client_core::NumberConvention::AllMine).as_deref(),
        Some("Numbers shown in fr; the document is in en")
    );
    assert_eq!(notice(ambre_client_core::NumberConvention::TypeMine), None);
}

/// Mount the status band over `stats` and return its text.
fn status_text(stats: Option<SelStats>) -> String {
    status_text_in(stats, None)
}

/// Mount the status band over `stats` under the workbook locale `tag`, read
/// by a reader of the same locale, and return its text.
fn status_text_in(stats: Option<SelStats>, tag: Option<&str>) -> String {
    let view = tag.map(|tag| ambre_trame::ui::locale::LocaleView {
        document: ambre_client_core::DocumentLocale::parse(tag).unwrap(),
        reader: ambre_client_core::ReaderLocale {
            own: ambre_client_core::DocumentLocale::parse(tag).unwrap(),
            convention: ambre_client_core::NumberConvention::TypeMine,
        },
    });
    let container = mount_in_container(move || {
        let stats = RwSignal::new(stats);
        let look = RwSignal::new(ambre_trame::ui::grid::GridLook::default());
        let zoom = RwSignal::new(ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE);
        let locale = RwSignal::new(view);
        view! { <StatusBar stats=stats look=look zoom=zoom locale=locale /> }
    });
    let text = container
        .query_selector(".statusbar-stats")
        .unwrap()
        .expect("the aggregates band is mounted")
        .text_content()
        .unwrap_or_default();
    container.remove();
    text
}

/// A selection with no number shows no aggregate (`TRAME-UI-107`).
#[wasm_bindgen_test]
fn a_selection_with_no_number_shows_no_numeric_aggregate() {
    let text = status_text(Some(SelStats {
        count: ambre_core::Count::<ambre_trame::message::Cells>::new(4),
        ..SelStats::default()
    }));
    assert_eq!(text, "", "no number, no aggregate");
    let text = status_text(Some(SelStats {
        count: ambre_core::Count::<ambre_trame::message::Cells>::new(4),
        numbers: totals(&[5.0]),
    }));
    assert_eq!(text, "Sum 5Average 5");
    assert_eq!(status_text(None), "", "a cleared band shows nothing");
}

/// A whole aggregate reads with no decimals, any other with two
/// (`TRAME-UI-135`).
#[wasm_bindgen_test]
fn an_aggregate_reads_whole_or_with_two_decimals() {
    let text = status_text(Some(SelStats {
        count: ambre_core::Count::<ambre_trame::message::Cells>::new(3),
        numbers: totals(&[-2.0, 1.0 / 3.0, 9.5 - 1.0 / 3.0]),
    }));
    assert_eq!(text, "Sum 7.50Average 2.50");
    let text = status_text(Some(SelStats {
        count: ambre_core::Count::<ambre_trame::message::Cells>::new(2),
        numbers: totals(&[-2.0, 4.0]),
    }));
    assert_eq!(text, "Sum 2Average 1");
}

/// A sum past the largest finite number reads `#NUM!`, and so does its
/// average (`TRAME-UI-179`).
#[wasm_bindgen_test]
fn a_sum_past_the_largest_number_reads_num() {
    let text = status_text(Some(SelStats {
        count: ambre_core::Count::<ambre_trame::message::Cells>::new(2),
        numbers: totals(&[f64::MAX, f64::MAX]),
    }));
    for present in ["Sum #NUM!", "Average #NUM!"] {
        assert!(text.contains(present), "{present} not in {text}");
    }
    for absent in ["inf", "NaN"] {
        assert!(!text.contains(absent), "{absent} in {text}");
    }
}

/// A refusal from the Logic thread reaches the user as a toast
/// (`TRAME-UI-120`): a refused merge and a refused command each say why.
#[wasm_bindgen_test]
fn a_refusal_reaches_the_user_as_a_toast() {
    let _owner = OwnerScope::new();
    let toasts = ambre_chrome::Toasts::new();
    for event in [
        TrameEvent::MergeRejected {
            at: ambre_trame::CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(1)),
        },
        TrameEvent::Error {
            refusal: ambre_trame::message::TrameRefusal::LastSheet,
        },
    ] {
        chrome::notify_event(
            &toasts,
            &Event::Viewport {
                document_id: Id::<Document>::mint(),
                event,
            },
        );
    }
    let root = mount_in_container(move || view! { <ambre_chrome::ToastHost toasts=toasts /> });
    let toasts = root.query_selector_all(".ambre-toast").unwrap();
    let text: Vec<String> = (0..toasts.length())
        .filter_map(|i| toasts.item(i)?.text_content())
        .collect();
    assert_eq!(text.len(), 2, "{text:?}");
    assert!(text[0].contains("cell B1 is not empty"), "{text:?}");
    assert!(text[1].contains("at least one sheet"), "{text:?}");
    root.remove();
}

/// The message of an `Info` rule reaches the user as an information, and the
/// one of a `Warn` rule as a warning (`TRAME-UI-307`).
#[wasm_bindgen_test]
fn a_rule_speaks_in_its_own_tone() {
    use ambre_trame::message::ValidationTone;
    let _owner = OwnerScope::new();
    let toasts = ambre_chrome::Toasts::new();
    for tone in [ValidationTone::Information, ValidationTone::Warning] {
        chrome::notify_event(
            &toasts,
            &Event::Viewport {
                document_id: Id::<Document>::mint(),
                event: TrameEvent::ValidationWarning {
                    tone,
                    version: Default::default(),
                    row: Pos::<Row>::new(0),
                    col: Pos::<Col>::new(0),
                    message: "a, b".to_owned(),
                },
            },
        );
    }
    let root = mount_in_container(move || view! { <ambre_chrome::ToastHost toasts=toasts /> });
    for (class, words) in [
        (".ambre-toast.info", "Validation: a, b"),
        (".ambre-toast.warning", "Validation warning: a, b"),
    ] {
        let toast = root.query_selector(class).unwrap().expect("the toast");
        let text = toast.text_content().unwrap_or_default();
        assert!(text.contains(words), "{text}");
    }
    root.remove();
}

/// Let the effects a click scheduled run before the DOM is read. Wait for the
/// browser tasks they queue too, such as the `close` event of a dialog.
async fn settle() {
    for _ in 0..2 {
        let wait = js_sys::Promise::new(&mut |resolve, _| {
            let _ = web_sys::window()
                .unwrap()
                .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 0);
        });
        wasm_bindgen_futures::JsFuture::from(wait).await.unwrap();
    }
}

/// A relay over fresh signals, as the shell builds it.
fn relay() -> chrome::TrameRelay {
    chrome::TrameRelay {
        sort_dialog: RwSignal::new(None),
        filter_popover: RwSignal::new(None),
        filter_values: RwSignal::new(Vec::new()),
        sheets: RwSignal::new(Vec::new()),
        hidden_sheets: RwSignal::new(Vec::new()),
        sel_stats: RwSignal::new(None),
        locale: RwSignal::new(None),
        threads: RwSignal::new(Vec::new()),
        data: chrome::DataSignals::new(),
    }
}

fn button(root: &web_sys::Element, selector: &str) -> web_sys::HtmlButtonElement {
    root.query_selector(selector)
        .unwrap()
        .unwrap_or_else(|| panic!("{selector}"))
        .dyn_into()
        .unwrap()
}

/// A sort dialog over `state`, recording what it emits.
fn sort_dialog(
    state: RwSignal<Option<SortDialogState>>,
) -> (web_sys::Element, RwSignal<Option<SortApply>>) {
    let emitted = RwSignal::new(None::<SortApply>);
    let on_apply = Callback::new(move |req: SortApply| emitted.set(Some(req)));
    let root = mount_in_container(move || view! { <SortDialog state=state on_apply=on_apply /> });
    (root, emitted)
}

/// The rule the owner replaced. The toast a filter raises says how many rows it hid.
#[wasm_bindgen_test]
fn the_filter_toast_says_how_many_rows_it_hid() {
    let _owner = OwnerScope::new();
    let toasts = ambre_chrome::Toasts::new();
    chrome::notify_event(
        &toasts,
        &Event::Viewport {
            document_id: Id::<Document>::mint(),
            event: TrameEvent::FilterApplied {
                hidden_row_count: Len::<Row>::new(37),
                col: Pos::<Col>::new(2),
            },
        },
    );
    let root = mount_in_container(move || view! { <ambre_chrome::ToastHost toasts=toasts /> });
    let toast = root
        .query_selector(".ambre-toast")
        .unwrap()
        .and_then(|t| t.text_content())
        .expect("a toast");
    assert!(toast.contains("37"), "{toast}");
    root.remove();
}

/// `TRAME-UI-101`: the reply to a sort request opens the dialog, and it
/// offers exactly the columns of that range, D to F.
#[wasm_bindgen_test]
fn the_sort_reply_opens_the_dialog_over_its_columns() {
    let _owner = OwnerScope::new();
    let relay = relay();
    relay.absorb(&Event::Viewport {
        document_id: Id::<Document>::mint(),
        event: TrameEvent::SortRange {
            r1: Pos::<Row>::new(2),
            c1: Pos::<Col>::new(3),
            r2: Pos::<Row>::new(9),
            c2: Pos::<Col>::new(5),
        },
    });
    let (root, _) = sort_dialog(relay.sort_dialog);
    let options = root
        .query_selector_all(".ambre-sort-col [role=option]")
        .unwrap();
    let labels: Vec<String> = (0..options.length())
        .filter_map(|i| options.item(i)?.text_content())
        .collect();
    assert_eq!(labels, ["Column D", "Column E", "Column F"]);
    root.remove();
}

/// `TRAME-UI-286`: a peer inserts a column to the left, and the dialog and the
/// popover name the same columns still. One inserted inside the range changes
/// the columns the dialog lists, so it closes.
#[wasm_bindgen_test]
fn the_sort_dialog_and_the_filter_popover_follow_their_lines() {
    let _owner = OwnerScope::new();
    let relay = relay();
    let event = |event| Event::Viewport {
        document_id: Id::<Document>::mint(),
        event,
    };
    let col = Pos::<Col>::new;
    let inserted = |at: u32| {
        let run = |from: u32, to: u32, len: u32| LineRun {
            from: col(from),
            to: col(to),
            len: Len::<Col>::new(len),
        };
        TrameEvent::LinesMoved {
            from: ambre_core::Seq::nth(1),
            to: ambre_core::Seq::nth(2),
            rows: LineMoves {
                runs: vec![LineRun {
                    from: Pos::<Row>::ZERO,
                    to: Pos::<Row>::ZERO,
                    len: Len::<Row>::new(u32::MAX),
                }],
                told: Told::Every,
            },
            cols: LineMoves {
                runs: vec![run(0, 0, at), run(at, at + 1, 100)],
                told: Told::Every,
            },
        }
    };
    relay.sort_dialog.set(Some(SortDialogState {
        r1: Pos::<Row>::new(2),
        c1: col(3),
        r2: Pos::<Row>::new(9),
        c2: col(5),
    }));
    relay.filter_popover.set(Some(FilterPopoverState {
        col: col(4),
        at: ambre_core::Point::new(ambre_core::Px::ZERO, ambre_core::Px::ZERO),
    }));
    relay.absorb(&event(inserted(1)));
    let dialog = relay.sort_dialog.get_untracked().expect("the range holds");
    assert_eq!((dialog.c1, dialog.c2), (col(4), col(6)));
    let popover = relay
        .filter_popover
        .get_untracked()
        .expect("the column is there");
    assert_eq!(popover.col, col(5));
    relay.absorb(&event(inserted(5)));
    assert_eq!(relay.sort_dialog.get_untracked(), None);
}

/// `TRAME-UI-150`: the dialog holds one level at least and one per column at
/// most. Both bounds are reached and both buttons refuse past them.
#[wasm_bindgen_test]
async fn the_dialog_holds_one_level_to_one_per_column() {
    let state = RwSignal::new(Some(SortDialogState {
        r1: Pos::<Row>::new(0),
        c1: Pos::<Col>::new(0),
        r2: Pos::<Row>::new(4),
        c2: Pos::<Col>::new(2),
    }));
    let (root, _) = sort_dialog(state);
    let levels = || {
        root.query_selector_all(".ambre-sort-level")
            .unwrap()
            .length()
    };
    settle().await;
    assert_eq!(levels(), 1);
    assert!(button(&root, ".ambre-sort-remove").disabled(), "the floor");
    for _ in 0..2 {
        button(&root, ".ambre-sort-add").click();
        settle().await;
    }
    assert_eq!(levels(), 3);
    assert!(button(&root, ".ambre-sort-add").disabled(), "the ceiling");
    assert!(!button(&root, ".ambre-sort-remove").disabled());
    for _ in 0..2 {
        button(&root, ".ambre-sort-remove").click();
        settle().await;
    }
    assert_eq!(levels(), 1);
    assert!(button(&root, ".ambre-sort-remove").disabled(), "the floor");
    root.remove();
    // One column: the ceiling is the floor.
    let state = RwSignal::new(Some(SortDialogState {
        r1: Pos::<Row>::new(0),
        c1: Pos::<Col>::new(4),
        r2: Pos::<Row>::new(9),
        c2: Pos::<Col>::new(4),
    }));
    let (root, _) = sort_dialog(state);
    settle().await;
    assert!(button(&root, ".ambre-sort-add").disabled());
    root.remove();
}

/// `TRAME-UI-151`: the open dialog is modal, so the sheet behind it takes no
/// pointer. The keys are held by the shell's key listener.
#[wasm_bindgen_test]
async fn the_open_sort_dialog_is_modal() {
    let state = RwSignal::new(Some(SortDialogState {
        r1: Pos::<Row>::new(0),
        c1: Pos::<Col>::new(0),
        r2: Pos::<Row>::new(4),
        c2: Pos::<Col>::new(1),
    }));
    let (root, _) = sort_dialog(state);
    settle().await;
    let dialog = root
        .query_selector("dialog.ambre-sort-modal")
        .unwrap()
        .unwrap();
    assert!(dialog.matches(":modal").unwrap());
    root.remove();
}

/// `TRAME-UI-153`: cancel, the close button and the backdrop each close the
/// dialog and none of them sorts.
///
/// Each path ends in the native `close` event, which the browser queues as a
/// task of its own source. A timer tick does not order after it, so the test
/// awaits the event itself before it reads the snapshot.
#[wasm_bindgen_test]
async fn closing_the_sort_dialog_sorts_nothing() {
    for selector in [
        ".ambre-sort-cancel",
        ".ambre-sort-close",
        "dialog.ambre-sort-modal",
    ] {
        let state = RwSignal::new(Some(SortDialogState {
            r1: Pos::<Row>::new(0),
            c1: Pos::<Col>::new(0),
            r2: Pos::<Row>::new(4),
            c2: Pos::<Col>::new(2),
        }));
        let (root, emitted) = sort_dialog(state);
        settle().await;
        let dialog = root
            .query_selector("dialog.ambre-sort-modal")
            .unwrap()
            .unwrap();
        let closed = js_sys::Promise::new(&mut |resolve, _| {
            dialog
                .add_event_listener_with_callback("close", &resolve)
                .unwrap();
        });
        root.query_selector(selector)
            .unwrap()
            .unwrap_or_else(|| panic!("{selector}"))
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
        wasm_bindgen_futures::JsFuture::from(closed).await.unwrap();
        settle().await;
        assert_eq!(state.get_untracked(), None, "{selector}");
        assert_eq!(emitted.get_untracked(), None, "{selector}");
        root.remove();
    }
}

/// `CHROME-255`: the function of the creation bar asks the grid view to open
/// the editor of the active cell on the sign of a formula. Nothing reaches the
/// shell, and the sheet's bar offers it.
#[wasm_bindgen_test]
fn the_function_of_the_creation_bar_asks_the_grid_for_a_formula() {
    use ambre_chrome::CommandHandler;
    let handler = ambre_trame::chrome::TrameHandler {
        find: chrome::find_port(),
        filter_popover: RwSignal::new(None),
        filter_values: RwSignal::new(Vec::new()),
        style: ambre_trame::chrome::StyleState::new(),
        anchor: RwSignal::new(None),
        view_cmd: RwSignal::new(None),
        sheets: RwSignal::new(Vec::new()),
        data: ambre_trame::chrome::DataSignals::new(),
    };
    assert!(
        handler
            .on_command(ambre_trame::chrome::INSERT_FUNCTION)
            .is_empty()
    );
    assert_eq!(
        handler.view_cmd.get_untracked(),
        Some(ambre_trame::chrome::INSERT_FUNCTION)
    );
    let homed = ambre_chrome::creation_entries(ambre_trame::chrome::COMMANDS);
    assert!(
        homed
            .iter()
            .any(|c| c.id == ambre_trame::chrome::INSERT_FUNCTION)
    );
}

/// `CHROME-457`, `CHROME-458`: the chords of the mockup run what their
/// entries run. Add a sheet sends the sheet of the `+` of the strip. Filter
/// the column opens its popover. Merge cells and Sort reach the sheet. A
/// text field keeps `Alt+S`.
#[wasm_bindgen_test]
fn the_chords_of_the_mockup_run_their_entries() {
    use ambre_chrome::{CommandHandler, KeyRoute, KeyTarget, ShellAction};
    use ambre_trame::message::TrameCommand;
    let handler = ambre_trame::chrome::TrameHandler {
        find: chrome::find_port(),
        filter_popover: RwSignal::new(None),
        filter_values: RwSignal::new(Vec::new()),
        style: ambre_trame::chrome::StyleState::new(),
        anchor: RwSignal::new(None),
        view_cmd: RwSignal::new(None),
        sheets: RwSignal::new(Vec::new()),
        data: ambre_trame::chrome::DataSignals::new(),
    };
    let sent = |route: KeyRoute<TrameCommand>| match route {
        KeyRoute::Run(actions) => match actions.as_slice() {
            [ShellAction::Send(command)] => Some(format!("{command:?}")),
            _ => None,
        },
        KeyRoute::Yield => None,
    };
    let add = sent(handler.on_key(registry::ADD_SHEET, KeyTarget::Canvas)).expect("a command");
    assert_eq!(
        add,
        format!("{:?}", registry::add_sheet_command(&[])),
        "the + of the strip and the chord send one sheet"
    );
    assert!(sent(handler.on_key(registry::FILTER_COLUMN, KeyTarget::Canvas)).is_some());
    assert!(
        handler.filter_popover.get_untracked().is_some(),
        "the popover opens"
    );
    for (id, command) in [
        (registry::MERGE, TrameCommand::MergeSelection),
        (registry::SORT_RANGE_ASC, TrameCommand::SortSelectionAsc),
        (registry::SORT_RANGE_DESC, TrameCommand::SortSelectionDesc),
    ] {
        assert_eq!(
            sent(handler.on_key(id, KeyTarget::Canvas)),
            Some(format!("{command:?}")),
            "{id:?}"
        );
    }
    for id in [registry::SORT_RANGE_ASC, registry::SORT_RANGE_DESC] {
        assert!(
            matches!(handler.on_key(id, KeyTarget::TextField), KeyRoute::Yield),
            "{id:?} in a text field"
        );
    }
}

/// `TRAME-UI-290`, `TRAME-UI-294`: each chord of the table, read by the
/// keymap as the page reads it, does what its entry does. No chord ends in
/// nothing. In a text field `Ctrl+B` and `Ctrl+I` style no cell.
#[wasm_bindgen_test]
fn each_chord_of_the_keymap_does_what_its_entry_does() {
    use ambre_chrome::commands::{Armed, Keymap, Runs};
    use ambre_chrome::{CommandHandler, KeyRoute, KeyTarget, ShellAction};
    use ambre_trame::message::TrameCommand;
    let mut keymap = Keymap::default();
    chrome::bind_keys(&mut keymap);
    // What the handler hands the shell, and the panels it opened itself.
    let run = |act: &dyn Fn(&chrome::TrameHandler) -> Vec<ShellAction<TrameCommand>>| {
        let handler = chrome::TrameHandler {
            find: chrome::find_port(),
            filter_popover: RwSignal::new(None),
            filter_values: RwSignal::new(Vec::new()),
            style: StyleState::new(),
            anchor: RwSignal::new(None),
            view_cmd: RwSignal::new(None),
            sheets: RwSignal::new(Vec::new()),
            data: chrome::DataSignals::new(),
        };
        let mut did: Vec<String> = act(&handler)
            .iter()
            .map(|action| match action {
                ShellAction::Send(command) => format!("{command:?}"),
                ShellAction::OpenPalette => "the palette".to_owned(),
                ShellAction::PickFile(_) => "a picker".to_owned(),
                _ => "another action".to_owned(),
            })
            .collect();
        did.extend(untrack(|| handler.find.rows()).map(|_| "find".to_owned()));
        did.extend(
            handler
                .view_cmd
                .get_untracked()
                .map(|id| format!("the grid runs {id:?}")),
        );
        did
    };
    let mut pressed = Vec::new();
    for command in chrome::COMMANDS {
        for &chord in command.keybindings {
            let Runs::Chord(id) = keymap.read(Armed::Idle, chord).runs else {
                continue;
            };
            // The grid reads the chord of a jump itself, so the caret of an
            // open editor keeps it. The entry asks the grid for the same jump.
            if ambre_trame::ui::block_jumps::of_command(id).is_some() {
                let keyed = run(&|handler| match handler.on_key(id, KeyTarget::Canvas) {
                    KeyRoute::Yield => Vec::new(),
                    KeyRoute::Run(_) => panic!("the page takes the chord of {id:?}"),
                });
                assert!(keyed.is_empty(), "{id:?} runs once, in the grid");
                assert_eq!(
                    run(&|handler| handler.on_command(id)),
                    [format!("the grid runs {id:?}")]
                );
                continue;
            }
            let keyed = run(&|handler| match handler.on_key(id, KeyTarget::Canvas) {
                KeyRoute::Run(actions) => actions,
                KeyRoute::Yield => Vec::new(),
            });
            assert!(!keyed.is_empty(), "the chord of {id:?} does nothing");
            assert_eq!(keyed, run(&|handler| handler.on_command(id)), "{id:?}");
            pressed.push(id);
        }
    }
    for id in [BOLD, ITALIC] {
        assert!(pressed.contains(&id), "{id:?} has a chord");
        let typed = run(&|handler| match handler.on_key(id, KeyTarget::TextField) {
            KeyRoute::Run(actions) => actions,
            KeyRoute::Yield => panic!("the browser takes {id:?}"),
        });
        assert!(typed.is_empty(), "{id:?} in a text field");
    }
}

/// `CHROME-298`, `CHROME-299`, `CHROME-304`: Import... and its chord open one
/// picker for every format Trame reads. The bytes of the file name the
/// reader, whatever the name of the file.
#[wasm_bindgen_test]
fn import_and_its_chord_open_one_picker_and_the_bytes_name_the_reader() {
    use ambre_chrome::{CommandHandler, FileAccept, KeyRoute, KeyTarget, ShellAction};
    use ambre_trame::message::{TrameCommand, TrameImport};
    let handler = ambre_trame::chrome::TrameHandler {
        find: chrome::find_port(),
        filter_popover: RwSignal::new(None),
        filter_values: RwSignal::new(Vec::new()),
        style: ambre_trame::chrome::StyleState::new(),
        anchor: RwSignal::new(None),
        view_cmd: RwSignal::new(None),
        sheets: RwSignal::new(Vec::new()),
        data: ambre_trame::chrome::DataSignals::new(),
    };
    let picked = |actions: Vec<ShellAction<TrameCommand>>| {
        let pick = match actions.as_slice() {
            [ShellAction::PickFile(pick)] => Some(pick),
            _ => None,
        }
        .expect("one picker");
        {
            assert_eq!(pick.accept, FileAccept::Spreadsheet);
            let read = |bytes: &[u8]| match (pick.read)(bytes.to_vec().into()) {
                TrameCommand::Interop(ambre_bus::interop::InteropRequest::Import(import)) => import,
                _ => panic!("an import"),
            };
            let xlsx = include_bytes!("../../ambre-xlsx/tests/fixtures/generated/trame.xlsx");
            let ods = include_bytes!("../../ambre-xlsx/tests/fixtures/generated/trame.ods");
            assert!(matches!(read(xlsx), TrameImport::Xlsx(_)));
            assert!(matches!(read(ods), TrameImport::Ods(_)));
            assert!(matches!(read(b"a,b\n1,2\n"), TrameImport::Csv(_)));
        }
    };
    picked(handler.on_command(ambre_trame::chrome::IMPORT));
    let actions = match handler.on_key(ambre_trame::chrome::IMPORT, KeyTarget::Canvas) {
        KeyRoute::Run(actions) => Some(actions),
        KeyRoute::Yield => None,
    }
    .expect("the chord runs the entry");
    picked(actions);
}

/// The formula bar of a sheet takes the row of the mockup under the shell
/// and token sheets (`TRAME-UI-200` to `TRAME-UI-203`). The row is 32 px
/// with its border. A name box of 78 px comes first, then an italic `fx`,
/// then the content in the platform's monospace face.
#[wasm_bindgen_test]
async fn the_formula_bar_takes_the_row_of_the_mockup() {
    use ambre_chrome::{AppShell, FormulaBar, Header, Toolbar};
    use leptos::mount::mount_to;
    /// The shell and token sheets, as the page loads them.
    const STYLES: &str = include_str!("../../ambre-app/styles.css");
    const TOKENS: &str = include_str!("../../ambre-canvas/src/theme.css");
    let frame: web_sys::HtmlIFrameElement = document()
        .create_element("iframe")
        .unwrap()
        .dyn_into()
        .unwrap();
    frame
        .set_attribute("style", "width:1280px;height:300px;border:0")
        .unwrap();
    document().body().unwrap().append_child(&frame).unwrap();
    let inner = frame.content_document().unwrap();
    for css in [TOKENS, STYLES] {
        let sheet = inner.create_element("style").unwrap();
        sheet.set_text_content(Some(css));
        inner.head().unwrap().append_child(&sheet).unwrap();
    }
    let handle = mount_to(inner.body().unwrap(), move || {
        view! {
            <AppShell rows=ambre_chrome::ShellRows {
                toolbar: ambre_chrome::RowShown::Absent,
                formula_bar: ambre_chrome::RowShown::Shown,
                tabs: ambre_chrome::RowShown::Absent,
            }>
                <Header slot>"Ambre"</Header>
                <Toolbar slot>""</Toolbar>
                <FormulaBar slot>
                    <chrome::NameBox
                        cell_ref=RwSignal::new("B2".to_owned())
                        names=RwSignal::new(ambre_trame::ui::names::NameList::default())
                        sheet=RwSignal::new(Id::<Sheet>::from_text("s0".to_owned()))
                        on_command=Callback::new(|_| {})
                        on_leave=Callback::new(|()| {})
                    />
                    <chrome::FormulaBar
                        content=RwSignal::new("2400".to_owned())
                        on_action=Callback::new(|_| {})
                        locale=RwSignal::new(None)
                        live=RwSignal::new(ambre_trame::ui::completion::LiveEdit::Closed)
                    />
                </FormulaBar>
            </AppShell>
        }
    });
    leptos::task::tick().await;
    let _ = frame.offset_width();
    let element = |sel: &str| inner.query_selector(sel).unwrap().expect(sel);
    let style = |sel: &str, property: &str| {
        frame
            .content_window()
            .unwrap()
            .get_computed_style(&element(sel))
            .unwrap()
            .unwrap()
            .get_property_value(property)
            .unwrap()
    };
    let bar = element(".ambre-formulabar").get_bounding_client_rect();
    assert_eq!(bar.height(), 32.0, "the row and its border");
    let name = element(".name-box").get_bounding_client_rect();
    assert_eq!(name.width(), 78.0);
    let fx = element(".formula-fx");
    assert_eq!(fx.text_content().as_deref(), Some("fx"));
    assert_eq!(style(".formula-fx", "font-style"), "italic");
    let input = element(".formula-input").get_bounding_client_rect();
    let mark = fx.get_bounding_client_rect();
    assert!(
        name.right() <= mark.left() && mark.right() <= input.left(),
        "the name box, then fx, then the content"
    );
    for sel in [".name-box", ".formula-input"] {
        assert!(
            style(sel, "font-family").starts_with("ui-monospace"),
            "{sel} takes the monospace face"
        );
        assert_eq!(style(sel, "font-size"), "13px", "{sel}");
    }
    drop(handle);
    frame.remove();
}

/// `TRAME-UI-207`: under the shell sheets, a tab is a rounded label with no
/// separator. The active one reads on the sunken ground, in bold, with the
/// accent under it. The add button is a 22 px icon, and the figures follow the
/// tabs, left of the toggles.
#[wasm_bindgen_test]
async fn the_sheet_tabs_take_the_look_of_the_mockup() {
    use leptos::mount::mount_to;
    /// The shell and token sheets, as the page loads them.
    const STYLES: &str = include_str!("../../ambre-app/styles.css");
    const TOKENS: &str = include_str!("../../ambre-canvas/src/theme.css");
    let frame: web_sys::HtmlIFrameElement = document()
        .create_element("iframe")
        .unwrap()
        .dyn_into()
        .unwrap();
    frame
        .set_attribute("style", "width:1280px;height:200px;border:0")
        .unwrap();
    document().body().unwrap().append_child(&frame).unwrap();
    let inner = frame.content_document().unwrap();
    for css in [TOKENS, STYLES] {
        let sheet = inner.create_element("style").unwrap();
        sheet.set_text_content(Some(css));
        inner.head().unwrap().append_child(&sheet).unwrap();
    }
    let handle = mount_to(inner.body().unwrap(), move || {
        let tab = |id: &str, name: &str| SheetTab {
            id: Id::<Sheet>::from_text(id.to_owned()),
            name: SheetName::new(name).unwrap(),
        };
        let sheets = RwSignal::new(vec![tab("s0", "Expenses"), tab("s1", "Income")]);
        let active = RwSignal::new(Id::<Sheet>::from_text("s0".to_owned()));
        let stats = RwSignal::new(Some(SelStats {
            count: ambre_core::Count::<ambre_trame::message::Cells>::new(2),
            numbers: totals(&[1.0, 2.0]),
        }));
        let look = RwSignal::new(ambre_trame::ui::grid::GridLook::default());
        let zoom = RwSignal::new(ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE);
        let locale = RwSignal::new(None);
        view! {
            <div class="ambre-statusbar">
                <StatusBar
                    stats=stats
                    zoom=zoom
                    look=look
                    locale=locale
                    tabs=move || view! {
                        <SheetTabs
                            sheets=sheets
                            hidden=RwSignal::new(Vec::new())
                            active=active
                            on_activate=Callback::new(move |_: Id<Sheet>| {})
                            on_create=Callback::new(move |()| {})
                            on_rename=Callback::new(move |_: (Id<Sheet>, SheetName)| {})
                            on_delete=Callback::new(move |_: Id<Sheet>| {})
                            on_visibility=Callback::new(move |_: (Id<Sheet>, SheetVisibility)| {})
                            on_reorder=Callback::new(move |_: ReorderSheet| {})
                        />
                    }
                />
            </div>
        }
    });
    leptos::task::tick().await;
    let _ = frame.offset_width();
    let element = |sel: &str| inner.query_selector(sel).unwrap().expect(sel);
    let style = |sel: &str, property: &str| {
        frame
            .content_window()
            .unwrap()
            .get_computed_style(&element(sel))
            .unwrap()
            .unwrap()
            .get_property_value(property)
            .unwrap()
    };
    for sel in [".tab.active", ".tab:not(.active)"] {
        assert_eq!(style(sel, "border-right-width"), "0px", "{sel}");
        assert_eq!(style(sel, "border-top-width"), "0px", "{sel}");
        assert_eq!(style(sel, "border-top-left-radius"), "6px", "{sel}");
    }
    assert_eq!(
        style(".tab.active", "background-color"),
        "rgb(239, 236, 230)"
    );
    assert_eq!(style(".tab.active", "font-weight"), "600");
    assert!(style(".tab.active", "box-shadow").contains("inset"));
    assert_eq!(
        style(".tab:not(.active)", "background-color"),
        "rgba(0, 0, 0, 0)"
    );
    let add = element(".tab-add").get_bounding_client_rect();
    assert_eq!((add.width(), add.height()), (22.0, 22.0));
    assert!(element(".tab-add svg").get_bounding_client_rect().width() > 0.0);
    let tabs = element(".statusbar-tabs").get_bounding_client_rect();
    let figures = element(".statusbar-stats").get_bounding_client_rect();
    let toggle = element(".statusbar-toggle").get_bounding_client_rect();
    assert!(tabs.right() < figures.left() && figures.right() < toggle.left());
    assert!(
        figures.left() - tabs.right() < 40.0,
        "the figures follow the tabs"
    );
    drop(handle);
    frame.remove();
}

/// `CHROME-383`: the function of Trame's creation bar shows the sum glyph of
/// the mockup.
#[wasm_bindgen_test]
fn the_function_of_the_creation_bar_shows_the_sum_glyph() {
    let command = ambre_chrome::commands::find(registry::COMMANDS, registry::INSERT_FUNCTION)
        .expect("the function is in the table");
    let icon = chrome::icon_of(command).expect("the function declares a glyph");
    assert!(std::ptr::eq(icon, icondata::LuSigma));
}

/// `CHROME-381`: the number format list names the currency format with the
/// sign of the workbook's currency, the euro until a locale names another.
/// `CHROME-382`: the font list names the base face of a cell that
/// names no family.
#[wasm_bindgen_test]
async fn the_cell_section_names_the_currency_and_the_base_face() {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    use ambre_trame::ui::panel;
    let style = StyleState::new();
    style.format.set(CellFormat::Currency);
    let container = mount_in_container(move || {
        let content = chrome::trame_panel(chrome::TramePanelSignals {
            style,
            theme: RwSignal::new(ambre_canvas::Theme::Light),
            on_command: Callback::new(|_| {}),
            on_style: Callback::new(|_| {}),
            on_link: Callback::new(|_| {}),
            selection: RwSignal::new(panel::PanelSelection {
                reference: ambre_core::Validated::new("B2:D5"),
                cells: ambre_core::Count::new(12),
                ..Default::default()
            }),
            sheet: RwSignal::new(None),
            sheets: RwSignal::new(Vec::new()),
            active_sheet: RwSignal::new(Id::<Sheet>::from_text("s0".to_owned())),
            on_size: Callback::new(|_| {}),
            on_rename: Callback::new(|_| {}),
            threads: RwSignal::new(Vec::new()),
            on_comment: Callback::new(|_| {}),
            data: chrome::DataSignals::new(),
            on_data: Callback::new(|_| {}),
        });
        let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
        view! { <ContextPanel prefs=prefs title=content.title sections=content.sections cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    });
    leptos::task::tick().await;
    let field = |label: &str| {
        (0..container
            .query_selector_all(".ambre-kit-field")
            .unwrap()
            .length())
            .filter_map(|i| {
                container
                    .query_selector_all(".ambre-kit-field")
                    .unwrap()
                    .item(i)
            })
            .filter_map(|n| n.dyn_into::<web_sys::Element>().ok())
            .find(|f| {
                f.query_selector(".ambre-kit-label")
                    .unwrap()
                    .and_then(|l| l.text_content())
                    .is_some_and(|t| t.trim() == label)
            })
            .and_then(|f| f.text_content())
            .unwrap_or_default()
    };
    // The list of every format sits under the four format icons.
    let format = field("All formats");
    assert!(format.contains("Currency \u{b7} \u{20ac}"), "{format}");
    style.currency.set("\u{a3}");
    leptos::task::tick().await;
    let format = field("All formats");
    assert!(format.contains("Currency \u{b7} \u{a3}"), "{format}");
    let font = field("Font");
    assert!(font.contains("Noto Sans"), "{font}");
    container.remove();
}

/// `TRAME-UI-208`: under the shell sheets, a frame of a phone shows the formula
/// bar while a cell is edited alone. A desktop frame always shows it.
#[wasm_bindgen_test]
async fn a_phone_shows_the_formula_bar_while_a_cell_is_edited() {
    use ambre_chrome::{AppShell, FormulaBar, Header, Toolbar};
    use leptos::mount::mount_to;
    /// The shell and token sheets, as the page loads them.
    const STYLES: &str = include_str!("../../ambre-app/styles.css");
    const TOKENS: &str = include_str!("../../ambre-canvas/src/theme.css");
    use ambre_trame::ui::completion::{FormulaHelp, LiveEdit};
    for (width, live, shown) in [
        (400, LiveEdit::Closed, false),
        (400, LiveEdit::Text, true),
        (400, LiveEdit::Formula(FormulaHelp::Nothing), true),
        (1280, LiveEdit::Closed, true),
        (1280, LiveEdit::Formula(FormulaHelp::Nothing), true),
    ] {
        let frame: web_sys::HtmlIFrameElement = document()
            .create_element("iframe")
            .unwrap()
            .dyn_into()
            .unwrap();
        frame
            .set_attribute("style", &format!("width:{width}px;height:300px;border:0"))
            .unwrap();
        document().body().unwrap().append_child(&frame).unwrap();
        let inner = frame.content_document().unwrap();
        for css in [TOKENS, STYLES] {
            let sheet = inner.create_element("style").unwrap();
            sheet.set_text_content(Some(css));
            inner.head().unwrap().append_child(&sheet).unwrap();
        }
        let handle = mount_to(inner.body().unwrap(), move || {
            view! {
                <AppShell rows=ambre_chrome::ShellRows {
                    toolbar: ambre_chrome::RowShown::Absent,
                    formula_bar: ambre_chrome::RowShown::Shown,
                    tabs: ambre_chrome::RowShown::Absent,
                }>
                    <Header slot>"Ambre"</Header>
                    <Toolbar slot>""</Toolbar>
                    <FormulaBar slot>
                        <chrome::FormulaBar
                            content=RwSignal::new("2400".to_owned())
                            on_action=Callback::new(|_| {})
                            locale=RwSignal::new(None)
                            live=RwSignal::new(live)
                        />
                    </FormulaBar>
                </AppShell>
            }
        });
        leptos::task::tick().await;
        let _ = frame.offset_width();
        let bar = inner
            .query_selector(".ambre-formulabar")
            .unwrap()
            .expect("the shell lays the row out");
        let height = bar.get_bounding_client_rect().height();
        assert_eq!(
            height > 0.0,
            shown,
            "a frame of {width} px, {live:?}: {height} px"
        );
        drop(handle);
        frame.remove();
    }
}

/// `CHROME-303`: each row of Export whose label ends on an ellipsis asks its
/// options in the shell's dialog first, and no other row does.
#[wasm_bindgen_test]
fn each_export_row_with_an_ellipsis_asks_its_options_first() {
    use ambre_chrome::{CommandHandler, ShellAction};
    let handler = ambre_trame::chrome::TrameHandler {
        find: chrome::find_port(),
        filter_popover: RwSignal::new(None),
        filter_values: RwSignal::new(Vec::new()),
        style: ambre_trame::chrome::StyleState::new(),
        anchor: RwSignal::new(None),
        view_cmd: RwSignal::new(None),
        sheets: RwSignal::new(Vec::new()),
        data: ambre_trame::chrome::DataSignals::new(),
    };
    for row in ambre_trame::ui::commands::FILE_MENU.exports {
        let asks = matches!(
            handler.on_command(row.command).as_slice(),
            [ShellAction::AskOptions(_)]
        );
        assert_eq!(asks, row.label.en.ends_with("..."), "{}", row.label.en);
    }
}

/// The sections of the panel of a sheet, over `selection` and `style`.
fn sheet_panel(
    selection: RwSignal<ambre_trame::ui::panel::PanelSelection>,
    style: StyleState,
) -> ambre_chrome::PanelContent {
    chrome::trame_panel(chrome::TramePanelSignals {
        style,
        theme: RwSignal::new(ambre_canvas::Theme::Light),
        on_command: Callback::new(|_| {}),
        on_style: Callback::new(|_| {}),
        on_link: Callback::new(|_| {}),
        selection,
        sheet: RwSignal::new(None),
        sheets: RwSignal::new(Vec::new()),
        active_sheet: RwSignal::new(Id::<Sheet>::from_text("s0".to_owned())),
        on_size: Callback::new(|_| {}),
        on_rename: Callback::new(|_| {}),
        threads: RwSignal::new(Vec::new()),
        on_comment: Callback::new(|_| {}),
        data: chrome::DataSignals::new(),
        on_data: Callback::new(|_| {}),
    })
}

/// Mount the sheet's context panel over `selection`, with `style` as the
/// style of the active cell.
fn mount_sheet_panel(
    selection: RwSignal<ambre_trame::ui::panel::PanelSelection>,
    style: StyleState,
) -> web_sys::Element {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    mount_in_container(move || {
        let content = sheet_panel(selection, style);
        let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
        view! { <ContextPanel prefs=prefs title=content.title sections=content.sections cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    })
}

/// Whether `button` shows an icon and no words outside its tooltip.
fn shows_its_icon_alone(button: &web_sys::Element) -> bool {
    let children = button.children();
    let words = (0..children.length())
        .filter_map(|i| children.item(i))
        .filter(|c| !c.class_list().contains("ambre-tip"))
        .filter_map(|c| c.text_content())
        .any(|t| !t.trim().is_empty());
    button.query_selector("svg").unwrap().is_some() && !words
}

/// `TRAME-333`, `TRAME-336`, `TRAME-104`: the grouping toggle sits beside the decimal
/// steps, its icon alone. On a word in General the steps and the toggle are
/// off; on a number in General they are on. The toggle reads pressed while
/// the active cell groups.
#[wasm_bindgen_test]
async fn the_grouping_toggle_takes_a_number_in_general() {
    use ambre_trame::message::{CellFormat, CellValueKind, Grouping};
    use ambre_trame::ui::panel;
    let selection = RwSignal::new(panel::PanelSelection {
        reference: ambre_core::Validated::new("B2"),
        cells: ambre_core::Count::new(1),
        ..Default::default()
    });
    let style = StyleState::new();
    let container = mount_sheet_panel(selection, style);
    leptos::task::tick().await;
    let button = |reach: ambre_chrome::commands::Reach, label: &str| -> web_sys::Element {
        let row = container
            .query_selector(&format!(
                ".ambre-ctx-section[data-section=\"{}\"] .ambre-joined-row",
                panel::NUMBER.as_str()
            ))
            .unwrap()
            .expect("the format row");
        row.query_selector(&format!(
            "button[data-reach=\"{}\"][aria-label=\"{label}\"]",
            reach.marker()
        ))
        .unwrap()
        .unwrap_or_else(|| panic!("{label}"))
    };
    let toggle = || {
        button(
            ambre_chrome::commands::Reach::Command(chrome::GROUPING),
            "Group thousands",
        )
    };
    let more = || {
        button(
            ambre_chrome::commands::Reach::Property(panel::DECIMALS),
            "More decimals",
        )
    };
    assert!(shows_its_icon_alone(&toggle()));
    // A word in General: nothing to step or to group.
    assert!(toggle().has_attribute("disabled"));
    assert!(more().has_attribute("disabled"));
    // A number in General: a step or the toggle turns it to Number.
    style.numeric.set(CellValueKind::Number);
    leptos::task::tick().await;
    assert!(!toggle().has_attribute("disabled"));
    assert!(!more().has_attribute("disabled"));
    assert_eq!(
        toggle().get_attribute("aria-pressed").as_deref(),
        Some("false")
    );
    style.format.set(CellFormat::Number);
    style.grouping.set(Some(Grouping::Grouped));
    leptos::task::tick().await;
    assert_eq!(
        toggle().get_attribute("aria-pressed").as_deref(),
        Some("true")
    );
    // A date never groups.
    style.format.set(CellFormat::Date);
    style.grouping.set(None);
    leptos::task::tick().await;
    assert!(toggle().has_attribute("disabled"));
}

/// `CHROME-478`: over a lone cell both halves of the merge button are off,
/// and over a range both are on.
#[wasm_bindgen_test]
async fn the_merge_arrow_is_off_on_a_lone_cell() {
    use ambre_trame::ui::panel;
    let selection = RwSignal::new(panel::PanelSelection {
        reference: ambre_core::Validated::new("B2"),
        cells: ambre_core::Count::new(1),
        ..Default::default()
    });
    let container = mount_sheet_panel(selection, StyleState::new());
    leptos::task::tick().await;
    let merge_marker = ambre_chrome::commands::Reach::Command(MERGE).marker();
    let halves = || {
        let split = container
            .query_selector(&format!(".ambre-split[data-reach=\"{merge_marker}\"]"))
            .unwrap()
            .expect("the split button of the merge");
        let buttons = split.query_selector_all(":scope > button").unwrap();
        (0..buttons.length())
            .filter_map(|i| buttons.item(i))
            .filter_map(|n| n.dyn_into::<web_sys::Element>().ok())
            .map(|b| b.has_attribute("disabled"))
            .collect::<Vec<_>>()
    };
    assert_eq!(halves(), [true, true], "a lone cell has nothing to merge");
    selection.set(panel::PanelSelection {
        reference: ambre_core::Validated::new("B2:D5"),
        cells: ambre_core::Count::new(12),
        ..Default::default()
    });
    leptos::task::tick().await;
    assert_eq!(halves(), [false, false], "a range merges");
}

/// `TRAME-UI-291`: over one merged cell the arrow of the merge is on and
/// offers unmerge alone. The merge beside it is off.
#[wasm_bindgen_test]
async fn the_merge_arrow_offers_unmerge_over_one_merged_cell() {
    let selection = RwSignal::new(ambre_trame::ui::panel::PanelSelection {
        reference: ambre_core::Validated::new("B2"),
        cells: ambre_core::Count::new(1),
        ..Default::default()
    });
    let style = StyleState::new();
    let container = mount_sheet_panel(selection, style);
    style.merged.set(ambre_trame::message::Merge::Merged);
    leptos::task::tick().await;
    let split = container
        .query_selector("[data-cell-part=\"merge\"]")
        .unwrap()
        .expect("the merge");
    let main = split.query_selector("button").unwrap().expect("the icon");
    assert!(main.has_attribute("disabled"));
    let arrow = button(&split, "[aria-label=\"Merge options\"]");
    assert!(!arrow.has_attribute("disabled"));
    arrow.click();
    leptos::task::tick().await;
    let items = split.query_selector_all(".ambre-split-item").unwrap();
    assert_eq!(items.length(), 1);
    assert_eq!(
        items.item(0).and_then(|i| i.text_content()).as_deref(),
        Some("Unmerge")
    );
    container.remove();
}

/// `CHROME-399`, `CHROME-441`, `CHROME-443`, `CHROME-463`. In the cell
/// and number sections, a choice among visual values is a list. Its button
/// previews the current value, then an arrow. An icon that is a convention
/// stands alone in a group that names it. A choice among named concepts is
/// a list in text. The four number icons are two joined groups.
#[wasm_bindgen_test]
async fn the_cell_lists_preview_their_value_and_the_number_icons_join() {
    use ambre_core::Wrapping;
    use ambre_trame::ui::panel;
    let selection = RwSignal::new(panel::PanelSelection {
        reference: ambre_core::Validated::new("B2:D5"),
        cells: ambre_core::Count::new(12),
        ..Default::default()
    });
    let style = StyleState::new();
    let container = mount_sheet_panel(selection, style);
    leptos::task::tick().await;
    let one = |sel: &str| -> web_sys::Element {
        container
            .query_selector(sel)
            .unwrap()
            .unwrap_or_else(|| panic!("{sel}"))
    };
    let property = |id| ambre_chrome::commands::Reach::Property(id).marker();

    // `CHROME-399`, `CHROME-418`: the wrap is a list of overflow, wrap and
    // clip. Its button previews the current choice, then an arrow; each row
    // draws its icon, then its name.
    let wrap_row = one(&format!("[data-reach=\"{}\"]", property(panel::WRAP)));
    let trigger: web_sys::HtmlElement = wrap_row
        .query_selector("button[aria-label=\"Text wrapping\"]")
        .unwrap()
        .expect("the button of the wrap list")
        .dyn_into()
        .unwrap();
    assert!(
        trigger
            .query_selector(".ambre-preview-arrow")
            .unwrap()
            .is_some()
    );
    assert_eq!(
        trigger.get_attribute("aria-expanded").as_deref(),
        Some("false")
    );
    let preview = || {
        trigger
            .query_selector("svg")
            .unwrap()
            .expect("the preview")
            .inner_html()
    };
    trigger.click();
    leptos::task::tick().await;
    let rows = wrap_row
        .query_selector_all("[role=\"menu\"] [role=\"menuitemradio\"]")
        .unwrap();
    let row = |k: u32| -> web_sys::Element { rows.item(k).unwrap().dyn_into().unwrap() };
    assert_eq!(rows.length(), 3, "overflow, wrap, then clip");
    let names: Vec<String> = (0..3)
        .map(|k| row(k).text_content().unwrap_or_default())
        .collect();
    assert_eq!(names, ["Overflow", "Wrap", "Clip"]);
    let glyph = |k: u32| row(k).query_selector("svg").unwrap().unwrap().inner_html();
    assert_eq!(preview(), glyph(0), "the button previews overflow");
    assert_eq!(
        row(0).get_attribute("aria-checked").as_deref(),
        Some("true")
    );
    let wrap_glyph = glyph(1);
    let clip_glyph = glyph(2);
    assert_ne!(wrap_glyph, clip_glyph, "each choice draws its own preview");
    trigger.click();
    leptos::task::tick().await;
    style.wrap.set(Wrapping::Wrap);
    leptos::task::tick().await;
    assert_eq!(preview(), wrap_glyph, "the button previews wrap");
    style.wrap.set(Wrapping::Clip);
    leptos::task::tick().await;
    assert_eq!(preview(), clip_glyph, "the button previews clip");

    // `CHROME-399`: the grid of borders and the style of the pen are lists
    // whose button shows a preview, then an arrow. The colour previews the
    // colour of the pen.
    let borders = one(&format!("[data-reach=\"{}\"]", property(panel::BORDERS)));
    for name in ["Borders", "Border style"] {
        let button = borders
            .query_selector(&format!("button[aria-label=\"{name}\"]"))
            .unwrap()
            .unwrap_or_else(|| panic!("{name}"));
        assert!(
            button
                .query_selector(".ambre-preview-arrow")
                .unwrap()
                .is_some(),
            "{name} ends on an arrow"
        );
    }
    let stroke = |borders: &web_sys::Element| {
        borders
            .query_selector("button[aria-label=\"Border style\"] > svg")
            .unwrap()
            .expect("the stroke of the pen")
            .inner_html()
    };
    let solid = stroke(&borders);
    style.border_line.set(BorderLine::Dashed);
    leptos::task::tick().await;
    assert_ne!(stroke(&borders), solid, "the button previews the stroke");
    assert!(borders.query_selector(".swatch-strip").unwrap().is_some());

    // `CHROME-463`, `CHROME-441`: the number format reads two joined groups,
    // the formats then the decimals. Each icon stands alone: the group and
    // its label give the context.
    let format_row = one(&format!(
        ".ambre-ctx-section[data-section=\"{}\"] .ambre-joined-row",
        panel::NUMBER.as_str()
    ));
    let groups = format_row.query_selector_all(".ambre-joined").unwrap();
    assert_eq!(groups.length(), 2);
    for (k, (label, size)) in [("Number format", 2), ("Decimals", 2)]
        .into_iter()
        .enumerate()
    {
        let group: web_sys::Element = groups
            .item(u32::try_from(k).unwrap())
            .unwrap()
            .dyn_into()
            .unwrap();
        assert_eq!(group.get_attribute("role").as_deref(), Some("group"));
        assert_eq!(group.get_attribute("aria-label").as_deref(), Some(label));
        let buttons = group.query_selector_all(":scope > button").unwrap();
        assert_eq!(buttons.length(), size, "{label}");
        for b in 0..buttons.length() {
            let button: web_sys::Element = buttons.item(b).unwrap().dyn_into().unwrap();
            assert!(shows_its_icon_alone(&button), "{label}: an icon alone");
        }
    }
    // `CHROME-441`: the alignments of each axis are icons alone under their
    // label.
    for name in ["Horizontal alignment", "Vertical alignment"] {
        let bar = one(&format!("[role=\"radiogroup\"][aria-label=\"{name}\"]"));
        let buttons = bar.query_selector_all("button").unwrap();
        assert!(buttons.length() >= 3, "{name}");
        for b in 0..buttons.length() {
            let button: web_sys::Element = buttons.item(b).unwrap().dyn_into().unwrap();
            assert!(shows_its_icon_alone(&button), "{name}: an icon alone");
        }
    }

    // `CHROME-443`: the formats, the freeze, the paper and the margins are
    // named concepts with no icon. Each is a list in text: its button reads a
    // word, and its rows draw no icon.
    for name in [
        "Number format",
        "Frozen rows",
        "Frozen columns",
        "Paper",
        "Margins",
    ] {
        let list = container.query_selector_all(".ambre-select").unwrap();
        let list = (0..list.length())
            .filter_map(|i| list.item(i))
            .filter_map(|n| n.dyn_into::<web_sys::Element>().ok())
            .find(|s| {
                s.query_selector(&format!(".ambre-select-trigger[aria-label=\"{name}\"]"))
                    .unwrap()
                    .is_some()
            })
            .unwrap_or_else(|| panic!("{name} is a list"));
        let options = list.query_selector_all("[role=\"option\"]").unwrap();
        assert!(options.length() >= 2, "{name}");
        for o in 0..options.length() {
            let option: web_sys::Element = options.item(o).unwrap().dyn_into().unwrap();
            assert!(
                option.query_selector("svg").unwrap().is_none(),
                "{name}: text"
            );
            assert!(
                !option.text_content().unwrap_or_default().trim().is_empty(),
                "{name}: a word"
            );
        }
    }
    container.remove();
}

/// `CHROME-445`, `CHROME-447`. The inserts of a row or a column differ by a
/// direction alone, and the sorts by a direction or an object. Each one is a
/// text action that leads with its icon. Each delete is a lone action whose
/// trash is universal: it shows its icon alone.
#[wasm_bindgen_test]
async fn the_sheet_actions_lead_with_their_icon_and_the_trash_stands_alone() {
    use ambre_trame::ui::panel;
    let selection = RwSignal::new(panel::PanelSelection {
        reference: ambre_core::Validated::new("B2:D5"),
        cells: ambre_core::Count::new(12),
        ..Default::default()
    });
    let container = mount_sheet_panel(selection, StyleState::new());
    leptos::task::tick().await;
    let action = |id: ambre_core::StaticKey<ambre_core::Commands>| -> web_sys::Element {
        let marker = ambre_chrome::commands::Reach::Command(id).marker();
        container
            .query_selector(&format!("button.ambre-action[data-reach=\"{marker}\"]"))
            .unwrap()
            .unwrap_or_else(|| panic!("{id:?} is an action"))
    };
    let leads_with_its_icon = |button: &web_sys::Element| {
        button.class_list().contains("ambre-action-text")
            && button
                .first_element_child()
                .is_some_and(|f| f.tag_name().eq_ignore_ascii_case("svg"))
            && button
                .query_selector(".ambre-action-label")
                .unwrap()
                .and_then(|l| l.text_content())
                .is_some_and(|t| !t.trim().is_empty())
    };
    let texts = panel::AXIS_GROUPS
        .iter()
        .flat_map(|g| g.inserts.iter().map(|&(id, _)| id))
        .chain(panel::RANGE_SORT_COMMANDS.iter().copied());
    for id in texts {
        assert!(
            leads_with_its_icon(&action(id)),
            "{id:?} leads with its icon"
        );
    }
    for group in panel::AXIS_GROUPS {
        let trash = action(group.delete);
        assert!(
            trash.class_list().contains("ambre-action-icon"),
            "{:?}",
            group.delete
        );
        assert!(
            shows_its_icon_alone(&trash),
            "{:?}: the trash alone",
            group.delete
        );
    }
    selection.set(panel::PanelSelection {
        reference: ambre_core::Validated::new("C3"),
        cells: ambre_core::Count::new(1),
        ..Default::default()
    });
    leptos::task::tick().await;
    for &id in &panel::CELL_SORT_COMMANDS {
        assert!(
            leads_with_its_icon(&action(id)),
            "{id:?} leads with its icon"
        );
    }
    container.remove();
}

/// `CHROME-449`: each command the panel shares with the range bar and the
/// context menu draws one glyph in the three.
#[wasm_bindgen_test]
async fn a_sheet_command_shows_one_icon_in_the_panel_the_bar_and_the_menu() {
    use ambre_trame::ui::panel;
    let selection = RwSignal::new(panel::PanelSelection {
        reference: ambre_core::Validated::new("B2:D5"),
        cells: ambre_core::Count::new(12),
        ..Default::default()
    });
    let root = mount_sheet_panel(selection, StyleState::new());
    let anchor = RwSignal::new(Some(panel::RangeBarAnchor {
        at: ambre_core::Point::new(
            ambre_core::Px::<ambre_core::View>::new(100.0),
            ambre_core::Px::<ambre_core::View>::new(80.0),
        ),
        right: ambre_core::Px::new(4000.0),
        over: panel::BarOver::Range,
    }));
    let bar = mount_in_container(move || {
        view! {
            <chrome::RangeBar
                anchor=anchor
                style=StyleState::new()
                theme=RwSignal::new(ambre_canvas::Theme::Light)
                on_command=Callback::new(|_| {})
                on_style=Callback::new(|_| {})
            />
        }
    });
    leptos::task::tick().await;
    let glyph = |host: &web_sys::Element, marker: &str| {
        host.query_selector(&format!("[data-reach=\"{marker}\"] svg"))
            .unwrap()
            .map(|svg| svg.inner_html())
    };
    let mut shared = 0;
    for entry in chrome::context_entries() {
        let ambre_chrome::MenuEntry::Item(item) = entry else {
            continue;
        };
        // The deletes of a row and of a column draw the trash in the panel
        // and the band of their axis in the menu. The mockup draws each so
        // (`CHROME-572`).
        if [
            ambre_trame::chrome::DELETE_ROWS,
            ambre_trame::chrome::DELETE_COLS,
        ]
        .contains(&item.command())
        {
            continue;
        }
        let marker = ambre_chrome::commands::Reach::Command(item.command()).marker();
        let Some(in_panel) = glyph(&root, &marker) else {
            continue;
        };
        let menu = item
            .icon()
            .expect("a menu row the panel shares draws an icon");
        // The panel's icon nests its path in groups, the menu's holds it
        // bare: the paths they draw are what they share.
        let paths = |svg: &str| -> Vec<String> {
            svg.split("d=\"")
                .skip(1)
                .filter_map(|rest| rest.split('"').next())
                .map(str::to_owned)
                .collect()
        };
        assert_eq!(
            paths(&in_panel),
            paths(menu.data),
            "{:?}: the panel and the menu",
            item.command()
        );
        if let Some(in_bar) = glyph(&bar, &marker) {
            assert_eq!(
                paths(&in_bar),
                paths(menu.data),
                "{:?}: the bar and the menu",
                item.command()
            );
        }
        shared += 1;
    }
    assert!(
        shared >= 6,
        "the inserts, the deletes, the sorts and the merge: {shared}"
    );
    root.remove();
    bar.remove();
}

/// `CHROME-403`: each row of action buttons of the panel fits one line at
/// the narrowest width of the panel, in each language Ambre ships. The Row
/// and the Column groups are the rows the longest words reach.
#[wasm_bindgen_test]
async fn each_row_of_actions_fits_one_line_in_every_locale() {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    use ambre_trame::ui::panel;
    /// The shell and token sheets, as the page loads them.
    const STYLES: &str = include_str!("../../ambre-app/styles.css");
    const TOKENS: &str = include_str!("../../ambre-canvas/src/theme.css");
    for locale in ambre_chrome::commands::Locale::ALL {
        ambre_chrome::set_language(locale);
        let frame: web_sys::HtmlIFrameElement = document()
            .create_element("iframe")
            .unwrap()
            .dyn_into()
            .unwrap();
        frame
            .set_attribute("style", "width:1280px;height:900px;border:0")
            .unwrap();
        document().body().unwrap().append_child(&frame).unwrap();
        let inner = frame.content_document().unwrap();
        for css in [TOKENS, STYLES] {
            let sheet = inner.create_element("style").unwrap();
            sheet.set_text_content(Some(css));
            inner.head().unwrap().append_child(&sheet).unwrap();
        }
        let selection = RwSignal::new(panel::PanelSelection {
            reference: ambre_core::Validated::new("B2:D5"),
            cells: ambre_core::Count::new(12),
            ..Default::default()
        });
        let handle = mount_to(inner.body().unwrap(), move || {
            let content = chrome::trame_panel(chrome::TramePanelSignals {
                style: StyleState::new(),
                theme: RwSignal::new(ambre_canvas::Theme::Light),
                on_command: Callback::new(|_| {}),
                on_style: Callback::new(|_| {}),
                on_link: Callback::new(|_| {}),
                selection,
                sheet: RwSignal::new(None),
                sheets: RwSignal::new(Vec::new()),
                active_sheet: RwSignal::new(Id::<Sheet>::from_text("s0".to_owned())),
                on_size: Callback::new(|_| {}),
                on_rename: Callback::new(|_| {}),
                threads: RwSignal::new(Vec::new()),
                on_comment: Callback::new(|_| {}),
                data: chrome::DataSignals::new(),
                on_data: Callback::new(|_| {}),
            });
            let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::MIN, Fold::Open);
            view! { <ContextPanel prefs=prefs title=content.title sections=content.sections cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
        });
        leptos::task::tick().await;
        // Open each folded section, so its rows take their place.
        let heads = inner
            .query_selector_all(".ambre-ctx-section[data-folded=\"true\"] .ambre-ctx-section-head")
            .unwrap();
        for i in 0..heads.length() {
            let head: web_sys::HtmlElement = heads.item(i).unwrap().dyn_into().unwrap();
            head.click();
        }
        leptos::task::tick().await;
        let _ = frame.offset_width();
        // A group of the panel is a row of action buttons under its caption.
        let rows = inner
            .query_selector_all(".ambre-ctx-section-body .ambre-action-group > .ambre-actions")
            .unwrap();
        assert!(
            rows.length() >= 2,
            "{locale:?}: the Row and the Column groups"
        );
        for r in 0..rows.length() {
            let row: web_sys::Element = rows.item(r).unwrap().dyn_into().unwrap();
            let buttons = row.query_selector_all(":scope > button").unwrap();
            let tops: Vec<f64> = (0..buttons.length())
                .filter_map(|b| buttons.item(b))
                .filter_map(|n| n.dyn_into::<web_sys::Element>().ok())
                .map(|b| b.get_bounding_client_rect().top())
                .collect();
            assert_eq!(tops.len(), 3, "{locale:?}: two inserts and a trash");
            assert!(
                tops.windows(2).all(|w| (w[0] - w[1]).abs() < 1.0),
                "{locale:?}: a group fits one line: {tops:?}"
            );
        }
        let groups = inner
            .query_selector_all(&format!(
                ".ambre-ctx-section[data-section=\"{}\"] .ambre-action-group",
                panel::ROWS_COLS.as_str()
            ))
            .unwrap();
        assert_eq!(
            groups.length(),
            2,
            "{locale:?}: the Row and the Column groups"
        );
        drop(handle);
        frame.remove();
    }
    ambre_chrome::set_language(ambre_chrome::commands::Locale::En);
}

/// The context panel over the cell of `selection`, holding `threads`. What
/// its comments section asks lands in `sent`.
fn comments_panel(
    threads: RwSignal<Vec<ambre_trame::message::CellThread>>,
    selection: RwSignal<ambre_trame::ui::panel::PanelSelection>,
    sent: RwSignal<Vec<ambre_trame::ui::comments::CommentIntent>>,
) -> web_sys::Element {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    mount_in_container(move || {
        let content = chrome::trame_panel(chrome::TramePanelSignals {
            style: StyleState::new(),
            theme: RwSignal::new(ambre_canvas::Theme::Light),
            on_command: Callback::new(|_| {}),
            on_style: Callback::new(|_| {}),
            on_link: Callback::new(|_| {}),
            selection,
            sheet: RwSignal::new(None),
            sheets: RwSignal::new(Vec::new()),
            active_sheet: RwSignal::new(Id::<Sheet>::from_text("s0".to_owned())),
            on_size: Callback::new(|_| {}),
            on_rename: Callback::new(|_| {}),
            threads,
            on_comment: Callback::new(move |intent| sent.update(|all| all.push(intent))),
            data: chrome::DataSignals::new(),
            on_data: Callback::new(|_| {}),
        });
        let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
        view! { <ContextPanel prefs=prefs title=content.title sections=content.sections cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    })
}

/// `TRAME-UI-344`: a reply of another user lands in an open thread. The reply
/// and the correction under way keep their words, and the field its focus.
#[wasm_bindgen_test]
async fn a_reply_of_a_peer_leaves_what_the_user_types() {
    use ambre_core::id::{Thread, User};
    use ambre_core::{Authored, Instant, PeerId, ThreadState};
    use ambre_trame::message::{CellPos, CellReply, CellThread, ReplyId, ReplyOwner};
    use ambre_trame::ui::comments::CommentIntent;
    let at = CellPos::new(Pos::<Row>::new(1), Pos::<Col>::new(1));
    let reply = |n: u64, owner: ReplyOwner, text: &str| CellReply {
        id: ReplyId {
            peer: PeerId::new(n),
            counter: ambre_core::OpCounter::new(0),
        },
        author: None,
        user: Id::<User>::mint(),
        owner,
        created_at: Instant::<Authored>::new(0),
        edited_at: None,
        text: text.to_owned(),
    };
    let mine = reply(1, ReplyOwner::Me, "tipo");
    let thread = CellThread {
        id: Id::<Thread>::mint_from(PeerId::new(1), ambre_core::IdCounter::ZERO),
        at: Some(at),
        state: ThreadState::Open,
        replies: vec![mine.clone()],
    };
    let threads = RwSignal::new(vec![thread.clone()]);
    let selection = RwSignal::new(ambre_trame::ui::panel::PanelSelection {
        active: at,
        ..Default::default()
    });
    let sent = RwSignal::new(Vec::<CommentIntent>::new());
    let container = comments_panel(threads, selection, sent);
    leptos::task::tick().await;
    let answer: web_sys::HtmlInputElement = container
        .query_selector(".ambre-trame-comment-answer")
        .unwrap()
        .expect("the reply field")
        .dyn_into()
        .unwrap();
    answer.set_value("half a rep");
    let input = web_sys::Event::new("input").unwrap();
    answer.dispatch_event(&input).unwrap();
    button(&container, ".ambre-trame-comment-edit").click();
    leptos::task::tick().await;
    let field: web_sys::HtmlTextAreaElement = container
        .query_selector(".ambre-trame-comment-correction")
        .unwrap()
        .expect("the field of the correction")
        .dyn_into()
        .unwrap();
    assert_eq!(field.value(), "tipo");
    field.set_value("typ");
    field
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();

    threads.update(|all| all[0].replies.push(reply(2, ReplyOwner::Another, "ok")));
    leptos::task::tick().await;
    let edits = container
        .query_selector_all(".ambre-trame-comment-edit")
        .unwrap();
    assert_eq!(edits.length(), 1, "the reply of another user has no Edit");
    assert!(field.is_connected() && answer.is_connected());
    assert_eq!(field.value(), "typ");
    assert_eq!(answer.value(), "half a rep");
    assert!(
        field.matches(":focus").unwrap(),
        "the field keeps the caret"
    );

    button(&container, ".ambre-trame-comment-save").click();
    assert!(
        sent.get_untracked()
            == [CommentIntent::Edit {
                thread: thread.id,
                reply: mine.id,
                text: "typ".to_owned(),
            }]
    );
}

/// `TRAME-UI-222`: the comments section shows the threads of the active
/// cell under their names, and no other. Its field opens a thread, and a
/// thread's buttons resolve it and delete it.
#[wasm_bindgen_test]
async fn the_comments_section_shows_the_threads_of_the_active_cell() {
    use ambre_core::id::{Thread, User};
    use ambre_core::{Authored, DisplayName, Instant, ThreadState, Validated};
    use ambre_trame::message::{CellPos, CellReply, CellThread, ReplyId, ReplyOwner};
    use ambre_trame::ui::comments::CommentIntent;
    use ambre_trame::ui::panel;
    let at = |row: u32, col: u32| CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col));
    let thread = |n: u64, cell: CellPos, text: &str| CellThread {
        id: Id::<Thread>::mint_from(ambre_core::PeerId::new(n), ambre_core::IdCounter::ZERO),
        at: Some(cell),
        state: ThreadState::Open,
        replies: vec![CellReply {
            author: Some(Validated::<DisplayName>::try_from("Ada".to_owned()).expect("a name")),
            id: ReplyId {
                peer: ambre_core::PeerId::new(n),
                counter: ambre_core::OpCounter::new(0),
            },
            user: Id::<User>::mint(),
            owner: ReplyOwner::Another,
            created_at: Instant::<Authored>::new(0),
            edited_at: None,
            text: text.to_owned(),
        }],
    };
    let shown = thread(1, at(1, 1), "why?");
    let threads = RwSignal::new(vec![shown.clone(), thread(2, at(2, 2), "elsewhere")]);
    let selection = RwSignal::new(panel::PanelSelection {
        reference: ambre_core::Validated::new("B2"),
        cells: ambre_core::Count::new(1),
        active: at(1, 1),
        ..panel::PanelSelection::default()
    });
    let sent = RwSignal::new(Vec::<CommentIntent>::new());
    let container = comments_panel(threads, selection, sent);
    leptos::task::tick().await;
    let section = format!(
        ".ambre-ctx-section[data-section=\"{}\"]",
        panel::COMMENTS.as_str()
    );
    let texts = |selector: &str| {
        let list = container
            .query_selector_all(&format!("{section} {selector}"))
            .unwrap();
        (0..list.length())
            .filter_map(|i| list.item(i))
            .filter_map(|n| n.text_content())
            .collect::<Vec<_>>()
    };
    assert_eq!(texts(".ambre-trame-comment-text"), ["why?"]);
    assert_eq!(texts(".ambre-trame-comment-author"), ["Ada"]);

    let marker =
        ambre_chrome::commands::Reach::Command(ambre_trame::ui::commands::COMMENT).marker();
    let field: web_sys::HtmlTextAreaElement = container
        .query_selector(&format!("{section} [data-reach=\"{marker}\"] textarea"))
        .unwrap()
        .expect("the field that opens a thread")
        .dyn_into()
        .unwrap();
    field.set_value("a note");
    field
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
    // The Enter that accepts a word of an input method posts nothing
    // (`CHROME-711`).
    for (code, posted) in [(229, 0), (13, 1)] {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key("Enter");
        init.set_key_code(code);
        let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init);
        field.dispatch_event(&ev.unwrap()).unwrap();
        assert_eq!(sent.with_untracked(Vec::len), posted, "code {code}");
    }
    button(&container, &format!("{section} .ambre-trame-comment-state")).click();
    button(
        &container,
        &format!("{section} .ambre-trame-comment-delete"),
    )
    .click();
    assert!(
        sent.get_untracked()
            == [
                CommentIntent::Add {
                    text: "a note".into()
                },
                CommentIntent::SetState {
                    thread: shown.id.clone(),
                    state: ThreadState::Resolved
                },
                CommentIntent::Delete {
                    thread: shown.id.clone()
                },
            ]
    );

    // Another active cell shows its own threads.
    selection.update(|s| s.active = at(2, 2));
    leptos::task::tick().await;
    assert_eq!(texts(".ambre-trame-comment-text"), ["elsewhere"]);
    container.remove();
}

/// `CHROME-650`: the rows and columns section ends on the Size group. A
/// column width field comes first, then a row height field, each in
/// pixels. `TRAME-UI-231`: a size out of range is refused, says why and
/// sends nothing. `TRAME-UI-229`: a size in range leaves as a column width.
#[wasm_bindgen_test]
async fn the_size_group_ends_the_rows_and_columns_and_refuses_a_size_out_of_range() {
    use ambre_trame::message::LineSize;
    use ambre_trame::ui::panel;
    let sent = RwSignal::new(None::<LineSize>);
    let selection = RwSignal::new(panel::PanelSelection {
        reference: ambre_core::Validated::new("B2:C4"),
        cells: ambre_core::Count::new(6),
        width: ambre_chrome::commands::Reading::Uniform(ambre_core::Px::new(120.0)),
        height: ambre_chrome::commands::Reading::Mixed,
        ..panel::PanelSelection::default()
    });
    let container = mount_in_container(move || {
        let content = chrome::trame_panel(chrome::TramePanelSignals {
            style: StyleState::new(),
            theme: RwSignal::new(ambre_canvas::Theme::Dark),
            on_command: Callback::new(|_| {}),
            on_style: Callback::new(|_| {}),
            on_link: Callback::new(|_| {}),
            selection,
            sheet: RwSignal::new(None),
            sheets: RwSignal::new(Vec::new()),
            active_sheet: RwSignal::new(Id::<Sheet>::from_text("s0".to_owned())),
            on_size: Callback::new(move |size| sent.set(Some(size))),
            on_rename: Callback::new(|_| {}),
            threads: RwSignal::new(Vec::new()),
            on_comment: Callback::new(|_| {}),
            data: chrome::DataSignals::new(),
            on_data: Callback::new(|_| {}),
        });
        let prefs = ambre_chrome::PanelPrefs::new(
            ambre_chrome::DockSide::Right,
            ambre_chrome::PanelWidth::DEFAULT,
            ambre_chrome::Fold::Open,
        );
        view! {
            <ambre_chrome::ContextPanel
                prefs=prefs
                title=content.title
                subtitle=content.subtitle
                sections=content.sections
                cover=RwSignal::new(ambre_client_core::cover::Cover::default())
            />
        }
    });
    leptos::task::tick().await;
    let section = format!(
        ".ambre-ctx-section[data-section=\"{}\"]",
        panel::ROWS_COLS.as_str()
    );
    let list = container
        .query_selector_all(&format!("{section} .ambre-kit-label"))
        .unwrap();
    let labels: Vec<String> = (0..list.length())
        .filter_map(|i| list.item(i))
        .filter_map(|n| n.text_content())
        .collect();
    let tail: Vec<&str> = labels
        .iter()
        .rev()
        .take(2)
        .rev()
        .map(String::as_str)
        .collect();
    assert_eq!(tail, ["Column width", "Row height"], "{labels:?}");
    let input = |name: &str| -> web_sys::HtmlInputElement {
        container
            .query_selector(&format!("{section} input[aria-label=\"{name}\"]"))
            .unwrap()
            .unwrap_or_else(|| panic!("the {name} field"))
            .dyn_into()
            .unwrap()
    };
    assert_eq!(input("Column width").value(), "120");
    assert_eq!(input("Row height").value(), "", "the rows disagree");
    assert_eq!(input("Row height").placeholder(), "Mixed");
    let change = || {
        let ev = web_sys::Event::new("change").unwrap();
        ev.init_event_with_bubbles("change", true);
        ev
    };

    input("Column width").set_value("5000");
    input("Column width").dispatch_event(&change()).unwrap();
    leptos::task::tick().await;
    assert_eq!(sent.get_untracked(), None, "a refused size is not sent");
    assert_eq!(
        input("Column width")
            .get_attribute("aria-invalid")
            .as_deref(),
        Some("true")
    );
    assert_eq!(
        input("Column width").title(),
        "a column is 24 to 4096 pixels wide"
    );

    input("Column width").set_value("150");
    input("Column width").dispatch_event(&change()).unwrap();
    leptos::task::tick().await;
    assert_eq!(
        sent.get_untracked(),
        Some(LineSize::ColWidth(ambre_core::Px::new(150.0)))
    );
    assert_eq!(input("Column width").get_attribute("aria-invalid"), None);
    container.remove();
}

/// `CHROME-651`, `CHROME-641`: over a range, the cell section draws the
/// shared fill, borders, two alignments and merge split button of the
/// toolkit, in that order. `CHROME-643`: the rows and columns section draws
/// the shared Row and Column groups.
#[wasm_bindgen_test]
async fn the_cell_sections_draw_the_shared_cell_parts() {
    use ambre_trame::ui::panel;
    let selection = RwSignal::new(panel::PanelSelection {
        reference: ambre_core::Validated::new("B2:D5"),
        cells: ambre_core::Count::new(12),
        ..panel::PanelSelection::default()
    });
    let container = mount_sheet_panel(selection, StyleState::new());
    leptos::task::tick().await;
    let parts_of = |section: &str| {
        let section = container
            .query_selector(&format!(".ambre-ctx-section[data-section=\"{section}\"]"))
            .unwrap()
            .expect("the section");
        ambre_chrome::cell::cell_parts(&section)
    };
    assert_eq!(
        parts_of(panel::CELL.as_str()),
        [
            "fill",
            "borders",
            "border-colour",
            "border-line",
            "h-align",
            "v-align",
            "merge",
        ]
        .map(str::to_owned)
    );
    assert_eq!(
        parts_of(panel::ROWS_COLS.as_str()),
        ["line-group", "line-group"].map(str::to_owned)
    );
    let cell = container
        .query_selector(&format!(
            ".ambre-ctx-section[data-section=\"{}\"]",
            panel::CELL.as_str()
        ))
        .unwrap()
        .expect("the cell section");
    // `CHROME-640`: the rows the sheet alone declares sit at the head.
    assert_shared_rows_run_unbroken(&cell);
    // `CHROME-642`: the sheet offers three alignments and no Justify, and
    // declares no padding.
    let aligns = cell
        .query_selector_all("[data-cell-part=\"h-align\"] [role=\"radio\"]")
        .unwrap();
    assert_eq!(aligns.length(), 3);
    assert!(
        cell.query_selector("[aria-label=\"Justify\"]")
            .unwrap()
            .is_none(),
        "a sheet cell does not justify"
    );
    assert!(!field_labels(&cell).iter().any(|l| l == "Padding"));
    container.remove();
}

/// The label of each field of `section`, in order.
fn field_labels(section: &web_sys::Element) -> Vec<String> {
    let fields = section
        .query_selector_all(".ambre-kit-field > .ambre-kit-label")
        .unwrap();
    (0..fields.length())
        .filter_map(|i| fields.item(i))
        .filter_map(|f| f.text_content())
        .collect()
}

/// `CHROME-640`: the fields of `section` that hold a shared cell part run
/// one after another, with no field of the application between two.
fn assert_shared_rows_run_unbroken(section: &web_sys::Element) {
    let fields = section.query_selector_all(".ambre-kit-field").unwrap();
    let shared: Vec<bool> = (0..fields.length())
        .filter_map(|i| fields.item(i))
        .filter_map(|f| f.dyn_into::<web_sys::Element>().ok())
        .map(|f| f.query_selector("[data-cell-part]").unwrap().is_some())
        .collect();
    let first = shared.iter().position(|s| *s).expect("a shared row");
    let last = shared.iter().rposition(|s| *s).expect("a shared row");
    assert!(
        shared[first..=last].iter().all(|s| *s),
        "a row of the sheet sits between two shared rows: {:?}",
        field_labels(section)
    );
}

/// `CHROME-648`, `CHROME-649`: each neutral edit of the shared cell controls
/// becomes one action of the sheet. A style edit sets the one property of
/// its control. A merge gesture is one command, which sends one message.
#[wasm_bindgen_test]
fn each_neutral_cell_edit_becomes_one_action_of_the_sheet() {
    use ambre_chrome::cell::{CellEdit, MergeGesture};
    use ambre_core::{BorderLine, BorderPen, BorderPreset, CellHAlign, CellVAlign};
    use ambre_trame::chrome::{CellAction, cell_action};
    use ambre_trame::message::{BorderEdit, StylePatch};
    let red = Some(ambre_core::Rgb::from_bits(0xC0_3020));
    let pen = BorderPen {
        line: BorderLine::Dashed,
        colour: red,
    };
    let preset = BorderPreset::Outline;
    let styles = [
        (
            CellEdit::Fill(red),
            StylePatch {
                bg: Some(red),
                ..StylePatch::default()
            },
        ),
        (
            CellEdit::Borders { preset, pen },
            StylePatch {
                border: Some(BorderEdit { preset, pen }),
                ..StylePatch::default()
            },
        ),
        (
            CellEdit::HAlign(CellHAlign::Right),
            StylePatch {
                h_align: Some(CellHAlign::Right),
                ..StylePatch::default()
            },
        ),
        (
            CellEdit::VAlign(CellVAlign::Middle),
            StylePatch {
                v_align: Some(CellVAlign::Middle),
                ..StylePatch::default()
            },
        ),
    ];
    for (edit, patch) in styles {
        assert_eq!(cell_action(edit), CellAction::Style(patch), "{edit:?}");
    }
    let merges = [
        (MergeGesture::Merge, registry::MERGE),
        (MergeGesture::Across, registry::MERGE_ACROSS),
        (MergeGesture::Down, registry::MERGE_DOWN),
        (MergeGesture::Unmerge, registry::UNMERGE),
    ];
    for (gesture, id) in merges {
        assert_eq!(
            cell_action(CellEdit::Merge(gesture)),
            CellAction::Command(id)
        );
        assert!(
            registry::command_to_app(id).is_some(),
            "{id:?} sends one message"
        );
    }
}

/// `CHROME-648`: a pick in the merge split of the panel reaches the sheet as
/// the one command of its gesture, and writes no style.
#[wasm_bindgen_test]
async fn a_merge_option_of_the_panel_runs_the_one_command_of_its_gesture() {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    use ambre_trame::ui::panel;
    let selection = RwSignal::new(panel::PanelSelection {
        reference: ambre_core::Validated::new("B2:D5"),
        cells: ambre_core::Count::new(12),
        ..panel::PanelSelection::default()
    });
    let commands = RwSignal::new(Vec::new());
    let styles = RwSignal::new(0_u32);
    let container = mount_in_container(move || {
        let content = chrome::trame_panel(chrome::TramePanelSignals {
            style: StyleState::new(),
            theme: RwSignal::new(ambre_canvas::Theme::Light),
            on_command: Callback::new(move |id| commands.update(|all: &mut Vec<_>| all.push(id))),
            on_style: Callback::new(move |_| styles.update(|n| *n += 1)),
            on_link: Callback::new(|_| {}),
            selection,
            sheet: RwSignal::new(None),
            sheets: RwSignal::new(Vec::new()),
            active_sheet: RwSignal::new(Id::<Sheet>::from_text("s0".to_owned())),
            on_size: Callback::new(|_| {}),
            on_rename: Callback::new(|_| {}),
            threads: RwSignal::new(Vec::new()),
            on_comment: Callback::new(|_| {}),
            data: chrome::DataSignals::new(),
            on_data: Callback::new(|_| {}),
        });
        let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
        view! { <ContextPanel prefs=prefs title=content.title sections=content.sections cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    });
    leptos::task::tick().await;
    let press = |sel: &str| {
        container
            .query_selector(sel)
            .unwrap()
            .expect(sel)
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
    };
    press("[data-cell-part=\"merge\"] button[aria-label=\"Merge options\"]");
    leptos::task::tick().await;
    press("[data-cell-part=\"merge\"] .ambre-split-item:nth-child(2)");
    assert_eq!(commands.get_untracked(), [registry::MERGE_DOWN]);
    assert_eq!(styles.get_untracked(), 0);
    container.remove();
}

/// `TRAME-UI-233`: a row that grows leaves the section the user opened, with
/// the words of its field. A move of the selection closes it.
#[wasm_bindgen_test]
async fn an_opened_section_outlives_the_size_of_a_row() {
    use ambre_bus::CellPos;
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    use ambre_trame::ui::panel;
    let data = chrome::DataSignals::new();
    let selection = RwSignal::new(panel::PanelSelection::default());
    let container = mount_in_container(move || {
        let content = chrome::trame_panel(chrome::TramePanelSignals {
            style: StyleState::new(),
            theme: RwSignal::new(ambre_canvas::Theme::Light),
            on_command: Callback::new(|_| {}),
            on_style: Callback::new(|_| {}),
            on_link: Callback::new(|_| {}),
            selection,
            sheet: RwSignal::new(None),
            sheets: RwSignal::new(Vec::new()),
            active_sheet: RwSignal::new(Id::<Sheet>::from_text("s0".to_owned())),
            on_size: Callback::new(|_| {}),
            on_rename: Callback::new(|_| {}),
            threads: RwSignal::new(Vec::new()),
            on_comment: Callback::new(|_| {}),
            data,
            on_data: Callback::new(|_| {}),
        });
        let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
        view! { <ContextPanel prefs=prefs title=content.title sections=content.sections cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    });
    leptos::task::tick().await;
    let field = || {
        container
            .query_selector(".ambre-trame-comment-field")
            .unwrap()
            .map(|f| f.unchecked_into::<web_sys::HtmlTextAreaElement>())
    };
    container
        .query_selector(&format!(
            "[data-reach=\"{}\"]",
            ambre_commands::Reach::Command(ambre_trame::ui::commands::COMMENT).marker()
        ))
        .unwrap()
        .expect("the comments of the \"+\" row")
        .unchecked_into::<web_sys::HtmlElement>()
        .click();
    leptos::task::tick().await;
    let typed = field().expect("the opened section");
    typed.set_value("Chek");
    typed
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
    leptos::task::tick().await;
    selection.update(|s| s.height = ambre_commands::Reading::Uniform(ambre_core::Px::new(40.0)));
    leptos::task::tick().await;
    leptos::task::tick().await;
    assert_eq!(field().expect("the section stays").value(), "Chek");
    selection.update(|s| s.active = CellPos::new(Pos::<Row>::new(3), Pos::<Col>::new(1)));
    // The effect closes the section, then the list drops it.
    leptos::task::tick().await;
    leptos::task::tick().await;
    assert!(field().is_none(), "a move closes it");
    container.remove();
}

/// `TRAME-UI-233`, `TRAME-UI-234`, `TRAME-UI-239`, `CHROME-436`: over a
/// selection that holds a rule, the validation section shows the rule and
/// its save writes the form. The "+" row opens the comments the selection
/// does not show, before Sheet. It also charts the selection
/// (`TRAME-UI-378`).
#[wasm_bindgen_test]
async fn the_data_sections_show_a_rule_and_the_plus_row_opens_the_rest() {
    use ambre_bus::{CellPos, CellRect};
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    use ambre_trame::message::{
        ListArrow, TrameCommand, TrameEvent, ValidationEntry, ValidationKind, ValidationOnInvalid,
    };
    use ambre_trame::ui::panel;
    let at = |row: u32, col: u32| CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col));
    let data = chrome::DataSignals::new();
    let sent = RwSignal::new(Vec::<TrameCommand>::new());
    let ran = RwSignal::new(Vec::new());
    let container = mount_in_container(move || {
        let content = chrome::trame_panel(chrome::TramePanelSignals {
            style: StyleState::new(),
            theme: RwSignal::new(ambre_canvas::Theme::Light),
            on_command: Callback::new(move |id| ran.update(|all| all.push(id))),
            on_style: Callback::new(|_| {}),
            on_link: Callback::new(|_| {}),
            selection: RwSignal::new(panel::PanelSelection::default()),
            sheet: RwSignal::new(None),
            sheets: RwSignal::new(Vec::new()),
            active_sheet: RwSignal::new(Id::<Sheet>::from_text("s0".to_owned())),
            on_size: Callback::new(|_| {}),
            on_rename: Callback::new(|_| {}),
            threads: RwSignal::new(Vec::new()),
            on_comment: Callback::new(|_| {}),
            data,
            on_data: Callback::new(move |c| sent.update(|all| all.push(c))),
        });
        let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
        view! { <ContextPanel prefs=prefs title=content.title sections=content.sections cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    });
    leptos::task::tick().await;
    // The panel asked for the rules of the selection and the views.
    assert!(sent.with_untracked(|all| {
        all.iter()
            .any(|c| matches!(c, TrameCommand::RequestDataRules { .. }))
            && all
                .iter()
                .any(|c| matches!(c, TrameCommand::RequestFilterViews { .. }))
    }));
    let order = || {
        let list = container
            .query_selector_all(".ambre-ctx-section, .ambre-ctx-bare")
            .unwrap();
        (0..list.length())
            .filter_map(|i| list.item(i))
            .filter_map(|n| n.dyn_into::<web_sys::Element>().ok())
            .filter_map(|e| e.get_attribute("data-section"))
            .collect::<Vec<_>>()
    };
    data.rules.update(|r| {
        r.absorb(&TrameEvent::DataRules {
            sheet_id: Id::<Sheet>::from_text("s0".to_owned()),
            selection: CellRect::cell(at(1, 1)),
            validation: Some(ValidationEntry {
                range: CellRect::spanning(at(1, 1), at(4, 1)),
                kind: ValidationKind::List(vec!["Paid".to_owned(), "Due".to_owned()]),
                on_invalid: ValidationOnInvalid::Reject,
                message: String::new(),
            }),
            cond_formats: vec![],
            protections: Box::default(),
            list_arrow: ListArrow::Shown,
        });
    });
    // The section mounts, then its effect fills the form.
    leptos::task::tick().await;
    leptos::task::tick().await;
    let keys = |ks: &[ambre_core::StaticKey<ambre_core::PanelSections>]| {
        ks.iter().map(|k| k.as_str().to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(
        order(),
        keys(&[
            panel::NUMBER,
            panel::CELL,
            panel::ROWS_COLS,
            panel::SORT_FILTER,
            panel::VALIDATION,
            panel::ADD_ROW,
            panel::SHEET,
            panel::PRINT,
        ])
    );
    let validation = format!(
        ".ambre-ctx-section[data-section=\"{}\"]",
        panel::VALIDATION.as_str()
    );
    let values: web_sys::HtmlInputElement = container
        .query_selector(&format!("{validation} input.ambre-kit-text"))
        .unwrap()
        .expect("the values of the list")
        .dyn_into()
        .unwrap();
    assert_eq!(values.value(), "Paid, Due");
    sent.set(Vec::new());
    button(
        &container,
        &format!("{validation} .ambre-trame-form-actions button"),
    )
    .click();
    assert!(sent.with_untracked(|all| matches!(
        all.as_slice(),
        [TrameCommand::WriteValidation { form }] if form.first == "Paid, Due"
    )));
    // The "+" row offers the two others; its Comment opens the comments.
    let marker =
        ambre_chrome::commands::Reach::Command(ambre_trame::ui::commands::COMMENT).marker();
    button(
        &container,
        &format!(".ambre-ctx-bare [data-reach=\"{marker}\"]"),
    )
    .click();
    leptos::task::tick().await;
    assert!(order().contains(&panel::COMMENTS.as_str().to_owned()));
    assert_eq!(
        container
            .query_selector_all(".ambre-ctx-bare button")
            .unwrap()
            .length(),
        5,
        "the chart, the picture, then the conditional formatting, the protection and the names"
    );
    // The first entry charts the selection, and opens no section.
    button(&container, ".ambre-ctx-bare button").click();
    assert_eq!(
        ran.get_untracked(),
        [
            ambre_trame::ui::commands::INSERT_CHART,
            ambre_trame::ui::commands::INSERT_PICTURE,
        ]
    );
    assert!(ambre_chrome::unreached_controls(&container).is_empty());
    assert!(ambre_chrome::native_controls(&container).is_empty());
    container.remove();
}

/// `TRAME-UI-244`: the bar shows only while this reader has a view open. It
/// names the view, its menu deletes it, and Leave sends the sheet back to
/// the shared filter.
#[wasm_bindgen_test]
async fn the_view_bar_names_the_open_view_and_leaves_it() {
    use ambre_trame::message::{FilterViewEntry, TrameCommand, TrameEvent};
    use ambre_trame::ui::data_forms::ViewList;
    let views = RwSignal::new(ViewList::default());
    let sent = RwSignal::new(Vec::<TrameCommand>::new());
    let container = mount_in_container(move || {
        view! {
            <chrome::FilterViewBar
                views=views
                on_data=Callback::new(move |c| sent.update(|all| all.push(c)))
            />
        }
    });
    leptos::task::tick().await;
    assert!(
        container
            .query_selector(".ambre-trame-view-bar")
            .unwrap()
            .is_none()
    );
    let sheet = Id::<Sheet>::from_text("s0".to_owned());
    let id = Id::from_text("v1".to_owned());
    let list = |active| TrameEvent::FilterViews {
        sheet_id: sheet.clone(),
        views: vec![FilterViewEntry {
            id: Id::from_text("v1".to_owned()),
            name: "Large items".to_owned(),
            criterion: None,
        }],
        active,
        temporary: None,
    };
    views.update(|v| {
        v.absorb(&list(Some(id.clone())));
    });
    leptos::task::tick().await;
    let name = container
        .query_selector(".ambre-trame-view-bar .ambre-trame-view-name")
        .unwrap()
        .expect("the bar names the view");
    assert_eq!(name.text_content().as_deref(), Some("Large items"));
    button(&container, ".ambre-trame-view-menu button").click();
    assert!(sent.with_untracked(|all| matches!(
        all.as_slice(),
        [TrameCommand::DeleteFilterView { view_id }] if *view_id == id
    )));
    sent.set(Vec::new());
    button(&container, ".ambre-trame-view-leave").click();
    assert!(sent.with_untracked(|all| matches!(
        all.as_slice(),
        [TrameCommand::LeaveFilterView { sheet_id }] if *sheet_id == sheet
    )));
    views.update(|v| {
        v.absorb(&list(None));
    });
    leptos::task::tick().await;
    assert!(
        container
            .query_selector(".ambre-trame-view-bar")
            .unwrap()
            .is_none()
    );
    container.remove();
}

/// `TRAME-UI-248`, `TRAME-UI-250`: the dropdown opens on the answer with the
/// focus on the value the cell holds. Down moves it, Enter writes the value
/// to the cell and closes, Escape and a press outside close with no write.
#[wasm_bindgen_test]
async fn the_dropdown_of_a_list_cell_picks_with_the_keyboard() {
    use ambre_core::index::Pos;
    use ambre_trame::message::{TrameCommand, TrameEvent};
    use ambre_trame::ui::cell_list::CellList;
    let list = RwSignal::new(CellList::Closed);
    let sent = RwSignal::new(Vec::<TrameCommand>::new());
    let container = mount_in_container(move || {
        view! {
            <chrome::CellListPopover
                list=list
                on_data=Callback::new(move |c| sent.update(|all| all.push(c)))
            />
        }
    });
    let open = || async {
        list.update(|l| {
            let _ = l.ask(ambre_core::Point::new(
                ambre_core::Px::<ambre_core::Css>::new(40.0),
                ambre_core::Px::<ambre_core::Css>::new(60.0),
            ));
            l.absorb(&TrameEvent::CellList {
                row: Pos::new(1),
                col: Pos::new(2),
                values: vec!["Paid".to_owned(), "Due".to_owned(), "Late".to_owned()],
                current: "Due".to_owned(),
            });
        });
        leptos::task::tick().await;
        leptos::task::tick().await;
    };
    let focused = || {
        web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.active_element())
            .and_then(|el| el.text_content())
            .unwrap_or_default()
    };
    let key = |name: &str| {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(name);
        init.set_bubbles(true);
        init.set_cancelable(true);
        let ev =
            web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
        web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.active_element())
            .expect("an item holds the focus")
            .dispatch_event(&ev)
            .unwrap();
    };
    let shown = || {
        container
            .query_selector(".ambre-trame-list-menu")
            .unwrap()
            .is_some()
    };
    leptos::task::tick().await;
    assert!(!shown(), "nothing before the answer");

    open().await;
    assert!(shown());
    let menu = container
        .query_selector(".ambre-trame-list-menu")
        .unwrap()
        .unwrap();
    assert_eq!(
        menu.get_attribute("aria-label").as_deref(),
        Some("Values of C2")
    );
    assert_eq!(focused(), "Due", "the focus starts on the value held");
    key("ArrowDown");
    assert_eq!(focused(), "Late");
    key("Enter");
    leptos::task::tick().await;
    assert!(sent.with_untracked(|all| matches!(
        all.as_slice(),
        [TrameCommand::SetCellsBatch { cells }]
            if cells.len() == 1 && cells[0].1 == "Late"
                && cells[0].0.row == Pos::new(1) && cells[0].0.col == Pos::new(2)
    )));
    assert!(!shown(), "a pick closes the dropdown");

    sent.set(Vec::new());
    open().await;
    key("Escape");
    leptos::task::tick().await;
    assert!(!shown(), "Escape closes");
    open().await;
    let backdrop = container
        .query_selector(".ambre-trame-list-backdrop")
        .unwrap()
        .expect("a backdrop under the dropdown");
    let init = web_sys::PointerEventInit::new();
    init.set_bubbles(true);
    backdrop
        .dispatch_event(
            &web_sys::PointerEvent::new_with_event_init_dict("pointerdown", &init).unwrap(),
        )
        .unwrap();
    leptos::task::tick().await;
    assert!(!shown(), "a press outside closes");
    assert!(
        sent.with_untracked(Vec::is_empty),
        "no write without a pick"
    );
    container.remove();
}

/// A clock that stands still.
struct StillClock;

impl ambre_draw::Clock for StillClock {
    fn now(&self) -> ambre_core::Instant<ambre_core::PageLoad> {
        ambre_core::Instant::<ambre_core::PageLoad>::new(0.0)
    }
}

/// A grid view as the shell mounts it. The test holds the signal the chrome
/// writes a view command to, and the Logic thread's two ends.
struct Grid {
    view: ambre_trame::ui::TrameView,
    view_cmd: RwSignal<Option<ambre_core::StaticKey<ambre_core::Commands>>>,
    formula_text: RwSignal<String>,
    formula_action: RwSignal<Option<ambre_trame::render::FormulaAction>>,
    to_logic: ambre_bus::conduit::Receiver<ambre_bus::LogicCommand<TrameCommand>>,
    /// Held open: a closed channel turns the view inert.
    _from_logic: ambre_bus::conduit::Sender<UiEvent<TrameEvent>>,
}

impl Grid {
    fn new() -> Self {
        let slots = ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<256>;
        let (tx, to_logic) = ambre_bus::conduit::local(slots());
        let (from_logic, rx) = ambre_bus::conduit::local(slots());
        let view_cmd = RwSignal::new(None);
        let formula_text = RwSignal::new(String::new());
        let formula_action = RwSignal::new(None);
        let view = ambre_trame::ui::TrameView::new(
            Id::<Document>::mint(),
            ambre_core::Size::new(
                ambre_core::Px::<ambre_core::Surface>::new(1200.0),
                ambre_core::Px::<ambre_core::Surface>::new(800.0),
            ),
            ambre_trame::ui::TrameWiring {
                to_logic: ambre_bus::Port::direct(tx),
                from_logic: ambre_bus::Feed::direct(rx),
                text_input: ambre_canvas::TextInput::detached(),
                embedding: ambre_canvas::Embedding::Standalone,
                anchor: ambre_canvas::AnchorPublisher::new(),
                perf_pub: ambre_canvas::PerfPublisher::new(),
                busy_pub: ambre_canvas::BusyPublisher::new(),
                filter_open: ambre_canvas::FilterOpenPublisher::new(),
                list_open: ambre_canvas::ListOpenPublisher::new(),
                theme_ctl: ambre_canvas::ThemeControl::default(),
                clock: Box::new(StillClock),
                signals: ambre_trame::ui::TrameSignals {
                    formula_ref: RwSignal::new(String::new()),
                    selection_ref: RwSignal::new(ambre_trame::ui::panel::PanelSelection::default()),
                    range_bar: RwSignal::new(None),
                    object: RwSignal::new(None),
                    dropped: RwSignal::new(None),
                    sheet_setup: RwSignal::new(None),
                    formula_text,
                    formula_action,
                    live_edit: RwSignal::new(ambre_trame::ui::completion::LiveEdit::Closed),
                    sel_stats: RwSignal::new(None),
                    ctx_scope: RwSignal::new(ambre_trame::ui::grid::MenuScope::default()),
                    zoom: RwSignal::new(ambre_core::Scale::ONE),
                    look: RwSignal::new(ambre_trame::ui::grid::GridLook::default()),
                    active_sheet: RwSignal::new(Id::<Sheet>::from_text(String::new())),
                    filter_active: RwSignal::new(ambre_trame::chrome::SheetFilter::default()),
                    place: RwSignal::new(ambre_trame::ui::why_off::Place::default()),
                    find: chrome::find_port(),
                    view_cmd,
                    cover: RwSignal::new(ambre_client_core::cover::Cover::default()),
                    followed: RwSignal::new(None),
                },
            },
        );
        Self {
            view,
            view_cmd,
            formula_text,
            formula_action,
            to_logic,
            _from_logic: from_logic,
        }
    }

    fn input(&mut self, ev: &ambre_canvas::InputEvent) {
        let _ = self.view.handle_input(ev);
    }

    fn type_text(&mut self, text: &str) {
        self.input(&ambre_canvas::InputEvent::Text {
            text: text.to_owned(),
        });
    }

    fn enter(&mut self) {
        self.input(&ambre_canvas::InputEvent::Key {
            key: ambre_commands::Key::Enter,
            mods: ambre_commands::ModifierKeys::NONE,
        });
    }

    /// One frame as the host runs it: drain, plan, then paint the overlay,
    /// where a commit lands.
    fn frame(&mut self) {
        self.view.update();
        self.view.plan_repaint(
            ambre_core::Instant::<ambre_core::PageLoad>::new(0.0),
            ambre_canvas::HudTick::Idle,
        );
        self.view.paint_overlay(
            &mut ambre_draw::testing::RecordingSurface::new(),
            &mut ambre_draw::FontContext::new(),
            &mut ambre_canvas::TextCache::new(),
            &ambre_canvas::FrameStats::default(),
        );
    }

    /// The texts committed since the last call, in order.
    fn commits(&mut self) -> Vec<String> {
        self.to_logic
            .try_iter()
            .filter_map(|msg| match msg {
                ambre_bus::LogicCommand::App {
                    command: TrameCommand::CommitCellEdit { text, .. },
                    ..
                } => Some(text),
                _ => None,
            })
            .collect()
    }
}

/// `TRAME-UI-253`: a text typed right after the function of the palette, with
/// no frame between the two, follows the sign of the formula.
#[wasm_bindgen_test]
fn a_text_typed_right_after_insert_function_follows_the_sign() {
    let mut grid = Grid::new();
    grid.frame();
    grid.view_cmd.set(Some(registry::INSERT_FUNCTION));
    grid.type_text("1+1");
    grid.enter();
    grid.frame();
    grid.frame();
    assert_eq!(grid.commits(), ["=1+1"]);
}

/// `TRAME-UI-253`: a commit that waits for its frame keeps its text. The
/// function opens on the next cell, and the text typed after it follows.
#[wasm_bindgen_test]
fn insert_function_lets_a_waiting_commit_land_first() {
    let mut grid = Grid::new();
    grid.frame();
    grid.type_text("42");
    grid.enter();
    grid.view_cmd.set(Some(registry::INSERT_FUNCTION));
    grid.type_text("1+1");
    grid.enter();
    for _ in 0..3 {
        grid.frame();
    }
    assert_eq!(grid.commits(), ["42", "=1+1"]);
}

/// `TRAME-UI-278`: `Enter` in the bar, then a key and a text in the grid, with
/// no frame between them. The formula lands once, and the text goes to the
/// cell the key reached.
#[wasm_bindgen_test]
fn an_input_right_after_a_commit_of_the_bar_follows_it() {
    let mut grid = Grid::new();
    grid.frame();
    grid.formula_text.set("=1+B$1".to_owned());
    grid.formula_action
        .set(Some(ambre_trame::render::FormulaAction::Commit(
            ambre_trame::render::CommitDirection::Down,
        )));
    grid.input(&ambre_canvas::InputEvent::Key {
        key: ambre_commands::Key::ArrowDown,
        mods: ambre_commands::ModifierKeys::NONE,
    });
    assert!(
        grid.formula_action.get_untracked().is_none(),
        "served, so the next frame does not serve it again"
    );
    grid.type_text("7");
    grid.enter();
    for _ in 0..3 {
        grid.frame();
    }
    assert_eq!(grid.commits(), ["=1+B$1", "7"]);
}

/// `TRAME-UI-280`: an input method composes in the bar. The keys it takes, such
/// as the `Enter` that accepts a candidate, ask for no commit and no cancel.
/// The same keys act once the composition ended.
#[wasm_bindgen_test]
async fn a_composition_in_the_bar_keeps_its_keys() {
    let action = RwSignal::new(None::<ambre_trame::render::FormulaAction>);
    let container = mount_in_container(move || {
        view! {
            <chrome::FormulaBar
                content=RwSignal::new(String::new())
                on_action=Callback::new(move |a| action.set(Some(a)))
                locale=RwSignal::new(None)
                live=RwSignal::new(ambre_trame::ui::completion::LiveEdit::Closed)
            />
        }
    });
    leptos::task::tick().await;
    let input = container
        .query_selector("input")
        .unwrap()
        .expect("the content field");
    // Safari ends the composition before the key, and marks it by code 229.
    for (composing, code) in [(true, 0), (false, 229), (false, 0)] {
        for key in ["Enter", "Tab", "Escape"] {
            action.set(None);
            let init = web_sys::KeyboardEventInit::new();
            init.set_key(key);
            init.set_cancelable(true);
            init.set_is_composing(composing);
            init.set_key_code(code);
            let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
                .unwrap();
            input.dispatch_event(&ev).unwrap();
            let taken = composing || code == 229;
            assert_eq!(action.get_untracked().is_none(), taken, "{key}, {code}");
            assert_eq!(ev.default_prevented(), !taken, "{key}, {code}");
        }
    }
}

/// `TRAME-UI-254`: the formula bar holds the focus and a text. The function
/// puts the sign in front of it, or leaves a formula alone. The focus and the
/// caret stay, and a commit the bar asked for lands before the function.
#[wasm_bindgen_test]
async fn insert_function_in_the_bar_keeps_its_caret() {
    for (typed, wanted, caret) in [("abc", "=abc", 2), ("=1+", "=1+", 1)] {
        let mut grid = Grid::new();
        let (content, action) = (grid.formula_text, grid.formula_action);
        let container = mount_in_container(move || {
            view! {
                <chrome::FormulaBar
                    content=content
                    on_action=Callback::new(move |a| action.set(Some(a)))
                    locale=RwSignal::new(None)
                    live=RwSignal::new(ambre_trame::ui::completion::LiveEdit::Closed)
                />
            }
        });
        leptos::task::tick().await;
        grid.frame();
        let input: web_sys::HtmlInputElement = container
            .query_selector("input")
            .unwrap()
            .expect("the content field")
            .dyn_into()
            .unwrap();
        input.focus().unwrap();
        input.set_value(typed);
        input
            .dispatch_event(&web_sys::Event::new("input").unwrap())
            .unwrap();
        input.set_selection_range(1, 1).unwrap();
        grid.view_cmd.set(Some(registry::INSERT_FUNCTION));
        grid.frame();
        leptos::task::tick().await;
        assert_eq!(input.value(), wanted);
        assert_eq!(input.selection_start().unwrap(), Some(caret));
        assert_eq!(input.selection_end().unwrap(), Some(caret));
        let active = web_sys::window().unwrap().document().unwrap();
        assert_eq!(
            active.active_element().as_ref(),
            Some(input.as_ref()),
            "the bar lost the focus"
        );
        grid.formula_action
            .set(Some(ambre_trame::render::FormulaAction::Commit(
                ambre_trame::render::CommitDirection::Down,
            )));
        grid.view_cmd.set(Some(registry::INSERT_FUNCTION));
        grid.frame();
        assert_eq!(grid.commits(), [wanted]);
        container.remove();
    }
}

/// The formula bar over `text`, while a formula is edited.
async fn formula_bar_over(
    text: &str,
    action: RwSignal<Option<ambre_trame::render::FormulaAction>>,
) -> (web_sys::Element, web_sys::HtmlInputElement) {
    let content = RwSignal::new(text.to_owned());
    let container = mount_in_container(move || {
        view! {
            <chrome::FormulaBar
                content=content
                on_action=Callback::new(move |a| action.set(Some(a)))
                locale=RwSignal::new(None)
                live=RwSignal::new(ambre_trame::ui::completion::LiveEdit::Formula(
                    ambre_trame::ui::completion::FormulaHelp::Nothing
                ))
            />
        }
    });
    leptos::task::tick().await;
    let input = container.query_selector("input").unwrap();
    let input = input.expect("the content field").dyn_into().unwrap();
    (container, input)
}

/// `TRAME-UI-366`: the letters under the field are the formula, each reference
/// in its colour. The two that name one cell share it.
#[wasm_bindgen_test]
async fn the_bar_colours_the_references_of_a_formula() {
    let (container, input) = formula_bar_over("=A1+B2+$A$1", RwSignal::new(None)).await;
    let layer = container.query_selector(".formula-ink").unwrap();
    let layer = layer.expect("the layer under the field");
    assert_eq!(layer.text_content().as_deref(), Some("=A1+B2+$A$1"));
    assert_eq!(input.value(), "=A1+B2+$A$1");
    let spans = layer.query_selector_all("span[style]").unwrap();
    let styles: Vec<_> = (0..spans.length())
        .filter_map(|i| spans.get(i)?.dyn_into::<web_sys::Element>().ok())
        .map(|el| (el.text_content(), el.get_attribute("style")))
        .collect();
    let inks: Vec<_> = styles
        .iter()
        .filter_map(|(_, ink)| ink.clone())
        .filter(|ink| ink.contains("--ref-"))
        .collect();
    assert_eq!(inks.len(), 3, "{styles:?}");
    assert_eq!(inks[0], inks[2]);
    assert_ne!(inks[0], inks[1]);
    container.remove();
}

/// `TRAME-UI-364`: with the focus in the bar the `$` button turns the
/// reference at its caret, and the focus stays. With the focus elsewhere it
/// asks the grid.
#[wasm_bindgen_test]
async fn the_anchor_button_turns_the_reference_in_the_bar() {
    let action = RwSignal::new(None);
    let (container, input) = formula_bar_over("=A1+B2", action).await;
    let button = container.query_selector(".formula-anchors").unwrap();
    let button: web_sys::HtmlElement = button.expect("the button").dyn_into().unwrap();
    button.click();
    assert_eq!(
        action.get_untracked(),
        Some(ambre_trame::render::FormulaAction::TurnAnchors)
    );
    action.set(None);
    input.focus().unwrap();
    input.set_selection_range(3, 3).unwrap();
    let init = web_sys::PointerEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    let press = web_sys::PointerEvent::new_with_event_init_dict("mousedown", &init).unwrap();
    button.dispatch_event(&press).unwrap();
    assert!(press.default_prevented(), "the press takes no focus");
    button.click();
    leptos::task::tick().await;
    assert_eq!(input.value(), "=$A$1+B2");
    assert_eq!(action.get_untracked(), None);
    assert_eq!(
        document().active_element().as_ref(),
        Some(input.as_ref()),
        "the bar lost the focus"
    );
    container.remove();
}

/// `TRAME-UI-372`: in the bar, `Tab` takes the function the list offers, with
/// the caret after its parenthesis. `Enter` commits, and a list closed by
/// `Escape` leaves `Tab` its commit.
#[wasm_bindgen_test]
async fn the_bar_takes_a_function_by_tab_alone() {
    use ambre_trame::render::FormulaAction;
    use ambre_trame::ui::completion::{FormulaHelp, LiveEdit, offers_at};
    let caret = ambre_core::index::Pos::<ambre_core::text_offset::Byte>::new(3);
    let offers = offers_at("=su", caret).expect("functions");
    let action = RwSignal::new(None);
    let live = RwSignal::new(LiveEdit::Formula(FormulaHelp::Offers {
        offers,
        chosen: ambre_core::index::Pos::new(1),
    }));
    let content = RwSignal::new("=su".to_owned());
    let container = mount_in_container(move || {
        view! {
            <chrome::FormulaBar
                content=content
                on_action=Callback::new(move |a| action.set(Some(a)))
                locale=RwSignal::new(None)
                live=live
            />
        }
    });
    leptos::task::tick().await;
    let input: web_sys::HtmlInputElement = container
        .query_selector("input")
        .unwrap()
        .expect("the content field")
        .dyn_into()
        .unwrap();
    let rows = container.query_selector_all("[role=option]").unwrap();
    assert_eq!(rows.length(), 6, "SUM, SUMIF, SUMIFS and the others");
    let on = container.query_selector("[aria-selected=true]").unwrap();
    let on = on.expect("one is chosen");
    assert_eq!(input.get_attribute("aria-activedescendant"), Some(on.id()));

    let press = |key: &str| {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        init.set_bubbles(true);
        init.set_cancelable(true);
        let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init);
        input.dispatch_event(&ev.unwrap()).unwrap();
    };
    input.focus().unwrap();
    input.set_selection_range(3, 3).unwrap();
    press("ArrowDown");
    let asked = action.get_untracked();
    assert!(
        matches!(asked, Some(FormulaAction::StepOffer(_))),
        "{asked:?}"
    );
    press("Enter");
    let asked = action.get_untracked();
    assert!(matches!(asked, Some(FormulaAction::Commit(_))), "{asked:?}");
    action.set(None);
    press("Tab");
    assert_eq!(input.value(), "=SUMIF(");
    assert_eq!(input.selection_start().unwrap(), Some(7));
    assert_eq!(action.get_untracked(), None);

    input.set_value("=su");
    input.set_selection_range(3, 3).unwrap();
    live.set(LiveEdit::Formula(FormulaHelp::Dismissed));
    press("Tab");
    let asked = action.get_untracked();
    assert!(matches!(asked, Some(FormulaAction::Commit(_))), "{asked:?}");
    container.remove();
}

/// `TRAME-UI-373`: the arguments of the open call show, with a mark on the one
/// at the caret.
#[wasm_bindgen_test]
async fn the_arguments_of_the_open_call_show() {
    use ambre_trame::ui::completion::{FormulaHelp, LiveEdit};
    let function = ambre_trame::ui::functions::function_named("SUMIF").expect("a function");
    let help = FormulaHelp::Call {
        function,
        argument: ambre_core::index::Pos::new(1),
    };
    let container = mount_in_container(move || {
        view! {
            <chrome::FormulaBar
                content=RwSignal::new("=SUMIF(A1:A5,".to_owned())
                on_action=Callback::new(|_| {})
                locale=RwSignal::new(None)
                live=RwSignal::new(LiveEdit::Formula(help))
            />
        }
    });
    leptos::task::tick().await;
    let call = container.query_selector(".ambre-formula-call").unwrap();
    let call = call.expect("the arguments show");
    assert_eq!(
        call.text_content().as_deref(),
        Some("SUMIF(range, test, [values])")
    );
    let on = call
        .query_selector("[data-on]")
        .unwrap()
        .expect("one is marked");
    assert_eq!(on.text_content().as_deref(), Some("test"));
    container.remove();
}

/// `CHROME-720`: no control of the panel leaves it sideways, over one cell
/// and over a range.
#[wasm_bindgen_test]
async fn no_row_of_the_panel_leaves_it_sideways() {
    use ambre_trame::ui::panel::PanelSelection;
    let mut past = Vec::new();
    for (reference, cells) in [("B2", 1), ("B2:D5", 12)] {
        let found = panel_edge::past_the_edge(reference, move || {
            let selection = RwSignal::new(PanelSelection {
                reference: ambre_core::Validated::new(reference),
                cells: ambre_core::Count::new(cells),
                ..Default::default()
            });
            sheet_panel(selection, StyleState::new())
        });
        past.extend(found.await);
    }
    assert!(past.is_empty(), "{}", past.join("\n"));
}
