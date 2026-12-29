//! The panel over a chart of a real board. Each press goes to the Logic state,
//! and the panel shows the chart that comes back.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_chart::{ChartKind, FileCell};
use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
use ambre_commands::Reach;
use ambre_core::{Bounded, Commands, StaticKey, Validated};
use ambre_toile::ToileState;
use ambre_toile::chrome::{DeckSignals, ToilePanelSignals, toile_panel};
use ambre_toile::message::{
    ChartContent, DisplayElement, DisplayNode, ElementKind, InitContent, SharedChart, ToileCommand,
    ToileEvent, Viewport,
};
use ambre_toile::ui::PanelState;
use ambre_toile::ui::chart_panel::ShownChart;
use ambre_toile::ui::menu::LockMix;
use ambre_toile::ui::menu_bar::{COPY_CHART_PICTURE, SAVE_CHART_PICTURE};
use ambre_toile::ui::panel::PanelEdit;
use ambre_toile::ui::style::{StyleModel, Styled};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

fn word(word: &str) -> FileCell {
    FileCell::Text(Validated::new(word.to_owned()))
}

fn number(value: f64) -> FileCell {
    FileCell::Number(Bounded::new(value).expect("a finite number"))
}

/// The panel over the one chart of a board.
struct Page {
    root: web_sys::Element,
    board: ToileState,
    model: RwSignal<Option<StyleModel>>,
    edits: RwSignal<Vec<PanelEdit>>,
    fired: RwSignal<Option<StaticKey<Commands>>>,
}

impl Page {
    async fn new() -> Self {
        Self::of(vec![
            vec![FileCell::Empty, word("Votes")],
            vec![word("Dark"), number(14.0)],
            vec![word("Forms"), number(9.0)],
        ])
        .await
    }

    async fn of(cells: Vec<Vec<FileCell>>) -> Self {
        Owner::new().set();
        let mut board = ToileState::new();
        board.handle_command(ToileCommand::CreateElement {
            kind: ElementKind::Chart,
            at: kurbo::Point::ZERO,
            size: kurbo::Size::new(480.0, 320.0),
            content: InitContent::Chart(Box::new(ChartContent {
                cells,
                ..ChartContent::default()
            })),
            fill: None,
            correlate: None,
        });
        let (model, edits) = (RwSignal::new(None), RwSignal::new(Vec::new()));
        let fired = RwSignal::new(None);
        let document = web_sys::window().unwrap().document().unwrap();
        let root = document.create_element("div").unwrap();
        document.body().unwrap().append_child(&root).unwrap();
        let mut page = Self {
            root: root.clone(),
            board,
            model,
            edits,
            fired,
        };
        page.show();
        StoredValue::new_local(mount_to(root.dyn_into().unwrap(), move || {
            let content = toile_panel(ToilePanelSignals {
                model,
                scope: RwSignal::default(),
                on_command: Callback::new(move |id| fired.set(Some(id))),
                edits,
                board: RwSignal::default(),
                deck: DeckSignals {
                    panel: RwSignal::new(PanelState::Closed),
                    view: RwSignal::default(),
                    intent: RwSignal::new(None),
                    show_bar: RwSignal::default(),
                    show_intent: RwSignal::new(None),
                    motion: RwSignal::default(),
                    presenter_view: RwSignal::new(PanelState::Closed),
                    notes: RwSignal::new(None),
                    pictures: RwSignal::default(),
                },
                stats: RwSignal::new(None),
                theme: RwSignal::new(ambre_canvas::Theme::Light),
            });
            view! {
                <ContextPanel
                    prefs=PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open)
                    title=content.title
                    subtitle=content.subtitle
                    sections=content.sections
                    cover=RwSignal::default()
                />
            }
        }));
        page.settle().await;
        page
    }

    fn elements(&mut self) -> Vec<DisplayElement> {
        let out = self
            .board
            .handle_command(ToileCommand::SetViewport(Viewport::default()));
        let nodes = out.display.into_iter().find_map(|event| match event {
            ToileEvent::ViewportData(viewport) => Some(viewport.nodes),
            _ => None,
        });
        let nodes = nodes.expect("a viewport answers").into_iter();
        nodes
            .filter_map(|node| match node {
                DisplayNode::Element(element) => Some(element),
                DisplayNode::Connector(_) => None,
            })
            .collect()
    }

    /// Show the chart of the board, as the view does at each frame.
    fn show(&mut self) {
        let elements = self.elements();
        let ids = vec![elements[0].id.clone()];
        self.model.set(Some(StyleModel {
            chart: ShownChart::of(&ids, &elements),
            wire: None,
            base: Default::default(),
            mixed: Default::default(),
            on: Styled::Elements(ids),
            placement: None,
            lone: None,
            kinds: vec![ElementKind::Chart],
            drawn_size: None,
            text: None,
            marks: Default::default(),
            locks: LockMix::Unlocked,
            layout: None,
            combines: Default::default(),
        }));
    }

    fn chart(&self) -> SharedChart {
        let chart = self.model.with_untracked(|m| m.as_ref()?.chart.clone());
        chart.expect("the panel shows a chart").chart
    }

    /// Run what the panel wrote, and show what comes back. It answers how many
    /// writes there were.
    async fn settle(&mut self) -> usize {
        leptos::task::tick().await;
        let edits = std::mem::take(&mut *self.edits.write());
        let count = edits.len();
        for edit in edits {
            let PanelEdit::Chart(id, write) = edit else {
                panic!("a write on the chart");
            };
            self.board
                .handle_command(ToileCommand::EditChart { id, write });
        }
        self.show();
        // The table follows the chart, then its fields follow the table.
        for _ in 0..3 {
            leptos::task::tick().await;
        }
        count
    }

    fn all(&self, selector: &str) -> Vec<web_sys::HtmlElement> {
        let found = self.root.query_selector_all(selector).unwrap();
        (0..found.length())
            .map(|at| found.item(at).unwrap().dyn_into().unwrap())
            .collect()
    }

    /// The field of the cell `row`, `column` of the table.
    fn field(&self, row: usize, column: usize) -> web_sys::HtmlInputElement {
        let path = format!(
            ".ambre-chart-table tr:nth-child({}) > td:nth-child({}) > input",
            row + 1,
            column + 1
        );
        let found = self.root.query_selector(&path).unwrap();
        found.expect("the cell shows").dyn_into().unwrap()
    }

    fn values(&self) -> Vec<String> {
        let fields = self.all(".ambre-chart-table input");
        let text = |field: web_sys::HtmlElement| {
            let field: web_sys::HtmlInputElement = field.dyn_into().unwrap();
            field.value()
        };
        fields.into_iter().map(text).collect()
    }

    /// Type `text` in a cell, and leave it with Enter.
    async fn write(&mut self, row: usize, column: usize, text: &str) -> usize {
        let field = self.field(row, column);
        field.focus().unwrap();
        field.set_value(text);
        let typed = web_sys::Event::new("input").unwrap();
        field.dispatch_event(&typed).unwrap();
        leptos::task::tick().await;
        let key = web_sys::KeyboardEventInit::new();
        key.set_bubbles(true);
        key.set_key("Enter");
        let enter = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &key);
        field.dispatch_event(&enter.unwrap()).unwrap();
        self.settle().await
    }

    async fn press(&mut self, name: &str) -> usize {
        let buttons = self.all("button");
        let button = buttons.into_iter().find(|button| {
            button.text_content().as_deref().map(str::trim) == Some(name)
                || button.get_attribute("aria-label").as_deref() == Some(name)
        });
        button.unwrap_or_else(|| panic!("no {name}")).click();
        self.settle().await
    }
}

/// `TOILE-UI-609`, `TOILE-UI-610`: the table holds the values of the chart. A
/// value typed in a cell reaches the chart at Enter, and the keys go to the
/// cell below.
#[wasm_bindgen_test]
async fn a_value_typed_in_the_table_reaches_the_chart() {
    let mut page = Page::new().await;
    assert_eq!(page.values(), ["", "Votes", "Dark", "14", "Forms", "9"]);
    let label = page.field(1, 1).get_attribute("aria-label");
    assert_eq!(label.as_deref(), Some("Row Dark, column Votes"));
    let kept = page.field(1, 1);
    assert_eq!(page.write(1, 1, "21.5").await, 1);
    assert_eq!(page.chart().cells[1][1], number(21.5));
    assert!(
        kept.is_same_node(Some(&page.field(1, 1))),
        "the field was rebuilt"
    );
    let document = web_sys::window().unwrap().document().unwrap();
    let below = page.field(2, 1);
    assert!(below.is_same_node(document.active_element().as_deref()));
    assert_eq!(page.write(2, 1, "").await, 1);
    assert_eq!(page.values(), ["", "Votes", "Dark", "21.5", "Forms", ""]);
}

/// `TOILE-UI-612`: a long table shows its first lines, and a press shows the
/// rest.
#[wasm_bindgen_test]
async fn a_press_shows_more_lines() {
    let line = |n: u32| vec![word("a"), number(f64::from(n))];
    let head = vec![FileCell::Empty, word("Votes")];
    let mut page = Page::of(std::iter::once(head).chain((0..60).map(line)).collect()).await;
    assert!(page.values().len() < 60);
    assert_eq!(page.press("Show more lines").await, 0);
    assert_eq!(page.values().len(), 122);
    let names = page
        .all("button")
        .into_iter()
        .filter_map(|b| b.text_content());
    assert!(
        !names
            .into_iter()
            .any(|name| name.trim() == "Show more lines")
    );
}

/// `TOILE-UI-616`: the buttons under the table add a row and a series, and the
/// cross of a line takes it out. The switch exchanges the two.
#[wasm_bindgen_test]
async fn the_buttons_of_the_table_add_and_remove_a_line() {
    let mut page = Page::new().await;
    page.press("Add a row").await;
    assert_eq!(page.chart().rows.len(), 4);
    page.write(3, 0, "Offline").await;
    let crosses = |page: &Page| page.all(".ambre-chart-table button").len();
    assert_eq!(crosses(&page), 3);
    page.press("Add a series").await;
    assert_eq!(page.chart().series.len(), 2);
    assert_eq!(page.field(0, 2).value(), "Series 2");
    let last = page.all(".ambre-chart-table button").pop().unwrap();
    last.click();
    page.settle().await;
    assert_eq!(page.chart().rows.len(), 3);
    page.press("Switch rows and columns").await;
    assert_eq!(page.chart().series.len(), 2);
    assert_eq!(page.chart().series[0].name.as_str(), "Dark");
    assert!(
        page.all("button")
            .iter()
            .any(|b| b.text_content().as_deref() == Some("Add a column"))
    );
    page.press("Switch rows and columns").await;
    assert_eq!(page.chart().series[0].name.as_str(), "Votes");
}

/// `CHART-062`, `TOILE-UI-615`: a press on a kind changes the chart, and a
/// round kind shows no axis. The two pictures are commands of the panel.
#[wasm_bindgen_test]
async fn a_press_on_a_kind_changes_the_chart_and_its_sections() {
    let mut page = Page::new().await;
    let axes = |page: &Page| {
        let heads = page.all("summary, h3, h4, button");
        heads
            .iter()
            .any(|h| h.text_content().as_deref().map(str::trim) == Some("Axes"))
    };
    assert!(axes(&page));
    page.press("Pie").await;
    assert_eq!(page.chart().choices.look.kind, ChartKind::Pie);
    assert!(!axes(&page));
    page.press("Columns").await;
    assert_eq!(page.chart().choices.look.kind, ChartKind::Columns);
    assert!(axes(&page));
    for id in [COPY_CHART_PICTURE, SAVE_CHART_PICTURE] {
        let selector = format!("[data-reach=\"{}\"]", Reach::Command(id).marker());
        let found = page
            .root
            .query_selector(&selector)
            .unwrap()
            .expect("a button");
        let button = found.query_selector("button").unwrap().unwrap_or(found);
        button.dyn_into::<web_sys::HtmlElement>().unwrap().click();
        assert_eq!(page.fired.get_untracked(), Some(id));
    }
}

/// `TOILE-UI-611`: a block copied from a sheet fills the table from the cell
/// it is pasted in.
#[wasm_bindgen_test]
async fn a_pasted_block_fills_the_table() {
    let mut page = Page::new().await;
    let data = web_sys::DataTransfer::new().unwrap();
    data.set_data("text/plain", "7\t8\n1\t2").unwrap();
    let init = web_sys::ClipboardEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_clipboard_data(Some(&data));
    let paste = web_sys::ClipboardEvent::new_with_event_init_dict("paste", &init).unwrap();
    page.field(1, 1).dispatch_event(&paste).unwrap();
    assert_eq!(page.settle().await, 1);
    let chart = page.chart();
    assert_eq!(chart.cells[1][1..], [number(7.0), number(8.0)]);
    assert_eq!(chart.cells[2][1..], [number(1.0), number(2.0)]);
}
