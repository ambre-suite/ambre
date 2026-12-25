//! The Prose chrome beside the comment panel, mounted in headless Chrome.
//! It covers the suggestion popover, the Go chip, the format bar, the slash
//! menu and a ruler drag (`features/ambre-spec-prose-track-changes.md section 4`,
//! `features/ambre-spec-prose-toolbar.md section 4`,
//! `features/ambre-spec-prose-slash-command.md section 4`,
//! `features/ambre-spec-prose-ruler.md section 4`).
//!
//! Each test mounts one surface on signals it fills by hand. It drives the
//! surface as the pointer does, then reads the elements and the signal the
//! surface writes back. The chrome is wasm-only Leptos, so these tests run
//! under `wasm-bindgen-test-runner` in headless Chrome (`just test-wasm`). On
//! the host target the whole file is empty.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_core::id::{Id, Suggestion};
use ambre_core::index::Pos;
use ambre_core::{Css, Point, PrintLength, Pt, Px, View};
use ambre_prose::chrome::{self, ProseSignals};
use ambre_prose::message::SuggestionKind;
use ambre_prose::message::{ActiveMarks, TriState};
use ambre_prose::ui::annotate::{AnnotationIntent, HoveredSuggestion, ScreenRect};
use ambre_prose::ui::ruler::{RulerDrag, RulerHandle, RulerHandles, RulerState};
use ambre_prose::ui::slash::SlashMenuState;
use ambre_prose::ui::toolbar::ToolbarState;
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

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

/// The canvas corner every test puts on the page.
fn origin() -> Point<Px<Css>> {
    Point::new(Px::<Css>::new(40.0), Px::<Css>::new(30.0))
}

/// A point on the canvas, in view pixels.
fn at(x: f32, y: f32) -> Point<Px<View>> {
    Point::new(Px::<View>::new(x), Px::<View>::new(y))
}

/// The one element under `root` that `selector` names, or `None`.
fn one(root: &web_sys::Element, selector: &str) -> Option<web_sys::HtmlElement> {
    root.query_selector(selector)
        .unwrap()
        .map(|e| e.dyn_into().unwrap())
}

/// Every element under `root` that `selector` names.
fn all(root: &web_sys::Element, selector: &str) -> Vec<web_sys::HtmlElement> {
    let found = root.query_selector_all(selector).unwrap();
    (0..found.length())
        .filter_map(|i| found.item(i))
        .map(|e| e.dyn_into().unwrap())
        .collect()
}

/// Dispatches a cancelable `mousedown` on `el`, and answers whether a
/// listener prevented its default, which keeps the focus where it was.
fn mousedown_is_held(el: &web_sys::HtmlElement) -> bool {
    let init = web_sys::PointerEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    // A pointer event is a mouse event, and the one init dictionary the
    // workspace builds for both.
    let ev = web_sys::PointerEvent::new_with_event_init_dict("mousedown", &init).unwrap();
    !el.dispatch_event(&ev).unwrap()
}

/// `PROSE-UI-148`: the popover shows over the suggestion the view names as
/// hovered, and over no other. A new hover moves the one popover, and no
/// hover takes it away.
#[wasm_bindgen_test]
async fn the_popover_sits_over_the_hovered_suggestion_alone() {
    let signals = ProseSignals::new();
    signals.canvas_origin.set(origin());
    let root =
        mount_in_container(move || view! { <chrome::ProseSuggestionPopover signals=signals /> });
    leptos::task::tick().await;
    assert!(one(&root, ".ambre-prose-suggestion").is_none(), "no hover");

    let rect = |x0: f32, y0: f32| ScreenRect {
        x0: Px::<View>::new(x0),
        y0: Px::<View>::new(y0),
        x1: Px::<View>::new(x0 + 50.0),
        y1: Px::<View>::new(y0 + 20.0),
    };
    signals.hovered.set(Some(HoveredSuggestion {
        suggestion_id: Id::<Suggestion>::mint(),
        kind: SuggestionKind::Insertion,
        rect: rect(100.0, 200.0),
    }));
    leptos::task::tick().await;
    let popovers = all(&root, ".ambre-prose-suggestion");
    assert_eq!(popovers.len(), 1);
    let r = popovers[0].get_bounding_client_rect();
    // The rectangle's corner, moved onto the page, then lifted 30 pixels.
    assert_eq!((r.left() as f32, r.top() as f32), (140.0, 200.0));
    assert!(one(&root, "[aria-label=\"Accept the insertion\"]").is_some());
    assert!(one(&root, "[aria-label=\"Reject the insertion\"]").is_some());

    signals.hovered.set(Some(HoveredSuggestion {
        suggestion_id: Id::<Suggestion>::mint(),
        kind: SuggestionKind::Deletion,
        rect: rect(300.0, 400.0),
    }));
    leptos::task::tick().await;
    let popovers = all(&root, ".ambre-prose-suggestion");
    assert_eq!(popovers.len(), 1, "one popover, over the new hover");
    let r = popovers[0].get_bounding_client_rect();
    assert_eq!((r.left() as f32, r.top() as f32), (340.0, 400.0));
    assert!(one(&root, "[aria-label=\"Accept the deletion\"]").is_some());
    assert!(one(&root, "[aria-label=\"Accept the insertion\"]").is_none());

    signals.hovered.set(None);
    leptos::task::tick().await;
    assert!(
        one(&root, ".ambre-prose-suggestion").is_none(),
        "hover gone"
    );
    root.remove();
}

/// `PROSE-UI-052`, `PROSE-UI-412`: each popover button hands its intent, naming the hovered
/// suggestion, back to the view. The DOM sends no command.
#[wasm_bindgen_test]
async fn each_popover_button_hands_its_intent_to_the_view() {
    let signals = ProseSignals::new();
    let suggestion_id = Id::<Suggestion>::mint();
    signals.hovered.set(Some(HoveredSuggestion {
        suggestion_id,
        kind: SuggestionKind::Insertion,
        rect: ScreenRect {
            x0: Px::<View>::new(100.0),
            y0: Px::<View>::new(200.0),
            x1: Px::<View>::new(150.0),
            y1: Px::<View>::new(220.0),
        },
    }));
    let root =
        mount_in_container(move || view! { <chrome::ProseSuggestionPopover signals=signals /> });
    leptos::task::tick().await;

    let accept = one(&root, ".ambre-prose-suggestion-accept").unwrap();
    assert_eq!(accept.text_content().as_deref(), Some("Accept"));
    accept.click();
    assert_eq!(
        signals.intent.get_untracked(),
        Some(AnnotationIntent::Accept { suggestion_id })
    );
    signals.intent.set(None);
    let reject = one(&root, ".ambre-prose-suggestion-reject").unwrap();
    assert_eq!(reject.text_content().as_deref(), Some("Reject"));
    reject.click();
    assert_eq!(
        signals.intent.get_untracked(),
        Some(AnnotationIntent::Reject { suggestion_id })
    );
    root.remove();
}

/// The `aria-pressed` value of each format bar control, in bar order.
fn pressed(root: &web_sys::Element) -> Vec<String> {
    all(root, ".ambre-format-control")
        .iter()
        .map(|c| c.get_attribute("aria-pressed").unwrap_or_default())
        .collect()
}

/// `PROSE-UI-053`: the bar is on the page only while the view gives it an
/// anchor. `PROSE-UI-096`: a mark the selection carries in part reads
/// mixed, never the state of either end.
#[wasm_bindgen_test]
async fn the_format_bar_follows_its_anchor_and_reports_each_mark() {
    let signals = ProseSignals::new();
    signals.canvas_origin.set(origin());
    let root = mount_in_container(
        move || view! { <chrome::ProseFormatBar signals=signals cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> },
    );
    leptos::task::tick().await;
    assert!(one(&root, ".ambre-format-bar").is_none(), "no selection");

    signals.toolbar.set(ToolbarState {
        anchor: Some(at(200.0, 100.0)),
        active: None,
        values: None,
        held: ambre_prose::ui::panel::TextSelected::Held,
        picture: None,
        copying: ambre_prose::ui::format_copy::FormatCopy::Off,
    });
    leptos::task::tick().await;
    assert!(one(&root, ".ambre-format-bar").is_some());
    assert_eq!(pressed(&root), ["false"; 4], "no answer yet: nothing on");

    signals.toolbar.set(ToolbarState {
        anchor: Some(at(200.0, 100.0)),
        active: Some(ActiveMarks {
            bold: TriState::On,
            italic: TriState::Mixed,
            ..ActiveMarks::default()
        }),
        values: None,
        held: ambre_prose::ui::panel::TextSelected::Held,
        picture: None,
        copying: ambre_prose::ui::format_copy::FormatCopy::Off,
    });
    leptos::task::tick().await;
    assert_eq!(pressed(&root), ["true", "mixed", "false", "false"]);

    signals.toolbar.set(ToolbarState::default());
    leptos::task::tick().await;
    assert!(one(&root, ".ambre-format-bar").is_none(), "selection gone");
    root.remove();
}

/// `PROSE-UI-098`: a press on each control hands that control's command id
/// back to the view, the one id its chord resolves to. The press keeps the
/// focus where it was, so the selection stays.
#[wasm_bindgen_test]
async fn a_control_press_hands_its_command_back_and_keeps_the_focus() {
    let signals = ProseSignals::new();
    signals.toolbar.set(ToolbarState {
        anchor: Some(at(200.0, 100.0)),
        active: None,
        values: None,
        held: ambre_prose::ui::panel::TextSelected::Held,
        picture: None,
        copying: ambre_prose::ui::format_copy::FormatCopy::Off,
    });
    let root = mount_in_container(
        move || view! { <chrome::ProseFormatBar signals=signals cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> },
    );
    leptos::task::tick().await;

    let controls = all(&root, ".ambre-format-control");
    let ids: Vec<_> = ambre_prose::ui::commands::BAR_MARKS
        .iter()
        .map(|(id, _)| *id)
        .chain([ambre_prose::ui::commands::LINK])
        .collect();
    assert_eq!(controls.len(), ids.len());
    for (control, id) in controls.iter().zip(ids) {
        assert!(mousedown_is_held(control), "{id:?} takes the focus");
        signals.format.set(None);
        control.click();
        assert_eq!(signals.format.get_untracked(), Some(id));
    }
    root.remove();
}

/// `PROSE-UI-089`: the slash menu lists the items the view gives it, marks
/// the selected one, and hands back the place of the item clicked. A press
/// inside it keeps the focus in the text, and a click is the one gesture
/// that picks.
#[wasm_bindgen_test]
async fn the_slash_menu_hands_back_the_item_clicked() {
    let signals = ProseSignals::new();
    signals.canvas_origin.set(origin());
    let root = mount_in_container(move || view! { <chrome::ProseSlashMenu signals=signals /> });
    leptos::task::tick().await;
    assert!(one(&root, ".ambre-prose-slash-menu").is_none(), "no slash");

    signals.slash.set(SlashMenuState {
        anchor: Some(at(100.0, 50.0)),
        query: String::new(),
        items: vec!["Heading 1", "Bullet list", "Quote"].into(),
        selected: Pos::new(1),
    });
    leptos::task::tick().await;
    let menu = one(&root, ".ambre-prose-slash-menu").unwrap();
    let r = menu.get_bounding_client_rect();
    // The anchor moved onto the page, then dropped 4 pixels. No stylesheet
    // sets the list's margin, so the border box sits below it by that margin.
    let margin = window()
        .get_computed_style(&menu)
        .unwrap()
        .unwrap()
        .get_property_value("margin-top")
        .unwrap();
    let margin: f32 = margin.trim_end_matches("px").parse().unwrap();
    assert_eq!((r.left() as f32, r.top() as f32 - margin), (140.0, 84.0));
    let items = all(&root, ".ambre-prose-slash-item");
    let labels: Vec<_> = items.iter().map(|i| i.text_content().unwrap()).collect();
    assert_eq!(labels, ["Heading 1", "Bullet list", "Quote"]);
    let selected: Vec<_> = items
        .iter()
        .map(|i| i.get_attribute("aria-selected").unwrap())
        .collect();
    assert_eq!(selected, ["false", "true", "false"]);

    assert!(mousedown_is_held(&items[2]), "a press takes the focus");
    assert_eq!(signals.slash_pick.get_untracked(), None, "a press picks");
    items[2].click();
    assert_eq!(signals.slash_pick.get_untracked(), Some(Pos::new(2)));
    root.remove();
}

/// Dispatches the pointer event `kind` on `el`, at `x` on the page.
fn pointer(el: &web_sys::Element, kind: &str, x: f32) {
    pointer_at(el, kind, x, 40);
}

/// A pointer event of `kind` at `x` and `y`, dispatched on `el`.
fn pointer_at(el: &web_sys::Element, kind: &str, x: f32, y: i32) {
    let init = web_sys::PointerEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_pointer_id(1);
    init.set_is_primary(true);
    init.set_client_x(x as i32);
    init.set_client_y(y);
    let ev = web_sys::PointerEvent::new_with_event_init_dict(kind, &init).unwrap();
    el.dispatch_event(&ev).unwrap();
}

/// A ruler of one page column, the caret in a paragraph indented 36 points.
fn a_ruler() -> RulerState {
    RulerState {
        visible: RulerHandles::Visible,
        canvas_width: Px::<View>::new(900.0),
        sheet_left: Px::<View>::new(20.0),
        sheet_width: Px::<View>::new(571.0),
        page_left: Px::<View>::new(80.0),
        content_width: Px::<View>::new(451.0),
        point_width: Px::<View>::new(4.0 / 3.0),
        indent_first: PrintLength::<Pt>::new(0.0),
        indent_left: PrintLength::<Pt>::new(36.0),
        indent_right: PrintLength::<Pt>::new(0.0),
        ..RulerState::default()
    }
}

/// `PROSE-UI-284`: a hidden ruler leaves the page bare, and shown again it
/// comes back. The toggle is view state alone: it reaches no release, so
/// nothing is written.
#[wasm_bindgen_test]
async fn a_hidden_ruler_leaves_the_page_bare() {
    use ambre_prose::ui::ruler::RulerShown;
    let signals = ProseSignals::new();
    assert_eq!(
        signals.ruler_shown.get_untracked(),
        RulerShown::Hidden,
        "the ruler is hidden by default"
    );
    signals.ruler_shown.set(RulerShown::Shown);
    signals.canvas_origin.set(origin());
    signals.ruler.set(a_ruler());
    let root = mount_in_container(move || view! { <chrome::ProseRuler signals=signals /> });
    leptos::task::tick().await;
    assert_eq!(all(&root, ".ambre-prose-ruler-handle").len(), 4);
    signals.ruler_shown.set(RulerShown::Hidden);
    leptos::task::tick().await;
    assert!(
        all(&root, ".ambre-prose-ruler-handle").is_empty(),
        "a hidden ruler shows"
    );
    assert_eq!(signals.ruler_release.get_untracked(), None);
    signals.ruler_shown.set(RulerShown::Shown);
    leptos::task::tick().await;
    assert_eq!(all(&root, ".ambre-prose-ruler-handle").len(), 4);
    root.remove();
}

/// `PROSE-UI-076`: a ruler handle in motion follows the pointer and hands
/// nothing back. `PROSE-UI-063`: its release hands back one value, the
/// indent where the pointer let go.
#[wasm_bindgen_test]
async fn a_ruler_drag_hands_back_one_release() {
    let signals = ProseSignals::new();
    let ruler = a_ruler();
    signals.canvas_origin.set(origin());
    signals.ruler.set(ruler.clone());
    signals
        .ruler_shown
        .set(ambre_prose::ui::ruler::RulerShown::Shown);
    let root = mount_in_container(move || view! { <chrome::ProseRuler signals=signals /> });
    leptos::task::tick().await;

    // The left indent block, the third of the four keys.
    let handle: web_sys::Element = all(&root, ".ambre-prose-ruler-handle")[2].clone().into();
    let centre = |el: &web_sys::Element| {
        let r = el.get_bounding_client_rect();
        (r.left() + r.width() / 2.0) as f32
    };
    let start = centre(&handle);
    assert_eq!(
        handle.text_content().as_deref(),
        Some(""),
        "no glyph draws the marker"
    );
    assert_eq!(handle.get_attribute("data-dragging"), None);
    pointer(&handle, "pointerdown", start);
    leptos::task::tick().await;
    // `PROSE-UI-257`: the marker in hand shows its drag state.
    assert_eq!(
        handle.get_attribute("data-dragging").as_deref(),
        Some("true")
    );
    for step in 1..=3 {
        pointer(&handle, "pointermove", start + 20.0 * step as f32);
        leptos::task::tick().await;
        assert_eq!(signals.ruler_release.get_untracked(), None, "step {step}");
        assert!(
            (centre(&handle) - (start + 20.0 * step as f32)).abs() < 0.5,
            "step {step}: the handle stays behind the pointer"
        );
    }
    pointer(&handle, "pointerup", start + 60.0);
    leptos::task::tick().await;

    let dropped = Px::<Css>::new(start + 60.0).in_canvas(origin().x);
    let expected = RulerDrag::press(RulerHandle::IndentLeft, dropped)
        .release(&ruler, ambre_prose::message::TabAlignment::Left);
    assert_eq!(signals.ruler_release.get_untracked(), Some(expected));
    assert_eq!(
        handle.get_attribute("data-dragging"),
        None,
        "the drag state ends"
    );
    signals.ruler_release.set(None);
    pointer(&handle, "pointerup", start + 80.0);
    assert_eq!(signals.ruler_release.get_untracked(), None, "one release");
    root.remove();
}

/// `PROSE-UI-460`, `PROSE-UI-461`: the edge of a margin follows the pointer
/// on either band, under a guide and a badge. It hands nothing back until
/// it lets go. Its release hands back one value, the margin where the
/// pointer let go.
#[wasm_bindgen_test]
async fn a_margin_edge_drag_hands_back_one_release() {
    use ambre_prose::ui::ruler::{RulerShown, length_text};
    let signals = ProseSignals::new();
    let ruler = RulerState {
        canvas_height: Px::<View>::new(700.0),
        sheet_top: Px::<View>::new(10.0),
        sheet_height: Px::<View>::new(800.0),
        body_top: Px::<View>::new(85.0),
        body_height: Px::<View>::new(650.0),
        ..a_ruler()
    };
    signals.canvas_origin.set(origin());
    signals.ruler.set(ruler.clone());
    signals.ruler_shown.set(RulerShown::Shown);
    let root = mount_in_container(move || view! { <chrome::ProseRuler signals=signals /> });
    leptos::task::tick().await;
    for (side, handle) in [
        ("left", RulerHandle::MarginLeft),
        ("top", RulerHandle::MarginTop),
    ] {
        let edge: web_sys::Element =
            one(&root, &format!(".ambre-ruler-edge[data-edge=\"{side}\"]"))
                .expect("an edge")
                .into();
        assert_eq!(edge.get_attribute("role").as_deref(), Some("slider"));
        let across = side == "left";
        let along = |el: &web_sys::Element| {
            let r = el.get_bounding_client_rect();
            if across {
                r.left() as f32
            } else {
                r.top() as f32
            }
        };
        let start = along(&edge);
        let press = |kind: &str, to: f32| {
            if across {
                pointer(&edge, kind, to);
            } else {
                pointer_at(&edge, kind, 5.0, to as i32);
            }
        };
        press("pointerdown", start);
        leptos::task::tick().await;
        assert_eq!(edge.get_attribute("data-dragging").as_deref(), Some("true"));
        for step in 1..=3 {
            press("pointermove", start + 10.0 * step as f32);
            leptos::task::tick().await;
            assert_eq!(
                signals.ruler_release.get_untracked(),
                None,
                "{side} step {step}"
            );
            assert!(
                (along(&edge) - (start + 10.0 * step as f32)).abs() < 1.0,
                "{side} step {step}"
            );
            assert_eq!(all(&root, ".ambre-ruler-guide").len(), 1, "{side}: a guide");
            let to = start + 10.0 * step as f32;
            let at = if across {
                Px::<Css>::new(to).in_canvas(origin().x)
            } else {
                Px::<Css>::new(to).in_canvas(origin().y)
            };
            let badge = all(&root, ".ambre-ruler-badge")[0].text_content();
            assert_eq!(
                badge,
                Some(length_text(ruler.points_at(handle, at), ruler.measure))
            );
        }
        press("pointerup", start + 30.0);
        leptos::task::tick().await;
        let dropped = if across {
            Px::<Css>::new(start + 30.0).in_canvas(origin().x)
        } else {
            Px::<Css>::new(start + 30.0).in_canvas(origin().y)
        };
        let expected = RulerDrag::press(handle, dropped)
            .release(&ruler, ambre_prose::message::TabAlignment::Left);
        assert_eq!(
            signals.ruler_release.get_untracked(),
            Some(expected),
            "{side}"
        );
        assert!(
            all(&root, ".ambre-ruler-guide").is_empty(),
            "{side}: no guide after"
        );
        signals.ruler_release.set(None);
    }
    root.remove();
}

/// `PROSE-UI-386`, `PROSE-UI-382`, `PROSE-UI-389`: a press on the scale
/// starts a new stop. While it is held, a guide drops into the page and a
/// badge names its value. The release hands back a new stop of the
/// alignment the selector picked.
#[wasm_bindgen_test]
async fn a_press_on_the_scale_places_a_stop_of_the_picked_alignment() {
    use ambre_prose::message::TabAlignment;
    use ambre_prose::ui::ruler::{RulerShown, length_text};
    let signals = ProseSignals::new();
    let ruler = a_ruler();
    signals.canvas_origin.set(origin());
    signals.ruler.set(ruler.clone());
    signals.ruler_shown.set(RulerShown::Shown);
    let root = mount_in_container(move || view! { <chrome::ProseRuler signals=signals /> });
    leptos::task::tick().await;
    let select: web_sys::HtmlElement = all(&root, ".ambre-ruler-select")[0]
        .clone()
        .dyn_into()
        .unwrap();
    select.click();
    leptos::task::tick().await;
    let paper: web_sys::Element = all(&root, ".ambre-ruler-paper")[0].clone().into();
    let at = origin().x.get() + 300.0;
    pointer(&paper, "pointerdown", at);
    leptos::task::tick().await;
    assert_eq!(all(&root, ".ambre-ruler-guide").len(), 1, "a guide drops");
    let dropped = Px::<Css>::new(at).in_canvas(origin().x);
    let points = ruler.points_at(RulerHandle::NewStop, dropped);
    let badge = all(&root, ".ambre-ruler-badge")[0].text_content();
    assert_eq!(badge, Some(length_text(points, ruler.measure)));
    assert_eq!(signals.ruler_release.get_untracked(), None, "nothing yet");
    pointer(&paper, "pointerup", at);
    leptos::task::tick().await;
    let expected =
        RulerDrag::press(RulerHandle::NewStop, dropped).release(&ruler, TabAlignment::Center);
    assert_eq!(signals.ruler_release.get_untracked(), Some(expected));
    assert!(
        all(&root, ".ambre-ruler-guide").is_empty(),
        "the guide goes"
    );
    root.remove();
}

/// `PROSE-UI-388`: a stop dragged off the ruler shows it, and its release
/// hands back a removal.
#[wasm_bindgen_test]
async fn a_stop_pulled_off_the_ruler_hands_back_a_removal() {
    use ambre_prose::message::{TabAlignment, TabLeader, TabStop};
    use ambre_prose::ui::ruler::{OnRuler, RulerShown};
    let signals = ProseSignals::new();
    let stop = TabStop {
        position: PrintLength::<Pt>::new(90.0),
        alignment: TabAlignment::Right,
        leader: TabLeader::None,
    };
    let ruler = RulerState {
        tab_stops: vec![stop],
        ..a_ruler()
    };
    signals.canvas_origin.set(origin());
    signals.ruler.set(ruler.clone());
    signals.ruler_shown.set(RulerShown::Shown);
    let root = mount_in_container(move || view! { <chrome::ProseRuler signals=signals /> });
    leptos::task::tick().await;
    let mark: web_sys::Element = all(&root, ".ambre-prose-ruler-stop")[0].clone().into();
    let at = ruler
        .handle_at(RulerHandle::Stop(stop))
        .on_page(origin().x)
        .get();
    pointer(&mark, "pointerdown", at);
    pointer_at(&mark, "pointermove", at, 400);
    leptos::task::tick().await;
    assert_eq!(mark.get_attribute("data-pulled").as_deref(), Some("true"));
    pointer_at(&mark, "pointerup", at, 400);
    leptos::task::tick().await;
    let release = signals.ruler_release.get_untracked().expect("one release");
    assert_eq!(release.handle, RulerHandle::Stop(stop));
    assert_eq!(release.on, OnRuler::PulledOff);
    root.remove();
}

/// `PROSE-UI-464`, `PROSE-UI-465`, `CHROME-634`: over a misspelled word the
/// page menu opens on its spelling group. The wait row comes first, then the
/// suggestions in bold. Ignore all and Add to dictionary follow, then a
/// separator and the clipboard.
#[wasm_bindgen_test]
fn the_spelling_group_heads_the_page_menu_in_bold() {
    use ambre_chrome::{Availability, MenuEntry, RowWeight};
    use ambre_convert::spelling::SpellWord;
    use ambre_core::Validated;
    use ambre_core::index::Span;
    use ambre_prose::message::DocChar;
    use ambre_prose::ui::annotate::{Offered, SpellingMenu};
    use ambre_prose::ui::commands as c;

    let block_id = ambre_prose::logic::outcome::block_id(loro::TreeID::new(1, 0));
    let range = Span::<DocChar>::new(Pos::<DocChar>::new(2), Pos::<DocChar>::new(9));
    let menu = |suggestions| SpellingMenu {
        block_id,
        range,
        suggestions,
    };
    let rows = |entries: &[MenuEntry]| -> Vec<(String, RowWeight, Availability)> {
        entries
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item(item) => {
                    Some((item.label().to_owned(), item.weight(), item.availability()))
                }
                MenuEntry::Separator => {
                    Some(("-".to_owned(), RowWeight::Regular, Availability::Enabled))
                }
                MenuEntry::Note(_) => None,
            })
            .collect()
    };
    let (on, off) = (Availability::Enabled, Availability::Disabled);
    let (bold, plain) = (RowWeight::Strong, RowWeight::Regular);

    let waiting =
        chrome::context_entries(chrome::MenuSelection::Caret, Some(&menu(Offered::Waiting)));
    let head: Vec<_> = rows(&waiting).into_iter().take(5).collect();
    assert_eq!(
        head,
        [
            ("Looking for suggestions...".to_owned(), plain, off),
            ("Ignore all".to_owned(), plain, on),
            ("Add to dictionary".to_owned(), plain, on),
            ("-".to_owned(), plain, on),
            ("Cut".to_owned(), plain, off),
        ]
    );

    let receive = Validated::<SpellWord>::parse("receive").unwrap();
    let relieve = Validated::<SpellWord>::parse("relieve").unwrap();
    let ready = chrome::context_entries(
        chrome::MenuSelection::Caret,
        Some(&menu(Offered::Ready(vec![receive, relieve]))),
    );
    let head: Vec<_> = rows(&ready).into_iter().take(3).collect();
    assert_eq!(
        head,
        [
            ("receive".to_owned(), bold, on),
            ("relieve".to_owned(), bold, on),
            ("Ignore all".to_owned(), plain, on),
        ]
    );
    let none = chrome::context_entries(
        chrome::MenuSelection::Caret,
        Some(&menu(Offered::Ready(Vec::new()))),
    );
    assert_eq!(rows(&none)[0], ("No suggestions".to_owned(), plain, off));

    assert!(
        matches!(&ready[0], MenuEntry::Item(first) if first.command() == c::SPELL_PICKS[0]),
        "the first suggestion runs the first pick"
    );
}

/// `PROSE-UI-364`, `PROSE-UI-365`: the Go chip sits under the reference or
/// the entry the tap landed on, as a text action: the icon, then `Go`. Its
/// press hands the Go intent back to the view. The DOM sends no command.
#[wasm_bindgen_test]
async fn the_go_chip_sits_under_its_target_and_hands_back_go() {
    use ambre_prose::ui::annotate::GoChip;

    let signals = ProseSignals::new();
    signals.canvas_origin.set(origin());
    let root = mount_in_container(move || view! { <chrome::ProseGoChip signals=signals /> });
    leptos::task::tick().await;
    assert!(one(&root, ".ambre-prose-go").is_none(), "nothing tapped");

    signals.go_chip.set(Some(GoChip {
        rect: ScreenRect {
            x0: Px::<View>::new(100.0),
            y0: Px::<View>::new(200.0),
            x1: Px::<View>::new(150.0),
            y1: Px::<View>::new(220.0),
        },
    }));
    leptos::task::tick().await;
    let r = one(&root, ".ambre-prose-go")
        .unwrap()
        .get_bounding_client_rect();
    // Under the target: its corner moved onto the page, 4 pixels below it.
    assert_eq!((r.left() as f32, r.top() as f32), (140.0, 254.0));
    let button = one(&root, ".ambre-prose-go .ambre-action-text").unwrap();
    assert!(button.query_selector("svg").unwrap().is_some(), "the icon");
    assert_eq!(
        one(&root, ".ambre-prose-go .ambre-action-label")
            .unwrap()
            .text_content()
            .as_deref(),
        Some("Go")
    );
    button.click();
    assert_eq!(signals.intent.get_untracked(), Some(AnnotationIntent::Go));

    signals.go_chip.set(None);
    leptos::task::tick().await;
    assert!(one(&root, ".ambre-prose-go").is_none(), "closed");
    root.remove();
}

/// `PROSE-UI-262`: the bar shows, in order, bold, italic, underline, the
/// link, the paragraph style list, the comment and the copy of a format. The list hands its pick to the view. The comment and the link
/// open a field whose Enter hands its text to the view.
#[wasm_bindgen_test]
async fn the_format_bar_follows_the_mockup_and_opens_its_fields() {
    use ambre_prose::ui::panel::{PanelKind, TextValue};
    use ambre_prose::ui::toolbar::BarPrompt;
    let signals = ProseSignals::new();
    signals.canvas_origin.set(origin());
    signals.toolbar.set(ToolbarState {
        anchor: Some(at(200.0, 100.0)),
        active: None,
        values: None,
        held: ambre_prose::ui::panel::TextSelected::Held,
        picture: None,
        copying: ambre_prose::ui::format_copy::FormatCopy::Off,
    });
    let root = mount_in_container(move || {
        view! { <chrome::ProseFormatBar signals=signals cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    });
    leptos::task::tick().await;
    // A mark control names its command by its label. The list and the
    // comment name theirs by their marker. In document order, they follow
    // the context bar of the selection (`CHROME-208`).
    let shown: Vec<String> = all(
        &root,
        ".ambre-format-control, .ambre-format-bar [data-reach]",
    )
    .iter()
    .map(|e| {
        e.get_attribute("data-reach")
            .or_else(|| e.get_attribute("aria-label"))
            .unwrap_or_default()
    })
    .collect();
    let expected = PanelKind::Text.bar();
    assert_eq!(shown.len(), expected.len(), "{shown:?}");
    for (found, entry) in shown.iter().zip(expected) {
        let named = match entry {
            ambre_chrome::commands::Reach::Command(id) => {
                ambre_commands::find(ambre_prose::ui::commands::COMMANDS, *id)
                    .map(|c| c.title.pick(&ambre_commands::Locale::En).into_string())
                    .is_some_and(|label| *found == label)
            }
            _ => false,
        };
        assert!(
            named || entry.matches_marker(found),
            "{found} is not {entry:?}"
        );
    }

    // The paragraph style list: a pick is one write.
    let option = |label: &str| -> web_sys::HtmlElement {
        all(
            &root,
            "[role=\"listbox\"][aria-label=\"Paragraph style\"] [role=\"option\"]",
        )
        .into_iter()
        .find(|o| o.text_content().unwrap_or_default() == label)
        .expect("the option")
    };
    option("Heading 1").click();
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::Kind(
            ambre_prose::message::ParagraphKind::Heading(ambre_prose::message::HeadingLevel::H1)
        ))
    );

    // The list names the style of the selection after its glyph: Body
    // before the Logic thread answers, then the style it reads
    // (`PROSE-UI-290`).
    let trigger = one(&root, ".ambre-format-bar .ambre-select .ambre-select-value")
        .expect("the list trigger");
    assert_eq!(trigger.text_content().unwrap_or_default(), "Body");
    signals.toolbar.update(|bar| {
        let mut marks = ambre_prose::message::ActiveMarks::default();
        marks.values.kind = ambre_commands::Reading::Uniform(Some(
            ambre_prose::message::ParagraphKind::Heading(ambre_prose::message::HeadingLevel::H2),
        ));
        bar.active = Some(marks);
    });
    leptos::task::tick().await;
    let trigger = one(&root, ".ambre-format-bar .ambre-select .ambre-select-value")
        .expect("the list trigger");
    assert_eq!(trigger.text_content().unwrap_or_default(), "Heading 2");
    // The glyph is an SVG element, no HTML element, so it is queried as an
    // element alone.
    assert!(
        root.query_selector(".ambre-format-bar .ambre-select-trigger > svg:first-child")
            .unwrap()
            .is_some(),
        "the heading glyph comes first"
    );

    // The comment of the bar opens its field under the bar; Enter hands the
    // text to the view.
    let comment = one(&root, ".ambre-format-bar [aria-label=\"Comment\"]")
        .expect("the bar holds the comment");
    comment.click();
    leptos::task::tick().await;
    assert_eq!(signals.prompt.get_untracked(), Some(BarPrompt::Comment));
    let field: web_sys::HtmlInputElement = one(&root, ".ambre-format-prompt")
        .expect("the field")
        .dyn_into()
        .unwrap();
    field.set_value("Why?");
    let enter = web_sys::KeyboardEventInit::new();
    enter.set_key("Enter");
    enter.set_bubbles(true);
    let event =
        web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &enter).unwrap();
    field.dispatch_event(&event).unwrap();
    assert!(matches!(
        signals.intent.get_untracked(),
        Some(ambre_prose::ui::annotate::AnnotationIntent::Comment { text }) if text == "Why?"
    ));
    assert_eq!(signals.prompt.get_untracked(), None, "the field closes");

    // The link field hands its address to the view.
    signals.prompt.set(Some(BarPrompt::Link));
    leptos::task::tick().await;
    let field: web_sys::HtmlInputElement = one(&root, ".ambre-format-prompt")
        .expect("the field")
        .dyn_into()
        .unwrap();
    field.set_value("https://example.org");
    field.dispatch_event(&event).unwrap();
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::Link(Some(ambre_core::LinkUrl::new(
            "https://example.org".to_owned()
        ))))
    );
    root.remove();
}

/// `PROSE-UI-262`, `PROSE-UI-529`: the copy of a format is the last control
/// of the bar. A press hands its id to the view, and the control and the
/// pointer over the page show the mode, over a link too.
#[wasm_bindgen_test]
async fn the_format_copy_shows_its_mode_in_the_bar_and_in_the_pointer() {
    use ambre_prose::chrome::{LinkHover, PageCursor};
    use ambre_prose::ui::commands::COPY_FORMAT;
    use ambre_prose::ui::format_copy::FormatCopy;
    let signals = ProseSignals::new();
    signals.toolbar.set(a_selection(None));
    let root = mount_in_container(move || {
        view! { <chrome::ProseFormatBar signals=signals cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    });
    leptos::task::tick().await;
    let control = |root: &web_sys::Element| {
        let reach = ambre_chrome::commands::Reach::Command(COPY_FORMAT).marker();
        one(root, &format!(".ambre-format-bar [data-reach=\"{reach}\"]"))
            .expect("the bar holds the control")
    };
    let pressed = |root: &web_sys::Element| control(root).get_attribute("aria-pressed");
    assert_eq!(pressed(&root).as_deref(), Some("false"));
    assert_eq!(signals.page_cursor(), PageCursor::Text);
    signals.over_link.set(LinkHover::OverLink);
    assert_eq!(signals.page_cursor(), PageCursor::Link);
    control(&root).click();
    assert_eq!(signals.format.get_untracked(), Some(COPY_FORMAT));

    signals.toolbar.update(|bar| bar.copying = FormatCopy::Kept);
    leptos::task::tick().await;
    assert_eq!(pressed(&root).as_deref(), Some("true"));
    assert_eq!(signals.page_cursor(), PageCursor::CopyFormat);
    root.remove();
}

/// The buttons of the phone text bar under `root`, in their order.
fn text_bar_buttons(root: &web_sys::Element) -> Vec<web_sys::HtmlElement> {
    all(root, ".ambre-prose-text-bar > button")
}

/// The name each button of the phone text bar reads, in its order.
fn text_bar_names(root: &web_sys::Element) -> Vec<String> {
    text_bar_buttons(root)
        .iter()
        .map(|b| b.get_attribute("aria-label").unwrap_or_default())
        .collect()
}

/// The title of a command of the page, in English.
fn title_of(id: ambre_core::StaticKey<ambre_core::Commands>) -> String {
    ambre_commands::find(ambre_prose::ui::commands::COMMANDS, id)
        .map(|c| c.title.pick(&ambre_commands::Locale::En).into_string())
        .unwrap()
}

/// A text field that holds the focus, as the text pipe of the page does
/// while the person types.
fn focused_pipe() -> web_sys::HtmlElement {
    let pipe: web_sys::HtmlElement = document()
        .create_element("textarea")
        .unwrap()
        .dyn_into()
        .unwrap();
    document().body().unwrap().append_child(&pipe).unwrap();
    pipe.focus().unwrap();
    pipe
}

/// Whether `el` holds the focus of the page.
fn holds_focus(el: &web_sys::HtmlElement) -> bool {
    document()
        .active_element()
        .is_some_and(|a| a.is_same_node(Some(el)))
}

/// A selection the view gives the bars, with the marks it reads.
fn a_selection(active: Option<ActiveMarks>) -> ToolbarState {
    ToolbarState {
        anchor: Some(at(200.0, 100.0)),
        active,
        values: None,
        held: ambre_prose::ui::panel::TextSelected::Held,
        picture: None,
        copying: ambre_prose::ui::format_copy::FormatCopy::Off,
    }
}

/// `PROSE-UI-334`: the text bar shows Bold, Italic, Underline, Link and
/// Bulleted list, then `Aa` and the key that hides the keyboard. It shows
/// over a selection and over a caret, and not with neither. `PROSE-UI-335`:
/// the marks and the link report the state of the whole selection.
#[wasm_bindgen_test]
async fn the_phone_text_bar_follows_the_mockup() {
    use ambre_prose::ui::commands::{BOLD, ITALIC, LINK, UNDERLINE};
    let signals = ProseSignals::new();
    let root = mount_in_container(move || view! { <chrome::ProseTextBar signals=signals /> });
    leptos::task::tick().await;
    assert!(
        text_bar_buttons(&root).is_empty(),
        "no selection and no caret"
    );

    let names = [
        title_of(BOLD),
        title_of(ITALIC),
        title_of(UNDERLINE),
        title_of(LINK),
        "Bulleted list".to_owned(),
        "Formatting".to_owned(),
        "Hide the keyboard".to_owned(),
    ];
    signals.caret.set(Some(Pos::new(0)));
    leptos::task::tick().await;
    assert_eq!(text_bar_names(&root), names, "over a caret");
    signals.caret.set(None);
    signals.toolbar.set(a_selection(None));
    leptos::task::tick().await;
    assert_eq!(text_bar_names(&root), names, "over a selection");

    let state = |root: &web_sys::Element| -> Vec<String> {
        text_bar_buttons(root)
            .iter()
            .take(4)
            .map(|b| b.get_attribute("aria-pressed").unwrap_or_default())
            .collect()
    };
    assert_eq!(state(&root), ["false"; 4], "no answer yet: nothing on");
    signals.toolbar.set(a_selection(Some(ActiveMarks {
        bold: TriState::On,
        italic: TriState::Mixed,
        link: Some(ambre_core::LinkUrl::new("https://ambre.example".to_owned())),
        ..ActiveMarks::default()
    })));
    leptos::task::tick().await;
    assert_eq!(state(&root), ["true", "mixed", "false", "true"]);

    signals.toolbar.set(ToolbarState::default());
    leptos::task::tick().await;
    assert!(text_bar_buttons(&root).is_empty(), "the selection went");
    root.remove();
}

/// `PROSE-UI-340`: a mark or the link of the text bar hands back the id its
/// chord hands. `PROSE-UI-341`: the list hands one write of a bulleted list.
/// `PROSE-UI-342`: no press takes the focus from the text.
#[wasm_bindgen_test]
async fn a_text_bar_press_hands_its_command_back_and_keeps_the_keyboard() {
    use ambre_prose::ui::commands::{BAR_MARKS, LINK};
    use ambre_prose::ui::panel::TextValue;
    let signals = ProseSignals::new();
    signals.toolbar.set(a_selection(None));
    let root = mount_in_container(move || view! { <chrome::ProseTextBar signals=signals /> });
    leptos::task::tick().await;
    let buttons = text_bar_buttons(&root);
    assert_eq!(buttons.len(), 7);
    for button in &buttons {
        assert!(mousedown_is_held(button), "a press takes the focus");
    }
    let ids: Vec<_> = BAR_MARKS.iter().map(|(id, _)| *id).chain([LINK]).collect();
    for (button, id) in buttons.iter().zip(ids) {
        signals.format.set(None);
        button.click();
        assert_eq!(signals.format.get_untracked(), Some(id));
    }
    signals.format.set(None);
    buttons[4].click();
    assert_eq!(signals.format.get_untracked(), None, "the list is no mark");
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::Kind(ambre_prose::message::ParagraphKind::List(
            ambre_prose::message::ListStyle::Bullet
        )))
    );
    root.remove();
}

/// `PROSE-UI-343`: `Aa` opens the context panel as a sheet and hides the
/// keyboard. `PROSE-UI-336`: the bar leaves while the sheet shows, and comes
/// back once it closes.
#[wasm_bindgen_test]
async fn aa_opens_the_sheet_and_hides_the_keyboard() {
    use ambre_chrome::PhoneSheet;
    let signals = ProseSignals::new();
    signals.toolbar.set(a_selection(None));
    let root = mount_in_container(move || view! { <chrome::ProseTextBar signals=signals /> });
    leptos::task::tick().await;
    let pipe = focused_pipe();
    assert!(holds_focus(&pipe));
    text_bar_buttons(&root)[5].click();
    leptos::task::tick().await;
    assert_eq!(signals.sheet.get_untracked(), PhoneSheet::Selection);
    assert!(!holds_focus(&pipe), "the keyboard hides");
    assert!(
        text_bar_buttons(&root).is_empty(),
        "the sheet takes the place of the bar"
    );
    signals.sheet.set(PhoneSheet::Closed);
    leptos::task::tick().await;
    assert_eq!(text_bar_buttons(&root).len(), 7, "the bar comes back");
    pipe.remove();
    root.remove();
}

/// `PROSE-UI-344`: the key that hides the keyboard takes the focus off the
/// text. `PROSE-UI-345`: neither it nor `Aa` writes or moves the selection.
#[wasm_bindgen_test]
async fn the_keyboard_key_hides_the_keyboard_and_writes_nothing() {
    let signals = ProseSignals::new();
    let selection = a_selection(None);
    signals.toolbar.set(selection.clone());
    let root = mount_in_container(move || view! { <chrome::ProseTextBar signals=signals /> });
    leptos::task::tick().await;
    let pipe = focused_pipe();
    text_bar_buttons(&root)[6].click();
    leptos::task::tick().await;
    assert!(!holds_focus(&pipe), "the keyboard hides");
    assert_eq!(text_bar_buttons(&root).len(), 7, "the bar stays");
    text_bar_buttons(&root)[5].click();
    leptos::task::tick().await;
    assert_eq!(signals.format.get_untracked(), None, "no command");
    assert_eq!(signals.text_write.get_untracked(), None, "no write");
    assert_eq!(signals.intent.get_untracked(), None, "no intent");
    assert_eq!(
        signals.toolbar.get_untracked(),
        selection,
        "the same selection"
    );
    pipe.remove();
    root.remove();
}

/// A scroll bar of a 600 px canvas on 40 pages, the canvas on the fifth
/// page. The thumb is 60 px long and 100 px down its track.
fn a_scroll_bar() -> ambre_prose::ui::scroll_bar::ScrollBar {
    ambre_prose::ui::scroll_bar::ScrollBar {
        canvas_width: Px::<View>::new(900.0),
        track: Px::<View>::new(600.0),
        thumb_top: Px::<View>::new(100.0),
        thumb_length: Px::<View>::new(60.0),
        page: Pos::new(4),
        page_count: ambre_core::index::Len::new(40),
    }
}

/// `PROSE-UI-405`: the bar sits over the right edge of the canvas, its
/// thumb where the view placed it. A drag of the thumb hands back the top
/// the pointer asks for. The same element follows the view, and a label
/// names the page while it moves (`PROSE-UI-403`). A press on the track
/// hands back the side it fell on (`PROSE-UI-402`), and a bar the view
/// takes away leaves the page.
#[wasm_bindgen_test]
async fn the_scroll_bar_sits_on_the_canvas_edge_and_hands_back_each_move() {
    use ambre_prose::ui::scroll_bar::{BarJump, TrackSide};
    let signals = ProseSignals::new();
    signals.canvas_origin.set(origin());
    let root = mount_in_container(move || view! { <chrome::ProseScrollBar signals=signals /> });
    leptos::task::tick().await;
    assert!(one(&root, ".ambre-prose-scrollbar").is_none(), "no bar yet");
    signals.scroll_bar.set(Some(a_scroll_bar()));
    leptos::task::tick().await;

    let bar = one(&root, ".ambre-prose-scrollbar").expect("the bar shows");
    let edge = bar.get_bounding_client_rect();
    assert!(
        (edge.right() - (40.0 + 900.0)).abs() < 0.5,
        "the right edge"
    );
    assert!((edge.top() - 30.0).abs() < 0.5 && (edge.height() - 600.0).abs() < 0.5);
    let thumb = one(&root, ".ambre-prose-scrollbar-thumb").expect("a thumb");
    let held = thumb.get_bounding_client_rect();
    assert!((held.top() - 130.0).abs() < 0.5 && (held.height() - 60.0).abs() < 0.5);
    assert!(
        one(&root, ".ambre-prose-scrollbar-label").is_none(),
        "no drag yet"
    );

    let x = (edge.left() + edge.width() / 2.0) as f32;
    pointer_at(&thumb, "pointerdown", x, 150);
    leptos::task::tick().await;
    assert_eq!(bar.get_attribute("data-dragging").as_deref(), Some("true"));
    assert_eq!(
        signals.bar_jump.get_untracked(),
        None,
        "a grab moves nothing"
    );
    let label = one(&root, ".ambre-prose-scrollbar-label").expect("a label");
    assert!(
        label.text_content().unwrap().contains("40"),
        "the page count"
    );
    assert!(
        label.text_content().unwrap().contains('5'),
        "the page shown"
    );

    pointer_at(&thumb, "pointermove", x, 200);
    leptos::task::tick().await;
    assert_eq!(
        signals.bar_jump.get_untracked(),
        Some(BarJump::Thumb(Px::<View>::new(150.0))),
        "the thumb top under the pointer, held where it was grabbed"
    );
    // The view takes the jump and publishes the bar it moved.
    signals.bar_jump.set(None);
    signals
        .scroll_bar
        .set(Some(ambre_prose::ui::scroll_bar::ScrollBar {
            thumb_top: Px::<View>::new(150.0),
            ..a_scroll_bar()
        }));
    leptos::task::tick().await;
    let same = one(&root, ".ambre-prose-scrollbar-thumb").expect("a thumb");
    assert!(same.is_same_node(Some(&thumb)), "a drag keeps its element");
    assert!((same.get_bounding_client_rect().top() - 180.0).abs() < 0.5);
    pointer_at(&thumb, "pointerup", x, 200);
    leptos::task::tick().await;
    assert!(one(&root, ".ambre-prose-scrollbar-label").is_none());

    pointer_at(&bar, "pointerdown", x, 500);
    leptos::task::tick().await;
    assert_eq!(
        signals.bar_jump.get_untracked(),
        Some(BarJump::Page(TrackSide::Below))
    );
    signals.scroll_bar.set(None);
    leptos::task::tick().await;
    assert!(
        one(&root, ".ambre-prose-scrollbar").is_none(),
        "the column fits"
    );
    root.remove();
}

/// A label the view publishes for `page` out of 12, on a canvas of 900 by
/// 600 pixels.
fn a_page_label(page: u32) -> ambre_prose::ui::page_label::PageLabel {
    ambre_prose::ui::page_label::PageLabel {
        page: Pos::new(page),
        count: ambre_core::index::Len::new(12),
        canvas_width: Px::<View>::new(900.0),
        canvas_height: Px::<View>::new(600.0),
    }
}

/// `PROSE-UI-428`, `PROSE-UI-429`: the label rests on the bottom right
/// corner of the canvas, left of the scroll bar. It shows the bare number,
/// hidden from a screen reader, which hears a polite atomic status that
/// reads the page out of the count. A canvas resized under the same page
/// keeps the text node of the status, so nothing is announced; a page turn
/// rewrites it. A label the view takes away leaves the page.
#[wasm_bindgen_test]
async fn the_page_label_sits_at_the_bottom_right_of_the_canvas() {
    let signals = ProseSignals::new();
    signals.canvas_origin.set(origin());
    let root = mount_in_container(move || view! { <chrome::ProsePageLabel signals=signals /> });
    leptos::task::tick().await;
    assert!(
        one(&root, ".ambre-prose-page-label").is_none(),
        "no label yet"
    );
    signals.page_label.set(Some(a_page_label(2)));
    leptos::task::tick().await;

    let label = one(&root, ".ambre-prose-page-label").expect("the label shows");
    let number = one(&root, ".ambre-prose-page-number").expect("the number");
    assert_eq!(
        number.text_content().as_deref(),
        Some("3"),
        "the bare number"
    );
    assert_eq!(number.get_attribute("aria-hidden").as_deref(), Some("true"));
    let status = one(&root, ".ambre-prose-page-label [role=status]").expect("a status");
    assert_eq!(status.text_content().as_deref(), Some("Page 3 of 12"));
    assert_eq!(status.get_attribute("aria-live").as_deref(), Some("polite"));
    assert_eq!(status.get_attribute("aria-atomic").as_deref(), Some("true"));
    let style = label.style();
    // The corner: the right edge of the canvas less the bar, and its foot.
    assert_eq!(style.get_property_value("left").unwrap(), "928px");
    assert_eq!(style.get_property_value("top").unwrap(), "630px");
    let text = status.first_child().expect("one text node");

    signals
        .page_label
        .set(Some(ambre_prose::ui::page_label::PageLabel {
            canvas_height: Px::<View>::new(500.0),
            ..a_page_label(2)
        }));
    leptos::task::tick().await;
    let same = one(&root, ".ambre-prose-page-label").expect("the label");
    assert!(same.is_same_node(Some(&label)), "the same element");
    assert!(
        status
            .first_child()
            .is_some_and(|node| node.is_same_node(Some(&text))),
        "the same text node"
    );
    assert_eq!(status.text_content().as_deref(), Some("Page 3 of 12"));
    assert_eq!(same.style().get_property_value("top").unwrap(), "530px");

    signals.page_label.set(Some(a_page_label(3)));
    leptos::task::tick().await;
    assert_eq!(
        status.text_content().as_deref(),
        Some("Page 4 of 12"),
        "a turn"
    );
    assert_eq!(number.text_content().as_deref(), Some("4"));

    signals.page_label.set(None);
    leptos::task::tick().await;
    assert!(
        one(&root, ".ambre-prose-page-label").is_none(),
        "the sheets touch"
    );
}
