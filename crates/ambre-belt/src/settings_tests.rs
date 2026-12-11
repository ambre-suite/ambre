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
