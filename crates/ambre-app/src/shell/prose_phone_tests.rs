// ambre-app/src/shell/prose_phone_tests.rs
// Browser-tier tests of the Prose page on a phone, under the shell
// stylesheet. They hold the sheet of the context panel, the text bar, the
// format bar and the ruler. A width query reads the viewport of the frame it runs
// in, so each test mounts into an iframe of the width it reads.

use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

/// The shell stylesheet, as the page loads it.
pub(super) const STYLES: &str = include_str!("../../styles.css");

/// The design tokens, as the page loads them.
pub(super) const TOKENS: &str = include_str!("../../../ambre-canvas/src/theme.css");

/// The frame's height.
pub(super) const HEIGHT: f64 = 300.0;

/// A frame of `width` pixels under the shell stylesheet, its body at the
/// height of the page.
pub(super) fn styled_frame(width: u32) -> (web_sys::HtmlIFrameElement, web_sys::Document) {
    let frame: web_sys::HtmlIFrameElement = document()
        .create_element("iframe")
        .unwrap()
        .dyn_into()
        .unwrap();
    let style = format!("width:{width}px;height:{HEIGHT}px;border:0");
    frame.set_attribute("style", &style).unwrap();
    document().body().unwrap().append_child(&frame).unwrap();
    let inner = frame.content_document().unwrap();
    let sheet = inner.create_element("style").unwrap();
    sheet.set_text_content(Some(&format!("{TOKENS}\n{STYLES}")));
    inner.head().unwrap().append_child(&sheet).unwrap();
    inner
        .body()
        .unwrap()
        .set_attribute("style", "margin:0;height:100%")
        .unwrap();
    (frame, inner)
}

/// The computed `display` of the first element `selector` names in the
/// frame, or `None` with no such element.
pub(super) fn display_of(
    frame: &web_sys::HtmlIFrameElement,
    inner: &web_sys::Document,
    selector: &str,
) -> Option<String> {
    let el = inner.query_selector(selector).unwrap()?;
    frame
        .content_window()
        .unwrap()
        .get_computed_style(&el)
        .unwrap()
        .and_then(|st| st.get_property_value("display").ok())
}

/// Whether the first element `selector` names in the frame takes a box.
pub(super) fn laid_out(
    frame: &web_sys::HtmlIFrameElement,
    inner: &web_sys::Document,
    selector: &str,
) -> bool {
    display_of(frame, inner, selector).is_some_and(|d| d != "none")
}

/// `PROSE-UI-333`, `CHROME-459`, `CHROME-460`: a page that holds its phone
/// sheet back shows no panel on a phone until a request opens the sheet.
/// The sheet shows a close button in place of the collapse button, and its
/// press hides the sheet and keeps the fold. A wider window keeps the panel
/// as its fold says, whatever the sheet.
#[wasm_bindgen_test]
async fn a_prose_phone_holds_the_panel_back_until_asked() {
    use ambre_chrome::{
        AppShell, ContextPanel, ContextRegion, Fold, Header, PanelPrefs, PanelSection, PanelWidth,
        PhoneSheet, Toolbar,
    };
    for width in [370, 800] {
        let (frame, inner) = styled_frame(width);
        let prefs = PanelPrefs::new(
            ambre_chrome::DockSide::default(),
            PanelWidth::DEFAULT,
            Fold::Open,
        );
        let fold = prefs.fold;
        let sheet = RwSignal::new(PhoneSheet::Closed);
        let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
        let sections = vec![PanelSection::new(
            ambre_core::StaticKey::new("t.page"),
            "Page",
            icondata::MdiViewDashboardOutline,
            || view! { <p>"A4"</p> }.into_any(),
        )];
        let handle = super::test_mount::mount_owned(inner.body().unwrap(), move || {
            view! {
                <AppShell rows=ambre_chrome::ShellRows {
                    toolbar: ambre_chrome::RowShown::Absent,
                    formula_bar: ambre_chrome::RowShown::Absent,
                    tabs: ambre_chrome::RowShown::Absent,
                }>
                    <Header slot>"Ambre"</Header>
                    <Toolbar slot>""</Toolbar>
                    <ContextRegion slot>
                        <ContextPanel
                            prefs=prefs
                            title="Document"
                            sections=sections.clone()
                            cover=cover
                            sheet=Some(sheet)
                        />
                    </ContextRegion>
                </AppShell>
            }
        });
        leptos::task::tick().await;
        if width == 800 {
            assert!(
                laid_out(&frame, &inner, ".ambre-ctx-panel"),
                "a desktop keeps its panel"
            );
            assert!(laid_out(&frame, &inner, ".ambre-ctx-collapse"));
            assert!(
                !laid_out(&frame, &inner, ".ambre-ctx-sheet-close"),
                "no close on a desktop"
            );
        } else {
            assert!(
                !laid_out(&frame, &inner, ".ambre-ctx-panel"),
                "a held sheet hides the panel"
            );
            ambre_chrome::show_panel();
            leptos::task::tick().await;
            assert_eq!(sheet.get_untracked(), PhoneSheet::Document);
            assert!(
                laid_out(&frame, &inner, ".ambre-ctx-panel"),
                "a request opens the sheet"
            );
            assert!(laid_out(&frame, &inner, ".ambre-ctx-sheet-close"));
            assert!(!laid_out(&frame, &inner, ".ambre-ctx-collapse"));
            let close: web_sys::HtmlElement = inner
                .query_selector(".ambre-ctx-sheet-close")
                .unwrap()
                .unwrap()
                .dyn_into()
                .unwrap();
            close.click();
            leptos::task::tick().await;
            assert_eq!(sheet.get_untracked(), PhoneSheet::Closed);
            assert!(
                !laid_out(&frame, &inner, ".ambre-ctx-panel"),
                "the close hides it"
            );
            assert_eq!(fold.get_untracked(), Fold::Open, "the close keeps the fold");
        }
        drop(handle);
        frame.remove();
    }
}

/// `PROSE-UI-338`: the text bar shows under the phone width alone, so a
/// desktop keeps its layout.
#[wasm_bindgen_test]
async fn the_prose_text_bar_shows_on_a_phone_alone() {
    for (width, shown) in [(370, true), (800, false)] {
        let (frame, inner) = styled_frame(width);
        let signals = ambre_prose::chrome::ProseSignals::new();
        signals.caret.set(Some(ambre_core::index::Pos::new(0)));
        let handle = super::test_mount::mount_owned(inner.body().unwrap(), move || {
            view! { <ambre_prose::chrome::ProseTextBar signals=signals /> }
        });
        leptos::task::tick().await;
        assert!(
            inner
                .query_selector(".ambre-prose-text-bar")
                .unwrap()
                .is_some(),
            "a caret raises the bar"
        );
        assert_eq!(
            laid_out(&frame, &inner, ".ambre-prose-text-bar"),
            shown,
            "a frame of {width} px"
        );
        drop(handle);
        frame.remove();
    }
}

/// `PROSE-UI-339`, `PROSE-UI-347`: on a phone the format bar over a selection shows no
/// control, and shows the field of the link once it opens. A desktop shows
/// the bar with its controls.
#[wasm_bindgen_test]
async fn a_phone_format_bar_shows_its_field_alone() {
    use ambre_prose::ui::toolbar::{BarPrompt, ToolbarState};
    for width in [370, 800] {
        let (frame, inner) = styled_frame(width);
        let signals = ambre_prose::chrome::ProseSignals::new();
        signals.toolbar.set(ToolbarState {
            anchor: Some(ambre_core::Point::new(
                ambre_core::Px::<ambre_core::View>::new(200.0),
                ambre_core::Px::<ambre_core::View>::new(120.0),
            )),
            active: None,
            values: None,
            held: ambre_prose::ui::panel::TextSelected::Held,
            picture: None,
            contents: None,
            copying: ambre_prose::ui::format_copy::FormatCopy::Off,
        });
        let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
        let handle = super::test_mount::mount_owned(inner.body().unwrap(), move || {
            view! { <ambre_prose::chrome::ProseFormatBar signals=signals cover=cover /> }
        });
        leptos::task::tick().await;
        let phone = width == 370;
        assert_eq!(
            laid_out(&frame, &inner, ".ambre-format-bar"),
            !phone,
            "a frame of {width} px"
        );
        signals.prompt.set(Some(BarPrompt::Link));
        leptos::task::tick().await;
        assert!(
            laid_out(&frame, &inner, ".ambre-format-bar"),
            "an open field shows"
        );
        assert!(laid_out(&frame, &inner, ".ambre-format-prompt"));
        assert_eq!(
            laid_out(&frame, &inner, ".ambre-format-bar > .ambre-icon-button"),
            !phone,
            "the controls in a frame of {width} px"
        );
        drop(handle);
        frame.remove();
    }
}

/// `CHROME-705`: over a selection near an edge of a narrow window, the format
/// bar shows each of its controls whole, inside the window.
#[wasm_bindgen_test]
async fn a_format_bar_near_an_edge_of_the_window_stays_whole_in_it() {
    use ambre_prose::ui::toolbar::ToolbarState;
    for (width, x) in [(620, 10.0), (620, 310.0), (620, 610.0), (1200, 1190.0)] {
        let (frame, inner) = styled_frame(width);
        let signals = ambre_prose::chrome::ProseSignals::new();
        signals.toolbar.set(ToolbarState {
            anchor: Some(ambre_core::Point::new(
                ambre_core::Px::<ambre_core::View>::new(x),
                ambre_core::Px::<ambre_core::View>::new(120.0),
            )),
            active: None,
            values: None,
            held: ambre_prose::ui::panel::TextSelected::Held,
            picture: None,
            contents: None,
            copying: ambre_prose::ui::format_copy::FormatCopy::Off,
        });
        let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
        let handle = super::test_mount::mount_owned(inner.body().unwrap(), move || {
            view! { <ambre_prose::chrome::ProseFormatBar signals=signals cover=cover /> }
        });
        leptos::task::tick().await;
        let shown = inner
            .query_selector_all(".ambre-format-bar, .ambre-format-bar button")
            .unwrap();
        assert!(shown.length() > 6, "the bar and its controls");
        for at in 0..shown.length() {
            let el: web_sys::Element = shown.get(at).unwrap().unchecked_into();
            let rect = el.get_bounding_client_rect();
            assert!(
                rect.left() >= 0.0 && rect.right() <= f64::from(width) && rect.width() > 0.0,
                "{}: {} to {} in {width} px, the selection at {x}",
                el.get_attribute("aria-label").unwrap_or_default(),
                rect.left(),
                rect.right()
            );
        }
        drop(handle);
        frame.remove();
    }
}

/// `PROSE-UI-346`: a phone shows no ruler, even one its user shows. A wider
/// window shows it.
#[wasm_bindgen_test]
async fn a_phone_page_shows_no_ruler() {
    use ambre_core::{PrintLength, Pt, Px, View};
    use ambre_prose::ui::ruler::{RulerHandles, RulerShown, RulerState};
    for (width, shown) in [(370, false), (800, true)] {
        let (frame, inner) = styled_frame(width);
        let signals = ambre_prose::chrome::ProseSignals::new();
        signals.ruler_shown.set(RulerShown::Shown);
        signals.ruler.set(RulerState {
            visible: RulerHandles::Visible,
            page_left: Px::<View>::new(20.0),
            content_width: Px::<View>::new(300.0),
            point_width: Px::<View>::new(4.0 / 3.0),
            indent_first: PrintLength::<Pt>::new(0.0),
            indent_left: PrintLength::<Pt>::new(0.0),
            indent_right: PrintLength::<Pt>::new(0.0),
            ..RulerState::default()
        });
        let handle = super::test_mount::mount_owned(inner.body().unwrap(), move || {
            view! { <ambre_prose::chrome::ProseRuler signals=signals /> }
        });
        leptos::task::tick().await;
        assert!(
            inner
                .query_selector(".ambre-prose-ruler")
                .unwrap()
                .is_some()
        );
        assert_eq!(
            laid_out(&frame, &inner, ".ambre-prose-ruler"),
            shown,
            "a frame of {width} px"
        );
        // The vertical ruler goes and comes with it (`PROSE-UI-457`).
        assert_eq!(
            laid_out(&frame, &inner, ".ambre-prose-side-ruler"),
            shown,
            "the vertical ruler in a frame of {width} px"
        );
        drop(handle);
        frame.remove();
    }
}

/// The canvas corner the ruler tests put in the frame: room for the band
/// above it and the vertical band beside it.
fn ruler_origin() -> ambre_core::Point<ambre_core::Px<ambre_core::Css>> {
    use ambre_core::{Css, Point, Px};
    Point::new(Px::<Css>::new(40.0), Px::<Css>::new(50.0))
}

/// A ruler on a flush paragraph. Its first-line, hanging and left keys stack
/// on the left margin edge, and its right key sits on the right one. A stop
/// sits on the column.
fn flush_ruler() -> ambre_prose::ui::ruler::RulerState {
    use ambre_core::{PrintLength, Pt, Px, View};
    use ambre_prose::message::{TabAlignment, TabLeader, TabStop};
    use ambre_prose::ui::ruler::{RulerHandles, RulerState};
    RulerState {
        visible: RulerHandles::Visible,
        canvas_width: Px::<View>::new(700.0),
        sheet_left: Px::<View>::new(100.0),
        sheet_width: Px::<View>::new(500.0),
        page_left: Px::<View>::new(160.0),
        content_width: Px::<View>::new(380.0),
        point_width: Px::<View>::new(4.0 / 3.0),
        tab_stops: vec![TabStop {
            position: PrintLength::<Pt>::new(90.0),
            alignment: TabAlignment::Left,
            leader: TabLeader::None,
        }],
        canvas_height: Px::<View>::new(240.0),
        sheet_top: Px::<View>::new(10.0),
        sheet_height: Px::<View>::new(600.0),
        body_top: Px::<View>::new(70.0),
        body_height: Px::<View>::new(480.0),
        ..RulerState::default()
    }
}

/// The ruler of `flush_ruler`, shown in a desktop frame.
async fn a_shown_ruler() -> (
    web_sys::HtmlIFrameElement,
    web_sys::Document,
    super::test_mount::Mounted,
) {
    use ambre_prose::ui::ruler::RulerShown;
    let (frame, inner) = styled_frame(800);
    let signals = ambre_prose::chrome::ProseSignals::new();
    signals.ruler_shown.set(RulerShown::Shown);
    signals.canvas_origin.set(ruler_origin());
    signals.ruler.set(flush_ruler());
    let handle = super::test_mount::mount_owned(inner.body().unwrap(), move || {
        view! { <ambre_prose::chrome::ProseRuler signals=signals /> }
    });
    leptos::task::tick().await;
    (frame, inner, handle)
}

/// The element under the point `x`, `y` of the frame, as a press finds it.
fn hit(inner: &web_sys::Document, x: f64, y: f64) -> web_sys::Element {
    inner
        .element_from_point(x as f32, y as f32)
        .unwrap_or_else(|| panic!("nothing at {x}, {y}"))
}

/// Which part of the ruler a press at `x`, `y` grabs: a key by its side, a
/// stop, or a margin edge by its side.
fn grabbed(inner: &web_sys::Document, x: f64, y: f64) -> String {
    let el = hit(inner, x, y);
    if let Some(key) = el.closest(".ambre-prose-ruler-handle").unwrap() {
        return format!(
            "key {}",
            key.get_attribute("data-handle").unwrap_or_default()
        );
    }
    if el.closest(".ambre-prose-ruler-stop").unwrap().is_some() {
        return "stop".to_owned();
    }
    if let Some(edge) = el.closest(".ambre-ruler-edge").unwrap() {
        return format!(
            "edge {}",
            edge.get_attribute("data-edge").unwrap_or_default()
        );
    }
    el.get_attribute("class").unwrap_or_default()
}

/// The computed cursor over the point `x`, `y` of the frame.
fn cursor_at(
    frame: &web_sys::HtmlIFrameElement,
    inner: &web_sys::Document,
    x: f64,
    y: f64,
) -> String {
    let el = hit(inner, x, y);
    frame
        .content_window()
        .unwrap()
        .get_computed_style(&el)
        .unwrap()
        .and_then(|st| st.get_property_value("cursor").ok())
        .unwrap_or_default()
}

/// The centre of the glyph of the key of `side`, in the frame.
fn key_box(inner: &web_sys::Document, side: &str) -> web_sys::DomRect {
    box_of(
        inner,
        &format!(".ambre-prose-ruler-handle[data-handle=\"{side}\"] .key"),
    )
}

/// `PROSE-UI-454`, `PROSE-UI-456`: a press at the visible point of each key
/// grabs that key. The first-line, hanging and left keys of a flush
/// paragraph stack on the left margin edge all the same. The edge takes the press above
/// and below them, and beside the right key.
#[wasm_bindgen_test]
async fn a_press_on_each_key_grabs_that_key() {
    let (frame, inner, handle) = a_shown_ruler().await;
    let centre = |r: &web_sys::DomRect| (r.left() + r.width() / 2.0, r.top() + r.height() / 2.0);
    for side in ["first", "hanging", "left", "right"] {
        let (x, y) = centre(&key_box(&inner, side));
        assert_eq!(
            grabbed(&inner, x, y),
            format!("key {side}"),
            "the body of {side}"
        );
    }
    // The tip of the first-line key, where it meets the hanging key, and the
    // tip of the hanging key.
    let first = key_box(&inner, "first");
    let (x, _) = centre(&first);
    assert_eq!(grabbed(&inner, x, first.bottom() - 3.0), "key first");
    let hanging = key_box(&inner, "hanging");
    assert_eq!(grabbed(&inner, x, hanging.top() + 3.0), "key hanging");
    let stop = box_of(&inner, ".ambre-prose-ruler-stop .tabmark");
    assert_eq!(grabbed(&inner, stop.left() + 1.5, stop.top() + 5.0), "stop");
    // The left edge, under the stacked keys, takes the band above and below.
    let band = box_of(&inner, ".ambre-prose-ruler");
    let left = box_of(&inner, ".ambre-ruler-edge[data-edge=\"left\"]");
    let (edge_x, _) = centre(&left);
    assert!((edge_x - x).abs() < 1.0, "the keys sit on the edge");
    assert_eq!(grabbed(&inner, edge_x, band.top() + 2.0), "edge left");
    assert_eq!(grabbed(&inner, edge_x, band.bottom() - 2.0), "edge left");
    // The right key sits low, so the edge takes the press above it.
    let right = box_of(&inner, ".ambre-ruler-edge[data-edge=\"right\"]");
    let (right_x, _) = centre(&right);
    let key = key_box(&inner, "right");
    assert_eq!(grabbed(&inner, right_x, key.top() - 4.0), "edge right");
    drop(handle);
    frame.remove();
}

/// `PROSE-UI-453`, `PROSE-UI-455`: the pointer stays the arrow over a key
/// and a stop. Over each margin edge it reads as a two-headed arrow along
/// its band. Over the column, where a press places a stop, it reads as a
/// copy.
#[wasm_bindgen_test]
async fn each_part_of_the_ruler_shows_its_pointer() {
    let (frame, inner, handle) = a_shown_ruler().await;
    let centre = |r: &web_sys::DomRect| (r.left() + r.width() / 2.0, r.top() + r.height() / 2.0);
    for side in ["first", "hanging", "left", "right"] {
        let (x, y) = centre(&key_box(&inner, side));
        assert_eq!(cursor_at(&frame, &inner, x, y), "default", "key {side}");
    }
    let (x, y) = centre(&box_of(&inner, ".ambre-prose-ruler-stop .tabmark"));
    assert_eq!(cursor_at(&frame, &inner, x, y), "default", "a stop");
    for (side, cursor) in [
        ("left", "ew-resize"),
        ("right", "ew-resize"),
        ("top", "ns-resize"),
        ("bottom", "ns-resize"),
    ] {
        let edge = box_of(&inner, &format!(".ambre-ruler-edge[data-edge=\"{side}\"]"));
        let (x, y) = centre(&edge);
        // The bottom edge lies past the canvas: the band clips it, and its
        // style still reads.
        if side == "bottom" {
            let el = inner
                .query_selector(".ambre-ruler-edge[data-edge=\"bottom\"]")
                .unwrap()
                .unwrap();
            let style = frame
                .content_window()
                .unwrap()
                .get_computed_style(&el)
                .unwrap()
                .unwrap();
            assert_eq!(style.get_property_value("cursor").unwrap(), cursor);
            continue;
        }
        // Above the keys on the left edge.
        let y = if side == "left" { edge.top() + 2.0 } else { y };
        assert_eq!(cursor_at(&frame, &inner, x, y), cursor, "edge {side}");
    }
    let paper = box_of(&inner, ".ambre-prose-ruler .ambre-ruler-paper");
    let column = paper.left() + 1.0 + 60.0 + 200.0;
    assert_eq!(
        cursor_at(&frame, &inner, column, paper.top() + 4.0),
        "copy",
        "the column"
    );
    drop(handle);
    frame.remove();
}

/// The box of the first element `selector` names in the frame.
fn box_of(inner: &web_sys::Document, selector: &str) -> web_sys::DomRect {
    inner
        .query_selector(selector)
        .unwrap()
        .unwrap_or_else(|| panic!("no {selector}"))
        .get_bounding_client_rect()
}

/// Whether two boxes share a line: each starts above the end of the other.
fn one_line(a: &web_sys::DomRect, b: &web_sys::DomRect) -> bool {
    a.top() < b.bottom() && b.top() < a.bottom()
}

/// `CHROME-604`: on a phone the mode chip in the pinch chip reads its
/// glyph, then its label, on one line inside its pill.
#[wasm_bindgen_test]
async fn the_mode_chip_of_the_pinch_holds_its_glyph_and_label_on_one_line() {
    let (frame, inner) = styled_frame(370);
    let signals = ambre_prose::chrome::ProseSignals::new();
    let handle = super::test_mount::mount_owned(inner.body().unwrap(), move || {
        view! {
            <span class="ambre-pinch">
                <ambre_prose::chrome::ProseModeChip signals=signals />
            </span>
        }
    });
    leptos::task::tick().await;
    let chip = box_of(&inner, ".ambre-mode-chip");
    let glyph = box_of(&inner, ".ambre-mode-chip > svg");
    let label = box_of(&inner, ".ambre-mode-chip-label");
    assert!(
        one_line(&glyph, &label),
        "the glyph and the label share a line"
    );
    assert!(label.left() >= glyph.right(), "the label follows the glyph");
    assert!(
        label.right() <= chip.right() && label.bottom() <= chip.bottom(),
        "the label stays inside the pill"
    );
    drop(handle);
    frame.remove();
}

/// `CHROME-605`: on a phone a held sheet of the panel heads its title and
/// its count on one line, the count after the title.
#[wasm_bindgen_test]
async fn a_held_sheet_heads_its_title_and_count_on_one_line() {
    use ambre_chrome::{ContextPanel, Fold, PanelPrefs, PanelWidth, PhoneSheet};
    let (frame, inner) = styled_frame(370);
    let prefs = PanelPrefs::new(
        ambre_chrome::DockSide::default(),
        PanelWidth::DEFAULT,
        Fold::Open,
    );
    let sheet = RwSignal::new(PhoneSheet::Selection);
    let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
    let subtitle = RwSignal::new("B2:D5 \u{b7} 12 cells".to_owned());
    let handle = super::test_mount::mount_owned(inner.body().unwrap(), move || {
        view! {
            <div class="ambre-body">
                <ContextPanel
                    prefs=prefs
                    title="Cells"
                    subtitle=subtitle
                    sections=Vec::new()
                    cover=cover
                    sheet=Some(sheet)
                />
            </div>
        }
    });
    leptos::task::tick().await;
    // The second one is the count of a selection of cells in Prose.
    for words in [
        "B2:D5 \u{b7} 12 cells",
        "128 words in 12 cells \u{b7} 3 rows, 4 columns",
    ] {
        subtitle.set(words.to_owned());
        leptos::task::tick().await;
        let title = box_of(&inner, ".ambre-ctx-title");
        let count = box_of(&inner, ".ambre-ctx-subtitle");
        assert!(one_line(&title, &count), "{words} shares a line");
        assert!(count.height() < 1.5 * 16.0, "{words}: {}", count.height());
        assert!(count.left() >= title.right(), "{words} follows the title");
        assert!(count.right() <= 370.0, "{words} ends at {}", count.right());
    }
    drop(handle);
    frame.remove();
}

/// `PROSE-STYLE-024`: on a phone, the sheet over a selection holds the Style
/// section. The edit view of a style fills the sheet in its place.
#[wasm_bindgen_test]
async fn a_phone_sheet_holds_the_style_section_and_the_edit_view() {
    use ambre_chrome::{ContextPanel, Fold, PanelPrefs, PanelWidth, PhoneSheet};
    use ambre_prose::message::{ActiveMarks, SelectionValues, StyleId, StyleShown};
    let (frame, inner) = styled_frame(370);
    let signals = ambre_prose::chrome::ProseSignals::new();
    let lead = StyleId::new("u:1".to_owned());
    signals.toolbar.set(ambre_prose::ui::toolbar::ToolbarState {
        anchor: None,
        active: None,
        values: Some(SelectionValues {
            named: ambre_chrome::commands::Reading::Uniform(Some(lead.clone())),
            ..SelectionValues::default()
        }),
        held: ambre_prose::ui::panel::TextSelected::Held,
        picture: None,
        contents: None,
        copying: ambre_prose::ui::format_copy::FormatCopy::Off,
    });
    let sheet = RwSignal::new(PhoneSheet::Closed);
    let prefs = PanelPrefs::new(
        ambre_chrome::DockSide::default(),
        PanelWidth::DEFAULT,
        Fold::Open,
    );
    let handle = super::test_mount::mount_owned(inner.body().unwrap(), move || {
        let content = ambre_prose::chrome::prose_panel(signals);
        view! {
            <ContextPanel
                prefs=prefs
                title=content.title
                sections=content.sections
                cover=RwSignal::new(ambre_client_core::cover::Cover::default())
                sheet=Some(sheet)
            />
        }
    });
    leptos::task::tick().await;
    let heads = |inner: &web_sys::Document| {
        let found = inner
            .query_selector_all(".ambre-ctx-section-head > span")
            .unwrap();
        (0..found.length())
            .filter_map(|i| found.item(i)?.text_content())
            .collect::<Vec<_>>()
    };
    // The palette leaves Edit style with the panel, and the handler opens
    // the sheet.
    signals
        .style_ask
        .set(Some(ambre_prose::ui::commands::EDIT_STYLE));
    ambre_chrome::show_panel();
    leptos::task::tick().await;
    assert_ne!(sheet.get_untracked(), PhoneSheet::Closed, "the sheet opens");
    assert!(laid_out(&frame, &inner, ".ambre-ctx-panel"));
    signals.style_values.set(Some(StyleShown {
        style: lead.clone(),
        kind: ambre_prose::logic::document::sheet::StyleKind::Paragraph,
        parent: None,
        next: None,
        stored: Some(lead),
        marks: ActiveMarks::default(),
        sources: Vec::new(),
    }));
    leptos::task::tick().await;
    assert_eq!(heads(&inner).first().map(String::as_str), Some("General"));
    // Done closes the view: the sheet holds the Style section again.
    signals
        .style_panel
        .set(ambre_prose::ui::style_list::StylePanel::Closed);
    leptos::task::tick().await;
    assert_eq!(heads(&inner).first().map(String::as_str), Some("Style"));
    drop(handle);
    frame.remove();
}

/// `CHROME-721`: the text bar of Prose and the one of Toile stay a hair
/// short of opaque over the canvas. A browser with no GPU blanks the top of
/// a canvas under an opaque one.
#[wasm_bindgen_test]
fn the_bar_over_the_canvas_is_a_hair_short_of_opaque() {
    let (frame, inner) = styled_frame(370);
    for class in ["ambre-prose-text-bar", "ambre-selbar toile-text-bar"] {
        let bar = inner.create_element("div").unwrap();
        bar.set_attribute("class", class).unwrap();
        bar.set_attribute("data-sheet", "closed").unwrap();
        inner.body().unwrap().append_child(&bar).unwrap();
        let style = frame.content_window().unwrap().get_computed_style(&bar);
        let read = |name| style.clone().unwrap().unwrap().get_property_value(name);
        assert_eq!(read("position").unwrap(), "fixed", "{class}: the phone bar");
        let opacity: f64 = read("opacity").unwrap().parse().unwrap();
        assert!((0.99..1.0).contains(&opacity), "{class}: {opacity}");
    }
    frame.remove();
}
