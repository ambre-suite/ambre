//! The bar of the main actions over a message, under a real pointer (the Murmure message list
//! spec, section 3, the actions of a message).

use super::*;

const BAR: &str = ".murmure-row-bar:not(:empty)";
const ESCAPE: &str = "\u{E00C}";

/// Moves the mouse to `(x, y)` of the page, and leaves it there.
pub(super) async fn rest_at(page: &Page, x: i64, y: i64) {
    page.browser
        .perform(json!([{ "type": "pointer", "id": "mouse",
            "parameters": { "pointerType": "mouse" },
            "actions": [{ "type": "pointerMove", "duration": 32, "x": x, "y": y }] }]))
        .await;
}

/// The foot of the bar on the page, once one shows, and the middle of its button named `name`.
async fn bar(page: &Page, name: &str) -> (f64, (i64, i64)) {
    let at = page
        .browser
        .wait_for(
            "the bar of a message",
            &format!(
                "const b = document.querySelector('{BAR}'); if (!b) return false; \
                 const r = b.querySelector('[aria-label=\"{name}\"]').getBoundingClientRect(); \
                 return [b.getBoundingClientRect().bottom, r.x + r.width / 2, r.y + r.height / 2];"
            ),
            STEP,
        )
        .await;
    let n = |i: usize| at[i].as_f64().unwrap_or(0.0);
    (n(0), (n(1) as i64, n(2) as i64))
}

async fn wait_no_bar(page: &Page) {
    page.browser
        .wait_for(
            "no bar of a message",
            &format!("return !document.querySelector('{BAR}');"),
            STEP,
        )
        .await;
}

/// `MURMURE-935`, `MURMURE-938`, `MURMURE-940`: the bar shows over the message the mouse rests
/// on, a lower one for a lower message, and leaves with the mouse. The mouse reaches the bar, and
/// a press on it opens the thread of that message. The menu it opens lists every action.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn the_bar_follows_the_mouse_and_opens_the_thread() {
    let relay = Arc::new(Relay::start().await);
    let (ada, bob) = (user(), user());
    let page = murmure(Arc::clone(&relay), &ada).await;
    let bob_page = murmure(Arc::clone(&relay), &bob).await;
    space_with_channel(&page, "Belt", "general", &bob, &bob_page).await;
    for text in ["alpha", "beta", "gamma"] {
        send(&page, CHANNEL, text).await;
    }
    read_latest(&page, CHANNEL, "gamma").await;

    let (ox, oy) = page.canvas_origin().await;
    let (x, top) = (ox as i64 + 200, oy as i64);
    rest_at(&page, x, top + 60).await;
    let (first, _) = bar(&page, "More actions").await;
    rest_at(&page, x, top - 20).await;
    wait_no_bar(&page).await;

    rest_at(&page, x, top + 100).await;
    let (second, more) = bar(&page, "More actions").await;
    assert!(
        second > first,
        "a lower message, a lower bar: {second} under {first}"
    );
    page.browser
        .perform(json!([drag(
            (more.0 as f64, more.1 as f64),
            (more.0 as f64, more.1 as f64),
            0
        )]))
        .await;
    page.browser
        .wait_for(
            "the menu of the message",
            "return ['Reply in thread', 'Delete message'].every(name => \
               [...document.querySelectorAll('.ambre-ctx-item')] \
                 .some(e => e.textContent.includes(name)));",
            STEP,
        )
        .await;
    press(&page, &[ESCAPE]).await;

    rest_at(&page, x, top - 20).await;
    wait_no_bar(&page).await;
    rest_at(&page, x, top + 100).await;
    let (_, (rx, ry)) = bar(&page, "Reply in thread").await;
    let reply = (rx as f64, ry as f64);
    page.browser.perform(json!([drag(reply, reply, 0)])).await;
    page.browser
        .wait_for(
            "the thread canvas",
            "const c = document.querySelector('#murmure-thread-canvas'); \
             return !!c && c.getBoundingClientRect().width > 0;",
            STEP,
        )
        .await;
}
