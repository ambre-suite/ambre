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
        drop(handle);
        frame.remove();
    }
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
    let handle = super::test_mount::mount_owned(inner.body().unwrap(), move || {
        view! {
            <div class="ambre-body">
                <ContextPanel
                    prefs=prefs
                    title="Cells"
                    subtitle="B2:D5 \u{b7} 12 cells"
                    sections=Vec::new()
                    cover=cover
                    sheet=Some(sheet)
                />
            </div>
        }
    });
    leptos::task::tick().await;
    let title = box_of(&inner, ".ambre-ctx-title");
    let count = box_of(&inner, ".ambre-ctx-subtitle");
    assert!(
        one_line(&title, &count),
        "the title and the count share a line"
    );
    assert!(count.left() >= title.right(), "the count follows the title");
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
