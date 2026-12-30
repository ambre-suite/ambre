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

/// The tags of the language picker, in the order of its options. The first
/// option is the language of the browser, which stores a tag of none
/// (`SETTINGS-042`, `SETTINGS-078`).
const LANGUAGES: [&str; 3] = ["", "en", "fr"];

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
            // A change of the language reloads the page.
            crate::page::BOOT,
        )
        .await;
}

/// Collapses the panel of the application the page shows.
async fn collapse(page: &Page) {
    press(page, "Collapse the panel").await;
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
