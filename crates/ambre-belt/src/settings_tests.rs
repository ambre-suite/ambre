use super::*;

use std::sync::Arc;

use crate::relay::Relay;

/// `SETTINGS-012`, `SETTINGS-041`: a theme switched on one device of an
/// account shows on the other, through the relay. A switch back on the
/// second shows on the first. The interface language picked in the
/// avatar menu follows the account into the boot hint of the other device
/// (`SETTINGS-046`). The fold of the panel follows the account in one
/// application alone.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn the_settings_follow_the_account_across_two_devices() {
    let name = format!("belt-{}", uuid::Uuid::new_v4());
    let laptop = Page::home(Arc::new(Relay::start().await)).await;
    laptop.sign_in(&name).await;
    laptop.open_new("prose").await;
    let phone = Page::home(laptop.relay()).await;
    phone.sign_in(&name).await;
    phone.open_new("trame").await;

    let first = theme(&laptop).await;
    assert_eq!(theme(&phone).await, first, "both start at one theme");
    switch_theme(&laptop).await;
    let switched = if first == "dark" { "light" } else { "dark" };
    wait_theme(&laptop, switched).await;
    wait_theme(&phone, switched).await;

    switch_theme(&phone).await;
    wait_theme(&phone, &first).await;
    wait_theme(&laptop, &first).await;

    // The interface language, one way and back (`SETTINGS-042`,
    // `SETTINGS-046`). Both devices end in English, the words the belt
    // finds the chrome by.
    pick_language(&laptop, "fr").await;
    wait_language(&laptop, "fr").await;
    wait_language(&phone, "fr").await;
    pick_language(&phone, "en").await;
    wait_language(&phone, "en").await;
    wait_language(&laptop, "en").await;

    // No control of the header sets the side (`CHROME-242`). The
    // browser tier follows the fold alone, the wasm tier the side
    // (`SETTINGS-041`).
    //
    // One fold per application: Trame folds on the phone, and Prose stays
    // open on the laptop until it opens Trame.
    collapse(&phone).await;
    wait_panel(&phone, "data-fold", "rail").await;
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    wait_panel(&laptop, "data-fold", "open").await;
    laptop.open_new("trame").await;
    wait_panel(&laptop, "data-fold", "rail").await;
}

/// Presses Theme in the avatar menu of the home, with a real pointer.
async fn press_theme(page: &Page) {
    page.press_on(".ambre-home .ambre-account-menu .ambre-header-menu-button")
        .await;
    page.press_on(".ambre-home .ambre-menu-theme").await;
}

/// Mends the sockets of `cut`, then waits until `other` draws `theme`. The
/// backoff of the cut may hold the first socket for some seconds.
async fn mend_and_wait(cut: &Page, other: &Page, theme: &str) {
    cut.link.mend();
    other
        .browser
        .wait_for(
            &format!("the {theme} theme across the mended link"),
            &format!(
                "return document.documentElement.getAttribute('data-theme') === {};",
                serde_json::json!(theme)
            ),
            crate::page::BOOT,
        )
        .await;
}

/// Whether the browser of `page` keeps a boot hint.
async fn hinted(page: &Page) -> bool {
    page.browser
        .script(
            "return localStorage.getItem('ambre.boot_hint') !== null;",
            serde_json::json!([]),
        )
        .await
        == serde_json::Value::Bool(true)
}

/// A person changes the theme with no socket to the relay: before the
/// settings open, then once they did (`SETTINGS-063`, `SETTINGS-060`,
/// `SETTINGS-016`). The page shows each change at once. The other device
/// keeps its theme until the socket is back. Then the person signs out:
/// the browser keeps no boot hint (`SETTINGS-039`), and the relay keeps the
/// settings, which the next sign-in shows (`SETTINGS-015`).
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_theme_changed_offline_leaves_later_and_outlives_a_sign_out() {
    let name = format!("belt-{}", uuid::Uuid::new_v4());
    let phone = Page::home(Arc::new(Relay::start().await)).await;
    phone.sign_in(&name).await;
    let first = theme(&phone).await;
    let other = if first == "dark" { "light" } else { "dark" };

    let laptop = Page::home(phone.relay()).await;
    laptop.link.cut();
    laptop.sign_in(&name).await;
    press_theme(&laptop).await;
    wait_theme(&laptop, other).await;
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    assert_eq!(
        theme(&phone).await,
        first,
        "a change left before the settings opened"
    );
    mend_and_wait(&laptop, &phone, other).await;

    laptop.link.cut();
    press_theme(&laptop).await;
    wait_theme(&laptop, &first).await;
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    assert_eq!(theme(&phone).await, other, "a change crossed a cut link");
    mend_and_wait(&laptop, &phone, &first).await;

    // The account ends on a theme no fresh page starts on.
    press_theme(&laptop).await;
    wait_theme(&phone, other).await;
    assert!(hinted(&laptop).await, "a signed-in device keeps a hint");
    laptop
        .press_on(".ambre-home .ambre-account-menu .ambre-header-menu-button")
        .await;
    laptop.press_on(".ambre-home .ambre-menu-sign-out").await;
    laptop
        .browser
        .wait_for(
            "the sign-in panel",
            "return !!document.querySelector('.ambre-signin-input');",
            crate::page::BOOT,
        )
        .await;
    assert!(!hinted(&laptop).await, "a sign-out leaves the hint");
    laptop.sign_in(&name).await;
    wait_theme(&laptop, other).await;
}
