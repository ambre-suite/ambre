//! The account keys on the home screen, driven as a person drives them.
//!
//! No anonymous account setup exists (`SRV-319`): the keys faces follow a
//! provider return. A development relay holds no provider, so the belt's
//! server stands in for its exchange (`crate::serve`). The code of the return
//! names the person, and the relay holds an account under that name that owes
//! its keys. The setup face creates the keys on the Sync worker, which answers
//! with the 24 recovery words, then the session. A later return under the same
//! name shows the unlock face of that account. The recovery form hands typed
//! words back to the worker, which refuses a phrase that spells no seed before
//! it derives any key.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::page::{BOOT, Page, STEP};
use crate::relay::Relay;

/// A passphrase above the strength floor of `ZK-035`.
pub(crate) const STRONG: &str = "violet-harbor-quietly-folds-ninety-kites";

/// How long a setup may take: the worker derives the sealing key with
/// Argon2, in a debug build.
const SETUP: std::time::Duration = std::time::Duration::from_secs(90);

/// Clicks the development link `selector` once the panel shows it.
pub(crate) async fn follow(page: &Page, selector: &str) {
    page.browser
        .wait_for(
            selector,
            &format!(
                "const b = document.querySelector({}); if (!b) return false; \
                 b.click(); return true;",
                Value::String(selector.to_owned())
            ),
            BOOT,
        )
        .await;
}

/// Passes the check of the recovery words (`CHROME-555`). It presses
/// Continue, types the two words the face asks for, read from its own list,
/// then presses Done.
pub(crate) async fn confirm_words(page: &Page) {
    follow(page, ".ambre-words-continue").await;
    page.browser
        .script(
            "const words = [...document.querySelectorAll('.ambre-recovery-words li')] \
               .map(li => li.textContent); \
             for (const id of ['ambre-check-first', 'ambre-check-second']) { \
               const label = document.querySelector(`label[for='${id}']`).textContent; \
               const n = parseInt(label.replace(/[^0-9]/g, ''), 10); \
               document.getElementById(id).value = words[n - 1]; \
             } \
             document.querySelector('.ambre-words-done').click();",
            json!([]),
        )
        .await;
}

/// Signs out from the avatar menu of the home (`CHROME-507`).
pub(crate) async fn sign_out_from_home(page: &Page) {
    follow(
        page,
        ".ambre-home .ambre-account-menu .ambre-header-menu-button",
    )
    .await;
    follow(page, ".ambre-home .ambre-menu-sign-out").await;
}

/// Types `fields`, pairs of a selector and a text, into the form shown, then
/// submits it.
pub(crate) async fn submit(page: &Page, fields: Value) {
    page.browser
        .script(
            "for (const [selector, text] of arguments[0]) { \
               document.querySelector(selector).value = text; \
             } \
             document.querySelector('.ambre-keys-submit').click();",
            json!([fields]),
        )
        .await;
}

/// Submits `words` to the recovery form, with a strong new passphrase.
async fn recover(page: &Page, words: &str) {
    submit(
        page,
        json!([
            [".ambre-keys-words-field", words],
            [".ambre-keys-passphrase", STRONG],
            [".ambre-keys-confirm", STRONG],
        ]),
    )
    .await;
}

/// Records in `window.beltRefusals` each text the refusal line of the form
/// shows, from now on.
async fn record_refusals(page: &Page) {
    page.browser
        .script(
            "window.beltRefusals = []; \
             const line = document.querySelector('.ambre-keys-refusal'); \
             new MutationObserver(() => window.beltRefusals.push(line.textContent)) \
               .observe(line, { childList: true, characterData: true, subtree: true });",
            json!([]),
        )
        .await;
}

/// Waits until the refusal line reads `text`, and returns every text it
/// showed since the recording began.
async fn wait_refusal(page: &Page, text: &str) -> Vec<String> {
    page.browser
        .wait_for(
            text,
            &format!(
                "const line = document.querySelector('.ambre-keys-refusal'); \
                 return !!line && line.textContent === {};",
                Value::String(text.to_owned())
            ),
            STEP,
        )
        .await;
    let shown = page
        .browser
        .script("return window.beltRefusals;", json!([]))
        .await;
    serde_json::from_value(shown).expect("a list of refusal texts")
}

/// A second passphrase above the floor, which a recovery sets.
const RECOVERED: &str = "amber-lantern-gravel-sixty-orchids-hum";

/// A name no other test signs in under: the relays of a run share one
/// database, and the stand-in signs in by name.
pub(crate) fn unique(name: &str) -> String {
    let tag = uuid::Uuid::new_v4().simple().to_string();
    format!("{name}-{}", tag.get(..8).unwrap_or_default())
}

/// The provider comes back to this tab for the person `name`, with the state
/// it was handed (`crate::serve`).
pub(crate) async fn provider_return(page: &Page, name: &str) {
    page.browser
        .script(
            "sessionStorage.setItem('ambre.signin.state', 'belt-state');",
            json!([]),
        )
        .await;
    page.browser
        .goto(&format!(
            "{}/signin/google?code={name}&state=belt-state",
            page.origin
        ))
        .await;
}

/// Signs `name` in through a provider return, sets up the keys the account
/// owes, and returns the 24 recovery words the page shows once.
pub(crate) async fn set_up(page: &Page, name: &str) -> String {
    provider_return(page, name).await;
    set_up_keys(page).await
}

/// Sets up the keys the account of a provider return owes, once the page shows
/// the setup face. Returns the 24 recovery words the page shows once.
pub(crate) async fn set_up_keys(page: &Page) -> String {
    page.browser
        .wait_for(
            "the setup face",
            "return !!document.querySelector('.ambre-keys-confirm');",
            SETUP,
        )
        .await;
    page.browser
        .script(
            "document.querySelector('.ambre-keys-passphrase').value = arguments[0]; \
             document.querySelector('.ambre-keys-confirm').value = arguments[0]; \
             document.querySelector('.ambre-signin-btn').click();",
            json!([STRONG]),
        )
        .await;
    let phrase = page
        .browser
        .wait_for(
            "the recovery words",
            "const items = document.querySelectorAll('.ambre-recovery-words li'); \
             return items.length === 24 \
               ? Array.from(items).map(item => item.textContent).join(' ') : false;",
            SETUP,
        )
        .await;
    phrase.as_str().expect("the words as text").to_owned()
}

/// Waits until the document list shows under the user `name`.
pub(crate) async fn wait_list(page: &Page, name: &str) {
    page.browser
        .wait_for(
            "the document list of the user",
            &format!(
                "const user = document.querySelector('.ambre-home .ambre-avatar'); \
                 return !!document.querySelector('.ambre-home') \
                   && !document.querySelector('.ambre-keys') \
                   && !!user && user.title === {};",
                Value::String(name.to_owned())
            ),
            SETUP,
        )
        .await;
}

/// The words of a refusal of the recovery words, as `AuthFailure` spells them.
/// The mistyped word of the test stands first (`CHROME-569`).
const UNKNOWN_WORD: &str =
    "Recovery failed: word 1 is not one of the recovery words. Check its spelling.";
const BAD_CHECKSUM: &str =
    "Recovery failed: the words do not match each other. Check each word and its order.";
const WRONG_COUNT: &str = "Recovery failed: the recovery phrase holds 24 words.";

/// The unit tests of this module.
#[cfg(test)]
#[path = "account_tests.rs"]
mod tests;
