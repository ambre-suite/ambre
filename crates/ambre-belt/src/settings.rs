//! The settings of a user, followed across two devices of one account
//! (`ambre-spec-user-settings.md`).
//!
//! Each device is a browser with a profile of its own, so it shares no local
//! storage with the other. The development sign-in derives the identity from
//! the name, so both browsers sign in to one account. A setting moves from one
//! to the other through the relay alone.

use serde_json::{Value, json};

use crate::page::{Page, STEP};

/// The theme the page draws, as its stylesheet reads it.
async fn theme(page: &Page) -> String {
    let theme = page
        .browser
        .script(
            "return document.documentElement.getAttribute('data-theme') || '';",
            json!([]),
        )
        .await;
    theme.as_str().unwrap_or_default().to_owned()
}

/// Waits until the page draws `theme`.
async fn wait_theme(page: &Page, theme: &str) {
    page.browser
        .wait_for(
            &format!("the {theme} theme"),
            &format!(
                "return document.documentElement.getAttribute('data-theme') === {};",
                Value::String(theme.to_owned())
            ),
            STEP,
        )
        .await;
}

/// Switches the theme from the account menu, as a person does.
async fn switch_theme(page: &Page) {
    page.browser
        .wait_for(
            "the theme item of the account menu",
            "const b = document.querySelector('.ambre-account-menu .ambre-header-menu-button'); \
             if (!b) return false; \
             if (b.getAttribute('aria-expanded') !== 'true') b.click(); \
             const item = document.querySelector('.ambre-menu-theme'); \
             if (!item) return false; \
             item.click(); \
             return true;",
            STEP,
        )
        .await;
}

/// Clicks the control of the context panel named `label`, once it shows.
async fn press(page: &Page, label: &str) {
    page.browser
        .wait_for(
            label,
            &format!(
                "const b = document.querySelector('.ambre-ctx-panel [aria-label=' + JSON.stringify({}) + ']'); \
                 if (!b) return false; b.click(); return true;",
                Value::String(label.to_owned())
            ),
            STEP,
        )
        .await;
}

/// Waits until the context panel shows `attribute` at `value`: its side or
/// its fold.
async fn wait_panel(page: &Page, attribute: &str, value: &str) {
    page.browser
        .wait_for(
            &format!("the panel {attribute} {value}"),
            &format!(
                "const p = document.querySelector('.ambre-ctx-panel'); \
                 return !!p && p.getAttribute({}) === {};",
                Value::String(attribute.to_owned()),
                Value::String(value.to_owned())
            ),
            STEP,
        )
        .await;
}

/// The tags of the language picker, in the order of its options.
const LANGUAGES: [&str; 2] = ["en", "fr"];

/// Picks the interface language `tag` in the avatar menu, as a person does,
/// then closes the menu.
async fn pick_language(page: &Page, tag: &str) {
    let option = LANGUAGES
        .iter()
        .position(|shown| *shown == tag)
        .expect("a language the picker offers");
    page.browser
        .wait_for(
            &format!("the {tag} option of the language picker"),
            &format!(
                "const d = document.querySelector('dialog.ambre-settings'); \
                 if (!d) return false; \
                 if (!d.open) {{ \
                   const b = document.querySelector('.ambre-account-menu .ambre-header-menu-button'); \
                   if (!b) return false; \
                   if (b.getAttribute('aria-expanded') !== 'true') b.click(); \
                   const s = document.querySelector('.ambre-menu-settings'); \
                   if (s) s.click(); \
                   return false; \
                 }} \
                 const t = d.querySelector('.ambre-settings-language .ambre-select-trigger'); \
                 if (!t) return false; \
                 if (t.getAttribute('aria-expanded') !== 'true') t.click(); \
                 const o = d.querySelectorAll('.ambre-settings-language .ambre-select-option')[{option}]; \
                 if (!o) return false; \
                 o.click(); \
                 const c = d.querySelector('.ambre-dialog-actions button'); \
                 if (c) c.click(); \
                 return true;"
            ),
            STEP,
        )
        .await;
}

/// Waits until the boot hint `page` keeps names the interface language
/// `tag`. The next boot of the device reads the language from the hint
/// (`SETTINGS-029`, `SETTINGS-037`).
async fn wait_language(page: &Page, tag: &str) {
    page.browser
        .wait_for(
            &format!("the interface language {tag} in the boot hint"),
            &format!(
                "const h = localStorage.getItem('ambre.boot_hint') || ''; \
                 return h.split(';')[2] === {};",
                Value::String(tag.to_owned())
            ),
            STEP,
        )
        .await;
}

/// Collapses the panel of the application the page shows.
async fn collapse(page: &Page) {
    press(page, "Collapse the panel").await;
}

#[cfg(test)]
mod tests {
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
}
