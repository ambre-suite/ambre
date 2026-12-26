//! The signed-in devices of an account, driven on two browsers at once
//! (`ambre-spec-session.md` section 3).

use serde_json::{Value, json};

use crate::account::follow;
use crate::page::{Page, STEP};

/// Opens the settings from the avatar menu of the home.
pub(crate) async fn open_settings(page: &Page) {
    follow(
        page,
        ".ambre-home .ambre-account-menu .ambre-header-menu-button",
    )
    .await;
    follow(page, ".ambre-home .ambre-menu-settings").await;
}

/// The devices the open settings list, once there are `count`.
async fn wait_devices(page: &Page, count: usize) -> Vec<String> {
    page.browser
        .wait_for(
            &format!("{count} signed-in devices"),
            &format!(
                "return document.querySelectorAll('.ambre-settings-session').length === {count};"
            ),
            STEP,
        )
        .await;
    let names = page
        .browser
        .script(
            "return [...document.querySelectorAll('.ambre-settings-session b')] \
               .map(b => b.textContent);",
            json!([]),
        )
        .await;
    names
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "sessions_tests.rs"]
mod tests;
