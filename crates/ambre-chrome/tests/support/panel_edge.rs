//! The controls that leave the context panel sideways (`CHROME-720`). The
//! tests of each application include this file, so the three panels are
//! measured one way.

use ambre_chrome::commands::Locale;
use ambre_chrome::{ContextPanel, DockSide, Fold, PanelContent, PanelPrefs, PanelWidth};
use leptos::mount::mount_to;
use leptos::prelude::*;
use web_sys::wasm_bindgen::JsCast;

/// The shell and token sheets, as the page loads them.
const SHEETS: [&str; 2] = [
    include_str!("../../../ambre-canvas/src/theme.css"),
    include_str!("../../../ambre-app/styles.css"),
];

/// Mount the panel `content` builds at its default width and at its
/// narrowest, in each locale, with each section open. Answer the controls
/// that pass its edge, `case` before each.
pub async fn past_the_edge(
    case: &str,
    content: impl Fn() -> PanelContent + Clone + 'static,
) -> Vec<String> {
    let mut past = Vec::new();
    for locale in Locale::ALL {
        ambre_chrome::set_language(locale);
        for width in [PanelWidth::DEFAULT, PanelWidth::MIN] {
            let found = one(content.clone(), width).await;
            past.extend(
                found
                    .into_iter()
                    .map(|control| format!("{case}, {locale:?} at {width:?}: {control}")),
            );
        }
    }
    ambre_chrome::set_language(Locale::En);
    past
}

async fn one(content: impl Fn() -> PanelContent + 'static, width: PanelWidth) -> Vec<String> {
    let document = web_sys::window().unwrap().document().unwrap();
    let frame: web_sys::HtmlIFrameElement = document
        .create_element("iframe")
        .unwrap()
        .dyn_into()
        .unwrap();
    frame
        .set_attribute("style", "width:1280px;height:900px;border:0")
        .unwrap();
    document.body().unwrap().append_child(&frame).unwrap();
    let inner = frame.content_document().unwrap();
    for css in SHEETS {
        let sheet = inner.create_element("style").unwrap();
        sheet.set_text_content(Some(css));
        inner.head().unwrap().append_child(&sheet).unwrap();
    }
    let handle = mount_to(inner.body().unwrap(), move || {
        let content = content();
        let prefs = PanelPrefs::new(DockSide::Right, width, Fold::Open);
        let cover = RwSignal::new(ambre_client_core::cover::Cover::default());
        view! {
            <div class="ambre-body" style="display:flex;height:900px">
                <ContextPanel prefs=prefs title=content.title sections=content.sections cover=cover />
            </div>
        }
    });
    leptos::task::tick().await;
    let folded = ".ambre-ctx-section[data-folded=\"true\"] .ambre-ctx-section-head";
    for head in all(inner.query_selector_all(folded).unwrap()) {
        head.unchecked_into::<web_sys::HtmlElement>().click();
    }
    leptos::task::tick().await;
    let list = inner
        .query_selector(".ambre-ctx-sections")
        .unwrap()
        .unwrap();
    assert!(list.client_width() > 200, "the panel is laid out");
    // A section grows with a row too wide for it, so the edge is the one of
    // the list that scrolls.
    let edge = list.get_bounding_client_rect().left() + f64::from(list.client_width());
    let controls = [
        "[aria-label]",
        "[role=\"button\"]",
        "button",
        "input",
        "select",
    ]
    .map(|control| format!(".ambre-ctx-section-body {control}"))
    .join(", ");
    let controls = all(list.query_selector_all(&controls).unwrap());
    assert!(controls.len() > 1, "the sections show their controls");
    let past = controls
        .into_iter()
        .filter_map(|control| {
            let past = control.get_bounding_client_rect().right() - edge;
            let named = control.get_attribute("aria-label");
            let name = named.or_else(|| control.text_content());
            (past > 0.5).then(|| format!("{:?} by {past:.0} px", name.unwrap_or_default()))
        })
        .collect();
    drop(handle);
    frame.remove();
    past
}

fn all(list: web_sys::NodeList) -> Vec<web_sys::Element> {
    (0..list.length())
        .filter_map(|at| list.item(at)?.dyn_into().ok())
        .collect()
}
