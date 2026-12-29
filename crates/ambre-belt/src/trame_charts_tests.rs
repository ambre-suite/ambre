//! A chart of a sheet, from the creation bar to its panel.

use super::*;
use crate::murmure::tests::{F10, SHIFT};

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

/// Fill A1:C4 with three months of two series, and stay beside them.
async fn type_months(page: &Page) {
    for (row, line) in [
        ["Month", "Units", "Sales"],
        ["Jan", "12", "30"],
        ["Feb", "19", "24"],
        ["Mar", "7", "41"],
    ]
    .iter()
    .enumerate()
    {
        go_to(page, 0, row).await;
        for text in line {
            type_text(page, text).await;
            press(page, &[TAB]).await;
        }
    }
    wait_cell(page, 2, 3, "C4, 41").await;
}

/// `TRAME-UI-334`, `TRAME-UI-332`, `TRAME-UI-333`, `CHART-027`: the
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
    type_months(&page).await;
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
    page.command("Select the next chart or picture").await;
    page.browser
        .wait_for("the kind", &picked("Lines"), STEP)
        .await;
    focus_grid(&page).await;
    press(&page, &[DELETE]).await;
    page.browser.wait_for("the cells", gone, STEP).await;
    chord(&page, CONTROL, "z").await;
    page.command("Select the next chart or picture").await;
    page.browser
        .wait_for("the kind", &picked("Lines"), STEP)
        .await;
}

/// `TRAME-UI-402`, `CANVAS-122`: a cell filled under a chart changes no pixel
/// of the chart. The frame of the active cell changes none either.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_chart_hides_a_filled_cell() {
    // F6 lies under a chart that stands on the right of A1:C4.
    const UNDER: (usize, usize) = (5, 5);
    let page = Page::new_document("trame").await;
    type_months(&page).await;
    page.press_on(".ambre-creation-bar [aria-label='Insert a chart']")
        .await;
    assert_eq!(field(&page, "Cells").await, "A1:C4");
    focus_grid(&page).await;
    press(&page, &[ESCAPE]).await;
    go_to(&page, 0, 6).await;
    page.wait_announced("A7, empty").await;
    // The cell, less its edges: 100 wide and 22 high, past the two headers.
    let under =
        |shot: &image::RgbImage| image::imageops::crop_imm(shot, 540, 110, 140, 60).to_image();
    let bare = settled(&page, under).await;
    let ink = bare.get_pixel(0, 0);
    assert!(
        bare.pixels().any(|pixel| pixel != ink),
        "a part of the chart stands there"
    );
    go_to(&page, UNDER.0, UNDER.1).await;
    type_text(&page, "Under the chart").await;
    press(&page, &[TAB]).await;
    go_to(&page, UNDER.0, UNDER.1).await;
    page.wait_announced("F6, Under the chart").await;
    assert!(settled(&page, under).await == bare, "the frame of F6 shows");
    go_to(&page, 0, 6).await;
    page.wait_announced("A7, empty").await;
    assert!(settled(&page, under).await == bare, "the text of F6 shows");
}

/// The part `of` the canvas, once two looks at it agree.
async fn settled(page: &Page, of: impl Fn(&image::RgbImage) -> image::RgbImage) -> image::RgbImage {
    let deadline = std::time::Instant::now() + STEP;
    let mut last = of(&page.canvas_shot().await);
    loop {
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        let next = of(&page.canvas_shot().await);
        if next == last {
            return next;
        }
        assert!(std::time::Instant::now() < deadline, "the canvas moves on");
        last = next;
    }
}

/// `TRAME-UI-378`: the panel and the menu of a cell each chart the cells
/// around it, as the creation bar does.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn the_panel_and_the_menu_of_a_cell_insert_a_chart() {
    let page = Page::new_document("trame").await;
    type_months(&page).await;
    let offer = ".ambre-ctx-bare [data-reach$='trame.insert.chart']";
    // The "+" row ends the panel, past the foot of a low window.
    let shown = format!(
        "const e = document.querySelector({}); e?.scrollIntoView(); return !!e;",
        json!(offer)
    );
    page.browser.wait_for("the offer", &shown, STEP).await;
    page.press_on(offer).await;
    assert_eq!(field(&page, "Cells").await, "A1:C4");
    focus_grid(&page).await;
    press(&page, &[ESCAPE]).await;
    let gone = "return ![...document.querySelectorAll('input')] \
                .some(i => i.getAttribute('aria-label') === 'Cells');";
    page.browser.wait_for("the cells", gone, STEP).await;
    chord(&page, SHIFT, F10).await;
    press_menu_row(&page, "Insert a chart").await;
    assert_eq!(field(&page, "Cells").await, "A1:C4");
}

/// `TRAME-UI-380`: the menu cuts the chart, and Ctrl+V brings it back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_chart_is_cut_and_pasted() {
    let page = Page::new_document("trame").await;
    type_months(&page).await;
    page.press_on(".ambre-creation-bar [aria-label='Insert a chart']")
        .await;
    assert_eq!(field(&page, "Cells").await, "A1:C4");
    focus_grid(&page).await;
    chord(&page, SHIFT, F10).await;
    press_menu_row(&page, "Cut").await;
    let gone = "return ![...document.querySelectorAll('input')] \
                .some(i => i.getAttribute('aria-label') === 'Cells');";
    page.browser.wait_for("the cells", gone, STEP).await;
    focus_grid(&page).await;
    chord(&page, CONTROL, "v").await;
    assert_eq!(field(&page, "Cells").await, "A1:C4");
}

/// The width and the height a PNG declares.
fn png_size(png: &[u8]) -> (u32, u32) {
    assert_eq!(png.get(1..4), Some(&b"PNG"[..]));
    let side = |at: usize| {
        let bytes: [u8; 4] = png[at..at + 4].try_into().expect("four bytes");
        u32::from_be_bytes(bytes)
    };
    (side(16), side(20))
}

/// Press the row `label` of the open menu with the pointer, as a hand does: a
/// click a script makes opens no clipboard.
async fn press_menu_row(page: &Page, label: &str) {
    let mark = format!(
        "const row = [...document.querySelectorAll('.ambre-ctx-item')] \
           .find(r => r.querySelector('.ambre-ctx-label')?.textContent === {}); \
         if (row) row.dataset.belt = 'row'; return !!row;",
        json!(label)
    );
    page.browser.wait_for(label, &mark, STEP).await;
    page.press_on(".ambre-ctx-item[data-belt=row]").await;
}

/// `CHART-048`, `UI-THREAD-095`, `TRAME-UI-375`: the menu of a chart puts its picture on the
/// clipboard, and saves the same picture as a file.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_chart_leaves_as_a_picture() {
    let page = Page::new_document("trame").await;
    page.browser.permit("clipboard-read").await;
    type_months(&page).await;
    page.press_on(".ambre-creation-bar [aria-label='Insert a chart']")
        .await;
    assert_eq!(field(&page, "Cells").await, "A1:C4");
    chord(&page, SHIFT, F10).await;
    press_menu_row(&page, "Copy as a picture").await;
    page.wait_toast("Picture copied").await;
    let read = "const done = arguments[arguments.length - 1]; \
        (async () => { \
          const [item] = await navigator.clipboard.read(); \
          const bytes = await (await item.getType('image/png')).arrayBuffer(); \
          const picture = await createImageBitmap(new Blob([bytes])); \
          return { types: item.types, size: [picture.width, picture.height] }; \
        })().then(done, e => done({ refused: String(e) }));";
    let held = page.browser.script_async(read, json!([])).await;
    chord(&page, SHIFT, F10).await;
    press_menu_row(&page, "Save as a picture...").await;
    let (name, file) = page.download().await;
    assert_eq!(name, "Sheet1.png");
    let (width, height) = png_size(&file);
    assert_eq!(held["types"], json!(["image/png"]), "{held}");
    assert_eq!(held["size"], json!([width, height]), "{held}");
}
