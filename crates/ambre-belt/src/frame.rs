//! The frame loop, read back from the page: behind a modal, and idle.
//!
//! A paused loop still takes its animation frames: each one runs the relay
//! and stops there (`CANVAS-058`). So a count of `requestAnimationFrame`
//! callbacks cannot tell a paused loop from a running one. The present can:
//! a paused frame draws nothing. A running frame presents when it rebuilds a
//! layer (`CANVAS-010`), and a spreadsheet rebuilds its overlay at each tick
//! of its read-out, twice a second. The canvas renders through WebGL2 on the
//! page's own thread, so a page script counts the draw calls of every
//! context. The product carries no hook for it.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use crate::page::{Page, STEP};
use crate::relay::Relay;

/// Counts in `window.beltDraws` every draw and blit any WebGL context makes.
/// It wraps the methods of each context type. A call finds its method on the
/// type at each call, so the script may also run after boot. A second run in
/// one page wraps nothing again.
///
/// It also watches the animation frame callbacks after a key. The loop is the
/// callback that draws, and it hands the same function to each frame. Once
/// the first draw call after the key lands, `window.beltLate` counts the runs
/// of that loop after the key that drew nothing. A frame's timestamp cannot
/// tell two frames apart: Firefox runs one timestamp across a key.
const COUNT_DRAWS: &str = "if (window.beltDraws === undefined) { \
    window.beltDraws = 0; window.beltRan = null; window.beltLate = -1; \
    const raf = window.requestAnimationFrame; \
    window.requestAnimationFrame = function (cb) { \
      return raf.call(window, function (t) { \
        const drawn = window.beltDraws; \
        const r = cb(t); \
        if (window.beltRan && window.beltLate < 0) { \
          if (window.beltDraws > drawn) window.beltLate = window.beltRan.filter(f => f === cb).length; \
          else window.beltRan.push(cb); \
        } \
        return r; \
      }); \
    }; \
    window.addEventListener('keydown', function () { \
      window.beltRan = []; window.beltLate = -1; \
    }, true); \
    for (const C of [self.WebGL2RenderingContext, self.WebGLRenderingContext]) { \
      if (!C) continue; \
      for (const m of ['drawArrays', 'drawElements', 'drawArraysInstanced', \
                       'drawElementsInstanced', 'drawRangeElements', 'blitFramebuffer']) { \
        const f = C.prototype[m]; \
        if (!f) continue; \
        C.prototype[m] = function (...a) { window.beltDraws++; return f.apply(this, a); }; \
      } \
    } \
  }";

/// How long a window of frames is watched. A running loop presents some
/// sixty times in it, a software device included.
const WATCH: Duration = Duration::from_millis(1000);

/// Opens a new document of `kind` in a page that counts its draw calls from
/// the first script of every document it loads.
async fn counted_document(kind: &str) -> Page {
    let page = Page::home(Arc::new(Relay::start().await)).await;
    page.browser
        .cdp(
            "Page.addScriptToEvaluateOnNewDocument",
            json!({ "source": COUNT_DRAWS }),
        )
        .await;
    page.sign_in(&format!("belt-{}", uuid::Uuid::new_v4()))
        .await;
    page.open_new(kind).await;
    page
}

/// Installs the draw counter in the page as it stands, on any browser. The
/// counting starts with the next call.
pub(crate) async fn count_draws(page: &Page) {
    page.browser
        .script(&format!("{COUNT_DRAWS} return true;"), json!([]))
        .await;
}

/// The draw calls the page has made since the counter was installed.
pub(crate) async fn draws(page: &Page) -> i64 {
    page.browser
        .script("return window.beltDraws;", json!([]))
        .await
        .as_i64()
        .expect("the draw counter is installed")
}

/// The draw calls the page made over one [`WATCH`].
pub(crate) async fn draws_over_a_watch(page: &Page) -> i64 {
    let before = draws(page).await;
    tokio::time::sleep(WATCH).await;
    draws(page).await - before
}

/// The runs of the loop that drew nothing after the last key, before the one
/// that drew. `0` is a draw on the next frame. Waits for that draw call.
pub(crate) async fn late_frames_after_key(page: &Page) -> i64 {
    page.browser
        .wait_for(
            "a draw call after the key",
            "return window.beltLate >= 0;",
            STEP,
        )
        .await;
    page.browser
        .script("return window.beltLate;", json!([]))
        .await
        .as_i64()
        .expect("the draw counter is installed")
}

/// Whether the command palette's modal is open.
async fn palette_open(page: &Page) -> Value {
    page.browser
        .script(
            "const d = document.querySelector('.ambre-palette-modal'); return !!d && d.open;",
            json!([]),
        )
        .await
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "frame_tests.rs"]
mod tests;
