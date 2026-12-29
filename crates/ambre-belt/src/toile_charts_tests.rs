//! A chart of the board, from the Insert menu to its panel and its picture.

use super::*;
use crate::murmure::tests::{F10, SHIFT};

/// What a screen reader says of a new chart.
const NEW: &str = "Chart, Columns. Series: 2. Points: 3. Highest: Series 1, Label 3: 5. \
                   Lowest: Series 2, Label 1: 2.";

/// The field of the table a screen reader calls `name`.
fn cell(name: &str) -> String {
    format!(".ambre-chart-table input[aria-label='{name}']")
}

/// Wait until the description the panel builds says `part`.
async fn wait_said(page: &Page, part: &str) {
    let script = format!(
        "return [...document.querySelectorAll('.ambre-ctx-panel :is(input, textarea, p)')] \
           .some(e => (e.placeholder || e.textContent || '').includes({})) || null;",
        json!(part)
    );
    page.browser.wait_for(part, &script, STEP).await;
}

/// `TOILE-UI-613`, `TOILE-UI-610`, `CHART-027`: the Insert menu puts a chart
/// on the board and a screen reader says it. A value typed in the table and
/// left with Enter reaches the chart. Delete takes the chart off.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_chart_is_inserted_typed_and_deleted() {
    const CTRL: &str = "\u{E009}";
    const DELETE: &str = "\u{E017}";
    const ENTER: &str = "\u{E007}";
    let page = Page::new_document("toile").await;
    press_entry(&page, ".ambre-creation-bar", "Insert").await;
    press_entry(&page, "[role=menu]", "Insert a chart").await;
    page.wait_announced(NEW).await;
    page.press_on(&cell("Row Label 1, column Series 1")).await;
    page.browser.perform(json!([key("a")])).await;
    wait_said(&page, "Highest: Series 1, Label 3: 5.").await;
    chord(&page, &[CTRL], "a").await;
    page.type_keys("40").await;
    page.browser.perform(json!([key(ENTER)])).await;
    wait_said(&page, "Highest: Series 1, Label 1: 40.").await;
    page.focus_canvas().await;
    page.browser.perform(json!([key(DELETE)])).await;
    page.wait_announced("Nothing selected").await;
    let left = "return !document.querySelector('.ambre-chart-table') || null;";
    page.browser.wait_for("no chart", left, STEP).await;
}

/// `CHART-048`, `UI-THREAD-095`: the menu of a chart puts its picture on the
/// clipboard, and saves the same picture as a file.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_chart_of_the_board_leaves_as_a_picture() {
    let page = Page::new_document("toile").await;
    page.browser.permit("clipboard-read").await;
    press_entry(&page, ".ambre-creation-bar", "Insert").await;
    press_entry(&page, "[role=menu]", "Insert a chart").await;
    page.wait_announced(NEW).await;
    page.focus_canvas().await;
    chord(&page, &[SHIFT], F10).await;
    press_entry(&page, MENU, "Copy as a picture").await;
    page.wait_toast("Picture copied").await;
    let read = "const done = arguments[arguments.length - 1]; \
        (async () => { \
          const [item] = await navigator.clipboard.read(); \
          const bytes = await (await item.getType('image/png')).arrayBuffer(); \
          const picture = await createImageBitmap(new Blob([bytes])); \
          return { types: item.types, size: [picture.width, picture.height] }; \
        })().then(done, e => done({ refused: String(e) }));";
    let held = page.browser.script_async(read, json!([])).await;
    page.focus_canvas().await;
    chord(&page, &[SHIFT], F10).await;
    press_entry(&page, MENU, "Save as a picture").await;
    let (name, file) = page.download().await;
    assert!(name.ends_with(".png"), "{name}");
    let picture = image::load_from_memory(&file).expect("a picture");
    assert_eq!(held["types"], json!(["image/png"]), "{held}");
    assert_eq!(held["size"], json!([picture.width(), picture.height()]));
}
