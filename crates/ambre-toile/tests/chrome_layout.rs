//! The Layout section of the board's panel (`toile-auto-layout`).
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
use ambre_commands::Reach;
use ambre_core::id::{Element, Id};
use ambre_core::{Board, Properties, Px, Radians, StaticKey};
use ambre_toile::chrome::{DeckSignals, ToilePanelSignals, toile_panel};
use ambre_toile::message::{
    Align, AutoLayout, Direction, ElementKind, LayoutEdit, PlacedBy, Sizing,
};
use ambre_toile::ui::PanelState;
use ambre_toile::ui::layout::FrameLayout;
use ambre_toile::ui::panel::{self, PanelEdit, Placement};
use ambre_toile::ui::style::{StyleModel, Styled};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

type Edits = RwSignal<Vec<PanelEdit>>;

fn id() -> Id<Element> {
    Id::from_text("f".to_owned())
}

/// One selected element: a frame with `rule`, or a card that `placed_by`
/// places.
fn one(layout: Option<Option<AutoLayout>>, placed_by: PlacedBy) -> StyleModel {
    StyleModel {
        chart: None,
        base: ambre_toile::message::ElementStyle::default(),
        mixed: Default::default(),
        on: Styled::Elements(vec![id()]),
        placement: Some(Placement {
            id: id(),
            frame: kurbo::Rect::new(10.0, 20.0, 110.0, 70.0),
            rotation: Radians::new(0.0),
            placed_by,
        }),
        lone: Some(panel::Lone {
            kind: ElementKind::Frame,
            text: String::new(),
        }),
        kinds: vec![ElementKind::Frame],
        drawn_size: None,
        text: None,
        wire: None,
        marks: Default::default(),
        locks: ambre_toile::ui::menu::LockMix::Unlocked,
        layout: layout.map(|rule| FrameLayout { id: id(), rule }),
        combines: ambre_toile::ui::combine::Combinable::No,
    }
}

fn panel_of(model: RwSignal<Option<StyleModel>>, edits: Edits) -> web_sys::Element {
    let deck = DeckSignals {
        panel: RwSignal::new(PanelState::Closed),
        view: RwSignal::default(),
        intent: RwSignal::new(None),
        show_bar: RwSignal::default(),
        show_intent: RwSignal::new(None),
        motion: RwSignal::default(),
        presenter_view: RwSignal::new(PanelState::Closed),
        notes: RwSignal::new(None),
        pictures: RwSignal::default(),
    };
    let document = web_sys::window().unwrap().document().unwrap();
    let root = document.create_element("div").unwrap();
    document.body().unwrap().append_child(&root).unwrap();
    let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
    let view = move || {
        let content = toile_panel(ToilePanelSignals {
            model,
            scope: RwSignal::default(),
            on_command: Callback::new(|_| ()),
            edits,
            board: RwSignal::default(),
            deck,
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
    };
    StoredValue::new_local(mount_to(target, view));
    root
}

fn control(root: &web_sys::Element, of: StaticKey<Properties>) -> Option<web_sys::Element> {
    let marker = Reach::Property(of).marker();
    root.query_selector(&format!("[data-reach=\"{marker}\"]"))
        .unwrap()
}

/// The seat of the row of `of` that `label` names.
fn seat(root: &web_sys::Element, of: StaticKey<Properties>, label: &str) -> web_sys::HtmlElement {
    let row = control(root, of).expect("the row shows");
    let seats = row.query_selector_all("button").unwrap();
    (0..seats.length())
        .filter_map(|i| seats.item(i)?.dyn_into::<web_sys::HtmlElement>().ok())
        .find(|b| {
            b.get_attribute("aria-label").as_deref() == Some(label)
                || b.text_content().is_some_and(|t| t.trim() == label)
        })
        .expect("the seat shows")
}

fn picked(seat: &web_sys::HtmlElement) -> bool {
    seat.get_attribute("aria-checked").as_deref() == Some("true")
}

/// `TOILE-UI-572`: a frame with free places offers the direction alone. A
/// press on a direction writes it, and Free places takes it back.
#[wasm_bindgen_test]
async fn a_press_on_a_direction_lays_the_frame_out() {
    Owner::new().set();
    let edits: Edits = RwSignal::new(Vec::new());
    let model = RwSignal::new(Some(one(Some(None), PlacedBy::User)));
    let root = panel_of(model, edits);
    leptos::task::tick().await;
    assert!(picked(&seat(&root, panel::LAYOUT, "Free places")));
    assert!(control(&root, panel::LAYOUT_SIZE).is_none());
    for (label, direction) in [
        ("In a row", Some(Direction::Horizontal)),
        ("In a column", Some(Direction::Vertical)),
        ("In rows that wrap", Some(Direction::Wrap)),
        ("Free places", None),
    ] {
        // Another press first: the seat the frame holds may write nothing.
        let held = direction.map_or(Some(AutoLayout::new(Direction::Wrap)), |_| None);
        model.set(Some(one(Some(held), PlacedBy::User)));
        leptos::task::tick().await;
        seat(&root, panel::LAYOUT, label).click();
        let write = PanelEdit::Layout(id(), LayoutEdit::Direction(direction));
        assert_eq!(edits.get_untracked(), [write], "{label}");
        edits.set(Vec::new());
        model.set(Some(one(
            Some(direction.map(AutoLayout::new)),
            PlacedBy::User,
        )));
        leptos::task::tick().await;
        assert!(picked(&seat(&root, panel::LAYOUT, label)), "{label}");
    }
    root.remove();
}

/// `TOILE-UI-572`: each row of a laid-out frame writes its one field. The
/// alignment along the direction takes no press while no room is left.
#[wasm_bindgen_test]
async fn each_row_of_the_rule_writes_its_field() {
    Owner::new().set();
    let edits: Edits = RwSignal::new(Vec::new());
    let rule = AutoLayout::new(Direction::Horizontal);
    let model = RwSignal::new(Some(one(Some(Some(rule)), PlacedBy::User)));
    let root = panel_of(model, edits);
    leptos::task::tick().await;
    let press = |of, label: &str| {
        seat(&root, of, label).click();
        edits.try_update(std::mem::take).unwrap()
    };
    let wrote = |edit| vec![PanelEdit::Layout(id(), edit)];
    let fit = wrote(LayoutEdit::Sizing(Sizing::Hug));
    assert_eq!(press(panel::LAYOUT_SIZE, "Fit"), fit);
    let end = wrote(LayoutEdit::Align(Align::End));
    assert_eq!(press(panel::LAYOUT_ALONG, "At the end"), end);
    let across = press(panel::LAYOUT_ACROSS, "In the middle");
    let middle = LayoutEdit::Cross(ambre_toile::message::CrossAlign::Center);
    assert_eq!(across, wrote(middle));

    let field = |of| {
        let control = control(&root, of).expect("the field shows");
        let input = control.query_selector("input").unwrap().unwrap_or(control);
        input.dyn_into::<web_sys::HtmlInputElement>().unwrap()
    };
    for (of, make) in [
        (panel::LAYOUT_GAP, LayoutEdit::Gap as fn(Px<Board>) -> _),
        (panel::LAYOUT_PADDING, LayoutEdit::Padding),
    ] {
        let input = field(of);
        assert_eq!(input.value(), "16");
        input.set_value("24");
        let change = web_sys::Event::new("change");
        input.dispatch_event(&change.unwrap()).unwrap();
        let write = edits.try_update(std::mem::take).unwrap();
        assert_eq!(write, wrote(make(Px::new(24.0))));
    }

    let fits = AutoLayout {
        sizing: Sizing::Hug,
        ..rule
    };
    model.set(Some(one(Some(Some(fits)), PlacedBy::User)));
    leptos::task::tick().await;
    assert_eq!(press(panel::LAYOUT_ALONG, "At the end"), []);
    root.remove();
}

/// `TOILE-UI-578`: the panel shows the place of an element its frame lays out,
/// closed to an edit, and says how to move it. The size stays open.
#[wasm_bindgen_test]
async fn the_place_of_a_laid_out_element_takes_no_edit() {
    Owner::new().set();
    let model = RwSignal::new(Some(one(None, PlacedBy::Rule)));
    let root = panel_of(model, RwSignal::new(Vec::new()));
    leptos::task::tick().await;
    // The section starts folded.
    if control(&root, panel::X).is_none() {
        let heads = root.query_selector_all("button").unwrap();
        let head = (0..heads.length())
            .filter_map(|i| heads.item(i)?.dyn_into::<web_sys::HtmlElement>().ok())
            .find(|b| b.text_content().is_some_and(|t| t.contains("Position")));
        head.expect("the section shows").click();
        leptos::task::tick().await;
    }
    let closed = |of| {
        let control = control(&root, of).expect("the field shows");
        control.closest("fieldset:disabled").unwrap().is_some()
    };
    assert!(closed(panel::X) && closed(panel::Y));
    assert!(!closed(panel::WIDTH) && !closed(panel::HEIGHT));
    let hint = "The frame gives this element its place.";
    assert!(root.text_content().unwrap().contains(hint));
    model.set(Some(one(None, PlacedBy::User)));
    leptos::task::tick().await;
    assert!(!closed(panel::X));
    assert!(!root.text_content().unwrap().contains(hint));
    root.remove();
}
