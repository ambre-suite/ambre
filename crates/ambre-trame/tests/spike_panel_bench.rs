//! Throwaway bench of the spike `claude/spike-leptos-0-9`: the run-time cost of
//! the Trame context panel under one leptos version. Never merged.
//!
//! Each round mounts `PANELS` full Trame context panels, then drives every
//! selection through the two changes the budgets spec measures:
//!
//! * a lone cell becomes a range and back, so the sections change;
//! * an arrow move between two lone cells, so the values change.
//!
//! Each change sets every selection, then waits one `tick` of the scheduler, so
//! a figure counts one pass of the scheduler per step. Round 0 is cold; the
//! growth of the wasm memory is read over it. The figures are per panel.
//!
//! Run: `cargo test --profile wasm-release --target wasm32-unknown-unknown
//! -p ambre-trame --test spike_panel_bench -- --nocapture` under the
//! environment of `just test-wasm`.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a throwaway bench asserts by panicking"
)]

use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
use ambre_core::id::{Id, Sheet};
use ambre_core::index::Pos;
use ambre_trame::chrome::{self, StyleState};
use ambre_trame::message::{CellPos, SheetName, SheetTab};
use ambre_trame::ui::panel::PanelSelection;
use leptos::mount::mount_to;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

const PANELS: usize = 200;
const ROUNDS: usize = 7;

fn now() -> f64 {
    let perf = js_sys::Reflect::get(&js_sys::global(), &"performance".into()).unwrap();
    let f: js_sys::Function = js_sys::Reflect::get(&perf, &"now".into())
        .unwrap()
        .dyn_into()
        .unwrap();
    f.call0(&perf).unwrap().as_f64().unwrap()
}

fn memory_bytes() -> f64 {
    let mem = wasm_bindgen::memory();
    let buf = js_sys::Reflect::get(&mem, &"buffer".into()).unwrap();
    js_sys::Reflect::get(&buf, &"byteLength".into())
        .unwrap()
        .as_f64()
        .unwrap()
}

fn lone(row: u32) -> PanelSelection {
    PanelSelection {
        reference: ambre_core::Validated::new(if row == 1 { "B2" } else { "B3" }),
        cells: ambre_core::Count::new(1),
        active: CellPos::new(Pos::new(row), Pos::new(1)),
        ..Default::default()
    }
}

fn range() -> PanelSelection {
    PanelSelection {
        reference: ambre_core::Validated::new("B2:D5"),
        cells: ambre_core::Count::new(12),
        active: CellPos::new(Pos::new(1), Pos::new(1)),
        ..Default::default()
    }
}

fn mount_panel(selection: RwSignal<PanelSelection>) -> web_sys::Element {
    let document = web_sys::window().unwrap().document().unwrap();
    let container = document.create_element("div").unwrap();
    document.body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    let handle = mount_to(target, move || {
        let content = chrome::trame_panel(chrome::TramePanelSignals {
            style: StyleState::new(),
            theme: RwSignal::new(ambre_canvas::Theme::Dark),
            on_command: Callback::new(|_| {}),
            on_style: Callback::new(|_| {}),
            on_link: Callback::new(|_| {}),
            selection,
            sheet: RwSignal::new(None),
            sheets: RwSignal::new(vec![SheetTab {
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
    StoredValue::new_local(handle);
    container
}

async fn set_all(selections: &[RwSignal<PanelSelection>], value: &PanelSelection) {
    for s in selections {
        s.set(value.clone());
    }
    leptos::task::tick().await;
}

#[wasm_bindgen_test]
async fn panel_bench() {
    let mut rows = Vec::new();
    for round in 0..ROUNDS {
        let owner = Owner::new();
        owner.set();
        let mem0 = memory_bytes();
        let selections: Vec<_> = (0..PANELS).map(|_| RwSignal::new(lone(1))).collect();
        let t0 = now();
        let containers: Vec<_> = selections.iter().map(|s| mount_panel(*s)).collect();
        let mount = (now() - t0) / PANELS as f64;
        let mem_growth = memory_bytes() - mem0;
        let nodes = containers[0].query_selector_all("*").unwrap().length();

        let t1 = now();
        set_all(&selections, &range()).await;
        set_all(&selections, &lone(1)).await;
        let sections = (now() - t1) / PANELS as f64;

        let t2 = now();
        set_all(&selections, &lone(2)).await;
        set_all(&selections, &lone(1)).await;
        // Two arrow moves: a figure counts one.
        let arrow = (now() - t2) / PANELS as f64 / 2.0;

        console_log!(
            "SPIKE round={round} nodes={nodes} mount_ms={mount:.3} sections_ms={sections:.3} arrow_us={:.2} mem_growth_kb={:.0}",
            arrow * 1000.0,
            mem_growth / 1024.0
        );
        rows.push((mount, sections, arrow));
        for c in &containers {
            c.remove();
        }
        owner.clone().unset();
        drop(owner);
    }
    let median = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let warm = &rows[1..];
    console_log!(
        "SPIKE warm-median mount_ms={:.3} sections_ms={:.3} arrow_us={:.2}",
        median(warm.iter().map(|r| r.0).collect()),
        median(warm.iter().map(|r| r.1).collect()),
        median(warm.iter().map(|r| r.2).collect()) * 1000.0
    );
}
