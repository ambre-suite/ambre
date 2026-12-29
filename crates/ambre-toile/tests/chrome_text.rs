//! The controls of a text of the board, mounted in a headless browser. The
//! context panel holds some, and so does the bar over a text under edit.
//!
//! The chrome is wasm-only, so on the host target the whole file is empty.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_chrome::commands::{Reach, Reading};
use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
use ambre_core::cell::CellVAlign;
use ambre_core::id::Id;
use ambre_core::index::Len;
use ambre_core::{
    Count, OrderedStyle, Properties, StaticKey, StepDirection, TextAlign, Underline, Weight,
};
use ambre_toile::chrome::{DeckSignals, SelectionToolbar, ToilePanelSignals, toile_panel};
use ambre_toile::message::{ElementKind, ElementStyle, ListKind, LookEdit, ShapeKind, TextEdit};
use ambre_toile::ui::floatbar::FloatBar;
use ambre_toile::ui::menu::{GroupHeld, LockMix};
use ambre_toile::ui::panel;
use ambre_toile::ui::panel::PanelEdit;
use ambre_toile::ui::style::{Mix, StyleModel, Styled};
use ambre_toile::ui::text_shown::TextShown;
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// A mounted surface over one model, and the writes it sent.
struct Rig {
    root: web_sys::Element,
    model: RwSignal<Option<StyleModel>>,
    edits: RwSignal<Vec<PanelEdit>>,
}

impl Rig {
    /// Mount what `f` builds on the model and on the sink of the writes.
    async fn mount<N: IntoView + 'static>(
        model: StyleModel,
        f: impl FnOnce(RwSignal<Option<StyleModel>>, RwSignal<Vec<PanelEdit>>) -> N + 'static,
    ) -> Self {
        Owner::new().set();
        let document = web_sys::window().unwrap().document().unwrap();
        let root = document.create_element("div").unwrap();
        document.body().unwrap().append_child(&root).unwrap();
        let model = RwSignal::new(Some(model));
        let edits = RwSignal::new(Vec::new());
        let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
        StoredValue::new_local(mount_to(target, move || f(model, edits)));
        leptos::task::tick().await;
        Self { root, model, edits }
    }

    async fn panel(model: StyleModel) -> Self {
        Self::mount(model, |model, edits| {
            let content = toile_panel(ToilePanelSignals {
                model,
                scope: RwSignal::default(),
                on_command: Callback::new(|_| {}),
                edits,
                board: RwSignal::default(),
                deck: DeckSignals {
                    panel: RwSignal::new(ambre_toile::ui::PanelState::Closed),
                    view: RwSignal::default(),
                    intent: RwSignal::new(None),
                    show_bar: RwSignal::default(),
                    show_intent: RwSignal::new(None),
                    motion: RwSignal::default(),
                    presenter_view: RwSignal::new(ambre_toile::ui::PanelState::Closed),
                    notes: RwSignal::new(None),
                    pictures: RwSignal::default(),
                },
                stats: RwSignal::new(None),
                theme: RwSignal::new(ambre_canvas::Theme::Light),
            });
            let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
            view! {
                <ContextPanel
                    prefs=prefs
                    title=content.title
                    subtitle=content.subtitle
                    sections=content.sections
                    cover=RwSignal::default()
                />
            }
        })
        .await
    }

    async fn bar(model: StyleModel) -> Self {
        Self::mount(model, |model, edits| {
            let bar = RwSignal::new(Some(FloatBar {
                at: ambre_core::Point::new(ambre_core::Px::new(200.0), ambre_core::Px::new(100.0)),
                count: Count::new(1),
                groups: GroupHeld::NoGroup,
                locks: LockMix::Unlocked,
                fill: None,
                mixed: Default::default(),
                lead: None,
            }));
            view! {
                <SelectionToolbar
                    bar=bar
                    model=model
                    on_command=Callback::new(|_| {})
                    edits=edits
                    cover=RwSignal::default()
                />
            }
        })
        .await
    }

    /// The control of `id`, or none.
    fn find(&self, id: StaticKey<Properties>) -> Option<web_sys::HtmlElement> {
        let marker = Reach::Property(id).marker();
        self.root
            .query_selector(&format!("[data-reach=\"{marker}\"]"))
            .unwrap()
            .map(|el| el.dyn_into().unwrap())
    }

    fn control(&self, id: StaticKey<Properties>) -> web_sys::HtmlElement {
        self.find(id).unwrap_or_else(|| panic!("no {id:?}"))
    }

    fn pressed(&self, id: StaticKey<Properties>) -> Option<String> {
        self.control(id).get_attribute("aria-pressed")
    }

    /// Press the button named `label`.
    fn press(&self, label: &str) {
        self.root
            .query_selector(&format!("button[aria-label=\"{label}\"]"))
            .unwrap()
            .unwrap_or_else(|| panic!("no {label}"))
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
    }

    fn sent(&self) -> Vec<TextEdit> {
        let texts = self.edits.get_untracked().into_iter().map(|e| match e {
            PanelEdit::Text(_, edit) | PanelEdit::Switch(_, edit) => edit,
            other => panic!("a text control wrote {other:?}"),
        });
        texts.collect()
    }

    /// Change what the controls show, and let them follow.
    async fn show(&self, f: impl FnOnce(&mut StyleModel)) {
        self.model.update(|m| f(m.as_mut().unwrap()));
        leptos::task::tick().await;
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.root.remove();
    }
}

/// One rectangle that holds a text.
fn shape() -> StyleModel {
    let kind = ElementKind::Shape(ShapeKind::Rect);
    StyleModel {
        chart: None,
        wire: None,
        text: Some(TextShown {
            align: Reading::Uniform(TextAlign::Center),
            place: Reading::Uniform(CellVAlign::Middle),
            list: Reading::Uniform(None),
            paragraphs: ambre_toile::ui::text_shown::Paragraphs::Some,
            letters: None,
        }),
        base: ElementStyle::default(),
        mixed: Default::default(),
        on: Styled::Elements(Vec::new()),
        placement: None,
        lone: Some(panel::Lone {
            kind,
            text: "one".to_owned(),
        }),
        kinds: vec![kind],
        drawn_size: None,
        marks: Default::default(),
        layout: None,
        combines: Default::default(),
        locks: Default::default(),
    }
}

/// The text of the rectangle under edit, `letters` of them selected.
fn edited(letters: u32) -> StyleModel {
    let mut model = shape();
    model.text.as_mut().unwrap().letters = Some(Len::new(letters));
    model.on = Styled::Letters(Id::from_text("e".to_owned()));
    model
}

/// Wait for the next frame of the page.
async fn frame() {
    let drawn = js_sys::Promise::new(&mut |resolve, _| {
        let window = web_sys::window().unwrap();
        window.request_animation_frame(&resolve).unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(drawn).await.unwrap();
}

/// `TOILE-UI-540`: one shape gets a swatch and a drag in the colour wheel, then
/// a press selects another before the first write leaves. The writes name the
/// shape they were made on, and a swatch pressed next names the new one.
#[wasm_bindgen_test]
async fn a_held_look_names_the_shape_it_was_made_on() {
    let on = |id: &str| Styled::Elements(vec![Id::from_text(id.to_owned())]);
    let mut model = shape();
    model.on = on("a");
    let rig = Rig::panel(model).await;
    let swatch = |at: u32| {
        rig.root
            .query_selector_all(".toile-swatches .ambre-swatch")
            .unwrap()
            .item(at)
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
    };
    swatch(0);
    let stroke = rig.control(panel::STROKE);
    let dot = stroke.query_selector("button").unwrap().unwrap();
    dot.dyn_into::<web_sys::HtmlElement>().unwrap().click();
    leptos::task::tick().await;
    let wheel = stroke
        .query_selector("input[type=color]")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::HtmlInputElement>()
        .unwrap();
    wheel.set_value("#112233");
    wheel
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
    let press = web_sys::PointerEvent::new("pointerdown").unwrap();
    web_sys::window().unwrap().dispatch_event(&press).unwrap();
    rig.show(|m| m.on = on("b")).await;
    swatch(1);
    let writes = || rig.edits.with_untracked(Vec::len);
    let start = js_sys::Date::now();
    while writes() < 3 && js_sys::Date::now() - start < 5_000.0 {
        frame().await;
    }
    let fill = |at: usize| LookEdit::Fill(panel::FILLS.get(at).map(|f| f.1));
    let ink = LookEdit::Stroke(Some(ambre_core::Rgba::from_bits(0x1122_33FF)));
    assert_eq!(
        rig.edits.get_untracked(),
        [
            PanelEdit::Look(on("a"), vec![fill(0)]),
            PanelEdit::Look(on("a"), vec![ink]),
            PanelEdit::Look(on("b"), vec![fill(1)]),
        ]
    );
}

/// `TOILE-UI-515`: the Text section holds the alignment, the vertical place
/// and the lists. Each shows the value the text has, and a press writes one
/// edit. The rows follow the next model with no other event.
#[wasm_bindgen_test]
async fn the_text_section_sets_the_alignment_the_place_and_the_lists() {
    let rig = Rig::panel(shape()).await;
    let checked = |rig: &Rig| {
        let nodes = rig
            .root
            .query_selector_all("[data-section=\"toile.text\"] [aria-checked=\"true\"]")
            .unwrap();
        (0..nodes.length())
            .filter_map(|i| nodes.item(i))
            .filter_map(|n| n.dyn_into::<web_sys::Element>().ok())
            .filter_map(|el| el.get_attribute("aria-label"))
            .collect::<Vec<_>>()
    };
    assert_eq!(checked(&rig), ["Centre", "Align middle"]);
    for label in [
        "Align right",
        "Justify",
        "Align bottom",
        "Bulleted list",
        "Numbered list",
    ] {
        rig.press(label);
    }
    assert_eq!(
        rig.sent(),
        [
            TextEdit::Align(TextAlign::Right),
            TextEdit::Align(TextAlign::Justify),
            TextEdit::Place(CellVAlign::Bottom),
            TextEdit::List(Some(ListKind::Bullet)),
            TextEdit::List(Some(ListKind::Ordered(OrderedStyle::Decimal))),
        ]
    );
    rig.show(|m| {
        let text = m.text.as_mut().unwrap();
        text.align = Reading::Uniform(TextAlign::Justify);
        text.place = Reading::Mixed;
        text.list = Reading::Uniform(Some(ListKind::Bullet));
    })
    .await;
    assert_eq!(checked(&rig), ["Justify"], "a mixed place checks no seat");
    assert_eq!(rig.pressed(panel::BULLETS).as_deref(), Some("true"));
    assert_eq!(rig.pressed(panel::NUMBERS).as_deref(), Some("false"));
}

/// `TOILE-UI-580`: the arrow beside Numbers opens the five ways to count, the
/// one of the list checked. A pick writes it and closes them. Escape closes
/// them and writes nothing.
#[wasm_bindgen_test]
async fn the_arrow_beside_the_numbers_opens_the_ways_to_count() {
    let mut model = shape();
    model.text.as_mut().unwrap().list =
        Reading::Uniform(Some(ListKind::Ordered(OrderedStyle::LowerRoman)));
    let rig = Rig::panel(model).await;
    // The arrow names the same property, so the open list is the one inside.
    let row = || {
        rig.control(panel::NUMBERING)
            .query_selector(".ambre-color-popover")
            .unwrap()
    };
    assert!(row().is_none(), "the list starts closed");
    rig.press("Kinds of number");
    leptos::task::tick().await;
    let seats = row().unwrap().query_selector_all("[role=radio]").unwrap();
    let seats: Vec<web_sys::HtmlElement> = (0..seats.length())
        .map(|i| seats.item(i).unwrap().dyn_into().unwrap())
        .collect();
    let faces: Vec<_> = seats.iter().map(|s| s.text_content().unwrap()).collect();
    let checked: Vec<_> = seats
        .iter()
        .map(|s| s.get_attribute("aria-checked").as_deref() == Some("true"))
        .collect();
    assert_eq!(faces, ["1 2 3", "a b c", "i ii iii", "A B C", "I II III"]);
    assert_eq!(checked, [false, false, true, false, false]);
    seats.last().unwrap().click();
    leptos::task::tick().await;
    let capitals = TextEdit::List(Some(ListKind::Ordered(OrderedStyle::UpperRoman)));
    assert_eq!(rig.sent(), std::slice::from_ref(&capitals));
    assert!(row().is_none(), "a pick closes the list");

    rig.press("Kinds of number");
    leptos::task::tick().await;
    let init = web_sys::KeyboardEventInit::new();
    init.set_key("Escape");
    init.set_bubbles(true);
    let escape = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init);
    row().unwrap().dispatch_event(&escape.unwrap()).unwrap();
    leptos::task::tick().await;
    assert!(row().is_none(), "Escape closes the list");
    assert_eq!(rig.sent(), [capitals]);
}

/// `TOILE-UI-515`: a level is out of reach until a paragraph is in a list. A
/// press on the kind the list has takes the list off.
#[wasm_bindgen_test]
async fn the_levels_wait_for_a_list() {
    let rig = Rig::panel(shape()).await;
    for label in ["Increase indent", "Decrease indent"] {
        rig.press(label);
    }
    assert_eq!(rig.sent(), [], "a plain paragraph has no level");
    rig.show(|m| {
        m.text.as_mut().unwrap().list = Reading::Uniform(Some(ListKind::Bullet));
    })
    .await;
    for label in ["Increase indent", "Decrease indent", "Bulleted list"] {
        rig.press(label);
    }
    assert_eq!(
        rig.sent(),
        [
            TextEdit::Level(StepDirection::Forward),
            TextEdit::Level(StepDirection::Backward),
            // The text decides whether this turns the list on or off
            // (`TOILE-UI-608`).
            TextEdit::List(Some(ListKind::Bullet)),
        ]
    );
}

/// `TOILE-UI-515`: an element that holds no text shows no such row.
#[wasm_bindgen_test]
async fn an_element_with_no_text_shows_no_paragraph_row() {
    let mut model = shape();
    model.text = None;
    let rig = Rig::panel(model).await;
    for id in [panel::ALIGN_TEXT, panel::PLACE_TEXT, panel::BULLETS] {
        assert!(rig.find(id).is_none(), "{id:?}");
    }
}

/// `TOILE-UI-513`: with a text under edit the panel holds the Text section
/// alone, and its second line counts the letters selected.
#[wasm_bindgen_test]
async fn under_edit_the_panel_shows_the_text_section_alone() {
    let rig = Rig::panel(edited(15)).await;
    let sections = rig.root.query_selector_all("[data-section]").unwrap();
    assert_eq!(sections.length(), 1);
    let shown = rig.root.text_content().unwrap();
    assert!(shown.contains("15 characters selected"), "{shown}");
}

/// `TOILE-UI-516`: over a text under edit the bar holds the marks, the colour
/// and the two lists, and none of the commands of an element. A mixed mark
/// says so, and a press turns it on.
#[wasm_bindgen_test]
async fn the_bar_over_a_text_under_edit_formats_the_letters() {
    let rig = Rig::bar(edited(3)).await;
    let want: Vec<_> = [
        panel::BOLD,
        panel::ITALIC,
        panel::UNDERLINE,
        panel::STRIKETHROUGH,
        panel::TEXT_COLOUR,
        panel::BULLETS,
        panel::NUMBERS,
    ]
    .iter()
    .map(|&id| Reach::Property(id).marker().to_string())
    .collect();
    let shown: Vec<_> = ambre_chrome::reach_markers(&rig.root)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(shown, want);
    let before = rig.control(panel::BOLD);
    rig.show(|m| m.mixed.bold = Mix::Mixed).await;
    assert_eq!(rig.pressed(panel::BOLD).as_deref(), Some("mixed"));
    assert!(
        before.is_same_node(Some(&rig.control(panel::BOLD))),
        "a change of look keeps the button under the pointer"
    );
    rig.press("Bold");
    rig.show(|m| {
        m.mixed.bold = Mix::Uniform;
        m.base.font.underline = Underline::Underlined;
    })
    .await;
    rig.press("Underline");
    assert_eq!(
        rig.sent(),
        [
            TextEdit::Weight(Weight::Bold),
            // The text decides whether this puts the line or takes it off.
            TextEdit::Underline(Underline::Underlined),
        ]
    );
    // The close of the editor gives the bar of the element back.
    rig.show(|m| {
        m.text.as_mut().unwrap().letters = None;
        m.on = Styled::Elements(Vec::new());
    })
    .await;
    assert!(rig.find(panel::BOLD).is_none());
    assert!(rig.find(panel::FILL).is_some());
}
