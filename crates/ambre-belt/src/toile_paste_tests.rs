//! What another application copied, pasted on a bare board, in the browser.

use super::*;

/// Dispatches the paste of a clipboard that holds `text`, `html` and the PNG
/// `picture`, each when it is not empty.
async fn paste(page: &Page, text: &str, html: &str, picture: &[u8]) {
    use base64::Engine as _;
    let png = base64::engine::general_purpose::STANDARD.encode(picture);
    page.browser
        .script(
            // Firefox takes no transfer in the constructor of the event.
            "const [text, html, png] = arguments; \
             const data = new DataTransfer(); \
             if (text) data.setData('text/plain', text); \
             if (html) data.setData('text/html', html); \
             if (png) data.items.add(new File([Uint8Array.from(atob(png), \
               c => c.charCodeAt(0))], 'image.png', { type: 'image/png' })); \
             const paste = new ClipboardEvent('paste', { bubbles: true, cancelable: true }); \
             Object.defineProperty(paste, 'clipboardData', { value: data }); \
             document.querySelector('.ambre-input').dispatchEvent(paste);",
            json!([text, html, png]),
        )
        .await;
}

/// `TOILE-366`, `TOILE-355`, `TOILE-357`: a page lands as one selected note
/// that holds its letters, and its remote picture asks for nothing. A range of
/// a sheet lands its text, and not the picture beside it. A second user reads
/// both.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_page_and_a_range_of_a_sheet_each_land_as_one_note() {
    let first = Page::new_document("toile").await;
    let remote = format!("{}/remote-picture.png", first.origin);
    let html = format!("<p>a <b>bold</b> word</p><img src='{remote}'>");
    paste(&first, "a bold word", &html, &[]).await;
    first.wait_announced("Sticky note, a bold word").await;
    let asked = first
        .browser
        .script(
            "return performance.getEntriesByName(arguments[0]).length;",
            json!([remote]),
        )
        .await;
    assert_eq!(asked, json!(0), "the page fetched a pasted picture");

    let sheet = "<table><tr><td>a</td><td>1</td></tr><tr><td>b</td><td>2</td></tr></table>";
    paste(
        &first,
        "a\t1\r\nb\t2\r\n",
        sheet,
        &square_png([255, 0, 255]),
    )
    .await;
    first.wait_announced("Sticky note, a\t1\nb\t2").await;
    select_all_until(&first, "2 elements selected").await;

    let second = invite_second(&first).await;
    open_board_of(&second, &first).await;
    select_all_until(&second, "2 elements selected").await;
}

/// `TOILE-356`: a screenshot pasted on a board lands as a picture, and one
/// undo takes it back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_screenshot_lands_as_a_picture() {
    let page = Page::new_document("toile").await;
    paste(&page, "", "", &square_png([255, 0, 255])).await;
    select_all_until(&page, "Image").await;
    page.command("Undo").await;
    select_all_until(&page, "Nothing selected").await;
}

/// `TOILE-UI-532`, `TOILE-360`: right after the paste of two lines, the
/// labelled entry of the context bar splits the note in two. One undo joins
/// them again.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn the_bar_after_a_paste_splits_the_note() {
    let page = Page::new_document("toile").await;
    paste(&page, "one\ntwo", "", &[]).await;
    let lead = "const b = document.querySelector('.ambre-selbar > .ambre-kit-command'); \
                if (!b || !b.checkVisibility()) return null; \
                b.click(); return b.textContent.trim();";
    let pressed = page
        .browser
        .wait_for("the split in the context bar", lead, STEP)
        .await;
    assert_eq!(pressed, json!("One note per line"));
    page.wait_announced("2 elements selected").await;
    let left = "return !document.querySelector('.ambre-selbar > .ambre-kit-command') || null;";
    page.browser
        .wait_for("the bar without the split", left, STEP)
        .await;
    page.command("Undo").await;
    select_all_until(&page, "Sticky note, one\ntwo").await;
}

/// `TOILE-UI-531`: the menu of a right-click on a note of two lines splits it.
/// Once the pieces are joined again, the arrange section splits it too.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn the_menu_and_the_panel_split_a_note() {
    let page = Page::new_document("toile").await;
    paste(&page, "one\ntwo", "", &[]).await;
    page.wait_announced("Sticky note, one\ntwo").await;
    deselect(&page).await;

    let centre = canvas_centre(&page).await;
    press(&page, centre, RIGHT).await;
    press_entry(&page, MENU, "One note per line").await;
    page.wait_announced("2 elements selected").await;

    page.command("Undo").await;
    select_all_until(&page, "Sticky note, one\ntwo").await;
    // The section of the panel opens folded.
    press_entry(&page, PANEL, "Arrange").await;
    press_entry(&page, PANEL, "One note per line").await;
    page.wait_announced("2 elements selected").await;
}
