//! The panel over a selected chart or picture in a real page. Each control
//! sends its command, from the press or the key a user makes. What a command does to
//! the document is a host test (`ui::view::view_tests::chart_panel`).
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_chart::{
    AxisRole, AxisSetting, BarOrder, ChartChoices, ChartKind, ChartSetting, EmptyCells, GridLines,
    LegendPlace, MarkerDots, SeriesLook, SeriesSetting, SeriesShape, Smoothing, Stacking,
    ValueLabels,
};
use ambre_chart_panel::{ChartFacts, DayLabels};
use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
use ambre_core::id::{Id, Sheet};
use ambre_core::index::Pos;
use ambre_core::{Count, Doc, Px, Size, Validated};
use ambre_trame::chrome::{self, StyleState};
use ambre_trame::message::{
    CellPos, CellRect, ChartHeads, ChartSource, FloatingWrite, LineNames, SeriesChange, SeriesIn,
    SeriesShown, SeriesView, TrameCommand,
};
use ambre_trame::ui::chart_panel::ChartPanel;
use ambre_trame::ui::panel;
use ambre_trame::ui::picture_panel::{ObjectPanel, PICTURE_ACTS, PICTURE_BAR, PicturePanel};
use leptos::mount::mount_to;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// Waits until the effects a press or a signal started have run.
async fn settle() {
    for _ in 0..2 {
        wait(0).await;
    }
}

async fn wait(ms: i32) {
    let tick = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(tick).await.unwrap();
}

/// A chart of two series over A1:C4.
fn shown() -> ChartPanel {
    let line = |at: u32, name: &str| SeriesView {
        id: Id::from_text(format!("line-{at}")),
        name: Validated::new(name.to_owned()),
        slot: Pos::new(at),
        look: SeriesLook::default(),
        shown: SeriesShown::Shown,
    };
    ChartPanel {
        facts: ChartFacts {
            chart: Id::from_text("chart-1".to_owned()),
            choices: ChartChoices::default(),
            series: vec![line(1, "Units"), line(2, "Sales")],
            description: String::new(),
            built: "Columns. Units and Sales.".to_owned(),
            forms: ambre_client_core::NumberForms::NEUTRAL,
            currency: "$",
            days: DayLabels::No,
            crowding: None,
        },
        sheet: Id::from_text("s0".to_owned()),
        id: Id::from_text("chart-1".to_owned()),
        source: Some(ChartSource {
            range: CellRect::spanning(CellPos::ORIGIN, CellPos::new(Pos::new(3), Pos::new(2))),
            series_in: SeriesIn::Columns,
            heads: ChartHeads {
                series: LineNames::Names,
                places: LineNames::Names,
            },
        }),
        unread: None,
    }
}

/// `chart`, as the view publishes the selected one.
fn chart(chart: ChartPanel) -> Option<ObjectPanel> {
    Some(ObjectPanel::Chart(Box::new(chart)))
}

/// A selected picture of 300 by 200.
fn picture(description: &str) -> ObjectPanel {
    ObjectPanel::Picture(PicturePanel {
        sheet: Id::from_text("s0".to_owned()),
        id: Id::from_text("picture-1".to_owned()),
        size: Size::new(Px::<Doc>::new(300.0), Px::<Doc>::new(200.4)),
        description: description.to_owned(),
    })
}

/// A mounted panel over a selected chart or picture, and what its controls sent.
struct Page {
    owner: Owner,
    root: web_sys::Element,
    data: chrome::DataSignals,
    sent: RwSignal<Vec<FloatingWrite>>,
    ran: RwSignal<Vec<ambre_core::StaticKey<ambre_core::Commands>>>,
}

impl Page {
    async fn over(chart: Option<ChartPanel>) -> Self {
        Self::showing(chart.map(|chart| ObjectPanel::Chart(Box::new(chart)))).await
    }

    async fn showing(object: Option<ObjectPanel>) -> Self {
        let owner = Owner::new();
        owner.set();
        let data = chrome::DataSignals::new();
        data.object.set(object);
        let sent = RwSignal::new(Vec::new());
        let ran = RwSignal::new(Vec::new());
        let doc = web_sys::window().unwrap().document().unwrap();
        let root = doc.create_element("div").unwrap();
        doc.body().unwrap().append_child(&root).unwrap();
        StoredValue::new_local(mount_to(root.clone().unchecked_into(), move || {
            let content = chrome::trame_panel(chrome::TramePanelSignals {
                style: StyleState::new(),
                theme: RwSignal::new(ambre_canvas::Theme::Light),
                on_command: Callback::new(move |id| ran.update(|all| all.push(id))),
                on_style: Callback::new(|_| {}),
                on_link: Callback::new(|_| {}),
                selection: RwSignal::new(panel::PanelSelection {
                    reference: Validated::new("B2"),
                    cells: Count::new(1),
                    ..Default::default()
                }),
                sheet: RwSignal::new(None),
                sheets: RwSignal::new(Vec::new()),
                active_sheet: RwSignal::new(Id::<Sheet>::from_text("s0".to_owned())),
                on_size: Callback::new(|_| {}),
                on_rename: Callback::new(|_| {}),
                threads: RwSignal::new(Vec::new()),
                on_comment: Callback::new(|_| {}),
                data,
                on_data: Callback::new(move |command| {
                    // The sections of the cells ask for what they list.
                    if let TrameCommand::Floating { write, .. } = command {
                        sent.update(|all| all.push(write));
                    }
                }),
            });
            let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
            view! {
                <ContextPanel
                    prefs=prefs
                    title=content.title
                    sections=content.sections
                    cover=RwSignal::new(ambre_client_core::cover::Cover::default())
                />
            }
        }));
        let page = Self {
            owner,
            root,
            data,
            sent,
            ran,
        };
        settle().await;
        page.unfold().await;
        page
    }

    async fn unfold(&self) {
        let heads = self
            .root
            .query_selector_all(".ambre-ctx-section[data-folded=\"true\"] .ambre-ctx-section-head")
            .unwrap();
        for at in 0..heads.length() {
            let head: web_sys::HtmlElement = heads.item(at).unwrap().dyn_into().unwrap();
            head.click();
        }
        settle().await;
    }

    /// The control a screen reader calls `name`.
    fn named(&self, name: &str) -> web_sys::HtmlElement {
        let all = self
            .root
            .query_selector_all("button, input, [role=\"radio\"]")
            .unwrap();
        (0..all.length())
            .filter_map(|at| all.item(at)?.dyn_into::<web_sys::HtmlElement>().ok())
            .find(|el| {
                el.get_attribute("aria-label").as_deref() == Some(name)
                    || el.text_content().as_deref().map(str::trim) == Some(name)
            })
            .unwrap_or_else(|| panic!("no control is called {name}"))
    }

    fn shows(&self, words: &str) -> bool {
        self.root.text_content().unwrap_or_default().contains(words)
    }

    /// Press `name`, and take what it sent.
    async fn press(&self, name: &str) -> Vec<FloatingWrite> {
        self.named(name).click();
        settle().await;
        self.taken()
    }

    /// Type `text` in the field `name`, then leave it.
    async fn write(&self, name: &str, text: &str) -> Vec<FloatingWrite> {
        let field: web_sys::HtmlInputElement = self.named(name).dyn_into().unwrap();
        field.set_value(text);
        for event in ["input", "change"] {
            field
                .dispatch_event(&web_sys::Event::new(event).unwrap())
                .unwrap();
        }
        settle().await;
        self.taken()
    }

    fn taken(&self) -> Vec<FloatingWrite> {
        self.sent.try_update(std::mem::take).unwrap()
    }

    async fn edit(&self, edit: impl FnOnce(&mut ChartPanel)) {
        self.data.object.update(|object| match object {
            Some(ObjectPanel::Chart(chart)) => edit(chart),
            _ => panic!("a chart"),
        });
        settle().await;
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        self.owner.cleanup();
        self.root.remove();
    }
}

fn set(setting: ChartSetting) -> Vec<FloatingWrite> {
    vec![FloatingWrite::Set {
        id: Id::from_text("chart-1".to_owned()),
        settings: vec![setting],
    }]
}

fn series(at: u32, change: SeriesChange) -> Vec<FloatingWrite> {
    vec![FloatingWrite::Series {
        id: Id::from_text("chart-1".to_owned()),
        series: Id::from_text(format!("line-{at}")),
        change,
    }]
}

/// `TRAME-UI-332`: a selected chart takes the panel, and the cells come back
/// when the user leaves it.
#[wasm_bindgen_test]
async fn a_selected_chart_takes_the_panel_and_gives_it_back() {
    let page = Page::over(None).await;
    assert!(page.shows("B2") && !page.shows("Legend"));
    page.data.object.set(chart(shown()));
    settle().await;
    assert!(page.shows("Legend") && !page.shows("B2"));
    page.data.object.set(None);
    settle().await;
    assert!(page.shows("B2") && !page.shows("Legend"));
}

/// `TRAME-UI-332`: a press on a kind or on a choice writes that setting, and
/// a kind that offers less hides the rest.
#[wasm_bindgen_test]
async fn a_press_on_a_choice_writes_it() {
    let page = Page::over(Some(shown())).await;
    for (name, setting) in [
        ("Pie", ChartSetting::Kind(ChartKind::Pie)),
        ("Stacked", ChartSetting::Stacking(Stacking::Stacked)),
        ("100%", ChartSetting::Stacking(Stacking::Full)),
        ("Zero", ChartSetting::Empty(EmptyCells::Zero)),
        ("Right", ChartSetting::Legend(LegendPlace::Right)),
        ("Value", ChartSetting::Labels(Some(ValueLabels::Value))),
    ] {
        assert_eq!(page.press(name).await, set(setting), "{name}");
    }
    page.edit(|chart| chart.facts.choices.look.kind = ChartKind::Pie)
        .await;
    assert!(!page.shows("Stacked") && !page.shows("Axes"));
    page.edit(|chart| chart.facts.choices.look.kind = ChartKind::Columns)
        .await;
    assert!(page.shows("Stacked") && page.shows("Axes"));
}

/// Another kind of chart and another name update the line of a
/// series, and its buttons stay the elements they were.
#[wasm_bindgen_test]
async fn the_line_of_a_series_keeps_its_buttons() {
    let page = Page::over(Some(shown())).await;
    let up = page.named("Move Units up");
    for kind in [ChartKind::Combined, ChartKind::Pie, ChartKind::Columns] {
        page.edit(|chart| chart.facts.choices.look.kind = kind)
            .await;
        assert!(up.is_connected(), "{kind:?} built the line again");
    }
    page.edit(|chart| {
        let first = chart.facts.series.first_mut().expect("a series");
        first.name = Validated::new("Boxes".to_owned());
    })
    .await;
    assert!(up.is_connected(), "another name built the line again");
    assert_eq!(
        up.get_attribute("aria-label").as_deref(),
        Some("Move Boxes up")
    );
}

/// `TRAME-UI-387`: the panel offers the order of the bars over horizontal
/// ones, and a press writes it, each way.
#[wasm_bindgen_test]
async fn the_order_of_the_bars_is_picked_over_horizontal_bars_alone() {
    let page = Page::over(Some(shown())).await;
    for kind in [ChartKind::Columns, ChartKind::Combined, ChartKind::Lines] {
        page.edit(|chart| chart.facts.choices.look.kind = kind)
            .await;
        assert!(!page.shows("Bottom"), "{kind:?}");
    }
    page.edit(|chart| chart.facts.choices.look.kind = ChartKind::Bars)
        .await;
    let order = |order| set(ChartSetting::Order(order));
    assert_eq!(page.press("Bottom").await, order(BarOrder::FromFoot));
    page.edit(|chart| chart.facts.choices.look.order = BarOrder::FromFoot)
        .await;
    assert_eq!(page.press("Top").await, order(BarOrder::FromTop));
}

/// `TRAME-UI-332`: a line of the panel turns a setting on, then off.
#[wasm_bindgen_test]
async fn a_switch_turns_a_setting_on_and_off() {
    let page = Page::over(Some(shown())).await;
    let grid = |lines| set(ChartSetting::Axis(AxisRole::Main, AxisSetting::Grid(lines)));
    assert_eq!(page.press("Grid lines").await, grid(GridLines::Hidden));
    page.edit(|chart| chart.facts.choices.look.main.grid = GridLines::Hidden)
        .await;
    assert_eq!(page.press("Grid lines").await, grid(GridLines::Shown));
    page.edit(|chart| chart.facts.choices.look.kind = ChartKind::Lines)
        .await;
    let every = |setting| {
        vec![FloatingWrite::EverySeries {
            id: Id::from_text("chart-1".to_owned()),
            series: shown()
                .facts
                .series
                .into_iter()
                .map(|line| line.id)
                .collect(),
            setting,
        }]
    };
    let smooth = page.press("Smoothed line").await;
    assert_eq!(smooth, every(SeriesSetting::Smoothing(Smoothing::Smooth)));
    let before = SeriesLook::default().markers;
    let turned = match before {
        MarkerDots::Shown => MarkerDots::Hidden,
        MarkerDots::Hidden => MarkerDots::Shown,
    };
    let dots = page.press("Markers").await;
    assert_eq!(dots, every(SeriesSetting::Markers(turned)));
}

/// `TRAME-UI-332`, `CHART-028`: a text leaves its field once, and an empty
/// one is none.
#[wasm_bindgen_test]
async fn a_text_is_written_when_the_user_leaves_its_field() {
    let page = Page::over(Some(shown())).await;
    let title = ChartSetting::Title(Some(Validated::new("Sales".to_owned())));
    assert_eq!(page.write("Title", "Sales").await, set(title));
    assert_eq!(
        page.write("Title", "").await,
        set(ChartSetting::Title(None))
    );
    let across = AxisSetting::Title(Some(Validated::new("Month".to_owned())));
    let across = ChartSetting::Axis(AxisRole::Across, across);
    assert_eq!(page.write("Across", "Month").await, set(across));
    let said: web_sys::HtmlInputElement = page.named("Said").dyn_into().unwrap();
    assert_eq!(said.placeholder(), "Columns. Units and Sales.");
    let described = vec![FloatingWrite::Describe {
        id: Id::from_text("chart-1".to_owned()),
        text: "Sales fell".to_owned(),
    }];
    assert_eq!(page.write("Said", "Sales fell").await, described);
}

/// `TRAME-UI-333`: the cells of the chart are typed, refused when they name
/// none, and read the other way at a press.
#[wasm_bindgen_test]
async fn the_cells_of_a_chart_are_typed_and_swapped() {
    let page = Page::over(Some(shown())).await;
    let sent = page.write("Cells", "A1:D9").await;
    let [FloatingWrite::Source { source, .. }] = sent.as_slice() else {
        panic!("{sent:?}");
    };
    assert_eq!(
        source.range.bottom_right,
        CellPos::new(Pos::new(8), Pos::new(3))
    );
    assert!(page.write("Cells", "nowhere").await.is_empty());
    let field = page.named("Cells");
    assert_eq!(field.get_attribute("aria-invalid").as_deref(), Some("true"));
    assert!(
        page.root
            .query_selector("[role=\"alert\"]")
            .unwrap()
            .is_some()
    );
    page.press("Switch rows and columns").await;
    let switch = ambre_trame::ui::commands::SWITCH_CHART;
    assert_eq!(page.ran.get_untracked(), [switch]);
}

/// `TRAME-UI-321`: the lines of the series raise, take out and add one.
#[wasm_bindgen_test]
async fn the_buttons_of_a_series_raise_it_take_it_out_and_add_one() {
    let page = Page::over(Some(shown())).await;
    assert!(page.press("Move Units up").await.is_empty(), "it is first");
    let sent = page.press("Move Sales up").await;
    let [FloatingWrite::Order { order, .. }] = sent.as_slice() else {
        panic!("{sent:?}");
    };
    let order: Vec<_> = order.iter().map(|id| id.as_str()).collect();
    assert_eq!(order, ["line-2", "line-1"]);
    let hide = SeriesChange::Shown(SeriesShown::Hidden);
    let sent = page.press("Take Units out of the chart").await;
    assert_eq!(sent, series(1, hide));
    page.edit(|chart| chart.facts.series.first_mut().unwrap().shown = SeriesShown::Hidden)
        .await;
    assert!(!page.shows("Units"));
    let show = SeriesChange::Shown(SeriesShown::Shown);
    assert_eq!(page.press("Add a series").await, series(1, show));
    assert!(
        page.press("Take Sales out of the chart").await.is_empty(),
        "the last one stays"
    );
}

/// `TRAME-UI-321`: a combined chart picks the shape of a series in a list.
#[wasm_bindgen_test]
async fn a_combined_chart_picks_the_shape_of_a_series() {
    let mut chart = shown();
    chart.facts.choices.look.kind = ChartKind::Combined;
    let page = Page::over(Some(chart)).await;
    page.named("Shape of Units").click();
    settle().await;
    let doc = web_sys::window().unwrap().document().unwrap();
    let options = doc.query_selector_all("[role=\"option\"]").unwrap();
    assert!(options.length() >= 2, "the shapes");
    let line = (0..options.length())
        .filter_map(|at| options.item(at)?.dyn_into::<web_sys::HtmlElement>().ok())
        .find(|el| el.text_content().unwrap_or_default().contains("Line"))
        .expect("a line");
    line.click();
    settle().await;
    let shape = SeriesChange::Look(SeriesSetting::Shape(Some(SeriesShape::Line)));
    assert_eq!(page.taken(), series(1, shape));
}

/// `CHART-063`: the ends of an axis are typed, refused with their reason,
/// and automatic again once emptied.
#[wasm_bindgen_test]
async fn the_ends_of_an_axis_are_typed_and_emptied() {
    let page = Page::over(Some(shown())).await;
    let main = |setting| set(ChartSetting::Axis(AxisRole::Main, setting));
    let ten = ambre_core::Bounded::new(10.0);
    let sent = page.write("Maximum", "10").await;
    assert_eq!(sent, main(AxisSetting::Highest(ten)));
    page.edit(|chart| chart.facts.choices.look.main.highest = ten)
        .await;
    assert!(page.write("Minimum", "20").await.is_empty());
    assert!(page.shows("The minimum stays under the maximum."));
    let sent = page.write("Maximum", "").await;
    assert_eq!(sent, main(AxisSetting::Highest(None)));
}

/// `TRAME-UI-332`: a value that comes back builds no control again, so the
/// field a user fills keeps the focus.
#[wasm_bindgen_test]
async fn a_new_value_keeps_the_controls_in_place() {
    let page = Page::over(Some(shown())).await;
    let title = page.named("Title");
    title.focus().unwrap();
    page.edit(|chart| {
        chart.facts.choices.look.legend = LegendPlace::Right;
        chart.facts.choices.look.main.highest = ambre_core::Bounded::new(4.0);
        chart.facts.built = "Columns.".to_owned();
    })
    .await;
    assert!(page.named("Title").is_same_node(Some(&title)));
    let doc = web_sys::window().unwrap().document().unwrap();
    assert!(title.is_same_node(doc.active_element().as_deref()));
}

/// `TRAME-UI-332`: the slider of the gap writes its last place.
#[wasm_bindgen_test]
async fn the_slider_of_the_gap_writes_its_place() {
    let page = Page::over(Some(shown())).await;
    let slider: web_sys::HtmlInputElement = page.named("Bar gap").dyn_into().unwrap();
    slider.set_value("0");
    slider
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
    wait(400).await;
    let gap = ambre_core::Bounded::new(0).unwrap();
    assert_eq!(page.taken(), set(ChartSetting::Gap(gap)));
}

/// `CHART-064`: the panel of a pie over two series names the one it draws.
#[wasm_bindgen_test]
async fn the_panel_of_a_pie_says_what_it_draws() {
    let mut chart = shown();
    let page = Page::over(Some(chart.clone())).await;
    let words = "A pie draws one series: Units.";
    assert!(!page.shows(words));
    chart.facts.choices.look.kind = ChartKind::Pie;
    page.data
        .object
        .set(Some(ObjectPanel::Chart(Box::new(chart))));
    settle().await;
    assert!(page.shows(words));
}

/// `TRAME-UI-332`: the eight kinds stand in two rows, with a line between two
/// kinds and none at the edge of the bar.
#[wasm_bindgen_test]
async fn the_bar_of_the_kinds_has_a_line_between_two_kinds_alone() {
    let window = web_sys::window().unwrap();
    let doc = window.document().unwrap();
    let sheet = doc.create_element("style").unwrap();
    let styles = include_str!("../../ambre-app/styles.css");
    let tokens = include_str!("../../ambre-canvas/src/theme.css");
    sheet.set_text_content(Some(&format!("{tokens}\n{styles}")));
    doc.head().unwrap().append_child(&sheet).unwrap();
    let page = Page::over(Some(shown())).await;
    let kinds = page
        .root
        .query_selector_all(".ambre-chart-kinds .ambre-segments > button")
        .unwrap();
    assert_eq!(kinds.length(), 8);
    for at in 0..8 {
        let kind: web_sys::Element = kinds.item(at).unwrap().dyn_into().unwrap();
        let style = window.get_computed_style(&kind).unwrap().unwrap();
        let line = |side: &str| style.get_property_value(side).unwrap() == "solid";
        assert_eq!(line("border-left-style"), at % 4 != 0, "kind {at}");
        assert_eq!(line("border-top-style"), at >= 4, "kind {at}");
    }
    sheet.remove();
}

/// `TRAME-UI-335`: the panel deletes the chart through its command.
#[wasm_bindgen_test]
async fn the_panel_deletes_the_chart() {
    let page = Page::over(Some(shown())).await;
    let delete = ambre_trame::ui::commands::DELETE_CHART;
    let marker = ambre_chrome::commands::Reach::Command(delete).marker();
    let button: web_sys::HtmlElement = page
        .root
        .query_selector(&format!("[data-reach=\"{marker}\"]"))
        .unwrap()
        .expect("the button")
        .dyn_into()
        .unwrap();
    button.click();
    settle().await;
    assert_eq!(page.ran.get_untracked(), [delete]);
}

/// `TRAME-UI-376`: the bar of the selected chart shows its declared entries in
/// order, with the kind of the chart checked. Each press sends its change. The
/// bar gives way to the one of a range.
#[wasm_bindgen_test]
async fn the_bar_of_a_chart_changes_its_kind_and_copies_it() {
    use ambre_trame::ui::commands::{COPY_CHART_PICTURE, DELETE_CHART};
    let mut page = Page::over(Some(shown())).await;
    page.root.remove();
    let (data, sent, ran) = (page.data, page.sent, page.ran);
    let at = ambre_core::Point::new(
        ambre_core::Px::<ambre_core::View>::new(400.0),
        ambre_core::Px::<ambre_core::View>::new(200.0),
    );
    let over = |over| {
        Some(panel::RangeBarAnchor {
            at,
            over,
            right: ambre_core::Px::new(4000.0),
        })
    };
    let anchor = RwSignal::new(over(panel::BarOver::Range));
    let doc = web_sys::window().unwrap().document().unwrap();
    page.root = doc.create_element("div").unwrap();
    doc.body().unwrap().append_child(&page.root).unwrap();
    StoredValue::new_local(mount_to(page.root.clone().unchecked_into(), move || {
        view! {
            <chrome::ChartBar
                anchor=anchor
                data=data
                theme=RwSignal::new(ambre_canvas::Theme::Light)
                on_data=Callback::new(move |command| {
                    if let TrameCommand::Floating { write, .. } = command {
                        sent.update(|all| all.push(write));
                    }
                })
                on_command=Callback::new(move |id| ran.update(|all| all.push(id)))
            />
        }
    }));
    settle().await;
    let bar = || page.root.query_selector(".ambre-format-bar").unwrap();
    assert!(bar().is_none(), "the bar of a range stands there");
    let top = || {
        let style = bar().unwrap().get_attribute("style").unwrap();
        let top = style.split("top:").nth(1).unwrap();
        let top = top.split("px").next().unwrap().trim();
        top.parse::<f64>().unwrap()
    };
    anchor.set(over(panel::BarOver::ChartTop));
    settle().await;
    let above = top();
    anchor.set(over(panel::BarOver::ChartFoot));
    settle().await;
    assert!(top() > above + 40.0, "{} is not below {above}", top());

    // A panel that begins beside the anchor is not covered (`CHROME-705`).
    let side = 500.0;
    let mut beside = over(panel::BarOver::ChartFoot).unwrap();
    beside.right = ambre_core::Px::new(side);
    anchor.set(Some(beside));
    settle().await;
    let edge = bar().unwrap().get_bounding_client_rect().right();
    assert!(edge <= f64::from(side), "the bar ends at {edge}");

    let markers = ambre_chrome::reach_markers(&page.root);
    let mut left = markers.iter();
    for entry in ambre_trame::ui::chart_commands::CHART_BAR {
        assert!(left.any(|m| entry.matches_marker(m)), "{entry:?}");
    }
    let checked = |name: &str| page.named(name).get_attribute("aria-checked");
    assert_eq!(checked("Columns").as_deref(), Some("true"));
    let lines = ChartSetting::Kind(ChartKind::Lines);
    assert_eq!(page.press("Lines").await, set(lines));
    page.press("Copy as a picture").await;
    page.press("Delete the chart").await;
    assert_eq!(ran.get_untracked(), [COPY_CHART_PICTURE, DELETE_CHART]);
}

/// `TRAME-UI-377`: on a phone, the quick sheet over a chart lists the entries
/// of its bar, and none that acts on a cell.
#[wasm_bindgen_test]
fn the_quick_sheet_of_a_chart_names_no_cell() {
    let owner = Owner::new();
    owner.set();
    let data = chrome::DataSignals::new();
    let entries = chrome::quick_entries(StyleState::new(), data);
    let reaches = || -> Vec<_> { entries.get_untracked().iter().map(|e| e.reach).collect() };
    let cells = reaches();
    let lone = RwSignal::new(panel::PanelSelection::default());
    assert_eq!(
        chrome::selection_held(lone, data),
        ambre_chrome::Selection::Empty
    );
    data.object.set(chart(shown()));
    assert_eq!(
        chrome::selection_held(lone, data),
        ambre_chrome::Selection::Held
    );
    assert_eq!(reaches(), ambre_trame::ui::chart_commands::CHART_BAR);
    data.object.set(None);
    assert_eq!(reaches(), cells);
    owner.cleanup();
}

/// `CHROME-209`: each row of the menu of a chart is a control of its panel, so
/// the foot of the menu says the truth.
#[wasm_bindgen_test]
async fn each_row_of_the_chart_menu_is_a_control_of_the_panel() {
    let page = Page::over(Some(shown())).await;
    let markers = ambre_chrome::reach_markers(&page.root);
    for &id in ambre_trame::ui::chart_commands::CHART_MENU {
        let row = ambre_chrome::commands::Reach::Command(id);
        assert!(markers.iter().any(|m| row.matches_marker(m)), "{id:?}");
    }
}

/// `TRAME-UI-412`: the panel of a picture shows its two sides, which nobody
/// types, and writes its description. A new size keeps the field in place.
#[wasm_bindgen_test]
async fn the_panel_of_a_picture_writes_its_description() {
    let page = Page::showing(Some(picture(""))).await;
    let field = |name: &str| -> web_sys::HtmlInputElement { page.named(name).dyn_into().unwrap() };
    let (width, height) = (field("Width"), field("Height"));
    assert_eq!(
        (width.value(), height.value()),
        ("300 px".into(), "200 px".into())
    );
    assert!(width.read_only() && height.read_only());
    let described = vec![FloatingWrite::Describe {
        id: Id::from_text("picture-1".to_owned()),
        text: "The front of the shop".to_owned(),
    }];
    let sent = page.write("Description", " The front of the shop ").await;
    assert_eq!(sent, described);

    let said = field("Description");
    let ObjectPanel::Picture(mut wider) = picture("The front of the shop") else {
        panic!("a picture");
    };
    wider.size.width = Px::<Doc>::new(420.0);
    page.data.object.set(Some(ObjectPanel::Picture(wider)));
    settle().await;
    assert_eq!(width.value(), "420 px");
    assert!(said.is_same_node(Some(&field("Description"))));
    assert_eq!(said.value(), "The front of the shop");
}

/// `TRAME-UI-411`: each command of a picture is a button of its panel, so the
/// foot of the menu says the truth. The quick sheet of a phone shows its bar.
#[wasm_bindgen_test]
async fn each_command_of_a_picture_is_a_control_of_its_panel() {
    let page = Page::showing(Some(picture(""))).await;
    let markers = ambre_chrome::reach_markers(&page.root);
    for &id in PICTURE_ACTS {
        let row = ambre_chrome::commands::Reach::Command(id);
        assert!(markers.iter().any(|m| row.matches_marker(m)), "{id:?}");
    }
    let entries = chrome::quick_entries(StyleState::new(), page.data);
    let reaches: Vec<_> = entries.get_untracked().iter().map(|e| e.reach).collect();
    assert_eq!(reaches, PICTURE_BAR);
}
