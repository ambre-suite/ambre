// ambre-app/src/shell/prose_headings_tests.rs
// Browser-tier tests of the headings list of Prose, under the shell
// stylesheet. They hold its rows, its column, its sheet and its keys. A width
// query reads the viewport of the frame it runs in, so each test mounts into
// an iframe of the width it reads.

use std::cell::{Cell, RefCell};

use ambre_chrome::{CommandHandler, DockSide};
use ambre_core::{OpCounter, PeerId};
use ambre_prose::chrome::{HeadingsColumn, ProseHandler, ProseSignals};
use ambre_prose::message::{BlockId, HeadingEntry, HeadingLevel};
use ambre_prose::ui::headings::{HeadingAsk, HeadingsDock, HeadingsList, LIST_WIDTH};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

use super::prose_phone::styled_frame;

/// A page of `width` pixels with the headings list, a context panel docked to
/// a side and a canvas between them. Its fields stand in for the page view.
struct Bench {
    signals: ProseSignals,
    column: RefCell<HeadingsColumn>,
    entries: RefCell<Vec<HeadingEntry>>,
    here: Cell<Option<BlockId>>,
    dock: Cell<HeadingsDock>,
    frame: web_sys::HtmlIFrameElement,
    page: web_sys::Document,
    _mounted: super::test_mount::Mounted,
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.frame.remove();
    }
}

impl Bench {
    async fn new(width: u32, side: DockSide) -> Self {
        use ambre_chrome::{
            AppShell, CanvasOverlay, ContextPanel, ContextRegion, Fold, Header, PanelPrefs,
            PanelWidth, Toolbar,
        };
        let (frame, page) = styled_frame(width);
        let signals = ProseSignals::new();
        let prefs = PanelPrefs::new(side, PanelWidth::DEFAULT, Fold::Open);
        let sheet = RwSignal::new(ambre_chrome::PhoneSheet::Closed);
        let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
        let mounted = super::test_mount::mount_owned(page.body().unwrap(), move || {
            view! {
                <AppShell rows=ambre_chrome::ShellRows {
                    toolbar: ambre_chrome::RowShown::Absent,
                    formula_bar: ambre_chrome::RowShown::Absent,
                    tabs: ambre_chrome::RowShown::Absent,
                }>
                    <Header slot>"Ambre"</Header>
                    <Toolbar slot>""</Toolbar>
                    <ContextRegion slot>
                        <ContextPanel
                            prefs=prefs
                            title="Document"
                            sections=Vec::new()
                            cover=cover
                            sheet=Some(sheet)
                        />
                    </ContextRegion>
                    <CanvasOverlay slot>
                        <span class="ambre-pinch">
                            <ambre_prose::chrome::ProseHeadingsButton signals=signals />
                        </span>
                    </CanvasOverlay>
                </AppShell>
            }
        });
        leptos::task::tick().await;
        Self {
            signals,
            column: RefCell::default(),
            entries: RefCell::default(),
            here: Cell::default(),
            dock: Cell::default(),
            frame,
            page,
            _mounted: mounted,
        }
    }

    /// One frame of the page view: what the reader did, then what shows.
    async fn frame(&self) {
        self.draw();
        leptos::task::tick().await;
    }

    fn draw(&self) {
        let list = self.signals.headings_list;
        let mut column = self.column.borrow_mut();
        column.listen(list);
        let entries = self.entries.borrow();
        let body = || self.page.query_selector(".ambre-body").unwrap();
        column.show(body, list, (&entries, self.here.get()), self.dock.get());
    }

    async fn stand_in(&self, here: BlockId) {
        self.here.set(Some(here));
        self.frame().await;
    }

    /// What the last press asks of the view, which takes it.
    fn asked(&self) -> Option<HeadingAsk> {
        self.column.borrow_mut().ask.take()
    }

    /// Fill the list with `rows`, and open it.
    async fn open(&self, rows: &[(HeadingLevel, &str)]) -> Vec<BlockId> {
        let entries: Vec<HeadingEntry> = rows
            .iter()
            .zip(0..)
            .map(|((level, text), at)| {
                let block_id = BlockId::new(PeerId::new(1), OpCounter::new(at));
                HeadingEntry {
                    block_id,
                    placed: block_id,
                    level: *level,
                    text: (*text).to_owned(),
                }
            })
            .collect();
        let blocks = entries.iter().map(|entry| entry.block_id).collect();
        self.entries.replace(entries);
        self.signals.headings_list.set(HeadingsList::Open);
        self.frame().await;
        blocks
    }

    fn all(&self, selector: &str) -> Vec<web_sys::HtmlElement> {
        let found = self.page.query_selector_all(selector).unwrap();
        (0..found.length())
            .filter_map(|i| found.item(i))
            .map(|node| node.unchecked_into())
            .collect()
    }

    fn one(&self, selector: &str) -> web_sys::HtmlElement {
        self.all(selector).remove(0)
    }

    fn rows(&self) -> Vec<web_sys::HtmlElement> {
        self.all(".ambre-headings li > button")
    }

    /// The accessible name of what holds the focus.
    fn focused(&self) -> String {
        let el = self.page.active_element().unwrap();
        el.get_attribute("aria-label").unwrap_or_default()
    }

    /// Press `key` on what holds the focus.
    async fn key(&self, key: &str) {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        init.set_bubbles(true);
        init.set_cancelable(true);
        let ev =
            web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
        let el = self.page.active_element().unwrap();
        el.dispatch_event(&ev).unwrap();
        self.frame().await;
    }
}

const PLAN: [(HeadingLevel, &str); 3] = [
    (HeadingLevel::H2, "Plan"),
    (HeadingLevel::H3, "Budget"),
    (HeadingLevel::H2, "Team"),
];

/// `PROSE-UI-552`, `PROSE-UI-553`: one row per heading in the order of the
/// document, with its text alone. A row steps in once per level from the
/// highest one used. The heading in view is the current location. A new list
/// replaces the rows.
#[wasm_bindgen_test]
async fn the_list_shows_the_headings_by_level_and_marks_the_one_in_view() {
    let bench = Bench::new(1200, DockSide::Right).await;
    assert!(bench.all(".ambre-headings").is_empty(), "it starts closed");
    let blocks = bench.open(&PLAN).await;
    let list = bench.one(".ambre-headings");
    assert_eq!(list.tag_name(), "NAV");
    assert_eq!(
        list.get_attribute("aria-label").as_deref(),
        Some("Headings")
    );
    let texts: Vec<_> = bench.rows().iter().map(|r| r.text_content()).collect();
    assert_eq!(
        texts,
        ["Plan", "Budget", "Team"].map(|t| Some(t.to_owned()))
    );
    let names: Vec<_> = bench
        .rows()
        .iter()
        .map(|row| row.get_attribute("aria-label").unwrap())
        .collect();
    assert_eq!(names, ["Plan, level 2", "Budget, level 3", "Team, level 2"]);
    let left = |at: usize| {
        let text = bench.rows()[at].first_element_child().unwrap();
        text.get_bounding_client_rect().left()
    };
    assert_eq!(left(1) - left(0), 14.0, "one step in per level");
    assert_eq!(left(2), left(0));

    assert!(
        bench.all("[aria-current]").is_empty(),
        "above the first one"
    );
    for (at, block) in blocks.iter().enumerate() {
        bench.stand_in(*block).await;
        let current = bench.all("[aria-current='location']");
        assert_eq!(current.len(), 1);
        assert!(current[0].is_same_node(Some(&bench.rows()[at])));
    }

    // A peer renames one heading and removes the others.
    bench.entries.borrow_mut().truncate(1);
    bench.entries.borrow_mut()[0].text = "Aims".to_owned();
    bench.frame().await;
    assert_eq!(bench.rows().len(), 1);
    assert_eq!(bench.rows()[0].text_content().as_deref(), Some("Aims"));
    let empty = bench.one(".ambre-headings-none");
    assert_eq!(empty.offset_height(), 0);
    bench.entries.borrow_mut().clear();
    bench.frame().await;
    assert!(bench.rows().is_empty());
    assert!(empty.offset_height() > 0);
    let words = empty.text_content().unwrap();
    assert!(words.starts_with("No headings yet"), "{words}");
}

/// `PROSE-UI-554`: a list longer than its box scrolls, so the heading in view
/// stays in sight while the reader moves.
#[wasm_bindgen_test]
async fn a_long_list_keeps_the_heading_in_view_in_sight() {
    let bench = Bench::new(1200, DockSide::Right).await;
    let blocks = bench.open(&[(HeadingLevel::H1, "Section"); 60]).await;
    let page = bench.one(".ambre-shell").get_bounding_client_rect();
    let list = bench.one(".ambre-headings").get_bounding_client_rect();
    assert!(list.bottom() <= page.bottom(), "the list ends in the page");
    let rows = bench.one(".ambre-headings ul");
    assert!(
        rows.scroll_height() > rows.client_height(),
        "the rows scroll"
    );
    for at in [59, 30, 0] {
        bench.stand_in(blocks[at]).await;
        let list = bench.one(".ambre-headings ul").get_bounding_client_rect();
        let row = bench.rows()[at].get_bounding_client_rect();
        assert!(row.top() >= list.top() - 1.0, "{at} is under the top");
        assert!(row.bottom() <= list.bottom() + 1.0, "{at} is over the foot");
    }
}

/// `PROSE-UI-555`, `PROSE-UI-556`: the list stands opposite the context panel.
/// A docked one takes its width from the canvas. A floating one leaves the
/// canvas as it was. The stylesheet and the view hold one width.
#[wasm_bindgen_test]
async fn the_list_stands_opposite_the_panel_and_docks_beside_the_canvas() {
    for side in [DockSide::Right, DockSide::Left] {
        let bench = Bench::new(1400, side).await;
        let canvas = || bench.one(".ambre-content").get_bounding_client_rect();
        let list = || bench.one(".ambre-headings").get_bounding_client_rect();
        let bare = canvas();
        bench.open(&PLAN).await;
        let (over, kept) = (list(), canvas());
        assert_eq!((kept.left(), kept.width()), (bare.left(), bare.width()));
        assert!(over.left() > bare.left() && over.right() < bare.right());
        assert!(over.top() > bare.top() && over.bottom() < bare.bottom());

        bench.dock.set(HeadingsDock::Docked);
        bench.frame().await;
        let (column, left) = (list(), canvas());
        let width = f64::from(LIST_WIDTH.get());
        assert_eq!(column.width(), width);
        assert_eq!(bare.width() - left.width(), width);
        if side == DockSide::Right {
            assert!(over.left() - bare.left() < 20.0, "floats at the left");
            assert_eq!((column.left(), column.right()), (bare.left(), left.left()));
        } else {
            assert!(bare.right() - over.right() < 20.0, "floats at the right");
            assert_eq!(
                (column.left(), column.right()),
                (left.right(), bare.right())
            );
        }
    }
}

/// `PROSE-UI-557`, `PROSE-UI-558`: on a desktop a press asks for the heading
/// and the caret. A docked list stays, and a floating one leaves the page it covered.
#[wasm_bindgen_test]
async fn a_press_goes_to_the_heading_and_a_floating_list_closes() {
    for (dock, after) in [
        (HeadingsDock::Docked, HeadingsList::Open),
        (HeadingsDock::Floating, HeadingsList::Closed),
    ] {
        let bench = Bench::new(1200, DockSide::Right).await;
        let blocks = bench.open(&PLAN).await;
        bench.dock.set(dock);
        bench.frame().await;
        bench.rows()[1].click();
        bench.frame().await;
        assert_eq!(bench.asked(), Some(HeadingAsk::Go(blocks[1])));
        assert_eq!(bench.signals.headings_list.get_untracked(), after);
    }
}

/// `PROSE-UI-559`, `PROSE-UI-560`: on a phone the button opens a sheet on the
/// bottom edge, its rows as tall as a finger. A press asks for the view alone and closes
/// the sheet, and so do the close button and the scrim, which ask nothing. A
/// wider window shows no such button.
#[wasm_bindgen_test]
async fn a_phone_opens_a_sheet_and_a_press_moves_the_view_alone() {
    let wide = Bench::new(800, DockSide::Right).await;
    assert_eq!(wide.one(".ambre-headings-open").offset_height(), 0);
    let bench = Bench::new(370, DockSide::Right).await;
    let button = bench.one(".ambre-headings-open");
    assert!(button.offset_height() >= 44 && button.offset_width() >= 44);
    let blocks = bench.open(&PLAN).await;
    let state = bench.signals.headings_list;
    let sheet = bench.one(".ambre-headings").get_bounding_client_rect();
    assert_eq!((sheet.left(), sheet.width()), (0.0, 370.0));
    assert_eq!(sheet.bottom(), super::prose_phone::HEIGHT);
    assert!(bench.rows().iter().all(|row| row.offset_height() >= 44));
    for closer in [
        ".ambre-headings header button",
        ".ambre-sheet-scrim[data-open='true']",
    ] {
        state.set(HeadingsList::Open);
        bench.frame().await;
        bench.one(closer).click();
        bench.frame().await;
        assert_eq!(state.get_untracked(), HeadingsList::Closed, "{closer}");
        assert_eq!(bench.asked(), None, "{closer}");
    }
    button.click();
    bench.frame().await;
    bench.rows()[2].click();
    bench.frame().await;
    assert_eq!(bench.asked(), Some(HeadingAsk::Show(blocks[2])));
    assert_eq!(state.get_untracked(), HeadingsList::Closed);
}

/// `PROSE-UI-561`, `PROSE-UI-562`, `PROSE-UI-563`: the palette opens the list
/// with the focus on the heading in view, or goes back into an open one. The arrows, Home and End move the
/// focus and stop at the ends. Escape closes the list and gives the focus back
/// to the page.
#[wasm_bindgen_test]
async fn the_palette_enters_the_list() {
    let bench = Bench::new(1200, DockSide::Right).await;
    let signals = bench.signals;
    let handler = ProseHandler {
        format: signals.format,
        at_caret: signals.at_caret,
        intent: signals.intent,
        page_setup: signals.page_setup,
        style_ask: signals.style_ask,
        headings_list: signals.headings_list,
        now: || ambre_core::Instant::<ambre_core::Authored>::new(0),
        zone: ambre_prose::message::TimeZone::default,
    };
    let blocks = bench.open(&PLAN).await;
    assert_eq!(bench.focused(), "", "a press of the toggle moves no focus");
    bench.stand_in(blocks[1]).await;
    let sent = handler.on_command(ambre_prose::ui::commands::HEADINGS);
    assert!(sent.is_empty(), "nothing reaches the document");
    bench.frame().await;
    assert_eq!(bench.focused(), "Budget, level 3");
    for (key, name) in [
        ("ArrowDown", "Team, level 2"),
        ("ArrowDown", "Team, level 2"),
        ("Home", "Plan, level 2"),
        ("ArrowUp", "Plan, level 2"),
        ("End", "Team, level 2"),
        ("ArrowUp", "Budget, level 3"),
    ] {
        bench.key(key).await;
        assert_eq!(bench.focused(), name, "{key}");
    }
    let stops = bench.all(".ambre-headings li [tabindex='0']");
    assert_eq!(stops.len(), 1, "the rows are one stop of the Tab key");
    bench.key("Escape").await;
    assert_eq!(signals.headings_list.get_untracked(), HeadingsList::Closed);
    assert_eq!(bench.asked(), Some(HeadingAsk::Page));

    // With no heading, the focus still enters the list.
    bench.entries.borrow_mut().clear();
    let _ = handler.on_command(ambre_prose::ui::commands::HEADINGS);
    bench.frame().await;
    assert_eq!(bench.focused(), "Close");
}

/// `PROSE-UI-564`: a band beside the context panel of a 1000 pixel window
/// holds each control. Its view toggles then show their icon alone and keep
/// their name. A wide band shows the words.
#[wasm_bindgen_test]
async fn a_narrow_band_keeps_its_controls_and_shows_the_toggles_as_icons() {
    for (width, words) in [
        (1156, "block"),
        (1041, "block"),
        (1040, "none"),
        (716, "none"),
    ] {
        let (frame, page) = styled_frame(width);
        let band = page.create_element("div").unwrap();
        band.set_class_name("ambre-statusbar");
        page.body().unwrap().append_child(&band).unwrap();
        let signals = ProseSignals::new();
        let figures = RwSignal::new(Some(ambre_prose::ui::state::StatusFigures {
            words: "12,661 words".to_owned(),
            characters: "73,633 characters".to_owned(),
            page: "page 12 of 34".to_owned(),
        }));
        let zoom = RwSignal::new(ambre_core::Scale::ONE);
        let mounted = super::test_mount::mount_owned(band.clone().unchecked_into(), move || {
            view! { <super::prose_status::ProseFigures figures=figures zoom=zoom signals=signals /> }
        });
        leptos::task::tick().await;
        let toggles = band.query_selector_all(".statusbar-toggle[aria-label]");
        assert_eq!(toggles.unwrap().length(), 4);
        let word = ".statusbar-toggle > span";
        let shown = super::prose_phone::display_of(&frame, &page, word);
        assert_eq!(shown.as_deref(), Some(words), "{width}");
        let zoom = band
            .last_element_child()
            .unwrap()
            .get_bounding_client_rect();
        assert!(
            zoom.right() <= f64::from(width),
            "{width}: {}",
            zoom.right()
        );
        drop(mounted);
        frame.remove();
    }
}
