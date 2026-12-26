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

/// Writes `types`, a text or the bytes of a picture by type, to the system
/// clipboard. It then presses the paste chord over the board.
async fn paste_with_the_keys(page: &Page, types: serde_json::Value) {
    page.browser.permit("clipboard-write").await;
    let wrote = page
        .browser
        .script_async(
            "const [types, done] = arguments; \
             const blobs = Object.entries(types).map(([type, held]) => \
               [type, new Blob([typeof held === 'string' ? held : new Uint8Array(held)], \
                 { type })]); \
             navigator.clipboard.write([new ClipboardItem(Object.fromEntries(blobs))]) \
               .then(() => done('ok'), e => done(e.name));",
            json!([types]),
        )
        .await;
    assert_eq!(wrote, json!("ok"));
    // The click gives the board the keys the scripted palette took.
    press(page, canvas_centre(page).await, 0).await;
    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": [
            { "type": "keyDown", "value": "\u{E009}" },
            { "type": "keyDown", "value": "v" },
            { "type": "keyUp", "value": "v" },
            { "type": "keyUp", "value": "\u{E009}" },
        ]}]))
        .await;
}

/// `TOILE-366`, `TOILE-355`, `TOILE-357`: a page lands as one selected note
/// that holds its letters, and its remote picture asks for nothing. A range of
/// a sheet lands its text, and not the picture beside it. The paste chord lands
/// a page of the clipboard of the system too. A second user reads the three.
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

    let copied = json!({
        "text/plain": "from another page",
        "text/html": "<p>from <b>another</b> page</p>",
    });
    paste_with_the_keys(&first, copied).await;
    first.wait_announced("Sticky note, from another page").await;
    select_all_until(&first, "3 elements selected").await;

    let second = invite_second(&first).await;
    open_board_of(&second, &first).await;
    select_all_until(&second, "3 elements selected").await;
}

/// `TOILE-356`: a picture the clipboard of the system holds lands with the
/// paste chord. A picture file with its name lands too, and one undo takes
/// each back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_screenshot_lands_as_a_picture() {
    let page = Page::new_document("toile").await;
    // A file manager may write the name of the file beside it.
    for name in ["", "image.png"] {
        paste(&page, name, "", &square_png([255, 0, 255])).await;
        select_all_until(&page, "Image").await;
        page.command("Undo").await;
        select_all_until(&page, "Nothing selected").await;
    }

    paste_with_the_keys(&page, json!({ "image/png": square_png([255, 0, 255]) })).await;
    select_all_until(&page, "Image").await;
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
    press_entry(&page, ".ambre-selbar", "One note per line").await;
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

/// `TOILE-UI-544`, `TOILE-UI-543`: Paste in the menu lands the text another
/// application wrote after the last copy of the board, and not that copy. A
/// note copied by the menu then lands as a second one. The Note row of the
/// palette arms its tool.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn the_menu_pastes_what_the_clipboard_holds() {
    let page = Page::new_document("toile").await;
    page.browser.permit("clipboard-read").await;
    page.browser.permit("clipboard-write").await;
    let (x, y) = canvas_centre(&page).await;
    let (left, right) = ((x - 250.0, y), (x + 250.0, y));
    press(&page, left, RIGHT).await;
    page.browser.perform(json!([key("\u{E00C}")])).await;
    paste(&page, "old", "", &[]).await;
    page.wait_announced("Sticky note, old").await;
    press(&page, left, RIGHT).await;
    press_entry(&page, MENU, "Copy").await;
    board_copied(&page).await;

    let wrote = page
        .browser
        .script_async(
            "const [text, done] = arguments; \
             navigator.clipboard.writeText(text).then(() => done('ok'), e => done(e.name));",
            json!(["from elsewhere"]),
        )
        .await;
    assert_eq!(wrote, json!("ok"));
    press(&page, right, RIGHT).await;
    press_entry(&page, MENU, "Paste").await;
    page.wait_announced("Sticky note, from elsewhere").await;

    press(&page, right, RIGHT).await;
    press_entry(&page, MENU, "Copy").await;
    board_copied(&page).await;
    press(&page, (x, y + 150.0), RIGHT).await;
    press_entry(&page, MENU, "Paste").await;
    select_all_until(&page, "3 elements selected").await;

    page.command("Note").await;
    page.press_and_type((x, y - 200.0), "typed").await;
    page.browser.perform(json!([key("\u{E00C}")])).await;
    select_all_until(&page, "4 elements selected").await;
}

/// Waits until the clipboard of the system holds the HTML a copy of the board
/// writes, once the Logic thread answers it. A text alone carries none.
async fn board_copied(page: &Page) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let held = page
            .browser
            .script_async(
                "const done = arguments[0]; \
                 navigator.clipboard.read() \
                   .then(items => done(items.flatMap(i => [...i.types]))) \
                   .catch(e => done(['refused: ' + e.name]));",
                json!([]),
            )
            .await;
        if held
            .as_array()
            .is_some_and(|types| types.contains(&json!("text/html")))
        {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the clipboard holds {held:?}, not a copy of the board"
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}
