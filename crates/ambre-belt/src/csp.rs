//! The content policy of the page, read back from the page under it.
//!
//! The post-build hook writes the policy into the page (`SRV-260`). A test
//! below the page reads the text of that policy. Only a browser can say that
//! the built application boots under it, and that an injected script runs
//! nowhere. A policy violation fires `securitypolicyviolation` at the document,
//! so a listener installed before the first script of the page records each
//! one. Chrome installs it through the DevTools Protocol, Firefox through
//! WebDriver BiDi (`Browser::preload`), so both engines run the test.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::page::{Page, STEP};
use crate::relay::Relay;

/// Records in `window.beltViolations` each violation of the page's policy. A
/// record holds the directive, the blocked address, the text sample and the
/// class of the element.
const RECORD_VIOLATIONS: &str = "if (window.beltViolations === undefined) { \
    window.beltViolations = []; \
    document.addEventListener('securitypolicyviolation', function (e) { \
      window.beltViolations.push(e.effectiveDirective + ' ' + e.blockedURI + ' ' \
        + (e.sample || '') + ' ' + ((e.target && e.target.className) || '')); \
    }, true); \
  }";

/// The violations the page recorded since it loaded.
async fn violations(page: &Page) -> Vec<String> {
    let found = page
        .browser
        .script("return window.beltViolations || null;", json!([]))
        .await;
    let Value::Array(found) = found else {
        panic!("the page installed no violation listener: {found}");
    };
    found
        .into_iter()
        .map(|v| v.as_str().unwrap_or_default().to_owned())
        .collect()
}

/// Opens the home screen in a page that records each policy violation from
/// the first script of every document it loads.
async fn watched_home() -> Page {
    let page = Page::home(Arc::new(Relay::start().await)).await;
    page.browser.preload(RECORD_VIOLATIONS).await;
    page.browser.goto(&format!("{}/", page.origin)).await;
    page
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "csp_tests.rs"]
mod tests;
