//! The deletion of an account that shares documents, driven on the browsers
//! of two people (`ambre-spec-session.md` section 3).

use serde_json::json;

use crate::account::{STRONG, follow};
use crate::page::{Page, STEP};

/// Opens the deletion of the account from the settings of the home.
async fn open_deletion(page: &Page) {
    crate::sessions::open_settings(page).await;
    follow(page, ".ambre-settings-account button").await;
}

/// Types the passphrase and runs the deletion.
async fn run_deletion(page: &Page) {
    page.browser
        .wait_for(
            "the passphrase of the deletion",
            &format!(
                "const f = document.querySelector('.ambre-delete-passphrase'); \
                 if (!f) return false; \
                 f.querySelector('input').value = '{STRONG}'; \
                 f.requestSubmit(); return true;"
            ),
            STEP,
        )
        .await;
}

/// Waits until the sign-in panel says the account is deleted.
async fn wait_deleted(page: &Page) {
    page.browser
        .wait_for(
            "the page of a deleted account",
            "const n = document.querySelector('.ambre-signin-ended'); \
             return !!n && n.textContent.includes('Your account is deleted.');",
            crate::page::BOOT,
        )
        .await;
}

/// How many databases of a user this browser holds (`RESID-037`).
async fn stores(page: &Page) -> u64 {
    page.browser
        .script_async(
            "const done = arguments[arguments.length - 1]; \
             indexedDB.databases().then(dbs => \
               done(dbs.filter(d => d.name.startsWith('ambre-store-')).length));",
            json!([]),
        )
        .await
        .as_u64()
        .expect("a count of databases")
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "deletion_tests.rs"]
mod tests;
