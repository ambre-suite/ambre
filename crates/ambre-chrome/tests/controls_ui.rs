//! Wasm tier: the control primitives and the layout of a panel section
//! (`ambre-spec-shell.md` section 2, the visual system).
//!
//! Each test mounts a panel under the shell stylesheet and the generated
//! token sheet, and reads the boxes and the attributes a person would see.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_chrome::commands::{Command, Home, KeyBinding, KeyChar, Property, Reach, Reading};
use ambre_chrome::{
    Choice, ChoiceRow, ChoiceView, ColorPopover, CommandButton, ContextPanel, DockSide,
    FONT_FAMILIES, Field, Fold, FontPicker, IconButton, LengthField, PanelPrefs, PanelSection,
    PanelWidth, Pressed, SegmentBar, Select, SelectField, Switch, native_controls, untipped_icons,
};
use ambre_core::index::Pos;
use ambre_core::{
    Categories, Commands, FontFamily, Mm, PanelSections, PrintLength, Properties, Rgb, StaticKey,
};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

const PAGE: StaticKey<PanelSections> = StaticKey::<PanelSections>::new("t.page");

static BOLD: Command = Command {
    id: StaticKey::<Commands>::new("t.format.bold"),
    title: ambre_commands::TitleWords {
        en: "Bold",
        fr: "Bold",
    },
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[KeyBinding::primary(KeyChar::B)],
    category: StaticKey::<Categories>::new("format"),
    home: Home::ContextPanel,
    description: None,
};

static HAND: Command = Command {
    id: StaticKey::<Commands>::new("t.tool.hand"),
    title: ambre_commands::TitleWords {
        en: "Hand",
        fr: "Hand",
    },
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[KeyBinding::primary(KeyChar::H)],
    category: StaticKey::<Categories>::new("tool"),
    home: Home::CreationBar,
    description: Some(ambre_commands::TitleWords {
        en: "Drag to move the view",
        fr: "Drag to move the view",
    }),
};

static ITALIC: Property = Property {
    id: StaticKey::<Properties>::new("t.italic"),
    title: ambre_commands::TitleWords {
        en: "Italic",
        fr: "Italic",
    },
    icon: None,
};

static MARGIN: Property = Property {
    id: StaticKey::<Properties>::new("t.margin"),
    title: ambre_commands::TitleWords {
        en: "Margin",
        fr: "Margin",
    },
    icon: None,
};

static PAPER: Property = Property {
    id: StaticKey::<Properties>::new("t.paper"),
    title: ambre_commands::TitleWords {
        en: "Paper",
        fr: "Paper",
    },
    icon: None,
};

/// The shell stylesheet and the token sheet, as the page loads them.
const STYLES: &str = include_str!("../../ambre-app/styles.css");
const TOKENS: &str = include_str!("../../ambre-canvas/src/theme.css");

fn document() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

/// Put the two stylesheets into the page once.
fn with_styles() {
    if document().get_element_by_id("t-control-styles").is_none() {
        let sheet = document().create_element("style").unwrap();
        sheet.set_id("t-control-styles");
        sheet.set_text_content(Some(&format!("{TOKENS}\n{STYLES}")));
        document().head().unwrap().append_child(&sheet).unwrap();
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

fn q(root: &web_sys::Element, sel: &str) -> web_sys::Element {
    root.query_selector(sel).unwrap().unwrap()
}

fn all(root: &web_sys::Element, sel: &str) -> Vec<web_sys::Element> {
    let list = root.query_selector_all(sel).unwrap();
    (0..list.length())
        .filter_map(|i| list.item(i)?.dyn_into().ok())
        .collect()
}

fn key(el: &web_sys::Element, name: &str) {
    let init = web_sys::KeyboardEventInit::new();
    init.set_key(name);
    init.set_bubbles(true);
    init.set_cancelable(true);
    let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    el.dispatch_event(&ev).unwrap();
}

fn active() -> Option<web_sys::Element> {
    document().active_element()
}

/// One section that holds the controls of the kit: two fields whose labels
/// differ in length, a row of icons, and a list.
fn kit_section(
    margin: RwSignal<Reading<PrintLength<Mm>>>,
    paper: RwSignal<Reading<u8>>,
) -> Vec<PanelSection> {
    vec![PanelSection::new(
        PAGE,
        "Page",
        icondata::MdiFileDocumentOutline,
        move || {
            view! {
                <Field label="Top">
                    <LengthField property=&MARGIN value=margin on_write=Callback::new(|_| {}) />
                </Field>
                <Field label="A longer label">
                    <SelectField
                        property=&PAPER
                        choices=vec![
                            Choice { value: 0_u8, label: "A4", icon: None },
                            Choice { value: 1_u8, label: "Letter", icon: None },
                        ]
                        value=paper
                        on_write=Callback::new(|_| {})
                    />
                </Field>
                <Field label="Style">
                    <CommandButton
                        command=&BOLD
                        icon=icondata::BsTypeBold
                        on_command=Callback::new(|_| {})
                    />
                    <IconButton
                        icon=icondata::BsTypeItalic
                        label=ambre_commands::shown(&ITALIC.title)
                        pressed=Some(Signal::stored(Pressed::On))
                        reach=Some(Reach::Property(ITALIC.id))
                        on_press=Callback::new(|()| {})
                    />
                </Field>
            }
            .into_any()
        },
    )]
}

fn mount_kit_panel() -> web_sys::Element {
    with_styles();
    let margin = RwSignal::new(Reading::Uniform(PrintLength::<Mm>::new(20.0)));
    let paper = RwSignal::new(Reading::Uniform(1_u8));
    mount_in_container(move || {
        let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
        view! {
            <div class="ambre-body" style="height:600px;width:900px;display:flex">
                <ContextPanel prefs=prefs title="Document" sections=kit_section(margin, paper) cover=RwSignal::new(ambre_client_core::cover::Cover::default()) />
            </div>
        }
    })
}

/// The left edge of `el` in the viewport.
fn left(el: &web_sys::Element) -> f64 {
    el.get_bounding_client_rect().left()
}

#[wasm_bindgen_test]
async fn every_label_of_a_section_sits_in_one_column_and_every_control_in_the_next() {
    let root = mount_kit_panel();
    leptos::task::tick().await;
    let labels = all(&root, ".ambre-ctx-section-body .ambre-kit-label");
    let controls = all(&root, ".ambre-ctx-section-body .ambre-kit-control");
    assert_eq!(labels.len(), 3);
    assert_eq!(controls.len(), 3);
    let label_x: Vec<f64> = labels.iter().map(left).collect();
    let control_x: Vec<f64> = controls.iter().map(left).collect();
    assert!(
        label_x.iter().all(|x| (x - label_x[0]).abs() < 0.5),
        "the labels start on one line: {label_x:?}"
    );
    assert!(
        control_x.iter().all(|x| (x - control_x[0]).abs() < 0.5),
        "the controls start on one line, whatever the label: {control_x:?}"
    );
    let widest_label = labels
        .iter()
        .map(|l| l.get_bounding_client_rect().right())
        .fold(f64::MIN, f64::max);
    assert!(
        widest_label <= control_x[0],
        "no label runs under a control"
    );
    root.remove();
}

#[wasm_bindgen_test]
async fn every_icon_of_the_panel_sits_in_a_box_of_one_size() {
    let root = mount_kit_panel();
    leptos::task::tick().await;
    // The open frame: its rail is out of the layout. The steps of a stepper
    // are icon buttons flattened into the box of their field.
    let buttons = all(
        &root,
        ".ambre-ctx-body .ambre-icon-button:not(.ambre-stepper-step)",
    );
    // The collapse button, the bold command and the italic property.
    assert!(buttons.len() >= 3, "{} icon buttons", buttons.len());
    let section_boxes: Vec<(f64, f64)> = all(
        &root,
        ".ambre-ctx-section-body .ambre-icon-button:not(.ambre-stepper-step)",
    )
    .iter()
    .map(|b| {
        let r = b.get_bounding_client_rect();
        (r.width(), r.height())
    })
    .collect();
    assert_eq!(section_boxes.len(), 2);
    assert!(
        section_boxes.iter().all(|b| *b == (28.0, 28.0)),
        "one box, the control height: {section_boxes:?}"
    );
    for button in &buttons {
        let glyph = q(button, "svg").get_bounding_client_rect();
        assert_eq!(
            (glyph.width(), glyph.height()),
            (16.0, 16.0),
            "one glyph size"
        );
        let style = web_sys::window()
            .unwrap()
            .get_computed_style(button)
            .unwrap()
            .unwrap();
        // The border of the toolkit, never the outset frame of the browser.
        assert_eq!(
            style.get_property_value("border-top-style").unwrap(),
            "solid",
            "no native frame"
        );
    }
    // The frame's own buttons are icon buttons too, and keep their hook.
    for hook in [
        ".ambre-ctx-collapse",
        ".ambre-ctx-open",
        ".ambre-ctx-rail-icon",
    ] {
        let class = q(&root, hook).get_attribute("class").unwrap();
        assert!(class.contains("ambre-icon-button"), "{hook}: {class}");
    }
    assert_eq!(native_controls(&root), Vec::<String>::new());
    root.remove();
}

#[wasm_bindgen_test]
async fn an_icon_button_names_itself_and_its_chord_in_a_tooltip_under_the_focus() {
    with_styles();
    let pressed = RwSignal::new(0_u32);
    let root = mount_in_container(move || {
        view! {
            <IconButton
                icon=icondata::BsTypeBold
                label="Bold"
                chord=Some(KeyBinding::primary(KeyChar::B))
                on_press=Callback::new(move |()| pressed.update(|n| *n += 1))
            />
        }
    });
    leptos::task::tick().await;
    let button: web_sys::HtmlElement = q(&root, ".ambre-icon-button").dyn_into().unwrap();
    let tip = q(&root, ".ambre-tip");
    assert_eq!(tip.get_attribute("data-shown").as_deref(), Some("false"));
    button.focus().unwrap();
    leptos::task::tick().await;
    assert_eq!(tip.get_attribute("data-shown").as_deref(), Some("true"));
    let text = tip.text_content().unwrap();
    assert!(text.contains("Bold"), "the name: {text}");
    assert!(q(&tip, ".ambre-kbd").is_object(), "the chord chip");
    assert_eq!(button.get_attribute("aria-label").as_deref(), Some("Bold"));
    assert!(button.get_attribute("aria-keyshortcuts").is_some());
    button.click();
    assert_eq!(pressed.get_untracked(), 1);
    leptos::task::tick().await;
    assert_eq!(tip.get_attribute("data-shown").as_deref(), Some("false"));
    root.remove();
}

/// Resolve after `ms` milliseconds, on a later task.
async fn sleep(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(promise).await.unwrap();
}

/// A pointer event of `kind` on `el`, as a finger or a mouse fires it.
fn pointer(el: &web_sys::Element, name: &str, kind: &str) {
    let init = web_sys::PointerEventInit::new();
    init.set_bubbles(true);
    init.set_pointer_type(kind);
    let ev = web_sys::PointerEvent::new_with_event_init_dict(name, &init).unwrap();
    el.dispatch_event(&ev).unwrap();
}

/// `CHROME-256`: a toggle passes the tip of the command its press runs now. The name, the
/// accessible name, the chord, the description and the reach follow the state.
#[wasm_bindgen_test]
async fn a_toggle_icon_names_the_command_its_press_runs() {
    use ambre_chrome::CommandTip;
    with_styles();
    let on = RwSignal::new(false);
    let root = mount_in_container(move || {
        view! {
            <IconButton
                icon=icondata::BsHandIndex
                tip=Signal::derive(move || CommandTip::of(if on.get() { &HAND } else { &BOLD }))
                on_press=Callback::new(move |()| on.update(|on| *on = !*on))
            />
        }
    });
    leptos::task::tick().await;
    let button = q(&root, "button");
    let read = |name: &str| button.get_attribute(name).unwrap_or_default();
    let tip = q(&root, ".ambre-tip");
    assert_eq!(read("aria-label"), "Bold");
    assert_eq!(q(&tip, ".ambre-tip-name").text_content().unwrap(), "Bold");
    assert_eq!(
        read("data-reach"),
        ambre_chrome::commands::Reach::Command(BOLD.id).marker()
    );
    assert!(
        tip.query_selector(".ambre-tip-description")
            .unwrap()
            .is_none()
    );
    let untipped = |command: &Command| untipped_icons(&root, std::slice::from_ref(command));
    assert_eq!(untipped(&BOLD), Vec::<String>::new());
    button.dyn_ref::<web_sys::HtmlElement>().unwrap().click();
    leptos::task::tick().await;
    assert_eq!(read("aria-label"), "Hand");
    assert_eq!(q(&tip, ".ambre-tip-name").text_content().unwrap(), "Hand");
    assert_eq!(
        read("data-reach"),
        ambre_chrome::commands::Reach::Command(HAND.id).marker()
    );
    assert_eq!(
        read("aria-keyshortcuts"),
        KeyBinding::primary(KeyChar::H).to_string()
    );
    assert_eq!(
        q(&tip, ".ambre-tip-description").text_content().unwrap(),
        "Drag to move the view"
    );
    assert_eq!(untipped(&HAND), Vec::<String>::new());
    root.remove();
}

/// `CHROME-186`: the tooltip of a command's icon shows the name, the chord
/// and the description the command declares. It has no word of its own.
#[wasm_bindgen_test]
async fn a_command_icon_shows_what_its_command_declares_in_its_tooltip() {
    with_styles();
    let root = mount_in_container(move || {
        view! {
            <CommandButton
                command=&HAND
                icon=icondata::BsHandIndex
                on_command=Callback::new(|_| {})
            />
        }
    });
    leptos::task::tick().await;
    assert_eq!(
        untipped_icons(&root, std::slice::from_ref(&HAND)),
        Vec::<String>::new()
    );
    let tip = q(&root, ".ambre-tip");
    assert_eq!(q(&tip, ".ambre-tip-name").text_content().unwrap(), "Hand");
    assert_eq!(
        q(&tip, ".ambre-kbd").text_content().unwrap(),
        KeyBinding::primary(KeyChar::H).to_string()
    );
    assert_eq!(
        q(&tip, ".ambre-tip-description").text_content().unwrap(),
        "Drag to move the view"
    );
    root.remove();

    // A tooltip that names its control otherwise than its command does
    // breaks the rule, and the probe says so.
    let root = mount_in_container(move || {
        view! {
            <IconButton
                icon=icondata::BsHandIndex
                label="Pan"
                reach=Some(ambre_chrome::commands::Reach::Command(HAND.id))
                on_press=Callback::new(|()| {})
            />
        }
    });
    leptos::task::tick().await;
    assert_eq!(
        untipped_icons(&root, std::slice::from_ref(&HAND)),
        vec!["Pan".to_owned()]
    );
    root.remove();
}

/// A transform centres a floating bar, and the bar holds the fixed box of the
/// tooltip. The tooltip measures from the bar and hangs under its icon.
#[wasm_bindgen_test]
async fn a_tooltip_hangs_under_its_icon_inside_a_bar_a_transform_moves() {
    with_styles();
    let root = mount_in_container(move || {
        view! {
            <div style="position: fixed; left: 200px; top: 120px; transform: translate(-50%, -20px)">
                <IconButton icon=icondata::BsTypeBold label="Bold" on_press=Callback::new(|()| {}) />
            </div>
        }
    });
    leptos::task::tick().await;
    let button: web_sys::HtmlElement = q(&root, ".ambre-icon-button").dyn_into().unwrap();
    button.focus().unwrap();
    leptos::task::tick().await;
    let tip = q(&root, ".ambre-tip");
    let (b, t) = (
        button.get_bounding_client_rect(),
        tip.get_bounding_client_rect(),
    );
    let centre = |r: &web_sys::DomRect| r.left() + r.width() / 2.0;
    assert!(
        (centre(&b) - centre(&t)).abs() < 1.0,
        "centred: {} {}",
        centre(&b),
        centre(&t)
    );
    assert!(
        t.top() >= b.bottom() && t.top() - b.bottom() < 16.0,
        "under: {} {}",
        b.bottom(),
        t.top()
    );
    root.remove();
}

/// `CHROME-188`: a long press of a finger on an icon shows its tooltip and
/// runs nothing. A short tap runs the command.
#[wasm_bindgen_test]
async fn a_long_press_shows_the_tooltip_in_place_of_the_command() {
    with_styles();
    let pressed = RwSignal::new(0_u32);
    let root = mount_in_container(move || {
        view! {
            <IconButton
                icon=icondata::BsTypeBold
                label="Bold"
                chord=Some(KeyBinding::primary(KeyChar::B))
                on_press=Callback::new(move |()| pressed.update(|n| *n += 1))
            />
        }
    });
    leptos::task::tick().await;
    let button: web_sys::HtmlElement = q(&root, ".ambre-icon-button").dyn_into().unwrap();
    let tip = q(&root, ".ambre-tip");

    pointer(&button, "pointerdown", "touch");
    sleep(700).await;
    assert_eq!(tip.get_attribute("data-shown").as_deref(), Some("true"));
    pointer(&button, "pointerup", "touch");
    pointer(&button, "pointerleave", "touch");
    button.click();
    leptos::task::tick().await;
    assert_eq!(pressed.get_untracked(), 0, "a long press runs nothing");
    assert_eq!(
        tip.get_attribute("data-shown").as_deref(),
        Some("true"),
        "the tooltip stays while the person reads it"
    );
    sleep(1700).await;
    assert_eq!(tip.get_attribute("data-shown").as_deref(), Some("false"));

    pointer(&button, "pointerdown", "touch");
    sleep(50).await;
    pointer(&button, "pointerup", "touch");
    button.click();
    sleep(700).await;
    assert_eq!(pressed.get_untracked(), 1, "a tap runs the command");
    assert_eq!(tip.get_attribute("data-shown").as_deref(), Some("false"));

    pointer(&button, "pointerdown", "mouse");
    sleep(700).await;
    pointer(&button, "pointerup", "mouse");
    button.click();
    assert_eq!(pressed.get_untracked(), 2, "a mouse press runs the command");
    root.remove();
}

/// `CHROME-187`, `CHROME-188`: the colour trigger of a property names itself
/// in a tooltip, under the focus and on a long press. The long press opens no
/// popover. The probe reads the controls of a property too, so a native
/// title under one breaks the rule (`CHROME-185`).
#[wasm_bindgen_test]
async fn a_colour_trigger_names_itself_under_the_focus_and_a_long_press() {
    with_styles();
    let marker = ambre_chrome::commands::Reach::Property(MARGIN.id).marker();
    let shown = marker.clone();
    let root = mount_in_container(move || {
        view! {
            <span data-reach=shown>
                <ColorPopover
                    title="Fill colour"
                    icon=icondata::BiColorFillSolid
                    current=RwSignal::new(None::<Rgb>)
                    default=Signal::stored(Rgb::from_bits(0))
                    reset_label="No fill"
                    on_pick=Callback::new(|_: Option<Rgb>| {})
                />
            </span>
        }
    });
    leptos::task::tick().await;
    assert_eq!(untipped_icons(&root, &[]), Vec::<String>::new());
    let button: web_sys::HtmlElement = q(&root, ".ambre-color > .ambre-icon-button")
        .dyn_into()
        .unwrap();
    let tip = q(&button, ".ambre-tip");
    assert_eq!(
        q(&tip, ".ambre-tip-name").text_content().as_deref(),
        Some("Fill colour")
    );
    button.focus().unwrap();
    leptos::task::tick().await;
    assert_eq!(tip.get_attribute("data-shown").as_deref(), Some("true"));
    button.blur().unwrap();
    leptos::task::tick().await;
    assert_eq!(tip.get_attribute("data-shown").as_deref(), Some("false"));

    pointer(&button, "pointerdown", "touch");
    sleep(700).await;
    assert_eq!(tip.get_attribute("data-shown").as_deref(), Some("true"));
    pointer(&button, "pointerup", "touch");
    button.click();
    leptos::task::tick().await;
    assert!(
        root.query_selector(".ambre-color-popover")
            .unwrap()
            .is_none(),
        "a long press opens no popover"
    );
    root.remove();

    let root = mount_in_container(move || {
        view! {
            <span data-reach=marker>
                <button aria-label="Fill colour" title="Fill colour">
                    <leptos_icons::Icon icon=icondata::BiColorFillSolid />
                </button>
            </span>
        }
    });
    leptos::task::tick().await;
    assert_eq!(untipped_icons(&root, &[]), vec!["Fill colour".to_owned()]);
    root.remove();
}

/// `CHROME-189`: a screen reader hears the name of an icon as its accessible
/// name, and its chord and its description as its accessible description.
#[wasm_bindgen_test]
async fn a_screen_reader_hears_the_name_the_chord_and_the_description_of_an_icon() {
    with_styles();
    let root = mount_in_container(move || {
        view! {
            <CommandButton
                command=&HAND
                icon=icondata::BsHandIndex
                on_command=Callback::new(|_| {})
            />
        }
    });
    leptos::task::tick().await;
    let button = q(&root, ".ambre-icon-button");
    assert_eq!(button.get_attribute("aria-label").as_deref(), Some("Hand"));
    let chord = KeyBinding::primary(KeyChar::H).to_string();
    assert_eq!(
        button.get_attribute("aria-keyshortcuts"),
        Some(chord.clone())
    );
    let described = button.get_attribute("aria-describedby").unwrap();
    let words = document()
        .get_element_by_id(&described)
        .unwrap()
        .text_content()
        .unwrap();
    assert!(words.contains(&chord), "the chord: {words}");
    assert!(
        words.contains("Drag to move the view"),
        "the description: {words}"
    );
    // The tooltip itself stays out of the tree, so nothing is heard twice.
    assert_eq!(
        q(&button, ".ambre-tip")
            .get_attribute("aria-hidden")
            .as_deref(),
        Some("true")
    );
    root.remove();

    // Two icons never share the id of their description.
    let root = mount_in_container(move || {
        view! {
            <IconButton icon=icondata::BsTypeBold label="Bold" chord=Some(KeyBinding::primary(KeyChar::B)) on_press=Callback::new(|()| {}) />
            <IconButton icon=icondata::BsTypeItalic label="Italic" chord=Some(KeyBinding::primary(KeyChar::I)) on_press=Callback::new(|()| {}) />
        }
    });
    leptos::task::tick().await;
    let ids: Vec<String> = all(&root, ".ambre-icon-button")
        .iter()
        .filter_map(|b| b.get_attribute("aria-describedby"))
        .collect();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    root.remove();
}

/// `CHROME-740`: the list of a trigger at the foot of the window opens over it.
#[wasm_bindgen_test]
async fn a_list_at_the_foot_of_the_window_stays_whole_in_it() {
    with_styles();
    for foot in [false, true] {
        let edge = if foot { "bottom" } else { "top" };
        let style = format!("position: fixed; left: 200px; {edge}: 4px");
        let sizes: Vec<_> = (0..20)
            .map(|n| ChoiceView::text(format!("Size {n}")))
            .collect();
        let root = mount_in_container(move || {
            view! {
                <div style=style>
                    <Select
                        label="Paper"
                        choices=sizes
                        selected=Signal::derive(|| None)
                        on_pick=Callback::new(|_| {})
                    />
                </div>
            }
        });
        leptos::task::tick().await;
        let trigger: web_sys::HtmlElement = q(&root, ".ambre-select-trigger").dyn_into().unwrap();
        trigger.click();
        leptos::task::tick().await;
        let list = q(&root, "[role=listbox]").get_bounding_client_rect();
        let button = trigger.get_bounding_client_rect();
        let window = web_sys::window()
            .unwrap()
            .inner_height()
            .unwrap()
            .as_f64()
            .unwrap();
        assert!(list.height() > 100.0, "the list is open");
        assert!(
            list.top() >= 0.0 && list.bottom() <= window,
            "{} to {} of {window}",
            list.top(),
            list.bottom()
        );
        if foot {
            assert!(list.bottom() <= button.top(), "over its trigger");
        } else {
            assert!(list.top() >= button.bottom(), "under its trigger");
        }
        root.remove();
    }
}

#[wasm_bindgen_test]
async fn a_select_is_operable_from_the_keyboard_alone() {
    with_styles();
    let picked = RwSignal::new(None::<Pos<ChoiceRow>>);
    let selected = RwSignal::new(Some(Pos::<ChoiceRow>::from_usize(0)));
    let root = mount_in_container(move || {
        view! {
            <Select
                label="Paper"
                choices=vec![
                    ChoiceView::text("A4"),
                    ChoiceView::text("A5"),
                    ChoiceView::text("Letter"),
                ]
                selected=selected
                on_pick=Callback::new(move |p| picked.set(Some(p)))
            />
        }
    });
    leptos::task::tick().await;
    let trigger: web_sys::HtmlElement = q(&root, ".ambre-select-trigger").dyn_into().unwrap();
    let list = q(&root, "[role=listbox]");
    assert_eq!(
        trigger.get_attribute("aria-expanded").as_deref(),
        Some("false")
    );
    assert!(list.has_attribute("hidden"));
    assert_eq!(trigger.text_content().unwrap().trim(), "A4");

    // A click opens the list and leaves the focus where it was.
    let before = active();
    trigger.click();
    leptos::task::tick().await;
    assert_eq!(
        trigger.get_attribute("aria-expanded").as_deref(),
        Some("true")
    );
    assert_eq!(active(), before, "the pointer moves no focus");
    trigger.click();
    leptos::task::tick().await;
    assert_eq!(
        trigger.get_attribute("aria-expanded").as_deref(),
        Some("false")
    );

    trigger.focus().unwrap();
    key(&trigger, "ArrowDown");
    leptos::task::tick().await;
    assert_eq!(
        trigger.get_attribute("aria-expanded").as_deref(),
        Some("true")
    );
    assert!(!list.has_attribute("hidden"));
    let options = all(&list, "[role=option]");
    assert_eq!(
        active().as_ref(),
        options.first(),
        "the current choice takes the focus"
    );

    key(&options[0], "ArrowDown");
    assert_eq!(active().as_ref(), options.get(1));
    key(&options[1], "l");
    assert_eq!(active().as_ref(), options.get(2), "a first letter jumps");
    key(&options[2], "Enter");
    leptos::task::tick().await;
    assert_eq!(
        picked.get_untracked(),
        Some(Pos::<ChoiceRow>::from_usize(2))
    );
    assert_eq!(
        trigger.get_attribute("aria-expanded").as_deref(),
        Some("false")
    );
    assert_eq!(
        active().as_ref(),
        Some(trigger.as_ref()),
        "the focus goes back"
    );

    // Escape closes and picks nothing.
    picked.set(None);
    key(&trigger, "Enter");
    leptos::task::tick().await;
    key(&all(&list, "[role=option]")[0], "Escape");
    leptos::task::tick().await;
    assert_eq!(
        trigger.get_attribute("aria-expanded").as_deref(),
        Some("false")
    );
    assert_eq!(picked.get_untracked(), None);

    // A mixed selection shows the placeholder and selects no option.
    selected.set(None);
    leptos::task::tick().await;
    assert_eq!(trigger.text_content().unwrap().trim(), "Mixed");
    assert!(all(&list, "[aria-selected=true]").is_empty());
    root.remove();
}

/// The `font-family` the inline style of `el` holds, as the browser spells it.
fn inline_face(el: &web_sys::Element) -> String {
    el.dyn_ref::<web_sys::HtmlElement>()
        .unwrap()
        .style()
        .get_property_value("font-family")
        .unwrap()
}

/// The browser's spelling of the CSS `font-family` stack `css`.
fn spelled_face(css: &str) -> String {
    let probe: web_sys::HtmlElement = document()
        .create_element("span")
        .unwrap()
        .dyn_into()
        .unwrap();
    probe.style().set_property("font-family", css).unwrap();
    probe.style().get_property_value("font-family").unwrap()
}

fn computed(el: &web_sys::Element, property: &str) -> String {
    web_sys::window()
        .unwrap()
        .get_computed_style(el)
        .unwrap()
        .unwrap()
        .get_property_value(property)
        .unwrap()
}

#[wasm_bindgen_test]
async fn an_unlisted_family_shows_its_name_and_the_face_that_draws_it() {
    let current = RwSignal::new(Some(FontFamily::from_label("Georgia")));
    let root = mount_in_container(move || {
        view! { <FontPicker current=current.into() on_pick=Callback::new(|_| {}) /> }
    });
    leptos::task::tick().await;
    let value = q(&root, ".ambre-select-value");
    assert_eq!(value.text_content().unwrap().trim(), "Georgia (Gelasio)");
    // A family no face stands in for shows its own name alone.
    current.set(Some(FontFamily::from_label("Comic Sans MS")));
    leptos::task::tick().await;
    let value = q(&root, ".ambre-select-value");
    assert_eq!(value.text_content().unwrap().trim(), "Comic Sans MS");
}

/// `CHROME-741`: a control no class styles reads in the font of the page, and
/// a class still sets its own size and weight.
#[wasm_bindgen_test]
fn a_control_of_the_browser_reads_in_the_font_of_the_page() {
    with_styles();
    let root = document().create_element("div").unwrap();
    root.set_inner_html(
        "<button>Go</button><input><select></select><textarea></textarea>\
         <button class='ambre-btn-primary'>Go</button>",
    );
    document().body().unwrap().append_child(&root).unwrap();
    let window = web_sys::window().unwrap();
    let of = |el: &web_sys::Element, name: &str| {
        let style = window.get_computed_style(el).unwrap().unwrap();
        style.get_property_value(name).unwrap()
    };
    let body: web_sys::Element = document().body().unwrap().into();
    for tag in ["button", "input", "select", "textarea"] {
        let el = q(&root, tag);
        for name in ["font-family", "font-size"] {
            assert_eq!(of(&el, name), of(&body, name), "{tag}");
        }
    }
    let styled = q(&root, ".ambre-btn-primary");
    assert_eq!(of(&styled, "font-family"), of(&body, "font-family"));
    assert_eq!(of(&styled, "font-weight"), "600");
    root.remove();
}

/// A select of `count` choices in a box of `style`, opened by a click. Answers
/// its root, the box of its button and the one of its list.
async fn opened_in(style: &str, count: usize) -> (web_sys::Element, [web_sys::DomRect; 2]) {
    with_styles();
    let style = style.to_owned();
    let root = mount_in_container(move || {
        let choices = (0..count).map(|n| ChoiceView::text(format!("Choice {n}")));
        let choices = Vec::from_iter(choices);
        view! {
            <div class="t-room" style=style>
                <div style="height: 600px"></div>
                <Select
                    label="Paper"
                    choices=choices
                    selected=RwSignal::new(None)
                    on_pick=Callback::new(|_| ())
                />
                <div style="height: 600px"></div>
            </div>
        }
    });
    leptos::task::tick().await;
    let trigger: web_sys::HtmlElement = q(&root, ".ambre-select-trigger").dyn_into().unwrap();
    trigger.scroll_into_view_with_bool(false);
    trigger.click();
    leptos::task::tick().await;
    let boxes = [&trigger, &q(&root, "[role=listbox]").dyn_into().unwrap()]
        .map(|el: &web_sys::HtmlElement| el.get_bounding_client_rect());
    (root, boxes)
}

/// The height of the window of the tests.
fn window_height() -> f64 {
    let height = web_sys::window().unwrap().inner_height().unwrap();
    height.as_f64().unwrap()
}

/// `CHROME-740`: at the bottom of a panel that scrolled, a list opens upward,
/// whole. A box a transform centres moves it no further.
#[wasm_bindgen_test]
async fn a_list_at_the_bottom_of_the_window_opens_upward() {
    for more in ["left: 200px", "left: 50%; transform: translateX(-50%)"] {
        let panel =
            format!("position: fixed; top: 0; bottom: 0; width: 240px; overflow: auto; {more}");
        let (root, [trigger, list]) = opened_in(&panel, 4).await;
        assert!(
            window_height() - trigger.bottom() < 40.0,
            "the button is low"
        );
        assert!((trigger.top() - 4.0 - list.bottom()).abs() < 1.0, "{more}");
        assert!(list.top() >= 0.0 && list.height() > 80.0, "{more}");
        let middle = |of: &web_sys::DomRect| of.left() + of.width() / 2.0;
        assert!((middle(&trigger) - middle(&list)).abs() < 1.0, "{more}");
        root.remove();
    }
}

/// `CHROME-744`: a list opens over the box that holds its button. A dialog
/// smaller than the list cuts no choice, and the press sends no form.
#[wasm_bindgen_test]
async fn a_list_in_a_small_box_shows_each_choice() {
    with_styles();
    let sent = RwSignal::new(false);
    let root = mount_in_container(move || {
        let choices = ["One", "Two", "Three", "Four"].map(ChoiceView::text);
        view! {
            <form
                style="position: fixed; top: 20px; left: 30px; width: 60px; height: 60px; \
                       overflow: auto; transform: translateX(-50%)"
                on:submit=move |ev| {
                    ev.prevent_default();
                    sent.set(true);
                }
            >
                <Select
                    label="Paper"
                    choices=Vec::from(choices)
                    selected=RwSignal::new(None)
                    on_pick=Callback::new(|_| ())
                />
            </form>
        }
    });
    leptos::task::tick().await;
    let trigger: web_sys::HtmlElement = q(&root, ".ambre-select-trigger").dyn_into().unwrap();
    trigger.click();
    leptos::task::tick().await;
    let last = q(&root, "[role=option]:last-child");
    let place = last.get_bounding_client_rect();
    assert!(place.left() >= 8.0, "{}", place.left());
    let (x, y) = (place.left() + 8.0, place.top() + place.height() / 2.0);
    let document = web_sys::window().unwrap().document().unwrap();
    let seen = document.element_from_point(x as f32, y as f32);
    assert!(
        seen.is_some_and(|seen| last.contains(Some(&seen))),
        "the last choice is on the screen"
    );
    assert!(!sent.get_untracked(), "a press sends no form");
    trigger.click();
    leptos::task::tick().await;
    assert_eq!(last.get_bounding_client_rect().height(), 0.0, "it closes");
    root.remove();
}

/// `CHROME-740`: with the keyboard of a phone open, a list keeps to what the
/// keyboard leaves, and the choices it cannot show scroll. The page plays the
/// visual viewport of the phone, which no test browser has.
#[wasm_bindgen_test]
async fn a_list_keeps_to_what_the_keyboard_leaves_and_scrolls() {
    let viewport = web_sys::window().unwrap().visual_viewport().unwrap();
    let left = 200.0;
    let height = js_sys::Object::new();
    js_sys::Reflect::set(&height, &"value".into(), &left.into()).unwrap();
    js_sys::Reflect::set(&height, &"configurable".into(), &true.into()).unwrap();
    js_sys::Object::define_property(&viewport, &"height".into(), &height);
    let page = "position: fixed; top: 0; left: 0; width: 240px; height: 120px; overflow: auto";
    let (root, [trigger, list]) = opened_in(page, 30).await;
    let held: web_sys::HtmlElement = q(&root, "[role=listbox]").dyn_into().unwrap();
    js_sys::Reflect::delete_property(&viewport, &"height".into()).unwrap();
    assert!(trigger.bottom() <= 120.0, "the button is over the keyboard");
    assert!(
        list.top() >= 0.0 && list.bottom() <= left,
        "{}",
        list.bottom()
    );
    assert!(
        held.scroll_height() > held.client_height(),
        "the rest scrolls"
    );
    root.remove();
}

#[wasm_bindgen_test]
async fn the_font_list_is_the_shared_select_and_shows_each_family_in_its_own_face() {
    with_styles();
    let current = RwSignal::new(Some(FontFamily::Sans));
    let picked = RwSignal::new(None::<Option<FontFamily>>);
    let root = mount_in_container(move || {
        view! {
            <div class="ambre-ctx-section-body">
                <span class="t-font">
                    <FontPicker
                        current=current.into()
                        on_pick=Callback::new(move |f| picked.set(Some(f)))
                    />
                </span>
                <span class="t-plain">
                    <Select
                        label="Paper"
                        choices=vec![ChoiceView::text("A4")]
                        selected=Signal::derive(|| Some(Pos::<ChoiceRow>::ZERO))
                        on_pick=Callback::new(|_| {})
                    />
                </span>
            </div>
        }
    });
    leptos::task::tick().await;
    let font = q(&root, ".t-font");
    let trigger: web_sys::HtmlElement = q(&font, ".ambre-select-trigger").dyn_into().unwrap();
    let plain = q(&root, ".t-plain .ambre-select-trigger");

    // One trigger, the shared one, drawn as every other list of the panel.
    assert_eq!(all(&font, "button").len(), 1, "the list draws one trigger");
    assert_eq!(trigger.get_attribute("aria-label").as_deref(), Some("Font"));
    for property in [
        "height",
        "border-top-width",
        "border-top-color",
        "border-radius",
        "background-color",
        "font-size",
    ] {
        assert_eq!(
            computed(&trigger, property),
            computed(&plain, property),
            "the font trigger matches a list on {property}"
        );
    }

    // Each entry, and the button, previews its family in its own face.
    let list = q(&font, "[role=listbox]");
    let options = all(&list, "[role=option]");
    assert_eq!(options.len(), FONT_FAMILIES.len());
    for (option, choice) in options.iter().zip(FONT_FAMILIES) {
        assert_eq!(option.text_content().unwrap().trim(), choice.label());
        assert_eq!(inline_face(option), spelled_face(choice.css));
    }
    let value = q(&font, ".ambre-select-value");
    assert_eq!(value.text_content().unwrap().trim(), "Noto Sans");
    assert_eq!(inline_face(&value), spelled_face(FONT_FAMILIES[1].css));

    // The keyboard opens on the current family and picks the next one.
    trigger.focus().unwrap();
    key(&trigger, "Enter");
    leptos::task::tick().await;
    assert_eq!(
        active().as_ref(),
        options.get(1),
        "the current family takes the focus"
    );
    key(&options[1], "ArrowDown");
    key(&options[2], "Enter");
    leptos::task::tick().await;
    assert_eq!(picked.get_untracked(), Some(Some(FontFamily::Serif)));

    // A pointer pick of "Default" reports no family.
    let first: web_sys::HtmlElement = options[0].clone().dyn_into().unwrap();
    trigger.click();
    leptos::task::tick().await;
    first.click();
    leptos::task::tick().await;
    assert_eq!(picked.get_untracked(), Some(None));

    // A family the list does not offer shows its own name, then the face that
    // draws it (`CANVAS-104`), no entry selected.
    current.set(Some(FontFamily::Other("Calibri".to_owned())));
    leptos::task::tick().await;
    assert_eq!(value.text_content().unwrap().trim(), "Calibri (Carlito)");
    assert!(
        options
            .iter()
            .all(|o| o.get_attribute("aria-selected").as_deref() == Some("false"))
    );
    root.remove();
}

/// `CHROME-729`: a control inside a form submits nothing. Enter presses the
/// first button of a form that submits. A choice with no type would then be
/// picked by a person who only typed a name.
#[wasm_bindgen_test]
async fn no_shared_control_submits_the_form_that_holds_it() {
    let owner = Owner::new();
    owner.set();
    let sent = RwSignal::new(0_u32);
    let root = mount_in_container(move || {
        view! {
            <form on:submit=move |ev| { ev.prevent_default(); sent.update(|n| *n += 1); }>
                <SegmentBar
                    label="Who"
                    choices=vec![ChoiceView::text("Public"), ChoiceView::text("Private")]
                    selected=Signal::stored(Some(Pos::<ChoiceRow>::ZERO))
                    on_pick=Callback::new(|_| {})
                />
                <IconButton
                    icon=icondata::BsTypeBold
                    label="Bold"
                    on_press=Callback::new(|()| {})
                />
                <Select
                    label="Paper"
                    choices=vec![ChoiceView::text("A4")]
                    selected=Signal::stored(Some(Pos::<ChoiceRow>::ZERO))
                    on_pick=Callback::new(|_| {})
                />
                <Switch property=&ITALIC on=Signal::stored(false) on_turn=Callback::new(|_| {}) />
                <button r#type="submit">"Send"</button>
            </form>
        }
    });
    let buttons = root.query_selector_all("button").unwrap();
    assert!(buttons.length() >= 6, "each control draws its button");
    for i in 0..buttons.length() - 1 {
        let button: web_sys::HtmlElement = buttons.item(i).unwrap().dyn_into().unwrap();
        button.click();
        assert_eq!(sent.get_untracked(), 0, "{}", button.outer_html());
    }
    root.remove();
}
