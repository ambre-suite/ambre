//! A locked element, and the way back to an unlocked one, in the browser.

use super::*;

/// The two corners of a rectangle about the centre of the canvas. The board
/// fits its content when it opens again, so the centre still holds it.
async fn about_centre(page: &Page) -> ((f64, f64), (f64, f64)) {
    let (x, y) = canvas_centre(page).await;
    ((x - 80.0, y - 60.0), (x + 80.0, y + 60.0))
}

/// Locks what lies at the centre from its menu, loses the selection, opens the
/// board again, and unlocks it from the menu of a right-click. `name` is what
/// a screen reader hears of it.
async fn lock_then_unlock(page: &Page, name: &str) {
    let locked = format!("{name}, locked");
    let centre = canvas_centre(page).await;
    press(page, centre, RIGHT).await;
    press_entry(page, MENU, "Lock").await;
    page.wait_announced(&locked).await;
    deselect(page).await;
    page.reopen().await;

    // The status bar counts what the board holds once it is read.
    page.browser
        .wait_for(
            "the count of the board",
            "return /[1-9]\\d* items?/.test(document.body.innerText) || null;",
            STEP,
        )
        .await;
    // Select-all skips it, and so does a click: neither says a word.
    let centre = canvas_centre(page).await;
    page.command("Select all").await;
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    click(page, centre).await;
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    assert_eq!(page.announced().await, "", "a pick took {locked}");
    press(page, centre, RIGHT).await;
    page.wait_announced(&locked).await;
    press_entry(page, MENU, "Unlock").await;
    page.wait_announced(name).await;
    deselect(page).await;
    click(page, centre).await;
    page.wait_announced(name).await;
}

/// `TOILE-UI-535`, `TOILE-UI-538`: a rectangle, a group and a frame are each
/// locked from their menu. The selection is lost and the board opens again. A right-click then
/// unlocks each one, and a click takes it again.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_locked_element_is_unlocked_after_the_board_opens_again() {
    let page = Page::new_document("toile").await;
    let (a, b) = about_centre(&page).await;
    draw_rect(&page, a, b).await;
    lock_then_unlock(&page, "Rectangle").await;

    page.open_new("toile").await;
    let (a, b) = about_centre(&page).await;
    draw_rect(&page, a, b).await;
    draw_rect(&page, (a.0 - 60.0, a.1 - 60.0), (b.0 - 60.0, b.1 - 60.0)).await;
    select_all_until(&page, "2 elements selected").await;
    page.command("Group").await;
    deselect(&page).await;
    lock_then_unlock(&page, "Group").await;

    page.open_new("toile").await;
    // No control of the page makes a frame, so a Miro export brings one.
    let frame = br##"{"type":"cursor-list","limit":50,"size":1,"total":1,"data":[
        {"id":"1","type":"frame","data":{"title":"Slide","format":"custom"},
         "style":{"fillColor":"#ffffff"},
         "position":{"x":0,"y":0,"origin":"center","relativeTo":"canvas_center"},
         "geometry":{"width":400,"height":400}}]}"##;
    let (x, y) = canvas_centre(&page).await;
    page.drop_file(
        (x - 100.0, y - 100.0),
        "one.json",
        "application/json",
        frame,
    )
    .await;
    select_all_until(&page, "Frame, Slide").await;
    lock_then_unlock(&page, "Frame, Slide").await;
}

/// `TOILE-UI-536`: a finger held on a locked rectangle opens its menu, and the
/// finger unlocks it there.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_finger_held_on_a_locked_element_unlocks_it() {
    let page = Page::new_document("toile").await;
    let (a, b) = about_centre(&page).await;
    draw_rect(&page, a, b).await;
    let centre = canvas_centre(&page).await;
    press(&page, centre, RIGHT).await;
    press_entry(&page, MENU, "Lock").await;
    page.wait_announced("Rectangle, locked").await;
    deselect(&page).await;

    let (ox, oy) = page.canvas_origin().await;
    page.browser
        .perform(json!([{ "type": "pointer", "id": "finger",
        "parameters": { "pointerType": "touch" }, "actions": [
            { "type": "pointerMove", "x": (ox + centre.0) as i64, "y": (oy + centre.1) as i64 },
            { "type": "pointerDown", "button": 0 },
            { "type": "pause", "duration": 900 },
            { "type": "pointerUp", "button": 0 },
        ]}]))
        .await;
    page.wait_announced("Rectangle, locked").await;
    press_entry(&page, MENU, "Unlock").await;
    page.wait_announced("Rectangle").await;
}
