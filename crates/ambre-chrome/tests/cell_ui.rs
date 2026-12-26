//! Wasm tier: the shared cell controls hand their application one neutral
//! edit per pick (`ambre-spec-cell-controls.md` section 2, the mapping).
//!
//! Each test mounts one control with a sink of edits, presses it as a person
//! would, and reads the edits the sink holds.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_chrome::Availability;
use ambre_chrome::cell::{
    BorderGrid, CellEdit, CellHAlignBar, CellVAlignBar, MergeGesture, MergeSplit,
};
use ambre_chrome::commands::{Command, Home, Reach};
use ambre_core::{
    BorderLine, BorderPen, BorderPreset, Categories, CellHAlign, CellVAlign, Commands, Properties,
    Rgb, StaticKey,
};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// A command of the merge split, by its title alone.
const fn merge_command(id: &'static str, en: &'static str) -> Command {
    Command {
        id: StaticKey::<Commands>::new(id),
        title: ambre_commands::TitleWords { en, fr: en },
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: StaticKey::<Categories>::new("cell"),
        home: Home::ContextPanel,
        description: None,
    }
}

static MERGE: Command = merge_command("t.merge", "Merge cells");
static ACROSS: Command = merge_command("t.merge.across", "Merge across");
static DOWN: Command = merge_command("t.merge.down", "Merge down");
static UNMERGE: Command = merge_command("t.unmerge", "Unmerge");

/// No icon for a command of the test.
fn no_icon(_: &Command) -> Option<icondata::Icon> {
    None
}

fn document() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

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

/// Click the element `sel` names under `root`.
fn click(root: &web_sys::Element, sel: &str) {
    let element: web_sys::HtmlElement = root
        .query_selector(sel)
        .unwrap()
        .expect(sel)
        .dyn_into()
        .unwrap();
    element.click();
}

/// A sink that keeps each edit a control hands.
fn sink() -> (RwSignal<Vec<CellEdit>>, Callback<CellEdit>) {
    let edits = RwSignal::new(Vec::new());
    (
        edits,
        Callback::new(move |edit| edits.update(|all| all.push(edit))),
    )
}

/// `CHROME-646`, `CHROME-648`, `CHROME-649`: a preset hands one borders edit
/// that carries the line and the colour the pen lists show, and nothing else.
#[wasm_bindgen_test]
async fn a_preset_hands_one_borders_edit_with_the_pen_the_row_shows() {
    let (edits, on_edit) = sink();
    let line = RwSignal::new(BorderLine::Dashed);
    let colour = RwSignal::new(Some(Rgb::from_bits(0xC0_3020)));
    let root = mount_in_container(move || {
        view! { <BorderGrid line=line colour=colour on_edit=on_edit /> }
    });
    leptos::task::tick().await;
    click(&root, "[data-cell-part=\"borders\"] > button");
    leptos::task::tick().await;
    click(&root, "button[aria-label=\"Outer borders\"]");
    assert_eq!(
        edits.get_untracked(),
        [CellEdit::Borders {
            preset: BorderPreset::Outline,
            pen: BorderPen {
                line: BorderLine::Dashed,
                colour: Some(Rgb::from_bits(0xC0_3020)),
            },
        }]
    );
    // A pen picked after the first preset reaches the next one.
    line.set(BorderLine::Double);
    colour.set(None);
    click(&root, "[data-cell-part=\"borders\"] > button");
    leptos::task::tick().await;
    click(&root, "button[aria-label=\"Top border\"]");
    assert_eq!(
        edits.get_untracked().last(),
        Some(&CellEdit::Borders {
            preset: BorderPreset::Top,
            pen: BorderPen {
                line: BorderLine::Double,
                colour: None,
            },
        })
    );
    root.remove();
}

/// `CHROME-648`, `CHROME-649`: each alignment bar hands one edit of its own
/// axis. The merge split hands the gesture of the part pressed, never the
/// command behind its face.
#[wasm_bindgen_test]
async fn each_pick_hands_one_edit_of_the_property_its_control_names() {
    const OFFERED: [CellHAlign; 4] = [
        CellHAlign::Left,
        CellHAlign::Centre,
        CellHAlign::Right,
        CellHAlign::Justify,
    ];
    let (edits, on_edit) = sink();
    let reach = Reach::Property(StaticKey::<Properties>::new("t.align"));
    let root = mount_in_container(move || {
        view! {
            <CellHAlignBar
                label="Alignment"
                offered=&OFFERED
                shown=Signal::stored(CellHAlign::Left)
                on_edit=on_edit
                reach=reach
            />
            <CellVAlignBar
                label="Vertical"
                shown=Signal::stored(CellVAlign::Top)
                on_edit=on_edit
                reach=reach
            />
            <MergeSplit
                main=&MERGE
                options=vec![
                    (&ACROSS, MergeGesture::Across),
                    (&DOWN, MergeGesture::Down),
                    (&UNMERGE, MergeGesture::Unmerge),
                ]
                icon_of=no_icon
                availability=Signal::stored(Availability::Enabled)
                arrow=Signal::stored(Availability::Enabled)
                on_edit=on_edit
            />
        }
    });
    leptos::task::tick().await;
    click(
        &root,
        "[data-cell-part=\"h-align\"] button[aria-label=\"Justify\"]",
    );
    click(
        &root,
        "[data-cell-part=\"v-align\"] button[aria-label=\"Align middle\"]",
    );
    click(&root, "[data-cell-part=\"merge\"] > button:first-of-type");
    click(
        &root,
        "[data-cell-part=\"merge\"] button[aria-label=\"Merge options\"]",
    );
    leptos::task::tick().await;
    click(
        &root,
        "[data-cell-part=\"merge\"] .ambre-split-item:nth-child(2)",
    );
    assert_eq!(
        edits.get_untracked(),
        [
            CellEdit::HAlign(CellHAlign::Justify),
            CellEdit::VAlign(CellVAlign::Middle),
            CellEdit::Merge(MergeGesture::Merge),
            CellEdit::Merge(MergeGesture::Down),
        ]
    );
    root.remove();
}
