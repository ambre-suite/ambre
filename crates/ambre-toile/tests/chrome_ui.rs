//! DOM tests for the Toile chrome (Epic `ET`, `ambre-spec-architecture.md`
//! "wasm" tier) -- the render and input belt of `toile-board-rendering`.
//!
//! The chrome (`ambre_toile::chrome`) is `cfg(target_arch = "wasm32")` -- leptos
//! CSR + DOM (`web-sys`/`wasm-bindgen`) that does not compile on the host. So its
//! tests run under the wasm target via the `wasm-bindgen-test-runner`, in
//! headless Chrome (`just test-wasm`).
//!
//! The pure models are host-tested in `ui::{status,menu,menu_bar,palette}`; this
//! belt mounts the real components and asserts the composed DOM plus input:
//! - the selection status band -- aggregates + shared zoom/fps chips;
//! - the right-click context menu end-to-end -- the entry rows a
//!   [`CtxScope`] renders, and that clicking a row fires its `StaticKey<Commands>`;
//! - the tool palette -- a click switches the shared active tool;
//! - the command palette and the floating selection toolbar -- a click fires
//!   its `StaticKey<Commands>` on the shared sink.
//!
//! On the host target the whole file is empty (the `cfg` gate below), so the
//! native tier (`just test-native`) skips it cleanly.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

/// The controls that leave the context panel, for the three applications.
#[path = "../../ambre-chrome/tests/support/panel_edge.rs"]
mod panel_edge;

use ambre_bus::UiEvent;
use ambre_bus::interop::{
    Direction, ExportedFile, FileFormat, InteropAnswer, InteropError, Occurrences, Outcome,
};
use ambre_canvas::PerfSnapshot;
use ambre_chrome::CommandStates;
use ambre_chrome::ContextMenu;
use ambre_chrome::{ToastHost, Toasts};
use ambre_core::id::{Document, Frame, Id, Thread, User};
use ambre_core::index::{Len, Pos};
use ambre_core::{Authored, Char, Count, Instant};
use ambre_core::{Board, Scale, View};
use ambre_core::{Commands, StaticKey};
use ambre_draw::Rect;
use ambre_toile::chrome::{
    CommentComposer, CommentDraft, CommentIntent, CommentsPanel, DeckIntent, DeckMove, DeckPanel,
    EditingSurfaces, FloatBar, PresenterIntent, PresenterPanel, REDO, SelStats, SelectionToolbar,
    StatusBar, StyleModel, ToileIntent, ToileRelay, ToolPalette, UNDO,
};
use ambre_toile::message::TextDelta;
use ambre_toile::message::{
    Broadcast, CommentAnchor, CommentMessage, CommentSummary, CommentThread, DeckFrame, DeckView,
    Elements, PresencePayload, PresenceUpdate, PresentMode, Slide, SlidePosition, ToileCommand,
    ToileEvent,
};
use ambre_toile::message::{ToileConstruct, ToileReport};
use ambre_toile::ui::menu::{self, ClickSite, CtxScope, GroupHeld, LockMix};
use ambre_toile::ui::menu_bar::ZOOM_IN;
use ambre_toile::ui::{PanelState, Tool};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

/// The events the chrome reads in these tests: ToileEvent documents, no channel.
type Event = UiEvent<ToileEvent>;

/// The page point at `(x, y)`, in CSS px.
fn css_point(x: f32, y: f32) -> ambre_core::Point<ambre_core::Px<ambre_core::Css>> {
    ambre_core::Point::new(
        ambre_core::Px::<ambre_core::Css>::new(x),
        ambre_core::Px::<ambre_core::Css>::new(y),
    )
}

wasm_bindgen_test_configure!(run_in_browser);

fn document() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

/// Mount `f` into a detached container appended to the body, returning it so the
/// test can query and then drop it. The mount lives as long as the test's
/// owner. An effect it queued then dies with the test's signals, rather than
/// reading a disposed one when a later test flushes the queue.
fn mount_in_container<F, N>(f: F) -> web_sys::Element
where
    F: FnOnce() -> N + 'static,
    N: IntoView + 'static,
{
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, f));
    container
}

fn mount_bar(
    stats: Option<SelStats>,
    zoom: f64,
    fps: ambre_core::FrameRate,
) -> (web_sys::Element, RwSignal<Scale<Board, View>>) {
    let stats = RwSignal::new(stats);
    let zoom = RwSignal::new(Scale::<Board, View>::within(zoom, 0.1, 10.0));
    let perf = RwSignal::new(PerfSnapshot {
        fps,
        ..PerfSnapshot::default()
    });
    let board = RwSignal::new(ambre_toile::ui::grid::BoardLook::default());
    let root = mount_in_container(move || {
        view! { <StatusBar stats=stats perf=perf zoom=zoom board=board on_command=Callback::new(|_| {}) /> }
    });
    (root, zoom)
}

/// `TOILE-UI-428`, `TOILE-UI-429`: the grid toggle of the status bar shows
/// the grid of this user and runs its command. The board section of the
/// panel shows the ground and the grid, and no snap.
#[wasm_bindgen_test]
async fn the_grid_toggle_and_the_board_section_show_their_state_and_act() {
    use ambre_toile::message::BoardEdit;
    use ambre_toile::ui::grid::{BoardLook, GridShown};
    let owner = Owner::new();
    owner.set();
    let board = RwSignal::new(BoardLook::default());
    let ran = RwSignal::new(None);
    let root = mount_in_container(move || {
        view! {
            <StatusBar
                stats=RwSignal::new(None)
                perf=RwSignal::new(PerfSnapshot::default())
                zoom=RwSignal::new(Scale::<Board, View>::within(1.0, 0.1, 10.0))
                board=board
                on_command=Callback::new(move |id| ran.set(Some(id)))
            />
        }
    });
    let grid = root
        .query_selector(".statusbar-toggle[title=\"Show grid\"]")
        .unwrap()
        .expect("the status bar shows the grid toggle");
    assert_eq!(
        grid.text_content().as_deref().map(str::trim),
        Some("Grid"),
        "the toggle is labelled"
    );
    assert!(
        grid.query_selector("svg").unwrap().is_some(),
        "the toggle has an icon"
    );
    assert_eq!(grid.get_attribute("aria-pressed").as_deref(), Some("true"));
    leptos::wasm_bindgen::JsCast::dyn_ref::<web_sys::HtmlElement>(&grid)
        .unwrap()
        .click();
    assert_eq!(ran.get_untracked(), Some(ambre_toile::ui::menu_bar::GRID));
    board.set(BoardLook {
        grid: GridShown::Hidden,
        ..BoardLook::default()
    });
    leptos::task::tick().await;
    assert_eq!(grid.get_attribute("aria-pressed").as_deref(), Some("false"));
    root.remove();

    let panel = mount_toile_panel_full(
        None,
        CtxScope::default(),
        panel_deck(),
        RwSignal::new(Vec::new()),
        board,
        Callback::new(move |id| ran.set(Some(id))),
    );
    leptos::task::tick().await;
    // `CHROME-334`: the Grid row names the dots and the unit, and a pick of
    // None runs the grid command of the status bar.
    let grid_marker =
        ambre_chrome::commands::Reach::Command(ambre_toile::ui::menu_bar::GRID).marker();
    let grid_row = panel
        .query_selector(&format!("[data-reach=\"{grid_marker}\"]"))
        .unwrap()
        .expect("the board section shows the grid");
    assert!(
        grid_row.text_content().unwrap_or_default().contains("None"),
        "a hidden grid reads None"
    );
    ran.set(None);
    let dots = grid_row.query_selector_all(".ambre-select-option").unwrap();
    leptos::wasm_bindgen::JsCast::dyn_ref::<web_sys::HtmlElement>(&dots.item(0).unwrap())
        .unwrap()
        .click();
    assert_eq!(ran.get_untracked(), Some(ambre_toile::ui::menu_bar::GRID));
    // `TOILE-UI-429`: the snap is a setting of the user, so the board
    // section shows no Snap row.
    assert!(
        !panel.text_content().unwrap_or_default().contains("Snap"),
        "the board section shows no snap"
    );
    // `CHROME-334`, `TOILE-UI-430`: three swatches, the ground of the theme,
    // white and the ink. The board's own is pressed, and a press writes another.
    let ground_marker =
        ambre_chrome::commands::Reach::Property(ambre_toile::ui::panel::BACKGROUND).marker();
    let swatches = panel
        .query_selector(&format!("[data-reach=\"{ground_marker}\"]"))
        .unwrap()
        .expect("the background row")
        .query_selector_all(".ambre-swatch")
        .unwrap();
    assert_eq!(swatches.length(), 3);
    let pressed = |i| {
        swatches
            .item(i)
            .and_then(|n| leptos::wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(n).ok())
            .and_then(|e| e.get_attribute("aria-pressed"))
    };
    assert_eq!(
        pressed(0).as_deref(),
        Some("true"),
        "a new board lies on the theme"
    );
    leptos::wasm_bindgen::JsCast::dyn_ref::<web_sys::HtmlElement>(&swatches.item(2).unwrap())
        .unwrap()
        .click();
    let ground = ambre_toile::ui::grid::GROUNDS[2].ground;
    assert_eq!(board.get_untracked().asked, Some(BoardEdit::Ground(ground)));
    board.set(BoardLook {
        ground,
        ..BoardLook::default()
    });
    leptos::task::tick().await;
    assert_eq!(pressed(0).as_deref(), Some("false"));
    assert_eq!(pressed(2).as_deref(), Some("true"));
    panel.remove();
}

/// `CHROME-277`: the band offers a Snap toggle of its own beside the grid
/// toggle. It reads pressed while this user keeps the snap on, and a press
/// runs the snap command of the view.
#[wasm_bindgen_test]
async fn the_snap_toggle_sits_beside_the_grid_and_acts() {
    use ambre_toile::ui::grid::{BoardLook, SnapToGrid};
    let owner = Owner::new();
    owner.set();
    let board = RwSignal::new(BoardLook::default());
    let ran = RwSignal::new(None);
    let root = mount_in_container(move || {
        view! {
            <StatusBar
                stats=RwSignal::new(None)
                perf=RwSignal::new(PerfSnapshot::default())
                zoom=RwSignal::new(Scale::<Board, View>::within(1.0, 0.1, 10.0))
                board=board
                on_command=Callback::new(move |id| ran.set(Some(id)))
            />
        }
    });
    let snap = root
        .query_selector(".statusbar-toggle[title=\"Snap to the grid\"]")
        .unwrap()
        .expect("the status bar shows the snap toggle");
    assert_eq!(snap.text_content().as_deref().map(str::trim), Some("Snap"));
    assert!(snap.query_selector("svg").unwrap().is_some());
    let before = snap
        .previous_element_sibling()
        .expect("a toggle before the snap");
    assert_eq!(before.get_attribute("title").as_deref(), Some("Show grid"));
    // `CHROME-502`: the snap starts off, and the toggle reads off.
    assert_eq!(snap.get_attribute("aria-pressed").as_deref(), Some("false"));
    leptos::wasm_bindgen::JsCast::dyn_ref::<web_sys::HtmlElement>(&snap)
        .unwrap()
        .click();
    assert_eq!(ran.get_untracked(), Some(ambre_toile::ui::menu_bar::SNAP));
    board.set(BoardLook {
        snap: SnapToGrid::On,
        ..BoardLook::default()
    });
    leptos::task::tick().await;
    assert_eq!(snap.get_attribute("aria-pressed").as_deref(), Some("true"));
    board.set(BoardLook {
        snap: SnapToGrid::Off,
        ..BoardLook::default()
    });
    leptos::task::tick().await;
    assert_eq!(snap.get_attribute("aria-pressed").as_deref(), Some("false"));
    root.remove();
}

/// `CHROME-365`: the Grid row names the unit the board holds now. The panel
/// mounts before the first frame, and the frame then brings the unit.
#[wasm_bindgen_test]
async fn the_grid_row_names_the_unit_the_board_holds_now() {
    use ambre_core::Px;
    use ambre_toile::ui::grid::BoardLook;
    let owner = Owner::new();
    owner.set();
    let board = RwSignal::new(BoardLook::default());
    let panel = mount_toile_panel_full(
        None,
        CtxScope::default(),
        panel_deck(),
        RwSignal::new(Vec::new()),
        board,
        Callback::new(|_| {}),
    );
    leptos::task::tick().await;
    let marker = ambre_chrome::commands::Reach::Command(ambre_toile::ui::menu_bar::GRID).marker();
    let row = || {
        panel
            .query_selector(&format!("[data-reach=\"{marker}\"]"))
            .unwrap()
            .expect("the board section shows the grid")
            .text_content()
            .unwrap_or_default()
    };
    assert!(row().contains("20 px"), "the base unit: {}", row());
    board.update(|b| b.unit = Px::<Board>::new(32.0));
    leptos::task::tick().await;
    assert!(row().contains("32 px"), "the unit of the frame: {}", row());
    // A register a peer emptied paints on the base unit, and says so.
    board.update(|b| b.unit = Px::<Board>::ZERO);
    leptos::task::tick().await;
    assert!(row().contains("20 px"), "the base unit again: {}", row());
    panel.remove();
}

/// `CHROME-434`, `CHROME-464`: the grid row is a list. Its button previews
/// the grid this user shows, and each row previews its own grid.
#[wasm_bindgen_test]
async fn the_grid_list_previews_the_grid_on_its_button() {
    use ambre_toile::ui::grid::{BoardLook, GridShown};
    let owner = Owner::new();
    owner.set();
    let board = RwSignal::new(BoardLook::default());
    let panel = mount_toile_panel_full(
        None,
        CtxScope::default(),
        panel_deck(),
        RwSignal::new(Vec::new()),
        board,
        Callback::new(|_| {}),
    );
    leptos::task::tick().await;
    let marker = ambre_chrome::commands::Reach::Command(ambre_toile::ui::menu_bar::GRID).marker();
    let list = || {
        panel
            .query_selector(&format!(".ambre-select[data-reach=\"{marker}\"]"))
            .unwrap()
            .expect("the grid row is a list")
    };
    let button = || {
        let trigger = list()
            .query_selector(".ambre-select-trigger")
            .unwrap()
            .expect("the button of the list");
        let glyph = trigger
            .query_selector("svg")
            .unwrap()
            .expect("a preview on the button")
            .inner_html();
        let face = trigger
            .query_selector(".ambre-select-value")
            .unwrap()
            .and_then(|v| v.text_content())
            .unwrap_or_default();
        (glyph, face)
    };
    let rows = list()
        .query_selector_all(".ambre-select-option svg")
        .unwrap();
    assert_eq!(rows.length(), 2, "each row previews its grid");
    let row_glyph = |i| {
        rows.item(i)
            .unwrap()
            .dyn_into::<web_sys::Element>()
            .unwrap()
            .inner_html()
    };
    let (dots, face) = button();
    assert_eq!(face, "Dots \u{b7} 20 px");
    assert_eq!(
        dots,
        row_glyph(0),
        "the button shows the preview of its row"
    );
    board.update(|b| b.grid = GridShown::Hidden);
    leptos::task::tick().await;
    let (none, face) = button();
    assert_eq!(face, "None");
    assert_eq!(none, row_glyph(1));
    assert_ne!(dots, none, "the two grids preview apart");
    panel.remove();
}

/// `CHROME-366`: under the shell stylesheet, each swatch of the background
/// and of the fill is the 18 px square of the mockup.
#[wasm_bindgen_test]
async fn the_board_swatches_keep_the_square_of_the_mockup() {
    let sheet = with_shell_stylesheet();
    let board = mount_toile_panel_with(
        None,
        CtxScope::default(),
        panel_deck(),
        RwSignal::new(Vec::new()),
    );
    let shape = mount_toile_panel_with(
        Some(styled(ambre_toile::ui::style::Styled::Elements(Vec::new()))),
        CtxScope::default(),
        panel_deck(),
        RwSignal::new(Vec::new()),
    );
    settle().await;
    for (root, count) in [(&board, 3), (&shape, 4)] {
        let swatches = root
            .query_selector_all(".toile-swatches > .ambre-swatch")
            .unwrap();
        assert_eq!(swatches.length(), count);
        for i in 0..count {
            let rect = swatches
                .item(i)
                .unwrap()
                .dyn_into::<web_sys::Element>()
                .unwrap()
                .get_bounding_client_rect();
            assert!(
                (rect.width() - 18.0).abs() < 0.5,
                "swatch {i}: {}",
                rect.width()
            );
            assert!(
                (rect.height() - 18.0).abs() < 0.5,
                "swatch {i}: {}",
                rect.height()
            );
        }
    }
    board.remove();
    shape.remove();
    sheet.remove();
}

/// `CHROME-206`: the zoom chip closes the status bar, at its right end.
#[wasm_bindgen_test]
fn the_zoom_chip_closes_the_status_bar() {
    let owner = Owner::new();
    owner.set();
    let (root, _zoom) = mount_bar(None, 1.0, ambre_core::FrameRate::new(60.0));
    let last = root.last_element_child().expect("a status bar child");
    assert!(
        last.class_list().contains("statusbar-zoom"),
        "the band ends on `{}`",
        last.class_name()
    );
    root.remove();
}

/// `CHROME-206`: under the shell stylesheet, the zoom chip is the rightmost
/// control of the band, the toggles before it.
#[wasm_bindgen_test]
async fn the_zoom_chip_ends_the_band_under_the_shell_stylesheet() {
    let owner = Owner::new();
    owner.set();
    let sheet = with_shell_stylesheet();
    let (root, _zoom) = mount_bar(None, 1.0, ambre_core::FrameRate::new(60.0));
    root.set_class_name("ambre-statusbar");
    settle().await;
    let right = |selector: &str| {
        root.query_selector(selector)
            .unwrap()
            .expect("the band shows the control")
            .get_bounding_client_rect()
            .right()
    };
    let zoom = right(".statusbar-zoom");
    assert!(
        right(".statusbar-toggle") < zoom,
        "the toggles sit before the zoom"
    );
    root.remove();
    sheet.remove();
}

/// `TOILE-UI-438`: the status bar offers no start of the presentation. Its
/// home is the Ambre menu.
#[wasm_bindgen_test]
fn the_status_bar_offers_no_start_of_the_presentation() {
    let owner = Owner::new();
    owner.set();
    let (root, _zoom) = mount_bar(None, 1.0, ambre_core::FrameRate::new(60.0));
    let marker = ambre_commands::Reach::Command(ambre_toile::ui::menu_bar::PRESENT).marker();
    assert!(
        root.query_selector(&format!("[data-reach=\"{marker}\"]"))
            .unwrap()
            .is_none()
    );
    assert!(
        root.query_selector("[aria-label=\"Start presentation\"]")
            .unwrap()
            .is_none()
    );
    assert!(
        !root
            .text_content()
            .unwrap_or_default()
            .contains("Start presentation")
    );
    root.remove();
}

/// `TOILE-UI-053`: the mounted band shows the count of a multi-selection.
#[wasm_bindgen_test]
fn multi_selection_shows_count_bounds_and_chips() {
    let owner = Owner::new();
    owner.set();
    let stats = SelStats::from_reply(
        ambre_core::Count::<ambre_toile::message::Elements>::new(3),
        Some(Rect::new(10.0, 20.0, 50.0, 80.0)),
    );
    let (root, _zoom) = mount_bar(Some(stats), 1.5, ambre_core::FrameRate::new(60.0));

    // Left side: the app label, the count and the combined-bounds captions.
    let text = root
        .query_selector(".statusbar-stats")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(text.contains("3 selected"), "count caption: {text}");
    assert!(
        text.contains("x 10 \u{b7} y 20 \u{b7} 40 \u{d7} 60"),
        "bounds caption: {text}"
    );

    // Right side: the shared interactive zoom + fps chips read their signals.
    let zoom_btn = root.query_selector(".statusbar-zoom-btn").unwrap().unwrap();
    assert_eq!(zoom_btn.text_content().as_deref(), Some("150%"));
    let fps_btn = root.query_selector(".statusbar-fps").unwrap().unwrap();
    assert_eq!(fps_btn.text_content().as_deref(), Some("60 fps"));

    root.remove();
}

/// `TOILE-UI-107`: with no selection the mounted band counts the board, as
/// `N items`, and shows no box; the zoom and frame-rate chips still show.
#[wasm_bindgen_test]
fn no_selection_counts_the_items_of_the_board() {
    let owner = Owner::new();
    owner.set();
    let mut board = SelStats::board(ambre_core::Count::<ambre_toile::message::Elements>::new(12));
    board.bounds = Some(Rect::new(0.0, 0.0, 900.0, 400.0));
    let (root, _zoom) = mount_bar(Some(board), 1.0, ambre_core::FrameRate::new(30.0));
    let shown: Vec<String> = (0..root.query_selector_all(".stat").unwrap().length())
        .filter_map(|i| root.query_selector_all(".stat").unwrap().item(i))
        .filter_map(|n| n.text_content())
        .collect();
    assert_eq!(shown, ["12 items"]);
    assert!(
        root.query_selector(".statusbar-zoom-btn")
            .unwrap()
            .is_some()
    );
    assert!(root.query_selector(".statusbar-fps").unwrap().is_some());
    root.remove();
}

/// Before the first reply the count area is empty: the band never shows a
/// stale or invented count.
#[wasm_bindgen_test]
fn empty_selection_shows_only_the_chips() {
    let owner = Owner::new();
    owner.set();
    // No reply yet: the aggregates area is empty, but the zoom chip (and fps
    // chip) still render.
    let (root, _zoom) = mount_bar(None, 1.0, ambre_core::FrameRate::new(30.0));

    let stats = root.query_selector(".statusbar-stats").unwrap().unwrap();
    assert_eq!(
        stats.text_content().as_deref().unwrap_or("").trim(),
        "",
        "no aggregates on an empty selection"
    );
    assert!(
        root.query_selector(".statusbar-zoom-btn")
            .unwrap()
            .is_some()
    );
    assert!(root.query_selector(".statusbar-fps").unwrap().is_some());

    root.remove();
}

/// `TOILE-UI-106`: a lone element shows its count and its own box in the
/// mounted band.
#[wasm_bindgen_test]
fn single_selection_shows_count_and_bounds() {
    let owner = Owner::new();
    owner.set();
    let stats = SelStats::from_reply(
        ambre_core::Count::<ambre_toile::message::Elements>::new(1),
        Some(Rect::new(240.0, 120.0, 460.0, 240.0)),
    );
    let (root, _zoom) = mount_bar(Some(stats), 1.0, ambre_core::FrameRate::new(60.0));

    let shown: Vec<String> = (0..root.query_selector_all(".stat").unwrap().length())
        .filter_map(|i| root.query_selector_all(".stat").unwrap().item(i))
        .filter_map(|n| n.text_content())
        .collect();
    assert_eq!(
        shown,
        ["1 selected", "x 240 \u{b7} y 120 \u{b7} 220 \u{d7} 120"]
    );

    root.remove();
}

/// `CHROME-273`: under the shell stylesheet the band is 32 pixels tall. It
/// lays its controls on one line. `CHROME-270`: the chip reads `75%` and a chevron. `CHROME-274`: its
/// menu opens above the chip at the right edge. `CHROME-271`: the menu lists
/// the ladder, then Fit to window, Zoom to selection while something is
/// selected, and the note naming the range.
#[wasm_bindgen_test]
async fn the_band_holds_one_line_and_its_zoom_menu_ends_on_the_fits_and_a_note() {
    let owner = Owner::new();
    owner.set();
    let sheet = with_shell_stylesheet();
    let stats = RwSignal::new(Some(SelStats::from_reply(
        ambre_core::Count::<ambre_toile::message::Elements>::new(1),
        Some(Rect::new(240.0, 120.0, 460.0, 240.0)),
    )));
    let ran = RwSignal::new(None);
    let root = mount_in_container(move || {
        view! {
            <div class="ambre-statusbar" style="width: 1100px">
                <StatusBar
                    stats=stats
                    perf=RwSignal::new(PerfSnapshot::default())
                    zoom=RwSignal::new(Scale::<Board, View>::within(0.75, 0.1, 10.0))
                    board=RwSignal::new(Default::default())
                    on_command=Callback::new(move |id| ran.set(Some(id)))
                />
            </div>
        }
    });
    settle().await;
    let band = root.query_selector(".ambre-statusbar").unwrap().unwrap();
    let rect = band.get_bounding_client_rect();
    assert!(
        (rect.height() - 32.0).abs() < 0.5,
        "the band is {} tall",
        rect.height()
    );
    let children = band.children();
    for i in 0..children.length() {
        let child = children.item(i).unwrap();
        let r = child.get_bounding_client_rect();
        if r.height() == 0.0 {
            continue;
        }
        assert!(
            r.top() >= rect.top() - 0.5 && r.bottom() <= rect.bottom() + 0.5,
            "`{}` leaves the line: {} to {}",
            child.class_name(),
            r.top(),
            r.bottom()
        );
    }

    let chip: web_sys::HtmlElement = band
        .query_selector(".statusbar-zoom-btn")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    assert_eq!(chip.text_content().as_deref(), Some("75%"));
    assert!(
        chip.query_selector("svg").unwrap().is_some(),
        "the chip has a chevron"
    );
    chip.click();
    settle().await;
    let menu = band
        .query_selector(".statusbar-zoom-menu")
        .unwrap()
        .unwrap();
    let (m, c) = (
        menu.get_bounding_client_rect(),
        chip.get_bounding_client_rect(),
    );
    assert!(m.bottom() <= c.top() + 0.5, "the menu opens above the chip");
    assert!(
        (m.right() - c.right()).abs() < 1.0,
        "the menu ends at the chip's right"
    );
    let rows: Vec<String> = (0..menu.query_selector_all("button").unwrap().length())
        .filter_map(|i| menu.query_selector_all("button").unwrap().item(i))
        .filter_map(|n| n.text_content())
        .collect();
    let ladder: Vec<String> = [
        "1000", "400", "200", "150", "125", "110", "100", "90", "75", "67", "50", "25", "10",
    ]
    .iter()
    .map(|pct| format!("{pct}%"))
    // A fit row names its chord at its end (`CHROME-250`, `CHROME-387`).
    .chain([
        "Fit to windowCtrl+Alt+0".to_owned(),
        "Zoom to selectionShift+2".to_owned(),
    ])
    .collect();
    assert_eq!(rows, ladder);
    let note = menu
        .query_selector(".statusbar-zoom-note")
        .unwrap()
        .unwrap();
    assert_eq!(
        note.text_content().as_deref(),
        Some("The same ladder of steps everywhere; Toile shows only 10% to 1000%.")
    );
    let fit: web_sys::HtmlElement = menu
        .query_selector(".statusbar-zoom-fit")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    assert_eq!(
        fit.get_attribute("aria-keyshortcuts").as_deref(),
        Some("Ctrl+Alt+0")
    );
    fit.click();
    assert_eq!(
        ran.get_untracked(),
        Some(ambre_toile::ui::menu_bar::ZOOM_FIT)
    );

    // With nothing selected, the zoom to the selection leaves the menu.
    stats.set(None);
    chip.click();
    settle().await;
    let menu = band
        .query_selector(".statusbar-zoom-menu")
        .unwrap()
        .unwrap();
    assert_eq!(
        menu.query_selector_all(".statusbar-zoom-fit")
            .unwrap()
            .length(),
        1
    );
    root.remove();
    sheet.remove();
}

/// `CHROME-601`: each step of the ladder of the zoom menu is 35 px tall,
/// under the theme and the shell stylesheet, in both themes.
#[wasm_bindgen_test]
async fn a_step_of_the_zoom_menu_is_35_px_tall() {
    let owner = Owner::new();
    owner.set();
    let sheet = with_shell_stylesheet();
    let tokens = document().create_element("style").unwrap();
    tokens.set_text_content(Some(ambre_canvas::theme::THEME_CSS));
    document().head().unwrap().append_child(&tokens).unwrap();
    let root = mount_in_container(move || {
        view! {
            <div class="ambre-statusbar" style="width: 1100px">
                <StatusBar
                    stats=RwSignal::new(None)
                    perf=RwSignal::new(PerfSnapshot::default())
                    zoom=RwSignal::new(Scale::<Board, View>::within(1.0, 0.1, 10.0))
                    board=RwSignal::new(Default::default())
                    on_command=Callback::new(|_| {})
                />
            </div>
        }
    });
    settle().await;
    let chip: web_sys::HtmlElement = root
        .query_selector(".statusbar-zoom-btn")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    chip.click();
    settle().await;
    let html = document().document_element().unwrap();
    for theme in ["light", "dark"] {
        html.set_attribute("data-theme", theme).unwrap();
        let steps = root
            .query_selector_all(".statusbar-zoom-item:not(.statusbar-zoom-fit)")
            .unwrap();
        assert!(steps.length() > 10, "{theme}: the ladder");
        for i in 0..steps.length() {
            let step: web_sys::Element = steps.item(i).unwrap().dyn_into().unwrap();
            let height = step.get_bounding_client_rect().height();
            assert!(
                (height - 35.0).abs() <= 1.0,
                "{theme}: the step {:?} is {height} px tall",
                step.text_content()
            );
        }
    }
    html.remove_attribute("data-theme").unwrap();
    root.remove();
    tokens.remove();
    sheet.remove();
}

/// `CHROME-625`: the zoom menu takes the room of the canvas over its chip.
/// That room is the window less the header, the status bar and the
/// clearance of the mockup. A desktop frame then shows the ladder whole.
#[wasm_bindgen_test]
async fn the_zoom_menu_takes_the_room_over_its_chip() {
    let owner = Owner::new();
    owner.set();
    let sheet = with_shell_stylesheet();
    let tokens = document().create_element("style").unwrap();
    tokens.set_text_content(Some(ambre_canvas::theme::THEME_CSS));
    document().head().unwrap().append_child(&tokens).unwrap();
    let root = mount_in_container(move || {
        view! {
            <div class="ambre-statusbar" style="width: 1100px">
                <StatusBar
                    stats=RwSignal::new(None)
                    perf=RwSignal::new(PerfSnapshot::default())
                    zoom=RwSignal::new(Scale::<Board, View>::within(1.0, 0.1, 10.0))
                    board=RwSignal::new(Default::default())
                    on_command=Callback::new(|_| {})
                />
            </div>
        }
    });
    settle().await;
    let chip: web_sys::HtmlElement = root
        .query_selector(".statusbar-zoom-btn")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    chip.click();
    settle().await;
    let menu = root
        .query_selector(".statusbar-zoom-menu")
        .unwrap()
        .expect("the zoom menu opens");
    let window = web_sys::window().unwrap();
    let style = window.get_computed_style(&menu).unwrap().unwrap();
    let room: f64 = style
        .get_property_value("max-height")
        .unwrap()
        .trim_end_matches("px")
        .parse()
        .expect("the room of the menu in pixels");
    let tall = window.inner_height().unwrap().as_f64().unwrap();
    // The header is 48 px, the status bar 32 px and the clearance 14 px.
    assert!(
        (room - (tall - 48.0 - 32.0 - 14.0)).abs() <= 1.0,
        "the menu takes {room} px of a window {tall} px tall"
    );
    root.remove();
    tokens.remove();
    sheet.remove();
}

/// `TOILE-UI-461`: a plain field of the panel sets its unit apart from its
/// number by a space, as the mockup writes `2 px` and `100 %`.
#[wasm_bindgen_test]
async fn a_plain_field_sets_its_unit_apart_from_its_number() {
    let owner = Owner::new();
    owner.set();
    let sheet = with_shell_stylesheet();
    let tokens = document().create_element("style").unwrap();
    tokens.set_text_content(Some(ambre_canvas::theme::THEME_CSS));
    document().head().unwrap().append_child(&tokens).unwrap();
    let root = mount_toile_panel(Some(styled_lone()));
    settle().await;
    let fields = root
        .query_selector_all(".toile-plain .ambre-stepper")
        .unwrap();
    assert!(fields.length() >= 2, "the plain fields of a shape");
    for i in 0..fields.length() {
        let field: web_sys::Element = fields.item(i).unwrap().dyn_into().unwrap();
        let number = field.query_selector("input").unwrap().expect("a number");
        let unit = field
            .query_selector(".ambre-stepper-unit")
            .unwrap()
            .expect("a unit");
        // The text of the unit starts past its own padding.
        let pad: f64 = web_sys::window()
            .unwrap()
            .get_computed_style(&unit)
            .unwrap()
            .unwrap()
            .get_property_value("padding-left")
            .unwrap()
            .trim_end_matches("px")
            .parse()
            .unwrap_or(0.0);
        let gap = unit.get_bounding_client_rect().left() + pad
            - number.get_bounding_client_rect().right();
        assert!(
            gap >= 3.0,
            "the unit {:?} sits {gap} px after its number",
            unit.text_content()
        );
    }
    root.remove();
    tokens.remove();
    sheet.remove();
}

// -- Context menu -----------------------------------------------------
// The pure `CtxScope -> entries` mapping and the `StaticKey<Commands> -> ToileCommand`
// resolver are host-tested in `ui::menu`; here we mount the real
// `ambre_chrome::ContextMenu` fed by `chrome::context_entries_for` and assert
// the DOM rows a scope renders, plus that clicking a row fires its `StaticKey<Commands>`
// on the shared `on_command` sink (the exact bridge the shell wires, `app_root`).

/// Mount a `ContextMenu` opened at a fixed point, fed by the entries a `scope`
/// renders. Returns the container and the signal the menu's `on_command` writes
/// (so a test can click a row and read back the fired `StaticKey<Commands>`).
fn mount_ctx_menu(scope: CtxScope) -> (web_sys::Element, RwSignal<Option<StaticKey<Commands>>>) {
    let entries = RwSignal::new(ambre_toile::chrome::context_entries_for(
        &scope,
        ambre_chrome::Writing::Allowed,
    ));
    let pos = RwSignal::new(Some(css_point(10.0, 10.0)));
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let on_command = Callback::new(move |id: StaticKey<Commands>| fired.set(Some(id)));
    let root = mount_in_container(
        move || view! { <ContextMenu pos=pos entries=entries on_command=on_command /> },
    );
    (root, fired)
}

/// The visible labels of the mounted context-menu item rows, top to bottom
/// (separators carry no label and are skipped).
fn ctx_item_labels(root: &web_sys::Element) -> Vec<String> {
    let items = root.query_selector_all(".ambre-ctx-item").unwrap();
    (0..items.length())
        .filter_map(|i| items.item(i))
        .filter_map(|n| n.dyn_into::<web_sys::Element>().ok())
        .filter_map(|el| el.query_selector(".ambre-ctx-label").ok().flatten())
        .filter_map(|lbl| lbl.text_content())
        .collect()
}

/// Click the context-menu row whose label matches `label`; returns false if no
/// such row is mounted.
fn click_ctx_item(root: &web_sys::Element, label: &str) -> bool {
    let items = root.query_selector_all(".ambre-ctx-item").unwrap();
    for i in 0..items.length() {
        let Some(el) = items
            .item(i)
            .and_then(|n| n.dyn_into::<web_sys::Element>().ok())
        else {
            continue;
        };
        let matches = el
            .query_selector(".ambre-ctx-label")
            .ok()
            .flatten()
            .and_then(|l| l.text_content())
            .is_some_and(|t| t == label);
        if matches {
            el.dyn_into::<web_sys::HtmlElement>().unwrap().click();
            return true;
        }
    }
    false
}

/// Click the first element carrying `aria-label`; returns false if none exists.
fn click_by_aria(root: &web_sys::Element, aria: &str) -> bool {
    match root
        .query_selector(&format!("[aria-label=\"{aria}\"]"))
        .unwrap()
    {
        Some(el) => {
            el.dyn_into::<web_sys::HtmlElement>().unwrap().click();
            true
        }
        None => false,
    }
}

/// `TOILE-UI-047`, `CHROME-355`, `CHROME-358`: the empty-canvas menu shows
/// the clipboard alone, cut and copy disabled, and ends on the note that only
/// the clipboard applies. A disabled row runs nothing, and paste runs.
#[wasm_bindgen_test]
fn context_menu_empty_canvas_shows_the_clipboard_alone() {
    let owner = Owner::new();
    owner.set();
    let (root, fired) = mount_ctx_menu(CtxScope::default());
    assert_eq!(ctx_item_labels(&root), vec!["Cut", "Copy", "Paste"]);
    let disabled = root.query_selector_all(".ambre-ctx-disabled").unwrap();
    assert_eq!(disabled.length(), 2, "cut and copy show disabled");
    let note = root
        .query_selector(".ambre-ctx-note")
        .unwrap()
        .expect("a note");
    assert_eq!(
        note.text_content().unwrap(),
        "Nothing selected: only the clipboard applies."
    );

    assert!(click_ctx_item(&root, "Copy"));
    assert_eq!(fired.get_untracked(), None, "a disabled row runs nothing");
    assert!(click_ctx_item(&root, "Paste"));
    assert_eq!(fired.get_untracked(), Some(menu::PASTE));

    root.remove();
}

/// `TOILE-UI-047`: a single unlocked element shows Group
/// disabled, as the mockup does, and no Unlock row.
#[wasm_bindgen_test]
fn context_menu_copy_row_fires_copy_command() {
    let owner = Owner::new();
    owner.set();
    // A single unlocked element: the clipboard group renders; clicking Copy fires
    // the COPY id the view resolves against its selection.
    let scope = CtxScope {
        site: ClickSite::Selection,
        count: Count::<Elements>::new(1),
        locks: LockMix::Unlocked,
        ..CtxScope::default()
    };
    let (root, fired) = mount_ctx_menu(scope);
    let labels = ctx_item_labels(&root);
    assert!(labels.contains(&"Copy".to_owned()), "labels: {labels:?}");
    assert!(labels.contains(&"Delete".to_owned()), "labels: {labels:?}");
    // A single-element, unlocked selection shows Group disabled and no
    // Unlock: a press on Group runs nothing.
    assert!(labels.contains(&"Group".to_owned()), "labels: {labels:?}");
    assert!(!labels.contains(&"Unlock".to_owned()), "labels: {labels:?}");
    assert!(click_ctx_item(&root, "Group"));
    assert_eq!(fired.get_untracked(), None, "a disabled Group runs nothing");

    assert!(click_ctx_item(&root, "Copy"));
    assert_eq!(fired.get_untracked(), Some(menu::COPY));

    root.remove();
}

/// `CHROME-216`, `CHROME-353`, `CHROME-355`: over a lone shape, the menu
/// lists the rows of the mockup, each with its icon. A row shows the first
/// chord its command declares. The note of a selection ends the menu.
#[wasm_bindgen_test]
fn context_menu_of_a_lone_shape_lists_the_rows_of_the_mockup() {
    let owner = Owner::new();
    owner.set();
    let scope = CtxScope {
        site: ClickSite::Selection,
        count: Count::<Elements>::new(1),
        locks: LockMix::Unlocked,
        ..CtxScope::default()
    };
    let (root, _) = mount_ctx_menu(scope);
    assert_eq!(
        ctx_item_labels(&root),
        vec![
            "Cut",
            "Copy",
            "Paste",
            "Duplicate",
            "Delete",
            "Link...",
            "\u{1F44D}",
            "\u{2764}\u{FE0F}",
            "\u{2705}",
            "\u{1F389}",
            "Bring to front",
            "Send to back",
            "Group",
            "Lock"
        ]
    );
    let items = root.query_selector_all(".ambre-ctx-item").unwrap();
    // `TOILE-UI-441`: one element forms no group, so its row is disabled.
    let group = (0..items.length())
        .filter_map(|i| items.item(i))
        .filter_map(|n| n.dyn_into::<web_sys::Element>().ok())
        .find(|el| el.text_content().unwrap_or_default().contains("Group"))
        .expect("a Group row");
    assert_eq!(
        group.get_attribute("aria-disabled").as_deref(),
        Some("true")
    );
    for i in 0..items.length() {
        let item: web_sys::Element = items.item(i).unwrap().dyn_into().unwrap();
        // An emoji is its own picture.
        if item.closest(".ambre-ctx-row").unwrap().is_some() {
            continue;
        }
        assert!(
            item.query_selector(".ambre-ctx-icon svg")
                .unwrap()
                .is_some(),
            "row {i} has an icon"
        );
    }
    let chords: Vec<String> = (0..items.length())
        .filter_map(|i| items.item(i))
        .filter_map(|n| n.dyn_into::<web_sys::Element>().ok())
        .map(|el| {
            el.query_selector(".ambre-ctx-kbd")
                .unwrap()
                .and_then(|k| k.text_content())
                .unwrap_or_default()
        })
        .collect();
    let declared: Vec<String> = [
        menu::CUT,
        menu::COPY,
        menu::PASTE,
        menu::DUPLICATE,
        menu::DELETE,
        ambre_toile::ui::menu_bar::LINK_SET,
        menu::REACT_THUMBSUP,
        menu::REACT_HEART,
        menu::REACT_CHECK,
        menu::REACT_PARTY,
        menu::BRING_FRONT,
        menu::SEND_BACK,
        menu::GROUP,
        menu::LOCK,
    ]
    .into_iter()
    .map(|id| {
        ambre_chrome::commands::find(ambre_toile::ui::commands::COMMANDS, id)
            .and_then(|c| c.keybindings.first())
            .map(ToString::to_string)
            .unwrap_or_default()
    })
    .collect();
    assert_eq!(chords, declared);
    let note = root
        .query_selector(".ambre-ctx-note")
        .unwrap()
        .expect("a note");
    assert_eq!(
        note.text_content().unwrap(),
        "After the clipboard, each row is also in the context panel."
    );
    root.remove();
}

/// `TOILE-UI-415`: choosing Group in the context menu reports the group
/// command id.
#[wasm_bindgen_test]
fn context_menu_multi_selection_offers_group() {
    let owner = Owner::new();
    owner.set();
    let scope = CtxScope {
        site: ClickSite::Selection,
        count: Count::<Elements>::new(2),
        locks: LockMix::Unlocked,
        ..CtxScope::default()
    };
    let (root, fired) = mount_ctx_menu(scope);
    assert!(ctx_item_labels(&root).contains(&"Group".to_owned()));

    assert!(click_ctx_item(&root, "Group"));
    assert_eq!(fired.get_untracked(), Some(menu::GROUP));

    root.remove();
}

/// `TOILE-UI-538`: the context menu holds each act of the pairs and its
/// opposite. A press on an entry reports the command of that entry.
#[wasm_bindgen_test]
fn each_menu_entry_of_the_pairs_reports_its_command() {
    let owner = Owner::new();
    owner.set();
    let picked = || CtxScope {
        site: ClickSite::Selection,
        count: Count::<Elements>::new(2),
        locks: LockMix::Unlocked,
        ..CtxScope::default()
    };
    let grouped = CtxScope {
        groups: GroupHeld::Group,
        ..picked()
    };
    let over_a_frame = CtxScope {
        containing_frame: Some(ambre_core::Id::<ambre_core::id::Element>::from_text(
            "frame".to_owned(),
        )),
        ..picked()
    };
    let framed = CtxScope {
        framed: menu::FrameHeld::Framed,
        ..picked()
    };
    for (scope, label, id) in [
        (picked(), "Delete", menu::DELETE),
        (picked(), "Group", menu::GROUP),
        (grouped, "Ungroup", menu::UNGROUP),
        (over_a_frame, "Add to frame", menu::ADD_TO_FRAME),
        (framed, "Remove from frame", menu::REMOVE_FROM_FRAME),
    ] {
        let (root, fired) = mount_ctx_menu(scope);
        assert!(click_ctx_item(&root, label), "{label} is in the menu");
        assert_eq!(fired.get_untracked(), Some(id), "{label}");
        root.remove();
    }
}

/// `TOILE-UI-047`: a locked selection shows the Unlock row and no Lock row.
#[wasm_bindgen_test]
fn context_menu_locked_selection_offers_only_unlock() {
    let owner = Owner::new();
    owner.set();
    // A wholly-locked selection: Unlock applies, Lock is omitted.
    let scope = CtxScope {
        site: ClickSite::Selection,
        count: Count::<Elements>::new(1),
        locks: LockMix::Locked,
        ..CtxScope::default()
    };
    let (root, fired) = mount_ctx_menu(scope);
    let labels = ctx_item_labels(&root);
    assert!(labels.contains(&"Unlock".to_owned()), "labels: {labels:?}");
    assert!(!labels.contains(&"Lock".to_owned()), "labels: {labels:?}");

    assert!(click_ctx_item(&root, "Unlock"));
    assert_eq!(fired.get_untracked(), Some(menu::UNLOCK));

    root.remove();
}

// -- Tool palette, input --------------------------------------

/// `TOILE-UI-408`: a palette button arms the tool it names.
#[wasm_bindgen_test]
fn tool_palette_click_switches_active_tool() {
    let owner = Owner::new();
    owner.set();
    let active = RwSignal::new(Tool::Select);
    let root = mount_in_container(
        move || view! { <ToolPalette active=active cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> },
    );

    // The Select button reflects the active tool through `aria-pressed`.
    let select_btn = root
        .query_selector("[aria-label=\"Select\"]")
        .unwrap()
        .unwrap();
    assert_eq!(
        select_btn.get_attribute("aria-pressed").as_deref(),
        Some("true")
    );

    // Pen sits in the Draw menu (`CHROME-389`): choosing it writes the shared
    // active-tool signal the canvas view reads.
    assert!(click_by_aria(&root, "Draw"));
    assert!(click_by_reach(&root, ambre_toile::ui::palette::TOOL_PEN));
    assert!(matches!(active.get_untracked(), Tool::Pen));

    root.remove();
}

/// `CHROME-364`: the Select and the Hand of the creation bar resolve to the
/// outlined arrow and the outlined hand, as the mockup strokes them.
#[wasm_bindgen_test]
fn select_and_hand_draw_the_outlined_glyphs() {
    use ambre_toile::chrome::{TOOL_HAND, TOOL_SELECT, icon_of};
    let glyph = |id| {
        ambre_chrome::commands::find(ambre_toile::ui::commands::COMMANDS, id).and_then(icon_of)
    };
    assert_eq!(glyph(TOOL_SELECT), Some(icondata::LuMousePointer2));
    assert_eq!(glyph(TOOL_HAND), Some(icondata::LuHand));
}

/// `CHROME-152`: the board's creation bar holds every command its table
/// homes there, tools, the picture and the embeds, and no other. A press on
/// an embed runs its command and arms no tool.
#[wasm_bindgen_test]
fn the_board_creation_bar_holds_its_tools_and_its_embeds_alone() {
    use ambre_toile::ui::menu_bar::{EMBED_DOC, EMBED_WEB};
    let owner = Owner::new();
    owner.set();
    let active = RwSignal::new(Tool::Pen);
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let on_command = Callback::new(move |id| fired.set(Some(id)));
    let root = mount_in_container(move || {
        view! { <ToolPalette active=active cover=RwSignal::new(ambre_client_core::cover::Cover::default()) on_command=on_command /> }
    });
    let marks: Vec<String> = (0..root.query_selector_all("[data-reach]").unwrap().length())
        .filter_map(|i| root.query_selector_all("[data-reach]").unwrap().item(i))
        .filter_map(|node| node.dyn_into::<web_sys::Element>().ok())
        .filter_map(|el| el.get_attribute("data-reach"))
        .collect();
    let homed = ambre_chrome::creation_entries(ambre_toile::ui::commands::COMMANDS);
    assert_eq!(marks.len(), homed.len(), "{marks:?}");
    for (mark, command) in marks.iter().zip(&homed) {
        assert!(
            ambre_commands::Reach::Command(command.id).matches_marker(mark),
            "{mark} for {:?}",
            command.id
        );
    }
    assert!(homed.iter().any(|c| c.id == EMBED_WEB) && homed.iter().any(|c| c.id == EMBED_DOC));
    assert!(click_by_aria(&root, "Insert"));
    assert!(click_by_reach(&root, EMBED_WEB));
    assert_eq!(fired.get_untracked(), Some(EMBED_WEB));
    assert!(
        matches!(active.get_untracked(), Tool::Pen),
        "an embed arms no tool"
    );
    root.remove();
}

/// Click the element that names `id` in its `data-reach` mark.
fn click_by_reach(root: &web_sys::Element, id: StaticKey<Commands>) -> bool {
    let marker = ambre_commands::Reach::Command(id).marker();
    match root
        .query_selector(&format!("[data-reach=\"{marker}\"]"))
        .unwrap()
    {
        Some(el) => {
            el.dyn_into::<web_sys::HtmlElement>().unwrap().click();
            true
        }
        None => false,
    }
}

/// The list of the creation menu whose button reads `label`.
fn creation_menu_list(root: &web_sys::Element, label: &str) -> web_sys::Element {
    root.query_selector(&format!(
        ".ambre-creation-menu-list[aria-label=\"{label}\"]"
    ))
    .unwrap()
    .expect("the menu list")
}

/// `CHROME-288`, `CHROME-289`, `CHROME-389`, `CHROME-390`: after the eight
/// modes the bar draws Insert, then the rule, Draw and Comment. No folded
/// command has a button of its own. Draw opens a menu of
/// the pen and the highlighter, each with its chord; a choice arms that tool,
/// closes the menu and presses Draw. Insert opens a menu of a slide, the
/// picture and the two embeds, and reads no pressed state.
#[wasm_bindgen_test]
async fn draw_and_insert_fold_their_members_into_a_menu() {
    use ambre_toile::ui::menu_bar::{EMBED_DOC, INSERT_PICTURE};
    use ambre_toile::ui::palette::{TOOL_LASER, TOOL_PEN};
    let owner = Owner::new();
    owner.set();
    let active = RwSignal::new(Tool::Select);
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let on_command = Callback::new(move |id| fired.set(Some(id)));
    let root = mount_in_container(move || {
        view! { <ToolPalette active=active cover=RwSignal::new(ambre_client_core::cover::Cover::default()) on_command=on_command /> }
    });
    // The bar's own buttons. Select, Hand, the shape in hand, its list and the
    // frame come first. The arrow, its list and three other modes follow, then
    // Insert, Draw and Comment.
    let bar = root.query_selector(".ambre-creation-bar").unwrap().unwrap();
    let names: Vec<String> = (0..bar
        .query_selector_all(".ambre-icon-button")
        .unwrap()
        .length())
        .filter_map(|i| {
            bar.query_selector_all(".ambre-icon-button")
                .unwrap()
                .item(i)
        })
        .filter_map(|n| n.dyn_into::<web_sys::Element>().ok())
        .filter_map(|el| el.get_attribute("aria-label"))
        .collect();
    assert_eq!(
        names.get(10..),
        Some(&["Insert", "Draw", "Comment"].map(String::from)[..]),
        "{names:?}"
    );
    // The one rule of the bar sits between Insert and Draw.
    let children = bar.children();
    let kinds: Vec<String> = (0..children.length())
        .filter_map(|i| children.item(i))
        .map(|el| {
            if el.class_list().contains("sep") {
                "|".to_owned()
            } else {
                el.query_selector(".ambre-icon-button")
                    .ok()
                    .flatten()
                    .or_else(|| Some(el.clone()))
                    .and_then(|b| b.get_attribute("aria-label"))
                    .unwrap_or_default()
            }
        })
        .filter(|k| !k.is_empty())
        .collect();
    assert_eq!(
        kinds.get(8..),
        Some(&["Insert", "|", "Draw", "Comment"].map(String::from)[..]),
        "{kinds:?}"
    );
    let insert = root
        .query_selector("[aria-label=\"Insert\"]")
        .unwrap()
        .unwrap();
    assert!(
        !insert.has_attribute("aria-pressed"),
        "Insert opens a menu and is no mode"
    );

    // Both menus start closed.
    let draw_list = creation_menu_list(&root, "Draw");
    let insert_list = creation_menu_list(&root, "Insert");
    assert!(draw_list.has_attribute("hidden"));
    assert!(insert_list.has_attribute("hidden"));

    // Draw lists the pen then the highlighter, each with its chord.
    assert!(click_by_aria(&root, "Draw"));
    settle().await;
    assert!(!draw_list.has_attribute("hidden"), "Draw opens its menu");
    let items = draw_list.query_selector_all("[role=\"menuitem\"]").unwrap();
    let rows: Vec<(String, Option<String>)> = (0..items.length())
        .filter_map(|i| items.item(i))
        .filter_map(|n| n.dyn_into::<web_sys::Element>().ok())
        .map(|el| {
            (
                el.text_content().unwrap_or_default().trim().to_owned(),
                el.get_attribute("aria-keyshortcuts"),
            )
        })
        .collect();
    assert_eq!(rows.len(), 2, "{rows:?}");
    let shown: Vec<(bool, Option<&str>)> = rows
        .iter()
        .zip(["Pen", "Highlighter"])
        .map(|((text, key), name)| (text.starts_with(name), key.as_deref()))
        .collect();
    assert_eq!(shown, [(true, Some("B")), (true, Some("L"))], "{rows:?}");

    // A choice arms the tool, closes the menu, and presses Draw.
    assert!(click_by_reach(&root, TOOL_LASER));
    settle().await;
    assert!(matches!(active.get_untracked(), Tool::Laser));
    assert!(
        draw_list.has_attribute("hidden"),
        "a choice closes the menu"
    );
    let draw = root
        .query_selector("[aria-label=\"Draw\"]")
        .unwrap()
        .unwrap();
    assert_eq!(draw.get_attribute("aria-pressed").as_deref(), Some("true"));
    active.set(Tool::Pen);
    settle().await;
    assert_eq!(draw.get_attribute("aria-pressed").as_deref(), Some("true"));
    active.set(Tool::Select);
    settle().await;
    assert_eq!(draw.get_attribute("aria-pressed").as_deref(), Some("false"));
    assert!(
        root.query_selector(&format!(
            "[aria-label=\"Pen\"].ambre-icon-button, [data-reach=\"{}\"].ambre-icon-button",
            ambre_commands::Reach::Command(TOOL_PEN).marker()
        ))
        .unwrap()
        .is_none(),
        "the pen has no button of its own"
    );

    // Insert lists the picture and the two embeds, and runs the one chosen.
    assert!(click_by_aria(&root, "Insert"));
    settle().await;
    assert!(!insert_list.has_attribute("hidden"));
    let inserts = insert_list
        .query_selector_all("[role=\"menuitem\"]")
        .unwrap();
    let names: Vec<String> = (0..inserts.length())
        .filter_map(|i| inserts.item(i))
        .filter_map(|n| n.text_content())
        .map(|t| t.trim().to_owned())
        .collect();
    assert_eq!(
        names,
        [
            "New slideCtrl+M",
            "Insert a chart",
            "Insert a picture",
            "Embed a web page...",
            "Embed a document..."
        ]
        .map(String::from),
    );
    assert!(
        root.query_selector(&format!(
            "[data-reach=\"{}\"].ambre-icon-button",
            ambre_commands::Reach::Command(INSERT_PICTURE).marker()
        ))
        .unwrap()
        .is_none(),
        "the picture has no button of its own"
    );
    assert!(click_by_reach(&root, EMBED_DOC));
    assert_eq!(fired.get_untracked(), Some(EMBED_DOC));
    assert!(
        matches!(active.get_untracked(), Tool::Select),
        "an embed arms no tool"
    );
    root.remove();
}

/// `CHROME-290`, `CHROME-291`: a press on the picture runs its command and
/// arms no tool. The handler opens a picker of the pictures Prose offers, each
/// one a type the board reads. Shapes shows the last shape used and arms it,
/// and its arrow opens the nine.
#[wasm_bindgen_test]
async fn the_board_bar_inserts_a_picture_and_arms_a_shape() {
    use ambre_chrome::CommandHandler;
    use ambre_toile::chrome::{INSERT_PICTURE, ToileDialogs, ToileHandler};
    use ambre_toile::message::{DrawnShape, FlowShape};
    use ambre_toile::ui::palette::TOOL_DIAMOND;
    let owner = Owner::new();
    owner.set();
    let active = RwSignal::new(Tool::Select);
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let on_command = Callback::new(move |id| fired.set(Some(id)));
    let root = mount_in_container(move || {
        view! { <ToolPalette active=active cover=RwSignal::new(ambre_client_core::cover::Cover::default()) on_command=on_command /> }
    });
    // The picture sits in the Insert menu (`CHROME-390`).
    assert!(click_by_aria(&root, "Insert"));
    assert!(click_by_reach(&root, INSERT_PICTURE));
    assert_eq!(fired.get_untracked(), Some(INSERT_PICTURE));
    assert_eq!(
        active.get_untracked(),
        Tool::Select,
        "a picture arms no tool"
    );

    // The nine shapes sit behind the arrow of Shapes (`CHROME-291`).
    let shapes = creation_menu_list(&root, "Shapes");
    assert!(shapes.has_attribute("hidden"));
    assert!(click_by_aria(&root, "Shapes"));
    settle().await;
    assert!(!shapes.has_attribute("hidden"), "the arrow opens the nine");
    let rows = shapes.query_selector_all("[role=\"menuitem\"]").unwrap();
    assert_eq!(rows.length(), 9);
    assert!(click_by_reach(&root, TOOL_DIAMOND));
    settle().await;
    let diamond = Tool::Shape(DrawnShape::Flow(FlowShape::Diamond));
    assert_eq!(active.get_untracked(), diamond);
    assert!(shapes.has_attribute("hidden"), "a choice closes the list");
    let pressed = |label: &str| {
        root.query_selector(&format!("[aria-label=\"{label}\"]"))
            .unwrap()
            .and_then(|el| el.get_attribute("aria-pressed"))
    };
    assert_eq!(pressed("Diamond").as_deref(), Some("true"));
    assert_eq!(pressed("Rectangle"), None, "one button for the nine");

    // Back to Select, the button keeps the diamond and arms it again.
    active.set(Tool::Select);
    settle().await;
    assert_eq!(pressed("Diamond").as_deref(), Some("false"));
    assert!(click_by_aria(&root, "Diamond"));
    settle().await;
    assert_eq!(active.get_untracked(), diamond);
    // A key arms the ellipse, and the button follows it.
    active.set(Tool::Shape(DrawnShape::Ellipse));
    settle().await;
    active.set(Tool::Hand);
    settle().await;
    assert_eq!(pressed("Ellipse").as_deref(), Some("false"));
    root.remove();

    // The picker never reaches the page: a stand-in for its `click` records
    // what it offers.
    js_sys::Function::new_no_args(
        "window.__ambrePicked = null; \
         HTMLInputElement.prototype.click = function () { window.__ambrePicked = this.accept; };",
    )
    .call0(&wasm_bindgen::JsValue::NULL)
    .unwrap();
    let menu_cmd = RwSignal::new(None);
    let handler = ToileHandler {
        find: ambre_toile::chrome::BoardFind::new(),
        tool: RwSignal::new(Tool::Select),
        menu_cmd,
        dropped: RwSignal::new(None),
        toasts: Toasts::new(),
        dialogs: ToileDialogs::new(),
        scope: RwSignal::new(Default::default()),
        live_start: RwSignal::new(ambre_toile::message::Broadcast::Broadcasting),
    };
    assert!(handler.on_command(INSERT_PICTURE).is_empty());
    assert_eq!(menu_cmd.get_untracked(), None, "the view runs nothing");
    let picked = js_sys::Reflect::get(&web_sys::window().unwrap(), &"__ambrePicked".into())
        .unwrap()
        .as_string();
    let filter = ambre_chrome::FileAccept::Picture.as_attr();
    assert_eq!(picked.as_deref(), Some(filter));
    // Each type the filter names is one the drop gate reads.
    for entry in filter.split(',').filter(|e| !e.starts_with('.')) {
        assert!(ambre_toile::chrome::accepts_file(&entry.into()), "{entry}");
    }
}

/// `CHROME-294`: the note of the board bar opens the note swatches. A pick
/// arms the note in that colour and presses the note, whose button keeps the
/// glyph of the mockup and no strip.
#[wasm_bindgen_test]
async fn the_note_of_the_board_bar_opens_its_swatches() {
    use ambre_toile::ui::palette::STICKY_SWATCHES;
    let owner = Owner::new();
    owner.set();
    let active = RwSignal::new(Tool::Select);
    let root = mount_in_container(move || {
        view! { <ToolPalette active=active cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    });
    assert!(click_by_aria(&root, "Note"));
    leptos::task::tick().await;
    let swatches = root
        .query_selector_all(".ambre-color-popover button")
        .unwrap();
    assert_eq!(swatches.length() as usize, STICKY_SWATCHES.len());
    let pick = *STICKY_SWATCHES.get(1).expect("a second swatch");
    swatches
        .item(1)
        .unwrap()
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    leptos::task::tick().await;
    assert_eq!(active.get_untracked(), Tool::Sticky(pick));
    let note = root
        .query_selector("[aria-label=\"Note\"]")
        .unwrap()
        .unwrap();
    assert_eq!(note.get_attribute("aria-pressed").as_deref(), Some("true"));
    // The button draws the glyph of the mockup, a card with a folded corner,
    // and no colour strip under it.
    assert!(note.query_selector(".swatch-strip").unwrap().is_none());
    let glyph = note
        .query_selector("svg")
        .unwrap()
        .expect("the glyph")
        .inner_html();
    assert!(glyph.contains("h9l7-7"), "the folded corner: {glyph}");
    root.remove();
}

/// `TOILE-UI-450`: under the shell stylesheet, the note swatches open above
/// the creation bar, as its menus do. The bar sits at the bottom of the
/// board, so swatches below it fall under the status bar and out of sight.
#[wasm_bindgen_test]
async fn the_note_swatches_open_above_the_creation_bar() {
    let sheet = with_shell_stylesheet();
    // The spacing the popover is placed with is a theme token.
    let tokens = document().create_element("style").unwrap();
    tokens.set_text_content(Some(include_str!("../../ambre-canvas/src/theme.css")));
    document().head().unwrap().append_child(&tokens).unwrap();
    let owner = Owner::new();
    owner.set();
    let active = RwSignal::new(Tool::Select);
    let root = mount_in_container(move || {
        view! { <ToolPalette active=active cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    });
    assert!(click_by_aria(&root, "Note"));
    settle().await;
    let rect = |selector: &str| {
        root.query_selector(selector)
            .unwrap()
            .expect("the control is laid out")
            .get_bounding_client_rect()
    };
    let (note, swatches) = (rect("[aria-label=\"Note\"]"), rect(".ambre-color-popover"));
    assert!(swatches.height() > 0.0, "the swatches show");
    assert!(
        swatches.bottom() <= note.top(),
        "the swatches end above the button: {} against {}",
        swatches.bottom(),
        note.top()
    );
    root.remove();
    sheet.remove();
    tokens.remove();
}

// -- Zoom from the palette ---------------------------------------

/// `TOILE-UI-416`: the zoom-in entry of the command palette reports the
/// zoom-in command. The board lays out no menu bar, so the palette and the
/// chord reach the zoom actions. The zoom chip of the status bar shows the
/// percentage.
#[wasm_bindgen_test]
async fn the_palette_reports_zoom_in() {
    assert_eq!(chosen_in_the_palette("Zoom in").await, Some(ZOOM_IN));
}

/// `TOILE-UI-538`: a press on each palette entry that sets a reaction or a
/// link, or takes it back, reports the command of that entry.
#[wasm_bindgen_test]
async fn each_palette_entry_of_the_pairs_reports_its_command() {
    for (label, id) in [
        ("React: heart", menu::REACT_HEART),
        ("Link...", ambre_toile::ui::menu_bar::LINK_SET),
        ("Remove link", ambre_toile::ui::menu_bar::LINK_CLEAR),
    ] {
        assert_eq!(chosen_in_the_palette(label).await, Some(id), "{label}");
    }
}

/// The command a press on the palette row `label` reports.
async fn chosen_in_the_palette(label: &str) -> Option<StaticKey<Commands>> {
    let owner = Owner::new();
    owner.set();
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let on_command = Callback::new(move |id: StaticKey<Commands>| fired.set(Some(id)));
    let open = RwSignal::new(ambre_chrome::Openness::Open);
    let root = mount_in_container(move || {
        view! {
            <ambre_chrome::CommandPalette
                open=open
                table=ambre_toile::chrome::COMMANDS
                on_command=on_command
            />
        }
    });
    leptos::task::tick().await;
    let rows = root.query_selector_all(".ambre-palette-row").unwrap();
    let row = (0..rows.length())
        .filter_map(|i| rows.item(i))
        .filter_map(|row| row.dyn_into::<web_sys::Element>().ok())
        .find(|row| {
            row.query_selector(".ambre-palette-label")
                .ok()
                .flatten()
                .and_then(|l| l.text_content())
                .as_deref()
                == Some(label)
        })
        .expect("a row of that label in the palette");
    row.dyn_into::<web_sys::HtmlElement>().unwrap().click();
    root.remove();
    fired.get_untracked()
}

/// `mirror_event` projects the authoritative Undo/Redo availability from
/// `ToileEvent::UndoState` into the command store the Ambre menu reads for its
/// `disabled` state (`UNDO-006`).
#[wasm_bindgen_test]
fn undo_state_mirrors_into_command_store() {
    let owner = Owner::new();
    owner.set();

    let store = CommandStates::new(ambre_toile::chrome::COMMANDS.iter().map(|c| c.id));
    ambre_toile::chrome::init_command_states(&store);
    // A fresh board starts with an empty history.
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
        event: ToileEvent::UndoState {
            undo: ambre_core::Availability::Enabled,
            redo: ambre_core::Availability::Disabled,
        },
    };
    ambre_toile::chrome::mirror_event(&store, &ev);
    assert_eq!(
        store.enabled_signal(UNDO).unwrap().get(),
        ambre_chrome::Availability::Enabled
    );
    assert_eq!(
        store.enabled_signal(REDO).unwrap().get(),
        ambre_chrome::Availability::Disabled
    );
}

// -- Floating selection toolbar, input ------------------------

/// `TOILE-UI-419`: the floating bar's Delete button reports the command id
/// the context menu's Delete entry carries.
#[wasm_bindgen_test]
fn selection_toolbar_delete_fires_command() {
    let owner = Owner::new();
    owner.set();
    // A live single-element bar: Delete is always present; Group/Ungroup/Lock are
    // gated by the same flags as the context menu.
    let bar = RwSignal::new(Some(FloatBar {
        at: css_point(40.0, 20.0),
        count: Count::<Elements>::new(1),
        groups: GroupHeld::NoGroup,
        locks: LockMix::Unlocked,
        fill: None,
        mixed: Default::default(),
        lead: None,
    }));
    let fired = RwSignal::new(None::<StaticKey<Commands>>);
    let on_command = Callback::new(move |id: StaticKey<Commands>| fired.set(Some(id)));
    let model = RwSignal::new(Some(styled_lone()));
    let root = mount_in_container(move || {
        view! { <SelectionToolbar bar=bar model=model on_command=on_command edits=RwSignal::new(Vec::new()) cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    });

    assert!(click_by_aria(&root, "Delete"));
    assert_eq!(fired.get_untracked(), Some(menu::DELETE));

    root.remove();
}

/// Assert that `root` holds a control announcing the registry title of each
/// of `ids`.
fn assert_registry_labels(root: &web_sys::Element, ids: &[StaticKey<Commands>]) {
    for &id in ids {
        let expected = ambre_toile::ui::commands::title(id, &ambre_commands::Locale::En)
            .expect("the command is described");
        let found = root
            .query_selector(&format!("[aria-label=\"{expected}\"]"))
            .unwrap();
        assert!(found.is_some(), "{id:?}: no control announces {expected:?}");
    }
}

/// The tool palette and the selection toolbar announce the title each
/// command's description carries (`UI-THREAD-036`).
#[wasm_bindgen_test]
fn the_button_bars_announce_the_registry_labels() {
    use ambre_toile::ui::menu_bar::{EMBED_DOC, EMBED_WEB, INSERT_PICTURE};
    use ambre_toile::ui::palette::{
        TOOL_COMMENT, TOOL_CONNECTOR, TOOL_DRAW, TOOL_HAND, TOOL_LASER, TOOL_PEN, TOOL_SELECT,
        TOOL_SHAPE, TOOL_STICKY, TOOL_TEXT,
    };
    let owner = Owner::new();
    owner.set();

    let active = RwSignal::new(Tool::Select);
    let palette = mount_in_container(
        move || view! { <ToolPalette active=active cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> },
    );
    assert_registry_labels(
        &palette,
        &[
            TOOL_SELECT,
            TOOL_STICKY,
            TOOL_SHAPE,
            TOOL_CONNECTOR,
            TOOL_DRAW,
            TOOL_TEXT,
            TOOL_COMMENT,
            TOOL_HAND,
        ],
    );
    // The members of the Draw and Insert menus (`CHROME-389`, `CHROME-390`)
    // are rows that show the registry title as their text.
    for id in [TOOL_PEN, TOOL_LASER, INSERT_PICTURE, EMBED_WEB, EMBED_DOC] {
        let expected = ambre_toile::ui::commands::title(id, &ambre_commands::Locale::En)
            .expect("the command is described")
            .to_string();
        let row = palette
            .query_selector(&format!(
                "[role=\"menuitem\"][data-reach=\"{}\"]",
                ambre_commands::Reach::Command(id).marker()
            ))
            .unwrap();
        let text = row.and_then(|row| row.text_content()).unwrap_or_default();
        let text = text.trim();
        assert!(
            text.starts_with(&expected),
            "{id:?}: the row reads {text:?}, not {expected:?}"
        );
    }
    palette.remove();

    let on_command = Callback::new(|_: StaticKey<Commands>| {});
    // A grouped selection holding a locked and an unlocked element shows every
    // command button the bar has.
    let bar = RwSignal::new(Some(FloatBar {
        at: css_point(40.0, 20.0),
        count: Count::<Elements>::new(2),
        groups: GroupHeld::Group,
        locks: LockMix::Both,
        fill: None,
        mixed: Default::default(),
        lead: None,
    }));
    let model = RwSignal::new(Some(styled_pair()));
    let toolbar = mount_in_container(move || {
        view! { <SelectionToolbar bar=bar model=model on_command=on_command edits=RwSignal::new(Vec::new()) cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    });
    assert_registry_labels(
        &toolbar,
        &[menu::DUPLICATE, menu::DELETE, menu::LOCK, menu::UNLOCK],
    );
    toolbar.remove();
}

/// `CHROME-185`, `CHROME-186`: each icon of the tool palette and of the
/// selection bar names itself in a tooltip. The tooltip shows the chord and
/// the description its command declares. `CHROME-187`: the keyboard focus shows
/// the tooltip, as the pointer does.
#[wasm_bindgen_test]
async fn each_icon_of_the_button_bars_names_itself_and_its_chord_in_a_tooltip() {
    let owner = Owner::new();
    owner.set();
    let table = ambre_toile::ui::commands::COMMANDS;

    let active = RwSignal::new(Tool::Select);
    let palette = mount_in_container(
        move || view! { <ToolPalette active=active cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> },
    );
    leptos::task::tick().await;
    assert_eq!(
        ambre_chrome::untipped_icons(&palette, table),
        Vec::<String>::new()
    );
    assert_eq!(
        palette
            .query_selector_all("[role=\"tooltip\"]")
            .unwrap()
            .length(),
        13,
        "one tooltip for each button of the bar: ten modes, Insert, Draw and Comment"
    );
    let hand: web_sys::HtmlElement = palette
        .query_selector("[aria-label=\"Hand\"]")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    let tip = hand.query_selector(".ambre-tip").unwrap().unwrap();
    assert_eq!(tip.get_attribute("data-shown").as_deref(), Some("false"));
    hand.focus().unwrap();
    leptos::task::tick().await;
    assert_eq!(tip.get_attribute("data-shown").as_deref(), Some("true"));
    let text = tip.text_content().unwrap();
    assert!(
        text.contains("Hand") && text.contains("H"),
        "the name and the chord: {text}"
    );
    assert!(
        text.contains("Drag to move the view"),
        "the description: {text}"
    );
    palette.remove();

    let on_command = Callback::new(|_: StaticKey<Commands>| {});
    let bar = RwSignal::new(Some(FloatBar {
        at: css_point(40.0, 20.0),
        count: Count::<Elements>::new(2),
        groups: GroupHeld::Group,
        locks: LockMix::Both,
        fill: None,
        mixed: Default::default(),
        lead: None,
    }));
    let model = RwSignal::new(Some(styled_pair()));
    let toolbar = mount_in_container(move || {
        view! { <SelectionToolbar bar=bar model=model on_command=on_command edits=RwSignal::new(Vec::new()) cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    });
    leptos::task::tick().await;
    assert_eq!(
        ambre_chrome::untipped_icons(&toolbar, table),
        Vec::<String>::new()
    );
    assert_eq!(
        toolbar
            .query_selector_all("[data-reach^=\"command:\"] > [role=\"tooltip\"]")
            .unwrap()
            .length(),
        5,
        "duplicate, bring to front, lock, unlock and delete each name themselves: a bar of two elements shows no text entry (CHROME-451)"
    );
    toolbar.remove();
}

// -- Presenter overlay panel (toile-presentation), input ---------------------

/// Mount a `PresenterPanel` with the given initial state, returning the container
/// and the signal that captures emitted intents. The input signals are created
/// here and moved into the view, so they stay alive for the panel's lifetime.
fn mount_presenter(
    open: bool,
    index: usize,
    count: usize,
    notes: &str,
) -> (web_sys::Element, RwSignal<Option<PresenterIntent>>) {
    mount_presenter_live(open, index, count, notes, false)
}

/// Mount a `PresenterPanel` with the Live switch set as `broadcasting` says.
fn mount_presenter_live(
    open: bool,
    index: usize,
    count: usize,
    notes: &str,
    broadcasting: bool,
) -> (web_sys::Element, RwSignal<Option<PresenterIntent>>) {
    let open = RwSignal::new(if open {
        PresentMode::Presenting
    } else {
        PresentMode::Editing
    });
    let slide = RwSignal::new(SlidePosition::new(
        Pos::<Slide>::from_usize(index),
        Len::<Slide>::of(count),
    ));
    let notes = RwSignal::new(notes.to_owned());
    let broadcasting = RwSignal::new(if broadcasting {
        Broadcast::Broadcasting
    } else {
        Broadcast::Private
    });
    let fired = RwSignal::new(None::<PresenterIntent>);
    let on_intent = Callback::new(move |i: PresenterIntent| fired.set(Some(i)));
    let show_bar = RwSignal::new(ambre_toile::chrome::ShowBar::default());
    let show_intent = RwSignal::new(None::<ambre_toile::chrome::ShowIntent>);
    let root = mount_in_container(move || {
        view! {
            <PresenterPanel
                open=open
                slide=slide
                notes=notes
                broadcasting=broadcasting
                show_bar=show_bar
                show_intent=show_intent
                motion=RwSignal::new(Default::default())
                presenter_view=RwSignal::new(ambre_toile::ui::PanelState::Closed)
                on_intent=on_intent
            />
        }
    });
    (root, fired)
}

/// Set a textarea's value and dispatch a bubbling `input` event, the shape leptos
/// `on:input` reads through `event_target_value`.
fn type_into(root: &web_sys::Element, aria: &str, value: &str) {
    let el = root
        .query_selector(&format!("[aria-label=\"{aria}\"]"))
        .unwrap()
        .expect("textarea present");
    let area: web_sys::HtmlTextAreaElement = el.dyn_into().unwrap();
    area.set_value(value);
    let ev = web_sys::Event::new("input").unwrap();
    area.dispatch_event(&ev).unwrap();
}

#[wasm_bindgen_test]
fn presenter_panel_hidden_when_closed() {
    let owner = Owner::new();
    owner.set();
    let (root, _fired) = mount_presenter(false, 0, 3, "");
    // Closed: the panel renders nothing, so the notes editor is absent.
    assert!(
        root.query_selector("[aria-label=\"Speaker notes\"]")
            .unwrap()
            .is_none()
    );
    root.remove();
}

#[wasm_bindgen_test]
fn presenter_panel_counter_is_one_based() {
    let owner = Owner::new();
    owner.set();
    let (root, _fired) = mount_presenter(true, 2, 10, "");
    let count = root
        .query_selector(".ambre-presenter-count")
        .unwrap()
        .unwrap();
    assert_eq!(count.text_content().as_deref(), Some("3 / 10"));
    root.remove();
}

#[wasm_bindgen_test]
fn presenter_nav_buttons_fire_intents() {
    let owner = Owner::new();
    owner.set();
    let (root, fired) = mount_presenter(true, 1, 3, "");

    assert!(click_by_aria(&root, "Next slide"));
    assert_eq!(fired.get_untracked(), Some(PresenterIntent::Next));

    assert!(click_by_aria(&root, "Previous slide"));
    assert_eq!(fired.get_untracked(), Some(PresenterIntent::Prev));

    assert!(click_by_aria(&root, "End the show"));
    assert_eq!(fired.get_untracked(), Some(PresenterIntent::Exit));

    root.remove();
}

#[wasm_bindgen_test]
fn presenter_notes_edit_fires_minimal_delta() {
    let owner = Owner::new();
    owner.set();
    // Seeded with "abc"; appending "d" must emit the single-splice insert, not a
    // full-text replace (toile-text-editing char-CRDT).
    let (root, fired) = mount_presenter(true, 0, 1, "abc");
    type_into(&root, "Speaker notes", "abcd");
    assert_eq!(
        fired.get_untracked(),
        Some(PresenterIntent::EditNotes {
            base: "abc".to_owned(),
            delta: TextDelta {
                at: Pos::<Char>::new(3),
                delete: Len::<Char>::ZERO,
                insert: "d".to_owned(),
            },
        })
    );
    root.remove();
}

/// The Live switch asks for the other broadcast state, and reads the one it has.
#[wasm_bindgen_test]
fn presenter_live_switch_fires_toggle() {
    let owner = Owner::new();
    owner.set();
    let (root, fired) = mount_presenter_live(true, 0, 3, "", false);
    let live = root
        .query_selector(".ambre-presenter-broadcast")
        .unwrap()
        .expect("the Live switch");
    assert_eq!(live.get_attribute("aria-pressed").as_deref(), Some("false"));
    assert!(click_by_aria(&root, "Let co-editors follow"));
    assert_eq!(
        fired.get_untracked(),
        Some(PresenterIntent::ToggleBroadcast(Broadcast::Broadcasting))
    );
    root.remove();

    let owner = Owner::new();
    owner.set();
    let (root, fired) = mount_presenter_live(true, 0, 3, "", true);
    assert!(click_by_aria(&root, "Let co-editors follow"));
    assert_eq!(
        fired.get_untracked(),
        Some(PresenterIntent::ToggleBroadcast(Broadcast::Private))
    );
    root.remove();
}

/// The grid and laser buttons of the bar hand their press to the view, which
/// owns both.
#[wasm_bindgen_test]
fn presenter_grid_and_laser_buttons_reach_the_view() {
    use ambre_toile::chrome::{ShowBar, ShowIntent};
    let owner = Owner::new();
    owner.set();
    let show_intent = RwSignal::new(None::<ShowIntent>);
    let presenter_view = RwSignal::new(ambre_toile::ui::PanelState::Closed);
    let root = mount_in_container(move || {
        view! {
            <PresenterPanel
                open=RwSignal::new(PresentMode::Presenting)
                slide=RwSignal::new(SlidePosition::new(Pos::<Slide>::ZERO, Len::<Slide>::of(3)))
                notes=RwSignal::new(String::new())
                broadcasting=RwSignal::new(Broadcast::Private)
                show_bar=RwSignal::new(ShowBar::default())
                show_intent=show_intent
                motion=RwSignal::new(Default::default())
                presenter_view=presenter_view
                on_intent=Callback::new(|_: PresenterIntent| {})
            />
        }
    });
    assert!(click_by_aria(&root, "Slide grid"));
    assert_eq!(show_intent.get_untracked(), Some(ShowIntent::Grid));
    assert!(click_by_aria(&root, "Laser pointer"));
    assert_eq!(show_intent.get_untracked(), Some(ShowIntent::Laser));
    assert!(click_by_aria(&root, "Presenter view"));
    assert!(presenter_view.get_untracked().is_open());
    root.remove();
}

/// The bar holds no follow control: a presenter follows no one.
#[wasm_bindgen_test]
fn presenter_bar_offers_no_follow() {
    let owner = Owner::new();
    owner.set();
    let (root, _fired) = mount_presenter(true, 0, 3, "");
    assert!(
        root.query_selector("[aria-label=\"Follow presenter\"]")
            .unwrap()
            .is_none()
    );
    root.remove();
}

// The tests that wait for an effect, the notes area's seeding among them, live
// in `chrome_effects`.

// -- The deck panel (`toile-presentation`) ------------------------------------

/// A deck row for the fixtures below: an id and a title.
fn deck_frame(id: &str, name: &str) -> DeckFrame {
    DeckFrame {
        id: Id::<Frame>::from_text(id.to_owned()),
        name: name.to_owned(),
        items: ambre_core::Count::<ambre_core::Elements>::new(0),
    }
}

/// Mount a `DeckPanel` over a deck and a pool of frames off it, returning the
/// container and the signal that captures emitted intents.
fn mount_deck(
    slides: Vec<DeckFrame>,
    off_deck: Vec<DeckFrame>,
) -> (web_sys::Element, RwSignal<Option<DeckIntent>>) {
    let state = RwSignal::new(PanelState::Open);
    // The board answers with the show it plays: the written deck here.
    let view = RwSignal::new(DeckView {
        show: slides.clone(),
        slides,
        off_deck,
    });
    let fired = RwSignal::new(None::<DeckIntent>);
    let on_intent = Callback::new(move |i: DeckIntent| fired.set(Some(i)));
    let root = mount_in_container(move || {
        view! { <DeckPanel state=state view=view on_intent=on_intent /> }
    });
    (root, fired)
}

/// Adding, reordering and removing each leave the panel as one intent
/// (`TOILE-FEAT-026`): the panel writes no order of its own.
#[wasm_bindgen_test]
fn deck_panel_edits_fire_intents() {
    let owner = Owner::new();
    owner.set();
    let (root, fired) = mount_deck(
        vec![deck_frame("a", "One"), deck_frame("b", "Two")],
        vec![deck_frame("c", "Three")],
    );

    assert!(click_by_aria(&root, "Move down"));
    assert_eq!(
        fired.get_untracked(),
        Some(DeckIntent::Shift(Pos::<Slide>::ZERO, DeckMove::Down)),
        "the first row's only reorder step is downwards"
    );

    assert!(click_by_aria(&root, "Remove from deck"));
    assert_eq!(
        fired.get_untracked(),
        Some(DeckIntent::Remove(Pos::<Slide>::ZERO))
    );

    let add: web_sys::HtmlElement = root
        .query_selector(".ambre-deck-add-btn")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    add.click();
    assert_eq!(
        fired.get_untracked(),
        Some(DeckIntent::Add(Id::<Frame>::from_text("c".to_owned())))
    );
    root.remove();
}

/// `TOILE-247`: the panel is where a frame is named, deck member or not. One
/// edit leaves as one intent naming that frame, so the engine writes one undo
/// item rather than one per keystroke (`TOILE-248`).
#[wasm_bindgen_test]
fn deck_panel_names_a_frame() {
    let owner = Owner::new();
    owner.set();
    let (root, fired) = mount_deck(vec![deck_frame("a", "One")], vec![deck_frame("c", "Three")]);

    let type_into = |sel: &str, text: &str| {
        let field: web_sys::HtmlInputElement = root
            .query_selector(sel)
            .unwrap()
            .unwrap()
            .dyn_into()
            .unwrap();
        field.set_value(text);
        field
            .dispatch_event(&web_sys::Event::new("change").unwrap())
            .unwrap();
    };

    type_into(".ambre-deck-list .ambre-deck-name", "Agenda");
    assert_eq!(
        fired.get_untracked(),
        Some(DeckIntent::Rename(
            Id::<Frame>::from_text("a".to_owned()),
            "Agenda".to_owned()
        ))
    );

    // A frame off the deck is named the same way: it has no rank to address.
    type_into(".ambre-deck-pool .ambre-deck-name", "Roadmap");
    assert_eq!(
        fired.get_untracked(),
        Some(DeckIntent::Rename(
            Id::<Frame>::from_text("c".to_owned()),
            "Roadmap".to_owned()
        ))
    );
    root.remove();
}

/// A board with no deck says so rather than showing an empty list.
#[wasm_bindgen_test]
fn deck_panel_empty_deck_invites_a_first_slide() {
    let owner = Owner::new();
    owner.set();
    let (root, _fired) = mount_deck(Vec::new(), vec![deck_frame("a", "One")]);
    assert!(root.query_selector(".ambre-deck-empty").unwrap().is_some());
    root.remove();
}

// -- The interop notifications (`toile-import-export`) ------------------------

/// Hand `event` to Toile's notifier, then mount a live toast host, returning
/// the container so the test can read what the user would see.
///
/// The notice goes up before the mount so the first `<For>` render carries it.
/// A later push reaches the DOM through an effect. The runtime queues that
/// effect on a microtask, so a test reading the container on the same turn
/// finds an empty host.
fn mount_notified(event: ToileEvent) -> web_sys::Element {
    let toasts = Toasts::new();
    ambre_toile::chrome::notify_event(
        &toasts,
        &Event::Viewport {
            document_id: Id::<Document>::mint(),
            event,
        },
    );
    mount_in_container(move || view! { <ToastHost toasts=toasts /> })
}

/// An import report reaches the user, and a lossy one says what it dropped
/// (`TOILE-IO-022`).
#[wasm_bindgen_test]
fn an_import_report_reaches_the_user() {
    let owner = Owner::new();
    owner.set();
    let mut report = ToileReport::new(Direction::Import, FileFormat::Svg);
    report.record_count(
        ToileConstruct::Element,
        Outcome::Carried,
        ambre_core::Count::<Occurrences>::new(4),
    );
    report.record(ToileConstruct::NonSolidPaint, Outcome::Dropped);
    let root = mount_notified(ToileEvent::Interop(InteropAnswer::ImportCompleted {
        report,
    }));
    let toast = root
        .query_selector(".ambre-toast")
        .unwrap()
        .expect("the report is on screen, not in the log");
    let text = toast.text_content().unwrap_or_default();
    assert!(text.contains("Imported 4 elements"), "{text}");
    assert!(text.contains("gradient"), "{text}");
    root.remove();
}

/// A file that never mapped says so: without a word the user cannot tell the
/// drop from a miss (`TOILE-IO-022`).
#[wasm_bindgen_test]
fn a_refused_file_reaches_the_user() {
    let owner = Owner::new();
    owner.set();
    let root = mount_notified(ToileEvent::Interop(InteropAnswer::failed(
        Direction::Import,
        InteropError::ParseFailed(ambre_core::FileRefusal::Malformed),
    )));
    let text = root
        .query_selector(".ambre-toast")
        .unwrap()
        .expect("the refusal is on screen")
        .text_content()
        .unwrap_or_default();
    assert!(text.contains("does not read"), "{text}");
    root.remove();
}

/// An export confirms which file left (`TOILE-IO-021`).
#[wasm_bindgen_test]
fn a_finished_export_names_its_file() {
    let owner = Owner::new();
    owner.set();
    let root = mount_notified(ToileEvent::Interop(InteropAnswer::ExportReady {
        file: ExportedFile {
            filename: ambre_client_core::ExportFilename::named(
                "board",
                ambre_client_core::ExportExtension::Svg,
            ),
            media_type: ambre_core::MediaType::from("image/svg+xml"),
            data: ambre_core::Payload::<ambre_client_core::FileBytes>::default(),
        },
        report: ToileReport::new(Direction::Export, FileFormat::Svg),
    }));
    let text = root
        .query_selector(".ambre-toast")
        .unwrap()
        .expect("the export is on screen")
        .text_content()
        .unwrap_or_default();
    assert!(text.contains("board.svg"), "{text}");
    root.remove();
}

/// An export that produced nothing says why (`TOILE-IO-048`). Without the toast
/// the gesture is indistinguishable from one that never arrived: no file lands,
/// and the board looks exactly as it did.
#[wasm_bindgen_test]
fn a_refused_export_says_why() {
    let owner = Owner::new();
    owner.set();
    let root = mount_notified(ToileEvent::Interop(InteropAnswer::failed(
        Direction::Export,
        InteropError::Stopped(ambre_core::StopCause::FontsLoading),
    )));
    let text = root
        .query_selector(".ambre-toast")
        .unwrap()
        .expect("the refusal is on screen")
        .text_content()
        .unwrap_or_default();
    assert!(text.contains("the fonts are still loading"), "{text}");
    root.remove();
}

/// Mount Toile's choosers over `docs`, with `here` open, and hand back the
/// dialogs' state and where a placed embed is published.
fn mount_choosers(
    docs: Vec<ambre_toile::chrome::DocChoice>,
    here: Id<Document>,
) -> (
    web_sys::Element,
    ambre_toile::chrome::ToileDialogs,
    RwSignal<Option<ambre_toile::chrome::PlacedEmbed>>,
) {
    use ambre_toile::chrome::{DeckSignals, ToileChoosers, ToileDialogs};
    let dialogs = ToileDialogs::new();
    let placed = RwSignal::new(None);
    let deck = DeckSignals {
        panel: RwSignal::new(PanelState::Closed),
        view: RwSignal::new(DeckView::default()),
        intent: RwSignal::new(None),
        show_bar: RwSignal::new(Default::default()),
        show_intent: RwSignal::new(None),
        motion: RwSignal::new(Default::default()),
        presenter_view: RwSignal::new(ambre_toile::ui::PanelState::Closed),
        notes: RwSignal::new(None),
        pictures: RwSignal::new(Default::default()),
    };
    let set_link = RwSignal::new(None);
    let root = mount_in_container(move || {
        view! {
            <ToileChoosers
                dialogs=dialogs
                docs=Signal::derive(move || docs.clone())
                here=Signal::derive(move || Some(here))
                deck=deck
                placed=placed
                set_link=set_link
            />
        }
    });
    (root, dialogs, placed)
}

/// Click the button labelled `label` inside the element `selector` names.
fn click_in(root: &web_sys::Element, selector: &str, label: &str) -> bool {
    let buttons = root
        .query_selector(selector)
        .unwrap()
        .expect("the dialog")
        .query_selector_all("button")
        .unwrap();
    for i in 0..buttons.length() {
        let b: web_sys::HtmlElement = buttons.item(i).unwrap().dyn_into().unwrap();
        if b.text_content().as_deref() == Some(label) {
            b.click();
            return true;
        }
    }
    false
}

/// `TOILE-087`: the web dialog places the address it normalised, and keeps a
/// refused one in the dialog, beside the field, with nothing placed.
#[wasm_bindgen_test]
async fn the_web_dialog_places_a_normalised_address_and_keeps_a_refusal() {
    use ambre_toile::chrome::{AddressError, EmbedTarget};
    let (root, dialogs, placed) = mount_choosers(Vec::new(), Id::<Document>::mint());
    dialogs.embed_web_open.set(ambre_chrome::Openness::Open);

    dialogs.embed_web_text.set("javascript:alert(1)".to_owned());
    assert!(click_in(&root, ".ambre-embed-web", "Embed"));
    assert_eq!(placed.get_untracked(), None, "a refused address was placed");
    assert_eq!(
        dialogs.embed_web_error.get_untracked(),
        Some(AddressError::NotHttps)
    );
    assert_eq!(
        dialogs.embed_web_open.get_untracked(),
        ambre_chrome::Openness::Open,
        "the refusal closed the dialog"
    );
    leptos::task::tick().await;
    let field = root
        .query_selector(".ambre-embed-web input")
        .unwrap()
        .expect("the address field");
    assert_eq!(field.get_attribute("aria-invalid").as_deref(), Some("true"));
    let words = root.text_content().unwrap_or_default();
    assert!(words.contains("There is no other document yet."));

    dialogs.embed_web_text.set("example.com".to_owned());
    assert!(click_in(&root, ".ambre-embed-web", "Embed"));
    let placed = placed.get_untracked().expect("the address was placed");
    assert_eq!(
        placed.target,
        EmbedTarget::Web(
            ambre_core::Validated::<ambre_toile::message::WebAddress>::parse("https://example.com")
                .expect("a safe address")
        )
    );
    assert_eq!(
        dialogs.embed_web_open.get_untracked(),
        ambre_chrome::Openness::Closed
    );
    root.remove();
}

/// `TOILE-086`: the document picker offers every document but the open one,
/// and a pick places a reference to the document it names.
#[wasm_bindgen_test]
fn the_document_picker_places_a_reference_and_never_offers_the_open_board() {
    use ambre_bus::DocType;
    use ambre_toile::chrome::{DocChoice, EmbedTarget};
    let here = Id::<Document>::mint();
    let other = Id::<Document>::mint();
    let docs = vec![
        DocChoice {
            document_id: here,
            doc_type: DocType::Toile,
            name: Some(ambre_core::Validated::<ambre_core::Name>::parse("This board").unwrap()),
        },
        DocChoice {
            document_id: other,
            doc_type: DocType::Trame,
            name: Some(ambre_core::Validated::<ambre_core::Name>::parse("Budget").unwrap()),
        },
    ];
    let (root, dialogs, placed) = mount_choosers(docs, here);
    dialogs.embed_doc_open.set(ambre_chrome::Openness::Open);

    let picker = root
        .query_selector(".ambre-embed-doc")
        .unwrap()
        .expect("the picker");
    let offered = picker
        .query_selector_all(".ambre-embed-docs button")
        .unwrap();
    assert_eq!(offered.length(), 1, "the open board was offered to itself");
    assert!(click_in(&root, ".ambre-embed-doc", "Budget"));
    let placed = placed.get_untracked().expect("the pick was placed");
    assert_eq!(
        placed.target,
        EmbedTarget::Document {
            document_id: other,
            doc_type: DocType::Trame
        }
    );
    assert_eq!(
        dialogs.embed_doc_open.get_untracked(),
        ambre_chrome::Openness::Closed
    );
    root.remove();
}

// -- The comments panel and the drop composer (chrome/comments.rs) -----------

fn summary(id: &str, preview: &str) -> CommentSummary {
    CommentSummary {
        id: Id::<Thread>::from_text(id.to_owned()),
        anchor: CommentAnchor::Point(kurbo::Point::new(10.0, 20.0)),
        resolved: ambre_core::ThreadState::Open,
        messages: Len::<ambre_toile::message::ThreadMessage>::new(1),
        preview: preview.to_owned(),
    }
}

/// The text of every element under `root` that matches `selector`.
fn texts(root: &web_sys::Element, selector: &str) -> Vec<String> {
    let found = root.query_selector_all(selector).unwrap();
    (0..found.length())
        .filter_map(|i| found.item(i)?.text_content())
        .collect()
}

/// `TOILE-UI-023`: the panel shows what the board answered and nothing else.
/// A new answer replaces the rows whole, and a click on a row leaves as an
/// intent. The panel changes nothing of its own.
#[wasm_bindgen_test]
async fn the_comment_panel_shows_what_the_board_answered() {
    let owner = Owner::new();
    owner.set();
    let state = RwSignal::new(PanelState::Open);
    let list = RwSignal::new(vec![summary("t1", "first"), summary("t2", "second")]);
    let open = RwSignal::new(None::<CommentThread>);
    let fired = RwSignal::new(None::<CommentIntent>);
    let on_intent = Callback::new(move |i| fired.set(Some(i)));
    let root = mount_in_container(move || {
        view! { <CommentsPanel state=state list=list open=open on_intent=on_intent /> }
    });
    assert_eq!(texts(&root, ".ambre-comments-preview"), ["first", "second"]);

    list.set(vec![summary("t3", "third")]);
    open.set(Some(CommentThread {
        id: Id::<Thread>::from_text("t3".to_owned()),
        anchor: CommentAnchor::Point(kurbo::Point::new(10.0, 20.0)),
        resolved: ambre_core::ThreadState::Open,
        messages: vec![CommentMessage {
            author: Id::<User>::mint(),
            by: ambre_toile::message::WrittenBy::Another,
            ts: Instant::<Authored>::new(0),
            edited: None,
            body: "read back".to_owned(),
        }],
    }));
    leptos::task::tick().await;
    assert_eq!(texts(&root, ".ambre-comments-preview"), ["third"]);
    assert_eq!(texts(&root, ".ambre-comments-body"), ["read back"]);

    assert!(click_in(&root, ".ambre-comments-list", "third1"));
    assert_eq!(
        fired.get_untracked(),
        Some(CommentIntent::Focus {
            thread: Id::<Thread>::from_text("t3".to_owned()),
            anchor: CommentAnchor::Point(kurbo::Point::new(10.0, 20.0)),
        })
    );
    leptos::task::tick().await;
    assert_eq!(
        texts(&root, ".ambre-comments-preview"),
        ["third"],
        "the click changed no row"
    );

    open.set(None);
    leptos::task::tick().await;
    assert!(texts(&root, ".ambre-comments-body").is_empty());
    root.remove();
}

/// `TOILE-UI-307`: a dropped comment opens its composer at the click, with
/// the field focused, so the user types where they clicked.
#[wasm_bindgen_test]
async fn a_dropped_comment_opens_its_composer_where_it_clicked() {
    let owner = Owner::new();
    owner.set();
    let draft = RwSignal::new(None::<CommentDraft>);
    let on_intent = Callback::new(move |_: CommentIntent| {});
    let root = mount_in_container(move || {
        view! { <CommentComposer draft=draft on_intent=on_intent /> }
    });
    assert!(
        root.query_selector(".ambre-comment-composer")
            .unwrap()
            .is_none()
    );

    draft.set(Some(CommentDraft {
        anchor: CommentAnchor::Point(kurbo::Point::new(0.0, 0.0)),
        at: ambre_draw::Point::new(120.0, 80.0),
    }));
    leptos::task::tick().await;
    let composer = root
        .query_selector(".ambre-comment-composer")
        .unwrap()
        .expect("the composer opened");
    let style = composer.get_attribute("style").unwrap_or_default();
    assert!(
        style.contains("left: 120px") && style.contains("top: 80px"),
        "at the click: {style}"
    );
    let field = root
        .query_selector(".ambre-comment-composer-input")
        .unwrap()
        .expect("the field");
    assert_eq!(
        document().active_element(),
        Some(field),
        "the field has the focus"
    );
    root.remove();
}

/// `TOILE-UI-083`: the editing chrome leaves the DOM while the board presents,
/// and comes back when the presentation ends.
#[wasm_bindgen_test]
async fn the_editing_chrome_leaves_while_the_board_presents() {
    let present = RwSignal::new(PresentMode::Editing);
    let active = RwSignal::new(Tool::Select);
    let root = mount_in_container(move || {
        view! {
            <EditingSurfaces present=present>
                <ToolPalette active=active cover=RwSignal::new(ambre_client_core::cover::Cover::default()) />
            </EditingSurfaces>
        }
    });
    let shown = |root: &web_sys::Element| root.child_element_count() > 0;
    assert!(shown(&root), "the palette is mounted");
    present.set(PresentMode::Presenting);
    leptos::task::tick().await;
    assert!(!shown(&root), "a presentation unmounts the palette");
    present.set(PresentMode::Editing);
    leptos::task::tick().await;
    assert!(shown(&root), "the palette comes back");
    root.remove();
}

/// A relay over fresh signals, as the launcher builds one.
fn relay() -> ToileRelay {
    ToileRelay {
        sel_stats: RwSignal::new(None),
        presenter_slide: RwSignal::new(SlidePosition::default()),
        presenter_notes: RwSignal::new(String::new()),
        presenter_frame: RwSignal::new(None),
        broadcasting: RwSignal::new(Broadcast::Private),
        live_start: RwSignal::new(Broadcast::Broadcasting),
        following: RwSignal::new(None),
        presenter_peer: RwSignal::new(None),
    }
}

/// `ev` as the launcher hands it to the relay.
fn board_event(ev: ToileEvent) -> Event {
    Event::Viewport {
        document_id: Id::<Document>::mint(),
        event: ev,
    }
}

/// One peer of the live set, broadcasting `slide` or not.
fn peer(user_id: Id<User>, slide: Option<u32>) -> PresenceUpdate {
    PresenceUpdate {
        user_id,
        presence: PresencePayload {
            present_slide: slide.map(Pos::<Slide>::new),
            ..Default::default()
        },
    }
}

/// `TOILE-UI-315`: the presenter signal names a peer only while that peer
/// broadcasts a slide. A peer that stops, or leaves the live set, names nobody.
#[wasm_bindgen_test]
fn the_presenter_is_named_only_while_it_broadcasts() {
    let relay = relay();
    let (alice, bob) = (Id::<User>::mint(), Id::<User>::mint());
    relay.absorb(&board_event(ToileEvent::PeerPresence(vec![
        peer(bob, None),
        peer(alice, Some(2)),
    ])));
    assert_eq!(relay.presenter_peer.get_untracked(), Some(alice));
    relay.absorb(&board_event(ToileEvent::PeerPresence(vec![
        peer(bob, None),
        peer(alice, None),
    ])));
    assert_eq!(relay.presenter_peer.get_untracked(), None, "alice stopped");
    relay.absorb(&board_event(ToileEvent::PeerPresence(vec![peer(
        alice,
        Some(0),
    )])));
    relay.absorb(&board_event(ToileEvent::PeerPresence(Vec::new())));
    assert_eq!(relay.presenter_peer.get_untracked(), None, "alice left");
}

/// `TOILE-FEAT-091`: a note edit with no frame on screen becomes no command.
/// Once a slide names its frame, the same edit lands on that frame.
#[wasm_bindgen_test]
fn a_note_edit_with_no_frame_on_screen_is_refused() {
    let relay = relay();
    let edit = || {
        ToileIntent::Present(PresenterIntent::EditNotes {
            base: String::new(),
            delta: TextDelta {
                at: Pos::<Char>::ZERO,
                delete: Len::<Char>::ZERO,
                insert: "hi".to_owned(),
            },
        })
    };
    assert!(
        relay.command(edit()).is_none(),
        "an edit with no frame left"
    );
    let frame = Id::<Frame>::from_text("f".to_owned());
    relay.presenter_frame.set(Some(frame.clone()));
    assert!(matches!(
        relay.command(edit()),
        Some(ToileCommand::EditNotes { frame: f, .. }) if f == frame
    ));
}

/// `TOILE-UI-319`: every control of the bar resolves to the local command it
/// names, and none to an edit of the board.
#[wasm_bindgen_test]
fn every_control_of_the_bar_resolves_to_its_local_command() {
    use ambre_toile::message::Broadcast;
    let relay = relay();
    let cmd = |i| relay.command(ToileIntent::Present(i)).expect("a command");
    assert!(matches!(
        cmd(PresenterIntent::Prev),
        ToileCommand::PrevSlide
    ));
    assert!(matches!(
        cmd(PresenterIntent::Next),
        ToileCommand::NextSlide
    ));
    assert!(matches!(
        cmd(PresenterIntent::Goto(Pos::new(2))),
        ToileCommand::GotoSlide(at) if at == Pos::new(2)
    ));
    assert!(matches!(
        cmd(PresenterIntent::Exit),
        ToileCommand::ExitPresent
    ));
    assert!(matches!(
        cmd(PresenterIntent::ToggleBroadcast(Broadcast::Private)),
        ToileCommand::SetPresentBroadcast(Broadcast::Private)
    ));
    for intent in [
        PresenterIntent::Prev,
        PresenterIntent::Next,
        PresenterIntent::Goto(Pos::new(0)),
        PresenterIntent::Exit,
        PresenterIntent::ToggleBroadcast(Broadcast::Broadcasting),
    ] {
        assert!(
            !cmd(intent).is_mutating(),
            "a control of the show edits nothing"
        );
    }
}

/// `TOILE-UI-494`: the Live switch of the Present menu becomes the choice
/// the board keeps for the next show, which edits nothing. The board's
/// answer is what the switch draws.
#[wasm_bindgen_test]
fn the_live_switch_of_the_menu_reaches_the_board_and_back() {
    let owner = Owner::new();
    owner.set();
    let relay = relay();
    let cmd = relay
        .command(ToileIntent::Present(PresenterIntent::LiveStart(
            Broadcast::Private,
        )))
        .expect("a command");
    assert!(matches!(
        cmd,
        ToileCommand::SetLiveStart(Broadcast::Private)
    ));
    assert!(!cmd.is_mutating(), "a choice edits nothing");
    assert!(relay.live_start.get_untracked().is_on(), "live by default");
    relay.absorb(&board_event(ToileEvent::LiveStartChanged(
        Broadcast::Private,
    )));
    assert!(!relay.live_start.get_untracked().is_on());
    assert!(
        !relay.broadcasting.get_untracked().is_on(),
        "the choice is no broadcast"
    );
}

/// `TOILE-UI-473`: the bar offers previous, the counter, next, the grid, the
/// laser, the presenter view, the Live switch and the end, in that order.
#[wasm_bindgen_test]
fn the_bar_offers_its_controls_in_order() {
    let owner = Owner::new();
    owner.set();
    let (root, _fired) = mount_presenter(true, 0, 3, "");
    let bar = root
        .query_selector(".ambre-presenter-nav")
        .unwrap()
        .expect("the bar");
    let names: Vec<String> = (0..bar.children().length())
        .filter_map(|i| bar.children().item(i))
        .map(|el| {
            el.get_attribute("aria-label")
                .unwrap_or_else(|| el.class_name())
        })
        .collect();
    let at = |name: &str| {
        names
            .iter()
            .position(|n| n.contains(name))
            .unwrap_or(usize::MAX)
    };
    let order = [
        at("Previous slide"),
        at("ambre-presenter-count"),
        at("Next slide"),
        at("Slide grid"),
        at("Laser pointer"),
        at("Presenter view"),
        at("Let co-editors follow"),
        at("End the show"),
    ];
    assert!(order.iter().all(|&i| i != usize::MAX), "{names:?}");
    assert!(order.is_sorted(), "{names:?}");
    root.remove();
}

/// Load the shell stylesheet into the page, as the app does, so the floating
/// surfaces take their real place and size. Remove it with the returned node.
fn with_shell_stylesheet() -> web_sys::Element {
    let sheet = document().create_element("style").unwrap();
    sheet.set_text_content(Some(include_str!("../../ambre-app/styles.css")));
    document().head().unwrap().append_child(&sheet).unwrap();
    sheet
}

/// Let the page lay out and deliver its resize observations: one reactive
/// tick, then two animation frames.
async fn settle() {
    leptos::task::tick().await;
    for _ in 0..2 {
        let frame = js_sys::Promise::new(&mut |resolve, _| {
            web_sys::window()
                .unwrap()
                .request_animation_frame(&resolve)
                .unwrap();
        });
        wasm_bindgen_futures::JsFuture::from(frame).await.unwrap();
    }
}

/// What the surface `surface` covers in `cover` now.
fn covered(
    cover: RwSignal<ambre_client_core::cover::Cover>,
    surface: ambre_client_core::cover::Surface,
) -> Option<ambre_client_core::cover::Covered> {
    cover.get_untracked().of(surface)
}

/// `CHROME-170`, `ZOOM-011`: the palette publishes the box it covers, as the
/// page lays it out. The box tracks a change of size, and clears when the
/// palette hides.
#[wasm_bindgen_test]
async fn the_palette_publishes_the_edge_it_covers_and_clears_it_when_it_hides() {
    use ambre_client_core::cover::{Cover, Covered, Surface};
    let sheet = with_shell_stylesheet();
    let active = RwSignal::new(Tool::Select);
    let cover = RwSignal::new(Cover::default());
    let root = mount_in_container(move || view! { <ToolPalette active=active cover=cover /> });
    settle().await;
    let palette: web_sys::HtmlElement = root
        .query_selector(".ambre-creation-bar")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    let measured = |cover| match covered(cover, Surface::CreationBar) {
        Some(Covered::Fixed(at)) => Some(f64::from(at.bottom_right.x.get())),
        _ => None,
    };
    let right = palette.get_bounding_client_rect().right();
    assert!(
        right > 8.0,
        "the palette sits right of the page edge: {right}"
    );
    assert!((measured(cover).unwrap() - right).abs() < 0.5);

    palette.style().set_property("width", "900px").unwrap();
    settle().await;
    let wider = palette.get_bounding_client_rect().right();
    assert!(wider > right);
    assert!((measured(cover).unwrap() - wider).abs() < 0.5);

    palette.style().set_property("display", "none").unwrap();
    settle().await;
    assert_eq!(measured(cover), None);

    root.remove();
    sheet.remove();
}

/// `CHROME-170`, `ZOOM-011`: the selection bar publishes how far it reaches
/// above the selection, its height and its lift, and clears it once it leaves.
#[wasm_bindgen_test]
async fn the_selection_bar_publishes_its_reach_and_clears_it_when_it_leaves() {
    use ambre_client_core::cover::{Cover, Covered, Surface};
    let sheet = with_shell_stylesheet();
    // The bar places itself with a space token of the theme.
    let tokens = document().create_element("style").unwrap();
    tokens.set_text_content(Some(ambre_canvas::theme::THEME_CSS));
    document().head().unwrap().append_child(&tokens).unwrap();
    let bar = RwSignal::new(Some(FloatBar {
        at: css_point(400.0, 300.0),
        count: Count::<Elements>::new(1),
        groups: GroupHeld::NoGroup,
        locks: LockMix::Unlocked,
        fill: None,
        mixed: Default::default(),
        lead: None,
    }));
    let model = RwSignal::new(None::<StyleModel>);
    let cover = RwSignal::new(Cover::default());
    let on_command = Callback::new(move |_id: StaticKey<Commands>| {});
    let root = mount_in_container(move || {
        view! {
            <SelectionToolbar bar=bar model=model on_command=on_command edits=RwSignal::new(Vec::new()) cover=cover />
        }
    });
    settle().await;
    let selbar = root.query_selector(".ambre-selbar").unwrap().unwrap();
    let rect = selbar.get_bounding_client_rect();
    let reach = match covered(cover, Surface::ContextBar) {
        Some(Covered::Above(reach)) => Some(reach),
        _ => None,
    }
    .expect("the bar publishes a reach above the selection");
    let reach = f64::from(reach.get());
    assert!((reach - (300.0 - rect.top())).abs() < 0.5);
    // The reach is the bar's own height and the lift above the selection.
    assert!(
        reach > rect.height(),
        "reach {reach}, height {}",
        rect.height()
    );

    bar.set(None);
    settle().await;
    assert_eq!(covered(cover, Surface::ContextBar), None);

    root.remove();
    sheet.remove();
    tokens.remove();
}

// -- The context panel (`ambre-spec-shell.md` section 2) ---------------------

/// A style model of what `on` names, with a text and nothing mixed.
fn styled(on: ambre_toile::ui::style::Styled) -> StyleModel {
    StyleModel {
        chart: None,
        wire: None,
        base: ambre_toile::message::ElementStyle::default(),
        mixed: Default::default(),
        on,
        placement: None,
        lone: None,
        kinds: Vec::new(),
        drawn_size: None,
        text: Some(ambre_toile::ui::text_shown::TextShown {
            align: ambre_commands::Reading::Uniform(ambre_core::TextAlign::Center),
            place: ambre_commands::Reading::Uniform(ambre_core::cell::CellVAlign::Middle),
            list: ambre_commands::Reading::Uniform(None),
            paragraphs: ambre_toile::ui::text_shown::Paragraphs::Some,
            letters: None,
        }),
        marks: Default::default(),
        layout: None,
        combines: Default::default(),
        locks: Default::default(),
    }
}

/// A style model of one element the user cannot move, such as a locked
/// shape: the panel shows a shape's sections and no position.
fn styled_lone() -> StyleModel {
    let mut model = styled(ambre_toile::ui::style::Styled::Elements(Vec::new()));
    let rect = ambre_toile::message::ElementKind::Shape(ambre_toile::message::ShapeKind::Rect);
    model.lone = Some(ambre_toile::ui::panel::Lone {
        kind: rect,
        text: String::new(),
    });
    model.kinds = vec![rect];
    model
}

/// A style model of two shapes of one kind.
fn styled_pair() -> StyleModel {
    let mut model = styled_lone();
    model.lone = None;
    model
}

/// Mount the board's context panel on `model`. The scope holds a locked and
/// an unlocked member of a group of two, so every conditional control shows.
/// Return the container.
fn mount_toile_panel(model: Option<StyleModel>) -> web_sys::Element {
    mount_toile_panel_on(
        model,
        CtxScope {
            site: ClickSite::Selection,
            count: Count::<Elements>::new(2),
            groups: GroupHeld::Group,
            locks: LockMix::Both,
            ..Default::default()
        },
    )
}

/// Mount the board's context panel on `model` and `scope`.
fn mount_toile_panel_on(model: Option<StyleModel>, scope: CtxScope) -> web_sys::Element {
    mount_toile_panel_with(model, scope, panel_deck(), RwSignal::new(Vec::new()))
}

/// Deck signals holding no frame.
fn panel_deck() -> ambre_toile::chrome::DeckSignals {
    ambre_toile::chrome::DeckSignals {
        panel: RwSignal::new(ambre_toile::ui::PanelState::Closed),
        view: RwSignal::new(DeckView::default()),
        intent: RwSignal::new(None),
        show_bar: RwSignal::new(Default::default()),
        show_intent: RwSignal::new(None),
        motion: RwSignal::new(Default::default()),
        presenter_view: RwSignal::new(ambre_toile::ui::PanelState::Closed),
        notes: RwSignal::new(None),
        pictures: RwSignal::new(Default::default()),
    }
}

/// Mount the board's context panel on `model` and `scope`, over `deck` and
/// the queue of its writes `edits`.
fn mount_toile_panel_with(
    model: Option<StyleModel>,
    scope: CtxScope,
    deck: ambre_toile::chrome::DeckSignals,
    edits: RwSignal<Vec<ambre_toile::ui::panel::PanelEdit>>,
) -> web_sys::Element {
    mount_toile_panel_full(
        model,
        scope,
        deck,
        edits,
        RwSignal::new(ambre_toile::ui::grid::BoardLook::default()),
        Callback::new(|_| {}),
    )
}

/// The sections of the panel of a board, over every signal it reads and
/// writes.
fn toile_panel(
    model: RwSignal<Option<StyleModel>>,
    scope: RwSignal<CtxScope>,
    deck: ambre_toile::chrome::DeckSignals,
    edits: RwSignal<Vec<ambre_toile::ui::panel::PanelEdit>>,
    board: RwSignal<ambre_toile::ui::grid::BoardLook>,
    on_command: Callback<StaticKey<Commands>>,
) -> ambre_chrome::PanelContent {
    ambre_toile::chrome::toile_panel(ambre_toile::chrome::ToilePanelSignals {
        theme: RwSignal::new(ambre_canvas::Theme::Light),
        model,
        scope,
        on_command,
        edits,
        board,
        deck,
        stats: RwSignal::new(Some(ambre_toile::ui::status::SelStats::from_reply(
            ambre_core::Count::new(3),
            None,
        ))),
    })
}

/// Mount the board's context panel over every signal it reads and writes.
fn mount_toile_panel_full(
    model: Option<StyleModel>,
    scope: CtxScope,
    deck: ambre_toile::chrome::DeckSignals,
    edits: RwSignal<Vec<ambre_toile::ui::panel::PanelEdit>>,
    board: RwSignal<ambre_toile::ui::grid::BoardLook>,
    on_command: Callback<StaticKey<Commands>>,
) -> web_sys::Element {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    let model = RwSignal::new(model);
    let scope = RwSignal::new(scope);
    let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
    // The panel is built inside the mount, where leptos has started the
    // executor its effects spawn on, so the test runs alone as well.
    mount_in_container(move || {
        let content = toile_panel(model, scope, deck, edits, board, on_command);
        view! {
            <ContextPanel
                prefs=prefs
                title=content.title
                subtitle=content.subtitle
                sections=content.sections
                cover=RwSignal::new(ambre_client_core::cover::Cover::default())
            />
        }
    })
}

/// `CHROME-251`: with nothing selected, the frames section lists each frame
/// with its count of items, and a press selects the frame.
#[wasm_bindgen_test]
async fn the_frames_section_lists_the_frames_and_selects_one() {
    let deck = panel_deck();
    deck.view.set(DeckView {
        slides: vec![DeckFrame {
            items: Count::<Elements>::new(3),
            ..deck_frame("f1", "Intro")
        }],
        off_deck: vec![deck_frame("f2", "")],
        ..Default::default()
    });
    let root = mount_toile_panel_with(None, CtxScope::default(), deck, RwSignal::new(Vec::new()));
    leptos::task::tick().await;
    let rows = root.query_selector_all(".ambre-kit-frame").unwrap();
    assert_eq!(rows.length(), 2);
    let text = |i| {
        rows.item(i)
            .and_then(|n| n.text_content())
            .unwrap_or_default()
    };
    assert!(
        text(0).contains("Intro") && text(0).contains("3 items"),
        "{}",
        text(0)
    );
    assert!(
        text(1).contains("Untitled frame") && text(1).contains("0 items"),
        "{}",
        text(1)
    );
    leptos::wasm_bindgen::JsCast::dyn_ref::<web_sys::HtmlElement>(&rows.item(0).unwrap())
        .unwrap()
        .click();
    assert!(
        matches!(
            deck.intent.get_untracked(),
            Some(ambre_toile::ui::deck::DeckIntent::Select(ref f)) if f.as_str() == "f1"
        ),
        "the press selects the frame"
    );
    root.remove();
}

/// `CHROME-247`: a lone movable shape shows its position as five length
/// fields. `CHROME-688`: two values typed before an answer each write their own
/// field alone, and neither replaces the other.
#[wasm_bindgen_test]
async fn the_position_section_shows_a_lone_shape_and_writes_one_field() {
    use ambre_toile::message::PlaceField;
    use ambre_toile::ui::panel::{self, PanelEdit, Placement};
    let mut model = styled(ambre_toile::ui::style::Styled::Elements(Vec::new()));
    model.placement = Some(Placement {
        id: Id::<ambre_core::id::Element>::from_text("e".to_owned()),
        frame: kurbo::Rect::new(10.0, 20.0, 110.0, 70.0),
        rotation: ambre_core::Radians::ZERO,
        placed_by: ambre_toile::message::PlacedBy::User,
    });
    let edits = RwSignal::new(Vec::new());
    let root = mount_toile_panel_with(Some(model), CtxScope::default(), panel_deck(), edits);
    leptos::task::tick().await;
    let markers = ambre_chrome::reach_markers(&root);
    for id in [
        panel::X,
        panel::Y,
        panel::WIDTH,
        panel::HEIGHT,
        panel::ROTATION,
    ] {
        let reach = ambre_chrome::commands::Reach::Property(id);
        assert!(markers.iter().any(|m| reach.matches_marker(m)), "{id:?}");
    }
    // A write answers nothing here, so the panel stays stale between the two.
    let write = |id, value: &str| {
        let marker = ambre_chrome::commands::Reach::Property(id).marker();
        let field = root
            .query_selector(&format!("[data-reach=\"{marker}\"] input"))
            .unwrap()
            .expect("the field")
            .dyn_into::<web_sys::HtmlInputElement>()
            .unwrap();
        let shown = field.value();
        field.set_value(value);
        let change = web_sys::Event::new("change").unwrap();
        field.dispatch_event(&change).unwrap();
        shown
    };
    assert_eq!(write(panel::WIDTH, "170"), "100");
    assert_eq!(write(panel::HEIGHT, "130"), "50");
    leptos::task::tick().await;
    let id = Id::<ambre_core::id::Element>::from_text("e".to_owned());
    assert_eq!(
        edits.get_untracked(),
        [
            PanelEdit::Place(id.clone(), PlaceField::Width(ambre_core::Px::new(170.0))),
            PanelEdit::Place(id, PlaceField::Height(ambre_core::Px::new(130.0))),
        ]
    );

    root.remove();
}

/// `CHROME-688`: a swatch is pressed, then a value typed in the corners at
/// once. They leave as one write that names the two fields.
#[wasm_bindgen_test]
async fn a_burst_of_look_edits_names_each_changed_field() {
    use ambre_toile::message::LookEdit;
    use ambre_toile::ui::panel::{self, PanelEdit};
    let edits = RwSignal::new(Vec::new());
    let model = styled(ambre_toile::ui::style::Styled::Elements(Vec::new()));
    let root = mount_toile_panel_with(Some(model), CtxScope::default(), panel_deck(), edits);
    leptos::task::tick().await;
    root.query_selector(".toile-swatches .ambre-swatch")
        .unwrap()
        .expect("a fill swatch")
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    let marker = ambre_chrome::commands::Reach::Property(panel::CORNERS).marker();
    let corners = root
        .query_selector(&format!("[data-reach=\"{marker}\"] input"))
        .unwrap()
        .expect("the corners field")
        .dyn_into::<web_sys::HtmlInputElement>()
        .unwrap();
    corners.set_value("3");
    let change = web_sys::Event::new("change").unwrap();
    corners.dispatch_event(&change).unwrap();
    let start = js_sys::Date::now();
    while edits.with_untracked(Vec::is_empty) && js_sys::Date::now() - start < 5_000.0 {
        settle().await;
    }
    assert_eq!(
        edits.get_untracked(),
        [PanelEdit::Look(
            ambre_toile::ui::style::Styled::Elements(Vec::new()),
            vec![
                LookEdit::Fill(Some(panel::FILLS[0].1)),
                LookEdit::Corner(ambre_core::Px::new(3.0)),
            ]
        )]
    );
    root.remove();
}

/// `CHROME-336`: under the shell stylesheet, the place and the size take
/// four columns on one line. Each is a label over a field with no step.
#[wasm_bindgen_test]
async fn the_position_section_lays_out_four_columns() {
    use ambre_toile::ui::panel::Placement;
    let sheet = with_shell_stylesheet();
    let mut model = styled(ambre_toile::ui::style::Styled::Elements(Vec::new()));
    model.placement = Some(Placement {
        id: Id::<ambre_core::id::Element>::from_text("e".to_owned()),
        frame: kurbo::Rect::new(240.0, 120.0, 460.0, 240.0),
        rotation: ambre_core::Radians::ZERO,
        placed_by: ambre_toile::message::PlacedBy::User,
    });
    let root = mount_toile_panel_with(
        Some(model),
        CtxScope::default(),
        panel_deck(),
        RwSignal::new(Vec::new()),
    );
    leptos::task::tick().await;
    // The section starts folded (`CHROME-429`): a press on its head opens it.
    root.query_selector(&format!(
        "{} .ambre-ctx-section-head",
        section(ambre_toile::ui::panel::POSITION)
    ))
    .unwrap()
    .expect("the head of the position section")
    .dyn_into::<web_sys::HtmlElement>()
    .unwrap()
    .click();
    settle().await;
    let columns = root.query_selector_all(".toile-place .toile-mini").unwrap();
    assert_eq!(columns.length(), 4);
    let el = |i| {
        columns
            .item(i)
            .unwrap()
            .dyn_into::<web_sys::Element>()
            .unwrap()
    };
    let top = el(0).get_bounding_client_rect().top();
    let mut left = f64::MIN;
    for i in 0..4 {
        let rect = el(i).get_bounding_client_rect();
        assert!((rect.top() - top).abs() < 0.5, "column {i} on the line");
        assert!(rect.left() > left, "column {i} after the last");
        left = rect.left();
        let label = el(i)
            .query_selector("span")
            .unwrap()
            .unwrap()
            .get_bounding_client_rect();
        let field = el(i)
            .query_selector(".ambre-stepper")
            .unwrap()
            .unwrap()
            .get_bounding_client_rect();
        assert!(
            label.bottom() <= field.top() + 0.5,
            "the label over the field"
        );
    }
    assert_eq!(
        columns
            .item(0)
            .unwrap()
            .dyn_into::<web_sys::Element>()
            .unwrap()
            .query_selector("input")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlInputElement>()
            .unwrap()
            .value(),
        "240"
    );
    let steps = root
        .query_selector_all(".toile-place .ambre-stepper-step, .toile-place .ambre-stepper-unit")
        .unwrap();
    for i in 0..steps.length() {
        let step = steps
            .item(i)
            .unwrap()
            .dyn_into::<web_sys::Element>()
            .unwrap();
        assert_eq!(
            step.get_bounding_client_rect().width(),
            0.0,
            "no step and no unit"
        );
    }
    root.remove();
    sheet.remove();
}

/// The markers of the controls under `selector`, in document order.
fn markers_in(root: &web_sys::Element, selector: &str) -> Vec<String> {
    root.query_selector(selector)
        .unwrap()
        .map(|el| ambre_chrome::reach_markers(&el))
        .unwrap_or_default()
}

/// The index of the first marker that names `reach`, if any.
fn place_of(markers: &[String], reach: ambre_chrome::commands::Reach) -> Option<usize> {
    markers.iter().position(|m| reach.matches_marker(m))
}

/// The panel of a lone rectangle, or of `count` rectangles.
fn mount_rectangle(count: u32) -> web_sys::Element {
    use ambre_toile::ui::panel::{Lone, Placement};
    let rect = ambre_toile::message::ElementKind::Shape(ambre_toile::message::ShapeKind::Rect);
    let mut model = styled(ambre_toile::ui::style::Styled::Elements(Vec::new()));
    model.base = ambre_toile::message::ElementStyle::for_kind(rect);
    model.kinds = (0..count).map(|_| rect).collect();
    // A rectangle draws its automatic label at 10.5 points.
    model.drawn_size = ambre_core::FontSize::new(10.5);
    if count == 1 {
        model.placement = Some(Placement {
            id: Id::<ambre_core::id::Element>::from_text("e".to_owned()),
            frame: kurbo::Rect::new(240.0, 120.0, 460.0, 240.0),
            rotation: ambre_core::Radians::ZERO,
            placed_by: ambre_toile::message::PlacedBy::User,
        });
        model.lone = Some(Lone {
            kind: ambre_toile::message::ElementKind::Shape(ambre_toile::message::ShapeKind::Rect),
            text: String::new(),
        });
    }
    mount_toile_panel_on(
        Some(model),
        CtxScope {
            site: ClickSite::Selection,
            count: Count::<Elements>::new(count),
            locks: LockMix::Unlocked,
            ..Default::default()
        },
    )
}

/// The selector of the section of `key`.
fn section(key: StaticKey<ambre_core::PanelSections>) -> String {
    format!(".ambre-ctx-section[data-section=\"{}\"]", key.as_str())
}

/// The keys of the sections the panel shows, in order.
fn section_keys(root: &web_sys::Element) -> Vec<String> {
    let list = root.query_selector_all(".ambre-ctx-section").unwrap();
    (0..list.length())
        .filter_map(|i| list.item(i)?.dyn_into::<web_sys::Element>().ok())
        .map(|e| e.get_attribute("data-section").unwrap_or_default())
        .collect()
}

/// The labels of the heads of the sections the panel shows, in order.
fn section_heads(root: &web_sys::Element) -> Vec<String> {
    let list = root.query_selector_all(".ambre-ctx-section-head").unwrap();
    (0..list.length())
        .map(|i| {
            list.item(i)
                .unwrap()
                .text_content()
                .unwrap_or_default()
                .trim()
                .to_owned()
        })
        .collect()
}

/// Whether the section of `key` shows folded.
fn is_folded(root: &web_sys::Element, key: StaticKey<ambre_core::PanelSections>) -> bool {
    root.query_selector(&section(key))
        .unwrap()
        .and_then(|e| e.get_attribute("data-folded"))
        .is_some_and(|f| f == "true")
}

/// Whether the control that reaches `id` in `root` is an icon button that
/// shows no label on its face.
fn is_icon(root: &web_sys::Element, id: StaticKey<Commands>) -> bool {
    let marker = ambre_chrome::commands::Reach::Command(id).marker();
    root.query_selector(&format!(".ambre-icon-button[data-reach=\"{marker}\"]"))
        .unwrap()
        .is_some_and(|b| b.query_selector(".ambre-action-label").unwrap().is_none())
}

/// The label a person reads on the face of the text action that reaches `id`
/// in `root`, empty for an icon alone.
fn face_of(root: &web_sys::Element, id: StaticKey<Commands>) -> String {
    let marker = ambre_chrome::commands::Reach::Command(id).marker();
    root.query_selector(&format!(
        ".ambre-action-text[data-reach=\"{marker}\"] .ambre-action-label"
    ))
    .unwrap()
    .and_then(|e| e.text_content())
    .unwrap_or_default()
}

/// `CHROME-428`, `CHROME-250`, `CHROME-429`: a lone shape reads
/// Appearance, Link, Reactions, Text, Arrange and Position, the last two
/// folded on their first showing. `CHROME-438`, `CHROME-426`, `CHROME-427`: the arrange
/// section opens on the four stacking icons, then the lock and delete as
/// icons, then Duplicate as a text action.
#[wasm_bindgen_test]
async fn a_lone_shape_reads_its_sections_and_folds_the_last_two() {
    use ambre_chrome::commands::Reach;
    use ambre_toile::ui::panel;
    let root = mount_rectangle(1);
    leptos::task::tick().await;
    let keys: Vec<&str> = [
        panel::SHAPE,
        panel::LINK,
        panel::REACTIONS,
        panel::TEXT,
        panel::ARRANGE,
        panel::POSITION,
    ]
    .iter()
    .map(|k| k.as_str())
    .collect();
    assert_eq!(section_keys(&root), keys);
    assert_eq!(
        section_heads(&root),
        [
            "Appearance",
            "Link",
            "Reactions",
            "Text",
            "Arrange",
            "Position"
        ]
    );
    assert!(!is_folded(&root, panel::SHAPE) && !is_folded(&root, panel::TEXT));
    assert!(is_folded(&root, panel::ARRANGE), "CHROME-250");
    assert!(is_folded(&root, panel::POSITION), "CHROME-429");

    let arrange = markers_in(&root, &section(panel::ARRANGE));
    let at = |id| place_of(&arrange, Reach::Command(id));
    let order: Vec<Option<usize>> = panel::ORDER.into_iter().map(at).collect();
    assert_eq!(order, [Some(0), Some(1), Some(2), Some(3)], "{arrange:?}");
    let host = root
        .query_selector(&section(panel::ARRANGE))
        .unwrap()
        .unwrap();
    for id in panel::ORDER {
        assert!(is_icon(&host, id), "{id:?} is an icon");
    }
    let bar = host
        .query_selector("[role=\"group\"]")
        .unwrap()
        .expect("one bar");
    assert_eq!(
        ambre_chrome::reach_markers(&bar).len(),
        4,
        "the bar holds the four"
    );
    assert!(
        bar.class_list()
            .contains(ambre_chrome::JOINED_CLASS.as_str()),
        "CHROME-462: the four orders are one joined group"
    );
    assert_eq!(at(menu::LOCK), Some(4));
    assert_eq!(at(menu::DELETE), Some(5));
    assert!(
        is_icon(&host, menu::LOCK) && is_icon(&host, menu::DELETE),
        "CHROME-426"
    );
    assert_eq!(at(menu::UNLOCK), None, "an unlocked shape locks");
    assert_eq!(at(menu::DUPLICATE), Some(6));
    assert_eq!(face_of(&host, menu::DUPLICATE), "Duplicate", "CHROME-427");
    assert_eq!(at(menu::GROUP), None, "one shape forms no group");
    root.remove();
}

/// `CHROME-430` to `CHROME-433`, `CHROME-435`: two shapes read the count
/// over their kinds. They add the Align section after Text, and drop the
/// position and the row that opens the text. Arrange ends on Duplicate,
/// then Group.
#[wasm_bindgen_test]
async fn two_shapes_align_and_drop_the_position_and_the_text_row() {
    use ambre_chrome::commands::Reach;
    use ambre_toile::ui::panel;
    let root = mount_rectangle(2);
    leptos::task::tick().await;
    let text = |sel: &str| {
        root.query_selector(sel)
            .unwrap()
            .and_then(|e| e.text_content())
            .unwrap_or_default()
    };
    assert_eq!(text(".ambre-ctx-title"), "2 elements");
    assert_eq!(text(".ambre-ctx-subtitle"), "Rectangle, Rectangle");
    let keys: Vec<&str> = [
        panel::SHAPE,
        panel::REACTIONS,
        panel::TEXT,
        panel::ALIGN,
        panel::COMBINED,
        panel::ARRANGE,
    ]
    .iter()
    .map(|k| k.as_str())
    .collect();
    assert_eq!(section_keys(&root), keys, "no link and no position");
    assert!(!is_folded(&root, panel::ALIGN));

    let txt = markers_in(&root, &section(panel::TEXT));
    assert_eq!(
        place_of(&txt, Reach::Command(menu::EDIT_TEXT)),
        None,
        "CHROME-433"
    );

    let host = root
        .query_selector(&section(panel::ALIGN))
        .unwrap()
        .unwrap();
    let labels = host.query_selector_all(".ambre-kit-label").unwrap();
    let labels: Vec<String> = (0..labels.length())
        .map(|i| labels.item(i).unwrap().text_content().unwrap_or_default())
        .collect();
    assert_eq!(labels, ["Horizontal", "Vertical", "Distribute"]);
    let bars = host.query_selector_all("[role=\"group\"]").unwrap();
    assert_eq!(bars.length(), 3, "three bars");
    for (i, ids) in panel::ALIGNED.iter().enumerate() {
        let bar = bars
            .item(u32::try_from(i).unwrap())
            .unwrap()
            .dyn_into::<web_sys::Element>()
            .unwrap();
        let shown = ambre_chrome::reach_markers(&bar);
        assert_eq!(shown.len(), ids.len(), "{shown:?}");
        assert!(
            bar.class_list()
                .contains(ambre_chrome::JOINED_CLASS.as_str()),
            "CHROME-462: each bar of the alignments is one joined group"
        );
        for (marker, id) in shown.iter().zip(ids.iter()) {
            assert!(
                Reach::Command(*id).matches_marker(marker),
                "{marker} is {id:?}"
            );
            assert!(is_icon(&bar, *id), "{id:?} is an icon");
        }
    }

    let arrange = markers_in(&root, &section(panel::ARRANGE));
    let dup = place_of(&arrange, Reach::Command(menu::DUPLICATE)).expect("duplicate");
    let group = place_of(&arrange, Reach::Command(menu::GROUP)).expect("group");
    assert_eq!(group, dup + 1, "{arrange:?}");
    let host = root
        .query_selector(&section(panel::ARRANGE))
        .unwrap()
        .unwrap();
    assert_eq!(face_of(&host, menu::GROUP), "Group", "CHROME-427");
    root.remove();
}

/// Whether the list that reaches `marker` in `root` names its choices in
/// text. Its button and its rows draw no preview, beside the arrow.
fn is_text_list(root: &web_sys::Element, marker: &str) -> bool {
    let Some(host) = root
        .query_selector(&format!("[data-reach=\"{marker}\"]"))
        .unwrap()
    else {
        return false;
    };
    let list = if host.class_list().contains("ambre-select") {
        host
    } else {
        host.query_selector(".ambre-select")
            .unwrap()
            .expect("a list")
    };
    let glyphs = list
        .query_selector_all(".ambre-select-trigger svg")
        .unwrap()
        .length();
    let rows = list
        .query_selector_all(".ambre-select-option svg")
        .unwrap()
        .length();
    let face = list
        .query_selector(".ambre-select-value")
        .unwrap()
        .and_then(|v| v.text_content())
        .unwrap_or_default();
    glyphs == 1 && rows == 0 && !face.trim().is_empty()
}

/// `CHROME-444`: the font of a shape names a concept with no established
/// icon. It is a list in text.
#[wasm_bindgen_test]
async fn the_named_choices_of_the_board_are_lists_in_text() {
    use ambre_chrome::commands::Reach;
    use ambre_toile::ui::panel;
    let shape = mount_rectangle(1);
    leptos::task::tick().await;
    assert!(is_text_list(&shape, &Reach::Property(panel::FONT).marker()));
    shape.remove();
}

/// `TOILE-UI-453`: under the shell stylesheet, the font field of the panel
/// shows the family, then the size. The family ends before the size starts,
/// so the default face and `Auto` never draw over each other.
#[wasm_bindgen_test]
async fn the_font_field_shows_the_family_before_the_size() {
    let sheet = with_shell_stylesheet();
    // The paddings and the gaps of the panel are theme tokens.
    let tokens = document().create_element("style").unwrap();
    tokens.set_text_content(Some(include_str!("../../ambre-canvas/src/theme.css")));
    document().head().unwrap().append_child(&tokens).unwrap();
    let shape = mount_rectangle(1);
    // The shell docks the panel at its default width; the container alone
    // would let it span the page.
    shape
        .query_selector(".ambre-ctx-panel")
        .unwrap()
        .expect("the panel")
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .style()
        .set_property("width", "var(--ctx-panel-w)")
        .unwrap();
    settle().await;
    let rect = |selector: &str| {
        shape
            .query_selector(selector)
            .unwrap()
            .expect("the font field shows the control")
            .get_bounding_client_rect()
    };
    let family = rect(".ambre-font-field .ambre-font .ambre-select-trigger");
    let size = rect(".ambre-font-field .ambre-font-size .ambre-select-trigger");
    let field = rect(".ambre-font-field");
    assert!(
        family.width() > 0.0 && size.width() > 0.0,
        "the field shows both values"
    );
    assert!(
        family.right() <= size.left() + 0.5,
        "the family ends at {}, the size starts at {}",
        family.right(),
        size.left()
    );
    assert!(
        family.left() >= field.left() - 0.5 && size.right() <= field.right() + 0.5,
        "both values sit inside the field"
    );
    shape.remove();
    tokens.remove();
    sheet.remove();
}

/// `TOILE-UI-397`: the closed font field names the face of a fresh rectangle
/// by its name, and the size it draws in points. The mockup reads it as
/// `Noto Sans 13`. The default mark and `Auto` stay in the open lists.
#[wasm_bindgen_test]
async fn the_font_field_reads_the_face_and_the_size_it_draws() {
    let shape = mount_rectangle(1);
    settle().await;
    let text = |selector: &str| {
        shape
            .query_selector(selector)
            .unwrap()
            .expect("the font field shows the control")
            .text_content()
            .unwrap_or_default()
    };
    assert_eq!(
        text(".ambre-font-field .ambre-font .ambre-select-value"),
        "Noto Sans"
    );
    assert_eq!(
        text(".ambre-font-field .ambre-font-size .ambre-select-value"),
        "10.5"
    );
    let options = |selector: &str| {
        let found = shape.query_selector_all(selector).unwrap();
        (0..found.length())
            .filter_map(|i| found.item(i)?.text_content())
            .collect::<Vec<_>>()
    };
    assert!(
        options(".ambre-font [role=\"option\"]").contains(&"Noto Sans (default)".to_owned()),
        "the list marks the default"
    );
    assert!(
        options(".ambre-font-size [role=\"option\"]").contains(&"Auto".to_owned()),
        "the list keeps Auto"
    );
    shape.remove();
}

/// `CHROME-446`: the frame rows the context menu adds differ by a direction
/// alone, so each shows as a text action that leads with its icon.
#[wasm_bindgen_test]
async fn the_frame_rows_show_as_text_actions_that_lead_with_their_icon() {
    let rect = ambre_toile::message::ElementKind::Shape(ambre_toile::message::ShapeKind::Rect);
    let mut model = styled(ambre_toile::ui::style::Styled::Elements(Vec::new()));
    model.kinds = vec![rect, rect];
    let root = mount_toile_panel_on(
        Some(model),
        CtxScope {
            site: ClickSite::Selection,
            count: Count::<Elements>::new(2),
            locks: LockMix::Unlocked,
            framed: ambre_toile::ui::menu::FrameHeld::Framed,
            containing_frame: Some(Id::<ambre_core::id::Element>::from_text("f1".to_owned())),
            ..Default::default()
        },
    );
    leptos::task::tick().await;
    for id in [menu::ADD_TO_FRAME, menu::REMOVE_FROM_FRAME] {
        let marker = ambre_chrome::commands::Reach::Command(id).marker();
        let button = root
            .query_selector(&format!(".ambre-action-text[data-reach=\"{marker}\"]"))
            .unwrap()
            .expect("a frame row is a text action");
        let first = button.first_element_child().expect("a face");
        assert_eq!(
            first.tag_name().to_lowercase(),
            "svg",
            "{id:?} leads with its icon"
        );
        assert!(!face_of(&root, id).is_empty(), "{id:?} names itself");
    }
    root.remove();
}

/// `CHROME-450`: each command the panel shares with the context bar and the
/// context menu draws one glyph in the three.
#[wasm_bindgen_test]
async fn a_board_command_shows_one_icon_in_the_panel_the_bar_and_the_menu() {
    use ambre_toile::chrome::context_entries_for;
    let scope = CtxScope {
        site: ClickSite::Selection,
        count: Count::<Elements>::new(1),
        locks: LockMix::Unlocked,
        ..Default::default()
    };
    let root = mount_rectangle(1);
    let bar = RwSignal::new(Some(FloatBar {
        at: css_point(40.0, 20.0),
        count: Count::<Elements>::new(1),
        groups: GroupHeld::Group,
        locks: LockMix::Unlocked,
        fill: None,
        mixed: Default::default(),
        lead: None,
    }));
    let model = RwSignal::new(Some(styled_lone()));
    let toolbar = mount_in_container(move || {
        view! {
            <SelectionToolbar bar=bar model=model on_command=Callback::new(|_| {}) edits=RwSignal::new(Vec::new()) cover=RwSignal::new(ambre_client_core::cover::Cover::default()) />
        }
    });
    leptos::task::tick().await;
    let glyph = |host: &web_sys::Element, marker: &str| {
        host.query_selector(&format!("[data-reach=\"{marker}\"] svg"))
            .unwrap()
            .map(|svg| svg.inner_html())
    };
    let mut shared = 0;
    for entry in context_entries_for(&scope, ambre_chrome::Writing::Allowed) {
        let ambre_chrome::MenuEntry::Item(item) = entry else {
            continue;
        };
        let marker = ambre_chrome::commands::Reach::Command(item.command()).marker();
        let Some(in_panel) = glyph(&root, &marker) else {
            continue;
        };
        let menu = item
            .icon()
            .expect("a menu row the panel shares draws an icon");
        // The panel draws the glyph inside its own groups, so the paths of
        // the glyph are compared, not the markup around them.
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
        if let Some(in_bar) = glyph(&toolbar, &marker) {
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
        shared >= 5,
        "duplicate, delete, the orders and the lock: {shared}"
    );
    root.remove();
    toolbar.remove();
}

/// `CHROME-335`, `CHROME-337`, `CHROME-339`, `CHROME-340`, `CHROME-342` to
/// `CHROME-344`: the sections of a rectangle follow the mockup, and keep the
/// differences their rows name.
#[wasm_bindgen_test]
async fn the_shape_sections_follow_the_mockup() {
    use ambre_chrome::commands::Reach;
    use ambre_toile::ui::panel;
    let root = mount_rectangle(1);
    leptos::task::tick().await;
    assert_eq!(
        root.query_selector(".ambre-ctx-title")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap(),
        "Rectangle"
    );
    let labels = |key| {
        let host = root
            .query_selector(&section(key))
            .unwrap()
            .expect("the section");
        let list = host.query_selector_all(".ambre-kit-label").unwrap();
        (0..list.length())
            .map(|i| list.item(i).unwrap().text_content().unwrap_or_default())
            .collect::<Vec<_>>()
    };
    // The appearance: four swatches of the fill and no picker, then the
    // width and the colour of the stroke, then the corners.
    assert_eq!(
        labels(panel::SHAPE),
        ["Fill", "Stroke", "Corners", "Opacity"]
    );
    let fill = Reach::Property(panel::FILL).marker();
    let fill = root
        .query_selector(&format!("[data-reach=\"{fill}\"]"))
        .unwrap()
        .expect("the fill");
    assert_eq!(
        fill.query_selector_all(".ambre-swatch").unwrap().length(),
        4
    );
    assert_eq!(
        fill.query_selector_all("button").unwrap().length(),
        4,
        "no picker"
    );
    let shape = markers_in(&root, &section(panel::SHAPE));
    let width = place_of(&shape, Reach::Property(panel::STROKE_WIDTH)).expect("the width");
    let stroke = place_of(&shape, Reach::Property(panel::STROKE)).expect("the stroke colour");
    let corners = place_of(&shape, Reach::Property(panel::CORNERS)).expect("the corners");
    assert!(width < stroke && stroke < corners, "{shape:?}");
    assert!(place_of(&shape, Reach::Property(panel::OPACITY)).is_some());
    // The text: the family and the size, the colour and the style. Then the
    // place of the paragraphs, their lists and the row that opens the text.
    let text = markers_in(&root, &section(panel::TEXT));
    for id in [
        panel::FONT,
        panel::SIZE,
        panel::TEXT_COLOUR,
        panel::BOLD,
        panel::ITALIC,
        panel::UNDERLINE,
        panel::STRIKETHROUGH,
    ] {
        assert!(place_of(&text, Reach::Property(id)).is_some(), "{id:?}");
    }
    assert!(
        text.last()
            .is_some_and(|m| Reach::Command(menu::EDIT_TEXT).matches_marker(m)),
        "{text:?}"
    );
    let rows = ["Font", "Colour", "Style", "Alignment", "Vertical", "Lists"];
    assert_eq!(labels(panel::TEXT), rows);
    // `CHROME-499`: the row that opens the text reads `Edit the text`.
    let edit = Reach::Command(menu::EDIT_TEXT).marker();
    assert_eq!(
        root.query_selector(&format!(
            "{} [data-reach=\"{edit}\"] .ambre-action-label",
            section(panel::TEXT)
        ))
        .unwrap()
        .expect("the row that opens the text")
        .text_content()
        .unwrap_or_default()
        .trim(),
        "Edit the text"
    );
    // `CHROME-500`: the opacity is a number field in percent.
    let opacity = Reach::Property(panel::OPACITY).marker();
    let opacity = root
        .query_selector(&format!("[data-reach=\"{opacity}\"]"))
        .unwrap()
        .expect("the opacity");
    assert!(
        opacity
            .query_selector("input[type=\"text\"]")
            .unwrap()
            .is_some()
    );
    assert_eq!(
        opacity
            .query_selector(".ambre-stepper-unit")
            .unwrap()
            .and_then(|u| u.text_content())
            .as_deref(),
        Some("%")
    );
    // `CHROME-337`: the arrangement reaches Duplicate, Delete, Bring to
    // front, Send to back and Lock. A lone shape shows no Group.
    let arrange = markers_in(&root, &section(panel::ARRANGE));
    for id in [
        menu::DUPLICATE,
        menu::DELETE,
        menu::BRING_FRONT,
        menu::SEND_BACK,
        menu::LOCK,
    ] {
        assert!(place_of(&arrange, Reach::Command(id)).is_some(), "{id:?}");
    }
    assert_eq!(place_of(&arrange, Reach::Command(menu::GROUP)), None);
    root.remove();

    // `CHROME-344`: two elements or more reach Group.
    let pair = mount_rectangle(2);
    leptos::task::tick().await;
    let arrange = markers_in(&pair, &section(panel::ARRANGE));
    assert!(
        place_of(&arrange, Reach::Command(menu::GROUP)).is_some(),
        "{arrange:?}"
    );
    pair.remove();
}

/// `CHROME-332`: with nothing selected the panel reads the board of the
/// mockup: its head, the slides, the board section, then the frames. The section holds
/// two rows: the snap of the mockup's third row is a setting of the user
/// (`TOILE-UI-429`).
#[wasm_bindgen_test]
async fn the_board_panel_reads_the_board_of_the_mockup() {
    let root = mount_toile_panel_on(None, CtxScope::default());
    leptos::task::tick().await;
    let text = |sel: &str| {
        root.query_selector(sel)
            .unwrap()
            .and_then(|e| e.text_content())
            .unwrap_or_default()
    };
    assert_eq!(text(".ambre-ctx-title"), "Board");
    assert_eq!(text(".ambre-ctx-subtitle"), "nothing selected");
    let sections = root.query_selector_all(".ambre-ctx-section").unwrap();
    let keys: Vec<String> = (0..sections.length())
        .map(|i| {
            sections
                .item(i)
                .unwrap()
                .dyn_into::<web_sys::Element>()
                .unwrap()
                .get_attribute("data-section")
                .unwrap_or_default()
        })
        .collect();
    assert_eq!(keys, ["toile.slides", "toile.board", "toile.frames"]);
    // `CHROME-346`: the header repeats the label of the board section.
    assert_eq!(
        ambre_chrome::repeated_title(&root).as_deref(),
        Some("Board")
    );
    let labels = root
        .query_selector(".ambre-ctx-section[data-section=\"toile.board\"]")
        .unwrap()
        .unwrap()
        .query_selector_all(".ambre-kit-label")
        .unwrap();
    let labels: Vec<String> = (0..labels.length())
        .map(|i| labels.item(i).unwrap().text_content().unwrap_or_default())
        .collect();
    assert_eq!(labels, ["Background", "Grid"]);
    assert!(text(".ambre-ctx-section[data-section=\"toile.board\"]").contains("Dots \u{b7} 20 px"));
    root.remove();
}

/// With nothing selected the panel shows the board. With a selection it shows
/// the sections that apply to it, in the one frame.
#[wasm_bindgen_test]
async fn the_board_panel_shows_the_board_then_what_applies_to_the_selection() {
    use ambre_toile::ui::panel::{self, PanelKind};
    use ambre_toile::ui::style::Styled;
    let board = mount_toile_panel(None);
    leptos::task::tick().await;
    assert_eq!(
        board
            .query_selector(".ambre-ctx-title")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap(),
        "Board"
    );
    // The subtitle reads the view state: nothing selected (`CHROME-241`).
    let subtitle = |root: &web_sys::Element| {
        root.query_selector(".ambre-ctx-subtitle")
            .unwrap()
            .and_then(|el| el.text_content())
            .unwrap_or_default()
    };
    assert_eq!(subtitle(&board), "nothing selected");
    assert_eq!(ambre_chrome::native_controls(&board), Vec::<String>::new());
    let markers = ambre_chrome::reach_markers(&board);
    assert!(
        markers
            .first()
            .is_some_and(|m| ambre_chrome::commands::Reach::Property(
                ambre_toile::ui::panel::BACKGROUND
            )
            .matches_marker(m)),
        "{markers:?}"
    );
    // Find has no control in the board section: the palette and its chord
    // reach it, and no icon row mixes it with the board's commands.
    let find = ambre_chrome::commands::Reach::Command(ambre_toile::ui::find::FIND);
    assert!(
        !markers.iter().any(|m| find.matches_marker(m)),
        "{markers:?}"
    );
    board.remove();

    let shape = mount_toile_panel(Some(styled(Styled::Elements(Vec::new()))));
    leptos::task::tick().await;
    assert_eq!(subtitle(&shape), "3 elements");
    assert_eq!(ambre_chrome::repeated_title(&shape), None);
    shape.remove();

    for (kind, model) in [
        (PanelKind::Shape, styled_lone()),
        (PanelKind::Several, styled(Styled::Elements(Vec::new()))),
        (PanelKind::Connector, styled(Styled::Arrows(Vec::new()))),
    ] {
        let root = mount_toile_panel(Some(model));
        leptos::task::tick().await;
        let shown: Vec<String> = (0..root
            .query_selector_all(".ambre-ctx-section")
            .unwrap()
            .length())
            .map(|i| {
                root.query_selector_all(".ambre-ctx-section")
                    .unwrap()
                    .item(i)
                    .unwrap()
                    .dyn_into::<web_sys::Element>()
                    .unwrap()
                    .get_attribute("data-section")
                    .unwrap()
            })
            .collect();
        assert_eq!(
            ambre_chrome::unreached_controls(&root),
            Vec::<String>::new(),
            "every control names its reach"
        );
        let expected: Vec<&str> = kind.sections().iter().map(|k| k.as_str()).collect();
        assert_eq!(shown, expected, "{kind:?}");
        // Every control of the panel names a declared command or property.
        for marker in ambre_chrome::reach_markers(&root) {
            let declared = ambre_toile::ui::commands::COMMANDS
                .iter()
                .any(|c| ambre_chrome::commands::Reach::Command(c.id).matches_marker(&marker))
                || panel::PROPERTIES
                    .iter()
                    .any(|p| ambre_chrome::commands::Reach::Property(p.id).matches_marker(&marker));
            assert!(declared, "{kind:?}: {marker} is declared");
        }
        root.remove();
    }
}

/// Each entry of the board's context bar is a control the panel shows for the
/// same kind. The bar shows its declared list alone.
#[wasm_bindgen_test]
async fn each_entry_of_the_board_bar_is_a_control_of_the_panel() {
    use ambre_commands::Reach;
    use ambre_toile::ui::panel::{self, PanelKind};
    use ambre_toile::ui::style::Styled;
    // A note takes a vote, so the bar shows each entry it declares.
    let mut lone = styled_lone();
    lone.marks.votable = ambre_toile::ui::marks::Votable::Yes;
    for (kind, model) in [
        (PanelKind::Shape, lone),
        (PanelKind::Several, styled(Styled::Elements(Vec::new()))),
    ] {
        let root = mount_toile_panel(Some(model.clone()));
        leptos::task::tick().await;
        let panel = ambre_chrome::reach_markers(&root);
        for entry in kind.bar() {
            // The panel shows the emoji and the combinations that the bar
            // folds in one button each.
            let entry = match entry {
                Reach::Property(id) if *id == panel::COMBINE => {
                    &Reach::Command(ambre_toile::ui::combine::UNITE)
                }
                Reach::Property(id) if *id == panel::REACT => &Reach::Command(menu::REACT_HEART),
                other => other,
            };
            assert!(
                panel.iter().any(|m| entry.matches_marker(m)),
                "{kind:?}: {entry:?} is in the panel: {panel:?}"
            );
        }
        root.remove();
        each_bar_entry_shows_alone(kind, model);
    }
}

/// The floating bar over `model` shows the entries `kind` declares alone, in
/// order, and its separator after the entries that style
/// (`CHROME-338`, `CHROME-451`).
fn each_bar_entry_shows_alone(kind: ambre_toile::ui::panel::PanelKind, model: StyleModel) {
    let bar = RwSignal::new(Some(FloatBar {
        at: css_point(40.0, 20.0),
        count: Count::<Elements>::new(2),
        groups: GroupHeld::Group,
        locks: LockMix::Both,
        fill: None,
        mixed: Default::default(),
        lead: None,
    }));
    let model = RwSignal::new(Some(model));
    let toolbar = mount_in_container(move || {
        view! {
            <SelectionToolbar bar=bar model=model on_command=Callback::new(|_| {}) edits=RwSignal::new(Vec::new()) cover=RwSignal::new(ambre_client_core::cover::Cover::default()) />
        }
    });
    let shown = ambre_chrome::reach_markers(&toolbar);
    assert_eq!(shown.len(), kind.bar().len(), "{kind:?}: {shown:?}");
    for (marker, entry) in shown.iter().zip(kind.bar()) {
        assert!(entry.matches_marker(marker), "{marker} is {entry:?}");
    }
    // `CHROME-338`: the separator falls between the text and duplicate.
    let bar = toolbar
        .query_selector(".ambre-selbar")
        .unwrap()
        .expect("the bar");
    let children = bar.children();
    let sep = (0..children.length())
        .find(|&i| {
            children
                .item(i)
                .is_some_and(|c| c.class_list().contains("ambre-selbar-sep"))
        })
        .expect("a separator");
    let before = (0..sep)
        .filter_map(|i| children.item(i))
        .map(|c| ambre_chrome::reach_markers(&c).len() + usize::from(c.has_attribute("data-reach")))
        .sum::<usize>();
    assert_eq!(before, kind.bar_style(), "{kind:?}: {shown:?}");
    toolbar.remove();
}

/// `CHROME-186`: the Fill and Stroke triggers of the board bar take
/// their names from the property registry, as the context panel does.
#[wasm_bindgen_test]
async fn the_colour_triggers_of_the_board_bar_take_their_names_from_the_registry() {
    use ambre_toile::ui::panel::{FILL, STROKE, property};
    use ambre_toile::ui::style::Styled;
    let bar = RwSignal::new(Some(FloatBar {
        at: css_point(40.0, 20.0),
        count: Count::<Elements>::new(1),
        groups: GroupHeld::NoGroup,
        locks: LockMix::Unlocked,
        fill: None,
        mixed: Default::default(),
        lead: None,
    }));
    let model = RwSignal::new(Some(styled(Styled::Elements(Vec::new()))));
    let toolbar = mount_in_container(move || {
        view! {
            <SelectionToolbar bar=bar model=model on_command=Callback::new(|_| {}) edits=RwSignal::new(Vec::new()) cover=RwSignal::new(ambre_client_core::cover::Cover::default()) />
        }
    });
    leptos::task::tick().await;
    for id in [FILL, STROKE] {
        let marker = ambre_commands::Reach::Property(id).marker();
        let trigger = toolbar
            .query_selector(&format!("[data-reach=\"{marker}\"] button"))
            .unwrap()
            .expect("the bar shows the trigger");
        let want = property(id)
            .title
            .pick(&ambre_commands::Locale::En)
            .into_string();
        assert_eq!(
            trigger.get_attribute("aria-label"),
            Some(want.clone()),
            "{id:?}"
        );
        let tip = trigger
            .query_selector(".ambre-tip-name")
            .unwrap()
            .and_then(|t| t.text_content());
        assert_eq!(tip.as_deref().map(str::trim), Some(want.as_str()), "{id:?}");
    }
    toolbar.remove();
}

/// Each entry of the board's context menu besides the clipboard is a control
/// the panel shows for the same selection (`CHROME-209`).
#[wasm_bindgen_test]
async fn each_entry_of_the_board_menu_is_a_control_of_the_panel() {
    use ambre_toile::ui::menu::{FrameHeld, context_menu_ids};
    use ambre_toile::ui::style::Styled;
    let frame = Some(Id::<ambre_core::id::Element>::from_text("f1".to_owned()));
    let mut scopes = vec![CtxScope::default()];
    for locks in [LockMix::Unlocked, LockMix::Locked, LockMix::Both] {
        for count in [1, 2] {
            scopes.push(CtxScope {
                site: ClickSite::Selection,
                count: Count::<Elements>::new(count),
                groups: GroupHeld::Group,
                locks,
                framed: FrameHeld::Framed,
                containing_frame: frame.clone(),
                frame: frame.clone(),
                ..Default::default()
            });
        }
    }
    for scope in scopes {
        let model = (scope.site == ClickSite::Selection).then(|| StyleModel {
            locks: scope.locks,
            ..if scope.count == Count::<Elements>::new(1) {
                styled_lone()
            } else {
                styled(Styled::Elements(Vec::new()))
            }
        });
        let root = mount_toile_panel_on(model, scope.clone());
        leptos::task::tick().await;
        let panel = ambre_chrome::reach_markers(&root);
        for id in context_menu_ids(&scope).into_iter().flatten() {
            if ambre_commands::shared::BROWSER_SERVICED.contains(&id) {
                continue;
            }
            let reach = ambre_chrome::commands::Reach::Command(id);
            assert!(
                panel.iter().any(|m| reach.matches_marker(m)),
                "{id:?} of {scope:?} is in the panel"
            );
        }
        root.remove();
    }
}

/// `CHROME-304`: the chord of Import... opens the one picker of the board, as
/// the entry does. A hook on the click of an input reads what the board
/// opens, so no file dialog of the browser shows.
#[wasm_bindgen_test]
fn the_chord_of_import_opens_the_one_picker_of_the_board() {
    use ambre_chrome::{CommandHandler, KeyRoute, KeyTarget};
    let hook = "window.__ambrePicked = []; \
        window.__ambreClick = HTMLInputElement.prototype.click; \
        HTMLInputElement.prototype.click = function () { \
          window.__ambrePicked.push(this.type + ' ' + this.accept); };";
    js_sys::eval(hook).expect("the hook");
    let handler = ambre_toile::chrome::ToileHandler {
        find: ambre_toile::chrome::BoardFind::new(),
        tool: RwSignal::new(ambre_toile::ui::Tool::Select),
        menu_cmd: RwSignal::new(None),
        dropped: RwSignal::new(None),
        toasts: Toasts::new(),
        dialogs: ambre_toile::chrome::ToileDialogs::new(),
        scope: RwSignal::new(Default::default()),
        live_start: RwSignal::new(ambre_toile::message::Broadcast::Broadcasting),
    };
    let route = handler.on_key(ambre_toile::ui::menu_bar::IMPORT_FILE, KeyTarget::Canvas);
    let picked = js_sys::eval(
        "const p = window.__ambrePicked; \
        HTMLInputElement.prototype.click = window.__ambreClick; p.join('|')",
    )
    .expect("the record")
    .as_string()
    .unwrap_or_default();
    assert!(
        matches!(route, KeyRoute::Run(_)),
        "the chord is the board's"
    );
    assert_eq!(
        picked,
        format!("file {}", ambre_toile::ui::interop::IMPORT_ACCEPT)
    );
}

// -- The Slides section and the notes of a frame (`toile-presentation`) -------

/// `TOILE-UI-342`, `TOILE-UI-490`: with nothing selected, the Slides
/// section lists what the show plays, in its order, and says every frame is
/// in it. `Alt+Down` on a row steps that slide. A drag of a row onto
/// another moves it there. Each leaves as one intent, which the view turns
/// into one order.
#[wasm_bindgen_test]
async fn the_slides_section_lists_the_show_and_moves_a_slide() {
    let deck = panel_deck();
    let frames = vec![
        deck_frame("a", "Kick-off"),
        deck_frame("b", "Discovery"),
        deck_frame("c", ""),
    ];
    deck.view.set(DeckView {
        slides: Vec::new(),
        off_deck: frames.clone(),
        show: frames,
    });
    let root = mount_toile_panel_with(None, CtxScope::default(), deck, RwSignal::new(Vec::new()));
    leptos::task::tick().await;
    let rows = root.query_selector_all(".toile-slide-row").unwrap();
    assert_eq!(rows.length(), 3, "one row per slide of the show");
    let head = root
        .query_selector("[data-section=\"toile.slides\"] .ambre-ctx-section-head")
        .unwrap()
        .and_then(|h| h.text_content())
        .unwrap_or_default();
    assert_eq!(head, "Slides \u{b7} 3", "the head counts the slides");
    let row = |i| {
        rows.item(i)
            .unwrap()
            .dyn_into::<web_sys::Element>()
            .unwrap()
    };
    let name = |i: u32| {
        row(i)
            .query_selector(".toile-slide-name")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlInputElement>()
            .unwrap()
    };
    assert_eq!(name(0).value(), "Kick-off");
    assert_eq!(
        name(2).placeholder(),
        "Frame 3",
        "an unnamed frame reads by its rank"
    );
    assert!(
        root.query_selector(".toile-slides-all").unwrap().is_some(),
        "with no order written, every frame is in the show"
    );

    let init = web_sys::KeyboardEventInit::new();
    init.set_key("ArrowDown");
    init.set_alt_key(true);
    init.set_bubbles(true);
    let down = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    row(0).dispatch_event(&down).unwrap();
    assert_eq!(
        deck.intent.get_untracked(),
        Some(DeckIntent::Shift(Pos::<Slide>::ZERO, DeckMove::Down)),
        "Alt+Down steps the slide later"
    );

    deck.intent.set(None);
    let drag = |kind: &str, at: u32| {
        let ev = web_sys::DragEvent::new(kind).unwrap();
        row(at).dispatch_event(&ev).unwrap();
    };
    drag("dragstart", 0);
    drag("drop", 2);
    assert_eq!(
        deck.intent.get_untracked(),
        Some(DeckIntent::MoveTo(Pos::<Slide>::ZERO, Pos::<Slide>::new(2))),
        "a drag moves the slide to the row it lands on"
    );
    root.remove();
}

/// `TOILE-UI-552`: the button of the Slides section adds a slide like the
/// current one, and its arrow offers the three other shapes. A choice closes
/// the list.
#[wasm_bindgen_test]
async fn the_slides_section_adds_a_slide_of_each_shape() {
    use ambre_toile::message::SlideFormat;
    let deck = panel_deck();
    let root = mount_toile_panel_with(None, CtxScope::default(), deck, RwSignal::new(Vec::new()));
    leptos::task::tick().await;
    let press = |selector: &str, at: u32| {
        let button = root.query_selector_all(selector).unwrap().item(at).unwrap();
        button.dyn_into::<web_sys::HtmlElement>().unwrap().click();
    };
    press(".toile-new-slide-add", 0);
    let added = |format| Some(DeckIntent::NewSlide(format));
    assert_eq!(deck.intent.get_untracked(), added(SlideFormat::Current));
    for (at, format) in [
        (1, SlideFormat::Wide),
        (2, SlideFormat::Standard),
        (3, SlideFormat::A4),
    ] {
        press(".toile-new-slide-arrow", 0);
        leptos::task::tick().await;
        press(".toile-new-slide-list [role=menuitem]", at);
        leptos::task::tick().await;
        assert_eq!(deck.intent.get_untracked(), added(format));
        let list = root.query_selector(".toile-new-slide-list").unwrap();
        assert!(list.is_none(), "the choice closes the list");
    }
    root.remove();
}

/// `TOILE-UI-342`: a row of the Slides section stays blank until the
/// picture of its frame lands, then shows it, and a new picture replaces it.
#[wasm_bindgen_test]
async fn a_slide_row_shows_the_picture_of_its_frame() {
    use ambre_toile::message::SlidePictureSize;
    use ambre_toile::ui::deck::SlidePng;
    let deck = panel_deck();
    let frames = vec![deck_frame("a", "Kick-off"), deck_frame("b", "Discovery")];
    deck.view.set(DeckView {
        slides: Vec::new(),
        off_deck: frames.clone(),
        show: frames,
    });
    let root = mount_toile_panel_with(None, CtxScope::default(), deck, RwSignal::new(Vec::new()));
    leptos::task::tick().await;
    let src = |root: &web_sys::Element| {
        root.query_selector_all(".toile-slide-thumb img")
            .unwrap()
            .item(0)
            .and_then(|img| img.dyn_into::<web_sys::HtmlImageElement>().ok())
            .map(|img| img.src())
    };
    assert_eq!(src(&root), None, "blank until a picture lands");
    let a = Id::<Frame>::from_text("a".to_owned());
    let png = |b: u8| SlidePng::new(ambre_core::Payload::new(vec![b]));
    deck.pictures.update(|held| {
        held.insert(
            &a,
            (
                SlidePictureSize::Thumb,
                ambre_toile::message::PageTheme::Dark,
            ),
            png(1),
        )
    });
    leptos::task::tick().await;
    let first = src(&root).expect("the row shows its picture");
    assert!(first.starts_with("blob:"), "{first}");
    assert_eq!(
        root.query_selector_all(".toile-slide-thumb img")
            .unwrap()
            .length(),
        1,
        "the other row stays blank"
    );
    deck.pictures.update(|held| {
        held.insert(
            &a,
            (
                SlidePictureSize::Thumb,
                ambre_toile::message::PageTheme::Dark,
            ),
            png(2),
        )
    });
    leptos::task::tick().await;
    let second = src(&root).expect("the row shows the new picture");
    assert_ne!(first, second, "a new picture takes a new address");
    root.remove();
}

/// `TOILE-UI-491`: a lone selected frame shows its speaker notes first. An
/// edit leaves as the one splice that explains it, measured against the text
/// the area held.
#[wasm_bindgen_test]
async fn the_notes_of_a_selected_frame_show_and_splice() {
    let mut model = styled(ambre_toile::ui::style::Styled::Elements(Vec::new()));
    model.lone = Some(ambre_toile::ui::panel::Lone {
        kind: ambre_toile::message::ElementKind::Frame,
        text: String::new(),
    });
    let deck = panel_deck();
    let frame = Id::<Frame>::from_text("f".to_owned());
    deck.notes.set(Some(ambre_toile::ui::deck::FrameNotes {
        frame: frame.clone(),
        text: "Say why".to_owned(),
    }));
    let root = mount_toile_panel_with(
        Some(model),
        CtxScope::default(),
        deck,
        RwSignal::new(Vec::new()),
    );
    leptos::task::tick().await;
    let area: web_sys::HtmlTextAreaElement = root
        .query_selector(".toile-notes")
        .unwrap()
        .expect("a lone frame shows its notes")
        .dyn_into()
        .unwrap();
    assert_eq!(area.value(), "Say why");
    area.set_value("Say why twice");
    area.dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
    assert_eq!(
        deck.intent.get_untracked(),
        Some(DeckIntent::EditNotes {
            frame,
            base: "Say why".to_owned(),
            delta: TextDelta {
                at: Pos::<Char>::new(7),
                delete: Len::<Char>::ZERO,
                insert: " twice".to_owned(),
            },
        })
    );
    root.remove();
}

/// `CHROME-720`: no control of the panel leaves it sideways, over the empty
/// selection and over each kind of selection.
#[wasm_bindgen_test]
async fn no_row_of_the_panel_leaves_it_sideways() {
    use ambre_toile::ui::style::Styled;
    let mut past = Vec::new();
    for (case, model, count) in [
        ("nothing", None, 0),
        ("a shape", Some(styled_lone()), 1),
        ("shapes", Some(styled(Styled::Elements(Vec::new()))), 2),
        ("a connector", Some(styled(Styled::Arrows(Vec::new()))), 1),
    ] {
        let found = panel_edge::past_the_edge(case, move || {
            let deck = panel_deck();
            deck.view.set(DeckView {
                slides: vec![deck_frame("f1", "Intro")],
                off_deck: vec![deck_frame("f2", "")],
                ..Default::default()
            });
            let scope = CtxScope {
                site: ClickSite::Selection,
                count: Count::<Elements>::new(count),
                groups: GroupHeld::Group,
                locks: LockMix::Both,
                ..Default::default()
            };
            toile_panel(
                RwSignal::new(model.clone()),
                RwSignal::new(scope),
                deck,
                RwSignal::new(Vec::new()),
                RwSignal::new(Default::default()),
                Callback::new(|_| {}),
            )
        });
        past.extend(found.await);
    }
    assert!(past.is_empty(), "{}", past.join("\n"));
}
