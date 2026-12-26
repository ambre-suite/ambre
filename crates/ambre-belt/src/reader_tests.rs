use serde_json::json;

use crate::page::{Page, STEP, drag, key};
use crate::prose::tests::{click_page, press, type_text, wait_counted};
use crate::toile::tests::{draw_rect, edge_colors, open_board_of, top_edge};

/// What the page tells a member who tries to write.
const READ_ONLY: &str = "You can read this document, not change it.";
/// What it tells one whose right to write goes away.
const LOST: &str = "You can now only read this document.";
/// What it tells one whose right to write comes back.
const REGAINED: &str = "You can change this document again.";
/// Past the thirty seconds the relay trusts a role it read (`SRV-043`).
const PAST_THE_MARK: std::time::Duration = std::time::Duration::from_secs(32);
/// The WebDriver code of `Enter`.
const ENTER: &str = "\u{E007}";

/// Signs a second user in, in a browser of their own, and shares the document
/// of `owner` with them under `role`. Answers their page and their name.
async fn member(owner: &Page, role: &str) -> (Page, String) {
    let name = format!("belt-{}", uuid::Uuid::new_v4());
    let page = Page::home(owner.relay()).await;
    page.sign_in(&name).await;
    owner.share_as(&name, role).await;
    (page, name)
}

/// The toasts of `page` that read `text`.
async fn standing(page: &Page, text: &str) -> usize {
    let shown = page
        .browser
        .script(
            "return [...document.querySelectorAll('.ambre-toast')].map(e => e.textContent);",
            json!([]),
        )
        .await;
    shown
        .as_array()
        .into_iter()
        .flatten()
        .filter(|toast| toast.as_str().is_some_and(|toast| toast.contains(text)))
        .count()
}

/// `BUS-050`, `BUS-051`, `BUS-052`: a reader opens a document from its link
/// and types. The page shows them no caret before a press,
/// draws none of what they type, and one notice says why. Made an
/// editor, they write, and the owner reads it after a reload. Made a reader
/// again, they write nothing more.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_reader_writes_only_while_the_owner_lets_them() {
    let ada = Page::new_document("prose").await;
    ada.press_and_type((300.0, 200.0), "Ada").await;
    wait_counted(&ada, "3 characters").await;
    let (bob, name) = member(&ada, "viewer").await;
    open_board_of(&bob, &ada).await;
    wait_counted(&bob, "3 characters").await;
    // The caret of an opening is announced, and a reader gets none.
    assert_eq!(bob.announced().await, "");

    click_page(&bob).await;
    type_text(&bob, "Bob").await;
    press(&bob, &[ENTER]).await;
    type_text(&bob, "Bob").await;
    bob.wait_toast(READ_ONLY).await;
    assert_eq!(standing(&bob, READ_ONLY).await, 1);
    wait_counted(&bob, "3 characters").await;

    ada.give_role(&name, "editor").await;
    bob.wait_toast(REGAINED).await;
    click_page(&bob).await;
    type_text(&bob, "Bob").await;
    wait_counted(&bob, "6 characters").await;
    wait_counted(&ada, "6 characters").await;
    ada.reopen().await;
    wait_counted(&ada, "6 characters").await;

    ada.give_role(&name, "viewer").await;
    bob.wait_toast(LOST).await;
    click_page(&bob).await;
    type_text(&bob, "again").await;
    bob.wait_toast(READ_ONLY).await;
    wait_counted(&bob, "6 characters").await;
    wait_counted(&ada, "6 characters").await;
}

/// `BUS-053`: the Sync worker of an editor is paused while the owner makes
/// them a reader, so the relay refuses what they type meanwhile. Made an
/// editor again, their document reopens. What the relay refused reaches the
/// owner then, and so does what they type next.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
#[cfg_attr(
    feature = "firefox",
    ignore = "pauses a worker through the DevTools Protocol, which Firefox does not speak"
)]
async fn an_edit_the_relay_refused_travels_once_the_right_comes_back() {
    let ada = Page::new_document("prose").await;
    ada.press_and_type((300.0, 200.0), "Ada").await;
    wait_counted(&ada, "3 characters").await;
    let (bob, name) = member(&ada, "editor").await;
    open_board_of(&bob, &ada).await;
    wait_counted(&bob, "3 characters").await;

    let sync = bob.worker("ambre-sync").await;
    let paused = bob.pause_worker(&sync).await;
    ada.give_role(&name, "viewer").await;
    click_page(&bob).await;
    type_text(&bob, "Bob").await;
    wait_counted(&bob, "6 characters").await;
    tokio::time::sleep(PAST_THE_MARK).await;
    bob.resume_worker(paused).await;
    bob.wait_toast("The server refused a change.").await;
    bob.wait_toast(LOST).await;
    wait_counted(&ada, "3 characters").await;

    ada.give_role(&name, "editor").await;
    bob.wait_toast(REGAINED).await;
    wait_counted(&ada, "6 characters").await;
    click_page(&bob).await;
    type_text(&bob, "more").await;
    wait_counted(&bob, "10 characters").await;
    wait_counted(&ada, "10 characters").await;
}

/// `BUS-050`: a reader drags a shape of a board. It is back in its place once
/// the drag ends, and one notice says why.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_shape_a_reader_drags_goes_back() {
    let (a, b) = ((300.0, 200.0), (460.0, 300.0));
    let ada = Page::new_document("toile").await;
    draw_rect(&ada, a, b).await;
    let (bob, _) = member(&ada, "viewer").await;
    open_board_of(&bob, &ada).await;
    let edge = top_edge(a, b);
    let deadline = tokio::time::Instant::now() + STEP;
    let still = loop {
        let seen = edge_colors(&bob, edge).await;
        if crate::toile::tests::shows_shape(&seen) {
            break seen;
        }
        assert!(tokio::time::Instant::now() < deadline, "no shape: {seen:?}");
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    };

    let (ox, oy) = bob.canvas_origin().await;
    bob.browser
        .perform(json!([drag(
            (ox + 380.0, oy + 250.0),
            (ox + 380.0, oy + 420.0),
            8
        )]))
        .await;
    bob.wait_toast(READ_ONLY).await;
    assert_eq!(standing(&bob, READ_ONLY).await, 1);
    let deadline = tokio::time::Instant::now() + STEP;
    while !crate::toile::tests::shows_shape(&edge_colors(&bob, edge).await) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the shape stays moved; it showed {still:?}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}

/// Waits for the number of controls of `page` that write to be zero for a
/// reader, and one or more of each for an editor.
async fn wait_controls(page: &Page, writers: &[&str], shown: bool) {
    let deadline = tokio::time::Instant::now() + STEP;
    loop {
        let counts = page
            .browser
            .script(
                "return arguments[0].map(s => document.querySelectorAll(s).length);",
                json!([writers]),
            )
            .await;
        let holds = counts
            .as_array()
            .is_some_and(|all| all.iter().all(|n| (n.as_u64() > Some(0)) == shown));
        if holds {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "{writers:?} shown {shown}: {counts}, over {}",
            panel_text(page).await
        );
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}

/// Shows the ruler of a page of Prose, which starts hidden.
async fn show_ruler(page: &Page, kind: &str) {
    if kind == "prose" {
        page.browser
            .script(
                "document.querySelector('.ambre-statusbar [aria-label=\"Ruler\"]').click();",
                json!([]),
            )
            .await;
        wait_controls(page, &[".ambre-prose-ruler .ambre-ruler-ticks"], true).await;
    }
}

/// The text of the context panel of `page`.
async fn panel_text(page: &Page) -> String {
    page.browser
        .script(
            "return document.querySelector('.ambre-ctx-panel').textContent;",
            json!([]),
        )
        .await
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

/// `CHROME-696`, `CHROME-698`, `CHROME-699`: the page and the board of a
/// reader draw no control that writes, and the panel says why. The controls
/// come with the right to write, with no reload.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn the_controls_that_write_follow_the_role_in_prose_and_toile() {
    let cases: [(&str, &[&str], &str); 2] = [
        (
            "prose",
            &[
                ".ambre-creation-bar",
                ".ambre-ruler-edge",
                ".ambre-mode-chip",
                ".ambre-ctx-sections [data-reach]",
            ],
            "A4, portrait, margins of",
        ),
        (
            "toile",
            &[
                ".ambre-creation-bar [aria-label^='Rectangle']",
                ".ambre-ctx-sections [data-reach]",
            ],
            "You can read this document.",
        ),
    ];
    for (kind, writers, says) in cases {
        let ada = Page::new_document(kind).await;
        show_ruler(&ada, kind).await;
        wait_controls(&ada, writers, true).await;
        let (bob, name) = member(&ada, "viewer").await;
        open_board_of(&bob, &ada).await;
        show_ruler(&bob, kind).await;
        wait_controls(&bob, writers, false).await;
        let panel = panel_text(&bob).await;
        assert!(panel.contains("read only"), "{panel}");
        assert!(panel.contains(says), "{panel}");

        ada.give_role(&name, "editor").await;
        wait_controls(&bob, writers, true).await;
        assert!(!panel_text(&bob).await.contains("read only"));
    }
}

/// `CHROME-700`: `F2` opens no field on the name of a document for a reader,
/// and the page says why.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_reader_cannot_rename_from_the_key() {
    let ada = Page::new_document("prose").await;
    let (bob, _) = member(&ada, "viewer").await;
    open_board_of(&bob, &ada).await;
    wait_controls(&bob, &[".ambre-creation-bar"], false).await;
    click_page(&bob).await;
    bob.browser.perform(json!([key("\u{E032}")])).await;
    bob.wait_toast(READ_ONLY).await;
    let field = bob
        .browser
        .script(
            "return [document.activeElement.className, document.querySelector('.ambre-doc-name').readOnly];",
            json!([]),
        )
        .await;
    assert_ne!(field[0], "ambre-doc-name");
    assert_eq!(field[1], true);
}
