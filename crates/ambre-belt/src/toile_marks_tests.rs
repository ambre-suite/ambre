//! The link, the reaction and the corrected comment of a board, from the
//! presses of a user to the board opened again.

use super::arrows::wait_pressed;
use super::*;

const ENTER: &str = "\u{e007}";
const END: &str = "\u{e010}";

/// Waits until an element `selector` finds shows `text`.
async fn wait_shows(page: &Page, selector: &str, text: &str) {
    page.browser
        .wait_for(
            &format!("{text:?} in {selector}"),
            &format!(
                "return [...document.querySelectorAll({selector:?})]\
                   .some(e => e.textContent.trim() === {text:?} && e.checkVisibility());"
            ),
            STEP,
        )
        .await;
}

/// Waits until the field `selector` finds has the focus.
async fn wait_focus(page: &Page, selector: &str) {
    page.browser
        .wait_for(
            &format!("the focus in {selector}"),
            &format!("return !!document.activeElement?.matches({selector:?});"),
            STEP,
        )
        .await;
}

/// `TOILE-UI-563`, `TOILE-UI-567`, `TOILE-UI-571`: the bar sets a link and a
/// reaction on a rectangle. The board opens again: both read pressed, the
/// dialog holds the address, and a second press takes the reaction back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn the_bar_links_and_reacts_and_the_board_keeps_both() {
    const BAR: &str = ".ambre-selbar";
    const FIELD: &str = ".ambre-link-chooser input[type=url]";
    let page = Page::new_document("toile").await;
    let (x, y) = canvas_centre(&page).await;
    draw_rect(&page, (x - 80.0, y - 60.0), (x + 80.0, y + 60.0)).await;
    press_entry(&page, BAR, "React").await;
    press_entry(&page, ".toile-emoji-popover", "React: heart").await;
    wait_pressed(&page, BAR, "React", "true").await;

    press_entry(&page, BAR, "Link...").await;
    let at = page
        .browser
        .wait_for(
            "the address field",
            &format!(
                "const r = document.querySelector({FIELD:?})?.getBoundingClientRect(); \
                 return r?.width ? [r.left + r.width / 2, r.top + r.height / 2] : null;"
            ),
            STEP,
        )
        .await;
    let (x, y) = (at[0].as_f64().unwrap(), at[1].as_f64().unwrap());
    press_at(&page, (x, y), 0).await;
    wait_focus(&page, FIELD).await;
    page.type_keys("example.com/plan").await;
    page.browser.perform(json!([key(ENTER)])).await;
    wait_shows(&page, ".toile-link-target", "https://example.com/plan").await;

    deselect(&page).await;
    page.reopen().await;
    select_all_until(&page, "Rectangle").await;
    wait_pressed(&page, BAR, "React", "true").await;
    press_entry(&page, PANEL, "Edit link...").await;
    page.browser
        .wait_for(
            "the address in the dialog",
            &format!(
                "return document.querySelector({FIELD:?})?.value === 'https://example.com/plan';"
            ),
            STEP,
        )
        .await;
    press_entry(&page, ".ambre-link-chooser", "Cancel").await;
    press_entry(&page, BAR, "React").await;
    press_entry(&page, ".toile-emoji-popover", "React: heart").await;
    wait_pressed(&page, BAR, "React", "false").await;
}

/// `TOILE-FEAT-022`, `TOILE-UI-581`: a member draws a note and votes for it in
/// its bar. The board opens again: the entry reads pressed, and a second press
/// takes the vote back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_vote_stands_when_the_board_opens_again() {
    const BAR: &str = ".ambre-selbar";
    let page = Page::new_document("toile").await;
    let centre = canvas_centre(&page).await;
    page.focus_canvas().await;
    page.browser.perform(json!([key("n")])).await;
    click(&page, centre).await;
    page.type_keys("Ship it").await;
    // The first `Escape` closes the editor, the second one drops the note.
    page.browser.perform(json!([key("\u{E00C}")])).await;
    deselect(&page).await;
    select_all_until(&page, "Sticky note, Ship it").await;
    press_entry(&page, BAR, "Vote").await;
    wait_pressed(&page, BAR, "Vote", "true").await;

    deselect(&page).await;
    page.reopen().await;
    select_all_until(&page, "Sticky note, Ship it").await;
    wait_pressed(&page, BAR, "Vote", "true").await;
    press_entry(&page, BAR, "Vote").await;
    wait_pressed(&page, BAR, "Vote", "false").await;
}

/// `TOILE-UI-565`, `TOILE-UI-566`, `TOILE-UI-569`, `TOILE-UI-579`: a user
/// drops a comment, presses Edit, types and presses Enter. The board opened
/// again shows the corrected words and the mark beside the time.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_comment_is_corrected_from_the_panel() {
    const COMPOSER: &str = ".ambre-comment-composer-input";
    let page = Page::new_document("toile").await;
    let centre = canvas_centre(&page).await;
    page.focus_canvas().await;
    page.browser.perform(json!([key("m")])).await;
    click(&page, centre).await;
    wait_focus(&page, COMPOSER).await;
    page.type_keys("Ship on Monday").await;
    page.browser.perform(json!([key(ENTER)])).await;

    page.command("Comments").await;
    press_entry(&page, ".ambre-comments-list", "Ship on Monday").await;
    press_entry(&page, ".ambre-comments-messages", "Edit").await;
    wait_focus(&page, ".ambre-comments-field").await;
    page.browser.perform(json!([key(END)])).await;
    page.type_keys(" at noon").await;
    page.browser.perform(json!([key(ENTER)])).await;
    wait_shows(&page, ".ambre-comments-body", "Ship on Monday at noon").await;
    wait_shows(&page, ".ambre-comments-edited", "edited").await;

    page.reopen().await;
    page.command("Comments").await;
    press_entry(&page, ".ambre-comments-list", "Ship on Monday at noon").await;
    wait_shows(&page, ".ambre-comments-edited", "edited").await;
}
