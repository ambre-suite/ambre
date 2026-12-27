//! A chart of a sheet, from the creation bar to its panel.

use super::*;

/// The value of the field a screen reader calls `name`, once the panel shows
/// one.
async fn field(page: &Page, name: &str) -> String {
    let script = format!(
        "const f = [...document.querySelectorAll('input')] \
           .find(i => i.getAttribute('aria-label') === {}); \
         return f ? {{ text: f.value }} : null;",
        json!(name)
    );
    let shown = page.browser.wait_for("the field", &script, STEP).await;
    shown["text"].as_str().expect("a text").to_owned()
}

/// Whether the choice `name` of the panel is on.
fn picked(name: &str) -> String {
    format!(
        "return [...document.querySelectorAll('[role=radio]')].some(r => \
           (r.getAttribute('aria-label') || r.textContent) === {} \
           && r.getAttribute('aria-checked') === 'true');",
        json!(name)
    )
}

async fn press_choice(page: &Page, name: &str) {
    let selector = format!(
        "[...document.querySelectorAll('[role=radio]')].find(r => \
           (r.getAttribute('aria-label') || r.textContent) === {})",
        json!(name)
    );
    page.browser
        .script(&format!("{selector}.click();"), json!([]))
        .await;
    page.browser.wait_for(name, &picked(name), STEP).await;
}

/// `TRAME-UI-320`, `TRAME-UI-328`, `TRAME-UI-329`, `CHART-027`: the
/// button of the bar charts the cells around the user, and says so. The panel
/// shows them and takes a kind. `Escape` gives the panel back to the cells,
/// and `Delete` takes the chart away.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_chart_is_made_changed_and_deleted() {
    const DELETE: &str = "\u{E017}";
    let page = Page::new_document("trame").await;
    for (row, line) in [
        ["Month", "Units", "Sales"],
        ["Jan", "12", "30"],
        ["Feb", "19", "24"],
        ["Mar", "7", "41"],
    ]
    .iter()
    .enumerate()
    {
        go_to(&page, 0, row).await;
        for text in line {
            type_text(&page, text).await;
            press(&page, &[TAB]).await;
        }
    }
    wait_cell(&page, 2, 3, "C4, 41").await;
    page.press_on(".ambre-creation-bar [aria-label='Insert a chart']")
        .await;
    let said = |words: &str| {
        format!(
            "const l = document.querySelector('.ambre-a11y-live'); \
             return !!l && l.textContent.startsWith({});",
            json!(words)
        )
    };
    let chart = said("Chart, Columns. Series: 2. Points: 3.");
    page.browser.wait_for("the new chart", &chart, STEP).await;
    assert_eq!(field(&page, "Cells").await, "A1:C4");
    press_choice(&page, "Lines").await;
    press_choice(&page, "Right").await;

    // Escape leaves the chart, and the palette finds it again.
    focus_grid(&page).await;
    press(&page, &[ESCAPE]).await;
    let gone = "return ![...document.querySelectorAll('input')] \
                .some(i => i.getAttribute('aria-label') === 'Cells');";
    page.browser.wait_for("the cells", gone, STEP).await;
    page.wait_announced("C4, 41").await;
    page.command("Select the next chart").await;
    page.browser
        .wait_for("the kind", &picked("Lines"), STEP)
        .await;
    focus_grid(&page).await;
    press(&page, &[DELETE]).await;
    page.browser.wait_for("the cells", gone, STEP).await;
    chord(&page, CONTROL, "z").await;
    page.command("Select the next chart").await;
    page.browser
        .wait_for("the kind", &picked("Lines"), STEP)
        .await;
}
