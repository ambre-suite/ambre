use super::*;
use crate::page::{drag, key};

/// `CHROME-019`, `CHROME-018`: a composition in a Prose page commits its
/// final text once. The count holds the typed prefix and the three kanji
/// alone, so no pre-edit reached the document, and the export reads the
/// committed run back.
///
/// `ARCH-120`: the UI thread and the Logic thread segment the kanji at the
/// same time, and no uncaught error reaches the page. A warning of ICU on
/// the standard error once trapped the commit in about one run in fifty.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
#[cfg_attr(
    feature = "firefox",
    ignore = "composes through the DevTools input methods, which Firefox does not speak"
)]
async fn a_composition_in_a_prose_page_commits_its_text_once() {
    let page = Page::new_document("prose").await;
    let (ox, oy) = page.canvas_origin().await;
    let p = (ox + 300.0, oy + 200.0);
    page.browser.perform(json!([drag(p, p, 0)])).await;
    let keys: Vec<Value> = ["H", "i", " "]
        .iter()
        .flat_map(|k| {
            [
                json!({ "type": "keyDown", "value": k }),
                json!({ "type": "keyUp", "value": k }),
            ]
        })
        .collect();
    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": keys }]))
        .await;
    wait_counted(&page, "2 characters").await;
    record_composition(&page).await;
    compose(&page).await;
    assert_one_cycle(&page).await;
    wait_counted(&page, "5 characters").await;

    page.command("Export to Markdown (.md)").await;
    let text = downloaded_text(&page).await;
    assert!(text.contains(&format!("Hi {COMMITTED}")), "{text}");
    assert_committed_once(&text);
    assert_no_page_error(&page).await;
}

/// `CHROME-019`, `CHROME-018`: a composition in a Trame cell commits its
/// final text once, into the cell. The CSV export reads the cell back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
#[cfg_attr(
    feature = "firefox",
    ignore = "composes through the DevTools input methods, which Firefox does not speak"
)]
async fn a_composition_in_a_trame_cell_commits_its_text_once() {
    let page = Page::new_document("trame").await;
    focus_pipe(&page).await;
    record_composition(&page).await;
    compose(&page).await;
    assert_one_cycle(&page).await;
    // The formula bar shows the cell's editor, so it reads the commit
    // before Enter writes the cell.
    page.browser
        .wait_for(
            "the commit in the formula bar",
            &format!(
                "return document.querySelector('#ambre-formula-input').value === {};",
                Value::String(COMMITTED.to_owned())
            ),
            STEP,
        )
        .await;
    page.browser.perform(json!([key("\u{E007}")])).await;
    // Enter writes the cell and moves the selection down.
    page.browser
        .wait_for(
            "the selection on A2",
            "const l = document.querySelector('.ambre-a11y-live'); \
             return !!l && l.textContent.startsWith('A2');",
            STEP,
        )
        .await;

    page.command("Export CSV").await;
    let text = downloaded_text(&page).await;
    assert!(text.starts_with(COMMITTED), "{text}");
    assert_committed_once(&text);
    assert_no_page_error(&page).await;
}
