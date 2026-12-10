//! The clock a renderer times its phases with, apart from the browser.

use ambre_core::{Instant, PageLoad};

/// Monotonic millisecond clock, abstracted so rendering code can measure its
/// sub-phase timings without depending on `web_sys::Performance` directly.
///
/// On the UI Thread the implementation wraps `performance.now()`; headless
/// tests pass a deterministic stub (see [`testing::FixedClock`](crate::testing::FixedClock)). This keeps the
/// renderers callable off the browser main thread, which is what makes the
/// mock-surface tests possible.
pub trait Clock {
    /// The page's monotonic clock. Sub-millisecond precision is expected on
    /// screen but never relied upon for correctness.
    fn now(&self) -> Instant<PageLoad>;
}
