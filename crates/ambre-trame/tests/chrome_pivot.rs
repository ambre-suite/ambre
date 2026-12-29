//! The pivot table section of the panel in a real page: each control sends
//! its command, from the press or the key a user makes. What a command does to
//! the document is a host test (`logic::pivot::live::tests`).
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
use ambre_core::id::{Id, Sheet};
use ambre_core::index::Pos;
use ambre_core::{Count, Validated};
use ambre_trame::chrome::{self, StyleState};
use ambre_trame::message::{
    CellPos, CellRect, ColumnHolds, LabelKept, PivotArea, PivotBlocker, PivotColumnView,
    PivotFigure, PivotLabel, PivotLabelView, PivotLabels, PivotPlace, PivotShare, PivotSheet,
    PivotSource, PivotStanding, PivotTotals, PivotValueView, PivotView, PivotWrite, SheetName,
    SheetTab, SourceGrows, TrameCommand,
};
use ambre_trame::ui::panel;
use ambre_trame::ui::pivot_form_state::Msg;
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

fn rect(r0: u32, c0: u32, r1: u32, c1: u32) -> CellRect {
    CellRect::spanning(
        CellPos::new(Pos::new(r0), Pos::new(c0)),
        CellPos::new(Pos::new(r1), Pos::new(c1)),
    )
}

fn source() -> PivotSource {
    PivotSource {
        sheet: Id::from_text("s0".to_owned()),
        range: rect(0, 0, 12, 1),
        grows: SourceGrows::Under,
    }
}

/// The sum of the amounts, in `D1:E3` of the sheet on screen.
fn table() -> PivotView {
    let column = |key: &str, title: &str, holds| PivotColumnView {
        id: Id::from_text(key.to_owned()),
        title: title.to_owned(),
        holds,
    };
    PivotView {
        id: Id::from_text("p".to_owned()),
        corner: CellPos::ORIGIN,
        standing: PivotStanding::Over(rect(0, 0, 2, 1)),
        source: Some(source()),
        columns: vec![
            column("region", "Region", ColumnHolds::Texts),
            column("amount", "Amount", ColumnHolds::Numbers),
        ],
        rows: Vec::new(),
        across: Vec::new(),
        values: vec![PivotValueView {
            id: Id::from_text("v".to_owned()),
            column: Id::from_text("amount".to_owned()),
            figure: PivotFigure::Sum,
            share: PivotShare::Off,
        }],
        filtered: Vec::new(),
        totals: PivotTotals::Shown,
        unread: None,
    }
}

/// A mounted panel, and what its controls sent.
struct Page {
    owner: Owner,
    root: web_sys::Element,
    data: chrome::DataSignals,
    sent: RwSignal<Vec<PivotWrite>>,
}

impl Page {
    async fn over(tables: Vec<PivotView>) -> Self {
        let owner = Owner::new();
        owner.set();
        let data = chrome::DataSignals::new();
        let sent = RwSignal::new(Vec::new());
        let doc = web_sys::window().unwrap().document().unwrap();
        let root = doc.create_element("div").unwrap();
        doc.body().unwrap().append_child(&root).unwrap();
        StoredValue::new_local(mount_to(root.clone().unchecked_into(), move || {
            let content = chrome::trame_panel(chrome::TramePanelSignals {
                style: StyleState::new(),
                theme: RwSignal::new(ambre_canvas::Theme::Light),
                on_command: Callback::new(|_| {}),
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
                    if let TrameCommand::Pivot { write } = command {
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
        };
        settle().await;
        data.sheets.set(vec![SheetTab {
            id: Id::from_text("s0".to_owned()),
            name: SheetName::new("Orders").unwrap(),
        }]);
        page.tell(Msg::Listed(PivotSheet { tables, made: None }))
            .await;
        page
    }

    async fn tell(&self, msg: Msg) {
        let sheets = self.data.sheets.get_untracked();
        self.data.pivot.update(|state| {
            state.update(msg, &sheets);
        });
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

    /// Press `name`, and take the one write it sent.
    async fn press(&self, name: &str) -> Option<PivotWrite> {
        self.named(name).click();
        settle().await;
        self.sent.try_update(Vec::pop).unwrap()
    }

    /// Open the list `name`, and pick the choice `choice` of it.
    async fn pick(&self, name: &str, choice: &str) -> Option<PivotWrite> {
        // Each list of the page holds its choices, open or not.
        let trigger = self.named(name);
        trigger.click();
        settle().await;
        let list = trigger.parent_element().unwrap();
        let choices = list.query_selector_all("[role=\"option\"]").unwrap();
        let choice = (0..choices.length())
            .filter_map(|at| choices.item(at)?.dyn_into::<web_sys::HtmlElement>().ok())
            .find(|el| el.text_content().as_deref().map(str::trim) == Some(choice))
            .unwrap_or_else(|| panic!("no choice is called {choice}"));
        choice.click();
        settle().await;
        self.sent.try_update(Vec::pop).unwrap()
    }

    /// Type `text` in the field `name`, then leave it.
    async fn write(&self, name: &str, text: &str) -> Option<PivotWrite> {
        let field: web_sys::HtmlInputElement = self.named(name).dyn_into().unwrap();
        field.set_value(text);
        for event in ["input", "change"] {
            let event = web_sys::Event::new(event).unwrap();
            field.dispatch_event(&event).unwrap();
        }
        settle().await;
        self.sent.try_update(Vec::pop).unwrap()
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        self.owner.cleanup();
        self.root.remove();
    }
}

/// `PIVOT-022`: the section shows over a table alone, before the format of
/// its cells.
#[wasm_bindgen_test]
async fn the_section_stands_first_over_a_table_alone() {
    let page = Page::over(Vec::new()).await;
    assert!(!page.shows("Delete the pivot table"));
    let tables = vec![table()];
    page.tell(Msg::Listed(PivotSheet { tables, made: None }))
        .await;
    let first = page.root.query_selector(".ambre-ctx-section").unwrap();
    let first = first.and_then(|section| section.get_attribute("data-section"));
    assert_eq!(first.as_deref(), Some(panel::PIVOT.as_str()));
    assert!(page.shows("Number"));
}

/// `PIVOT-019`: the form proposes the filled cells and makes the table on a
/// new sheet or at a cell. It names a text that is no cell.
#[wasm_bindgen_test]
async fn the_form_makes_a_table_of_the_source_it_proposes() {
    let page = Page::over(Vec::new()).await;
    page.tell(Msg::InsertPressed).await;
    page.tell(Msg::Proposed(Some(source()))).await;
    let field: web_sys::HtmlInputElement = page.named("Source").dyn_into().unwrap();
    assert_eq!(field.value(), "Orders!A1:B13");
    assert!(matches!(
        page.press("Create").await,
        Some(PivotWrite::Make { source: made, place: PivotPlace::NewSheet(_) }) if made == source()
    ));
    page.write("Source", "Nowhere!A1").await;
    assert!(page.press("Create").await.is_none());
    assert!(page.shows("These cells do not exist"));
    page.write("Source", "A1:B4").await;
    let radios = page
        .root
        .query_selector_all("[type=\"radio\"][name=\"ambre-trame-pivot-place\"]");
    let at_a_cell: web_sys::HtmlElement = radios.unwrap().item(1).unwrap().dyn_into().unwrap();
    at_a_cell.click();
    settle().await;
    page.write("Cell", "D2").await;
    assert!(matches!(
        page.press("Create").await,
        Some(PivotWrite::Make { source, place: PivotPlace::At(_, at) })
            if source.range == rect(0, 0, 3, 1) && at == rect(1, 3, 1, 3).top_left
    ));
    page.press("Cancel").await;
    assert!(!page.shows("On a new sheet"));
}

/// `PIVOT-022`: each control of the section sends its own write.
#[wasm_bindgen_test]
async fn each_control_writes_its_setting() {
    let page = Page::over(vec![table()]).await;
    assert!(matches!(
        page.pick("Add a column to Rows", "Region").await,
        Some(PivotWrite::AddField {
            area: PivotArea::Rows,
            ..
        })
    ));
    assert!(matches!(
        page.pick("Add a column to Columns", "Region").await,
        Some(PivotWrite::AddField {
            area: PivotArea::Columns,
            ..
        })
    ));
    assert!(matches!(
        page.pick("Figure of Amount", "Average").await,
        Some(PivotWrite::SetValue {
            figure: PivotFigure::Average,
            share: PivotShare::Off,
            ..
        })
    ));
    assert!(matches!(
        page.press("Totals").await,
        Some(PivotWrite::Totals {
            totals: PivotTotals::Hidden,
            ..
        })
    ));
    assert!(matches!(
        page.press("Remove Amount").await,
        Some(PivotWrite::RemoveValue { .. })
    ));
    assert!(matches!(
        page.write("Source", "A1:B4").await,
        Some(PivotWrite::Source { source, .. }) if source.range == rect(0, 0, 3, 1)
    ));
    assert!(matches!(
        page.press("Delete the pivot table").await,
        Some(PivotWrite::Remove { .. })
    ));
}

/// `PIVOT-022`: a filter shows the labels of its column, and a box leaves one
/// out.
#[wasm_bindgen_test]
async fn a_filter_shows_its_labels() {
    let page = Page::over(vec![table()]).await;
    page.pick("Add a column to Filters", "Region").await;
    page.tell(Msg::Labels(PivotLabels {
        pivot: Id::from_text("p".to_owned()),
        column: Id::from_text("region".to_owned()),
        labels: vec![PivotLabelView {
            label: PivotLabel::Text("North".to_owned()),
            text: "North".to_owned(),
            kept: LabelKept::Kept,
        }],
    }))
    .await;
    assert!(matches!(
        page.press("North").await,
        Some(PivotWrite::Keep {
            kept: LabelKept::LeftOut,
            ..
        })
    ));
    assert!(matches!(
        page.press("Remove the filter on Region").await,
        Some(PivotWrite::KeepAll { .. })
    ));
}

/// `PIVOT-013`: a stopped table names what is in the way. A filled cell alone
/// has a button that empties it.
#[wasm_bindgen_test]
async fn a_stopped_table_names_what_is_in_the_way() {
    let mut stopped = table();
    let blocked = |by| PivotStanding::Blocked {
        at: CellPos::new(Pos::new(3), Pos::new(2)),
        by,
        needs: rect(0, 0, 6, 2),
    };
    stopped.standing = blocked(PivotBlocker::FilledCell);
    let page = Page::over(vec![stopped.clone()]).await;
    assert!(page.shows("C4 is in the way. The table needs A1:C7."));
    assert!(matches!(
        page.press("Empty C4").await,
        Some(PivotWrite::MakeRoom { .. })
    ));
    stopped.standing = blocked(PivotBlocker::MergedCells);
    let tables = vec![stopped];
    page.tell(Msg::Listed(PivotSheet { tables, made: None }))
        .await;
    assert!(page.shows("The merged cells at C4 are in the way."));
    assert!(!page.shows("Empty C4"));
}
