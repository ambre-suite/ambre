//! A document whose Logic thread takes nothing, driven in the browser.
//!
//! The DevTools Protocol pauses the Logic worker in its debugger, so the
//! command queue between the views and that thread fills and stays full.

use serde_json::{Value, json};

use crate::page::{Page, Paused};

/// More presses than the queue holds: 1024 slots, then the outbox's 64.
pub const FLOOD: usize = 1200;

/// Pauses the page's Logic worker (`Page::pause_worker`).
pub async fn pause_logic(page: &Page) -> Paused {
    let logic = page.worker("logic").await;
    page.pause_worker(&logic).await
}

/// Presses `Delete` on the active cell `n` times. Each press clears the
/// cell through one lossless command, whatever the cell holds.
pub async fn clear_cell(page: &Page, n: usize) {
    page.focus_canvas().await;
    let mut keys = Vec::new();
    for _ in 0..n {
        keys.push(json!({ "type": "keyDown", "value": "\u{E017}" }));
        keys.push(json!({ "type": "keyUp", "value": "\u{E017}" }));
    }
    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": keys }]))
        .await;
}

/// Whether a toast on the page reads `text`.
async fn toasted(page: &Page, text: &str) -> bool {
    page.browser
        .script(
            "const [text] = arguments; \
             return [...document.querySelectorAll('[role=status]')] \
               .some(e => e.textContent.includes(text));",
            json!([text]),
        )
        .await
        == Value::Bool(true)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "busy_tests.rs"]
mod tests;
