//! Wasm tier: the button system of the context panel (`ambre-spec-shell.md`
//! section 2, the button system).
//!
//! Each test mounts action buttons under the shell stylesheet and the
//! generated token sheet, and reads the boxes a person would see.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_chrome::commands::{Command, Home, KeyBinding, KeyChar, TitleWords};
use ambre_chrome::{ActionButton, ActionFace, ActionFlow, ActionGroup, IconButton, JoinedGroup};
use ambre_core::{Categories, Commands, StaticKey};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

static LINK: Command = Command {
    id: StaticKey::<Commands>::new("t.insert.link"),
    title: TitleWords {
        en: "Link",
        fr: "Lien",
    },
    icon: Some(ambre_core::StaticKey::<ambre_core::Icons>::new("link")),
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[KeyBinding::primary(KeyChar::K)],
    category: StaticKey::<Categories>::new("insert"),
    home: Home::ContextPanel,
    description: None,
};

static ROW_ABOVE: Command = Command {
    id: StaticKey::<Commands>::new("t.row.above"),
    title: TitleWords {
        en: "Insert row above",
        fr: "Ins\u{e9}rer une ligne au-dessus",
    },
    icon: Some(ambre_core::StaticKey::<ambre_core::Icons>::new("row-above")),
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: StaticKey::<Categories>::new("edit"),
    home: Home::ContextPanel,
    description: None,
};

static DELETE_ROW: Command = Command {
    id: StaticKey::<Commands>::new("t.row.delete"),
    title: TitleWords {
        en: "Delete row",
        fr: "Supprimer la ligne",
    },
    icon: Some(ambre_core::StaticKey::<ambre_core::Icons>::new("trash")),
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[KeyBinding::primary(KeyChar::D)],
    category: StaticKey::<Categories>::new("edit"),
    home: Home::ContextPanel,
    description: None,
};

static BARE: Command = Command {
    id: StaticKey::<Commands>::new("t.bare"),
    title: TitleWords {
        en: "Bare",
        fr: "Bare",
    },
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[],
    category: StaticKey::<Categories>::new("edit"),
    home: Home::ContextPanel,
    description: None,
};

/// The icon map of the test application (`CHROME-411`).
fn icon_of(command: &Command) -> Option<icondata::Icon> {
    Some(match command.icon?.as_str() {
        "link" => icondata::LuLink,
        "row-above" => icondata::LuBetweenHorizontalStart,
        "trash" => icondata::LuTrash2,
        _ => return None,
    })
}

/// The shell stylesheet and the token sheet, as the page loads them.
const STYLES: &str = include_str!("../../ambre-app/styles.css");
const TOKENS: &str = include_str!("../../ambre-canvas/src/theme.css");

fn document() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

/// Put the two stylesheets into the page once.
fn with_styles() {
    if document().get_element_by_id("t-action-styles").is_none() {
        let sheet = document().create_element("style").unwrap();
        sheet.set_id("t-action-styles");
        sheet.set_text_content(Some(&format!("{TOKENS}\n{STYLES}")));
        document().head().unwrap().append_child(&sheet).unwrap();
    }
}

fn mount_in_container<F, N>(f: F) -> web_sys::Element
where
    F: FnOnce() -> N + 'static,
    N: IntoView + 'static,
{
    with_styles();
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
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

fn computed(el: &web_sys::Element, property: &str) -> String {
    web_sys::window()
        .unwrap()
        .get_computed_style(el)
        .unwrap()
        .unwrap()
        .get_property_value(property)
        .unwrap()
}

/// One text action beside one icon button, in a flow.
fn mount_pair() -> web_sys::Element {
    mount_in_container(move || {
        view! {
            <div style="width:284px">
                <ActionFlow>
                    <ActionButton command=&LINK icon_of=icon_of on_command=Callback::new(|_| {}) />
                    <IconButton
                        icon=icondata::LuBold
                        label="Bold"
                        on_press=Callback::new(|()| {})
                    />
                </ActionFlow>
            </div>
        }
    })
}

#[wasm_bindgen_test]
async fn a_text_action_takes_the_box_and_the_states_of_an_icon_button() {
    let root = mount_pair();
    leptos::task::tick().await;
    let action = q(&root, ".ambre-action");
    let icon = q(&root, ".ambre-icon-button:not(.ambre-action)");
    assert!(
        action.class_list().contains("ambre-icon-button"),
        "one component draws both"
    );
    for property in [
        "border-top-width",
        "border-top-style",
        "border-top-color",
        "border-top-left-radius",
        "background-color",
        "height",
        "cursor",
    ] {
        assert_eq!(
            computed(&action, property),
            computed(&icon, property),
            "`{property}` of a text action and of an icon button"
        );
    }
    root.remove();
}

#[wasm_bindgen_test]
async fn a_text_action_shows_its_16_px_icon_then_its_label_and_hugs_them() {
    let root = mount_pair();
    leptos::task::tick().await;
    let action = q(&root, ".ambre-action");
    let glyph = q(&action, "svg").get_bounding_client_rect();
    let label = q(&action, ".ambre-action-label");
    assert_eq!((glyph.width(), glyph.height()), (16.0, 16.0));
    assert_eq!(label.text_content().as_deref(), Some("Link"));
    let words = label.get_bounding_client_rect();
    assert!(glyph.right() <= words.left(), "the icon leads the label");
    let face = action.get_bounding_client_rect();
    let flow = q(&root, ".ambre-actions").get_bounding_client_rect();
    assert!(
        face.width() < flow.width() / 2.0,
        "the width hugs the content: {} of {}",
        face.width(),
        flow.width()
    );
    assert!(
        face.right() - words.right() <= 12.0 && glyph.left() - face.left() <= 10.0,
        "the padding alone surrounds the content"
    );
    root.remove();
}

#[wasm_bindgen_test]
async fn an_action_button_names_its_chord_in_the_tooltip_alone() {
    let root = mount_pair();
    leptos::task::tick().await;
    let action = q(&root, ".ambre-action");
    let chords = all(&action, ".ambre-kbd");
    assert!(!chords.is_empty(), "the tooltip names the chord");
    assert!(
        chords
            .iter()
            .all(|k| k.closest(".ambre-tip").unwrap().is_some()),
        "no chord on the face"
    );
    assert_eq!(action.get_attribute("aria-label").as_deref(), Some("Link"));
    assert!(action.get_attribute("aria-keyshortcuts").is_some());
    root.remove();
}

#[wasm_bindgen_test]
async fn the_actions_of_a_section_wrap_left_aligned_6_px_apart() {
    let root = mount_in_container(move || {
        view! {
            <div style="width:200px">
                <ActionFlow>
                    <ActionButton command=&LINK icon_of=icon_of on_command=Callback::new(|_| {}) />
                    <ActionButton command=&ROW_ABOVE icon_of=icon_of on_command=Callback::new(|_| {}) />
                    <ActionButton command=&LINK icon_of=icon_of on_command=Callback::new(|_| {}) />
                    <ActionButton command=&DELETE_ROW icon_of=icon_of on_command=Callback::new(|_| {}) />
                </ActionFlow>
            </div>
        }
    });
    leptos::task::tick().await;
    let flow = q(&root, ".ambre-actions").get_bounding_client_rect();
    let boxes: Vec<web_sys::DomRect> = all(&root, ".ambre-action")
        .iter()
        .map(web_sys::Element::get_bounding_client_rect)
        .collect();
    assert_eq!(boxes.len(), 4);
    assert!(
        (boxes[0].left() - flow.left()).abs() < 0.5,
        "the flow starts at its left edge"
    );
    let rows: Vec<f64> = {
        let mut tops: Vec<f64> = boxes.iter().map(|b| b.top()).collect();
        tops.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        tops
    };
    assert!(rows.len() >= 2, "a narrow section wraps: {rows:?}");
    for pair in boxes.windows(2) {
        if (pair[0].top() - pair[1].top()).abs() < 0.5 {
            assert!(
                (pair[1].left() - pair[0].right() - 6.0).abs() < 0.5,
                "6 px across"
            );
        } else {
            assert!(
                (pair[1].top() - pair[0].bottom() - 6.0).abs() < 0.5,
                "6 px down"
            );
            assert!(
                (pair[1].left() - flow.left()).abs() < 0.5,
                "a new line starts on the left"
            );
        }
    }
    root.remove();
}

#[wasm_bindgen_test]
async fn a_lone_universal_action_shows_its_icon_alone() {
    let root = mount_in_container(move || {
        view! {
            <ActionFlow>
                <ActionButton
                    command=&DELETE_ROW
                    icon_of=icon_of
                    face=ActionFace::Icon
                    on_command=Callback::new(|_| {})
                />
                <ActionButton command=&BARE icon_of=icon_of face=ActionFace::Icon on_command=Callback::new(|_| {}) />
            </ActionFlow>
        }
    });
    leptos::task::tick().await;
    let trash = q(&root, ".ambre-action-icon");
    assert!(
        trash
            .query_selector(".ambre-action-label")
            .unwrap()
            .is_none()
    );
    let rect = trash.get_bounding_client_rect();
    assert_eq!((rect.width(), rect.height()), (28.0, 28.0));
    assert_eq!(
        trash.get_attribute("aria-label").as_deref(),
        Some("Delete row"),
        "the tooltip and the name keep the command"
    );
    // A command with no icon keeps its words, whatever the face asks.
    let bare = q(&root, ".ambre-action-bare");
    assert_eq!(
        q(&bare, ".ambre-action-label").text_content().as_deref(),
        Some("Bare")
    );
    root.remove();
}

#[wasm_bindgen_test]
async fn a_caption_names_the_object_once_above_its_actions() {
    let pressed = RwSignal::new(None::<StaticKey<Commands>>);
    let root = mount_in_container(move || {
        view! {
            <ActionGroup caption=TitleWords { en: "Row", fr: "Ligne" }>
                <ActionButton
                    command=&ROW_ABOVE
                    icon_of=icon_of
                    label=Some(TitleWords { en: "Above", fr: "Au-dessus" })
                    on_command=Callback::new(move |id| pressed.set(Some(id)))
                />
            </ActionGroup>
        }
    });
    leptos::task::tick().await;
    let caption = q(&root, ".ambre-action-caption");
    let action = q(&root, ".ambre-action");
    assert_eq!(caption.text_content().as_deref(), Some("Row"));
    assert_eq!(
        q(&action, ".ambre-action-label").text_content().as_deref(),
        Some("Above")
    );
    assert_eq!(
        action.get_attribute("aria-label").as_deref(),
        Some("Insert row above")
    );
    assert!(caption.get_bounding_client_rect().bottom() <= action.get_bounding_client_rect().top());
    action.dyn_ref::<web_sys::HtmlElement>().unwrap().click();
    assert_eq!(pressed.get_untracked(), Some(ROW_ABOVE.id));
    root.remove();
}

#[wasm_bindgen_test]
async fn on_a_phone_an_action_button_is_at_least_44_px_high() {
    let root = mount_pair();
    leptos::task::tick().await;
    let markup = q(&root, ".ambre-actions").outer_html();
    // A frame as wide as a phone evaluates the media queries of the sheet
    // against its own width.
    let frame: web_sys::HtmlIFrameElement = document()
        .create_element("iframe")
        .unwrap()
        .dyn_into()
        .unwrap();
    frame
        .set_attribute("style", "width:390px;height:400px;border:0")
        .unwrap();
    document().body().unwrap().append_child(&frame).unwrap();
    let inner = frame.content_document().unwrap();
    let sheet = inner.create_element("style").unwrap();
    sheet.set_text_content(Some(&format!("{TOKENS}\n{STYLES}")));
    inner.head().unwrap().append_child(&sheet).unwrap();
    let body = inner.body().unwrap();
    body.set_inner_html(&markup);
    let window = frame.content_window().unwrap();
    for button in all(&body, ".ambre-action") {
        let height = button.get_bounding_client_rect().height();
        assert!(height >= 44.0, "a finger reaches it: {height} px");
        let style = window.get_computed_style(&button).unwrap().unwrap();
        assert_ne!(style.get_property_value("display").unwrap(), "none");
    }
    frame.remove();
    root.remove();
}

/// `CHROME-462`, `CHROME-463`: a joined group draws its icon buttons as one segmented
/// control. The buttons sit on one line with no gap, two neighbours share one
/// border, and only the outer corners are round.
#[wasm_bindgen_test]
async fn a_joined_group_draws_its_icons_as_one_control() {
    let root = mount_in_container(move || {
        view! {
            <JoinedGroup label="Order">
                <ActionButton command=&LINK icon_of=icon_of face=ActionFace::Icon on_command=Callback::new(|_| {}) />
                <ActionButton command=&ROW_ABOVE icon_of=icon_of face=ActionFace::Icon on_command=Callback::new(|_| {}) />
                <ActionButton command=&DELETE_ROW icon_of=icon_of face=ActionFace::Icon on_command=Callback::new(|_| {}) />
            </JoinedGroup>
        }
    });
    leptos::task::tick().await;
    let group = q(&root, ".ambre-joined");
    assert_eq!(group.get_attribute("role").as_deref(), Some("group"));
    assert_eq!(group.get_attribute("aria-label").as_deref(), Some("Order"));
    let buttons = all(&group, ":scope > button");
    assert_eq!(buttons.len(), 3);
    let rects: Vec<web_sys::DomRect> = buttons
        .iter()
        .map(|b| b.get_bounding_client_rect())
        .collect();
    for pair in rects.windows(2) {
        assert_eq!(pair[0].top(), pair[1].top(), "one line");
        assert_eq!(
            pair[1].left(),
            pair[0].right() - 1.0,
            "two neighbours share one border"
        );
    }
    let radius =
        |b: &web_sys::Element, corner: &str| computed(b, &format!("border-{corner}-radius"));
    let (first, middle, last) = (&buttons[0], &buttons[1], &buttons[2]);
    assert_ne!(
        radius(first, "top-left"),
        "0px",
        "the outer corner is round"
    );
    assert_eq!(radius(first, "top-right"), "0px");
    for corner in ["top-left", "top-right", "bottom-left", "bottom-right"] {
        assert_eq!(radius(middle, corner), "0px", "{corner}");
    }
    assert_eq!(radius(last, "top-left"), "0px");
    assert_ne!(
        radius(last, "bottom-right"),
        "0px",
        "the outer corner is round"
    );
    for button in &buttons {
        assert_eq!(
            button.get_attribute("aria-pressed"),
            None,
            "an action stays unpressed"
        );
        assert!(
            button
                .query_selector(".ambre-action-label")
                .unwrap()
                .is_none()
        );
    }
    root.remove();
}

/// `CHROME-403`: a row of action buttons under its caption fits one line in
/// German, the longest locale the mockup checks. The words are those of the
/// mockup's Row group, in a box as wide as the narrowest panel.
#[wasm_bindgen_test]
async fn a_row_of_actions_fits_one_line_in_german() {
    let root = mount_in_container(move || {
        view! {
            <div style="width:240px">
                <ActionGroup caption=TitleWords { en: "Zeile", fr: "Zeile" }>
                    <ActionButton
                        command=&ROW_ABOVE
                        icon_of=icon_of
                        label=Some(TitleWords { en: "Oberhalb", fr: "Oberhalb" })
                        on_command=Callback::new(|_| {})
                    />
                    <ActionButton
                        command=&ROW_ABOVE
                        icon_of=icon_of
                        label=Some(TitleWords { en: "Unterhalb", fr: "Unterhalb" })
                        on_command=Callback::new(|_| {})
                    />
                    <ActionButton command=&DELETE_ROW icon_of=icon_of face=ActionFace::Icon on_command=Callback::new(|_| {}) />
                </ActionGroup>
            </div>
        }
    });
    leptos::task::tick().await;
    let tops: Vec<f64> = all(&root, ".ambre-action")
        .iter()
        .map(|b| b.get_bounding_client_rect().top())
        .collect();
    assert_eq!(tops.len(), 3);
    assert!(tops.windows(2).all(|w| w[0] == w[1]), "one line: {tops:?}");
    root.remove();
}
