//! The thresholds a proof reads its figures against. Each comes from the budget register
//! (`ambre-spec-budgets.md`) or from the roadmap row of the proof, never from this file alone.

/// `Call chunk, one seal or one open in the transform`: under 5 ms at the 99th percentile.
pub const CHUNK_P99_MS: f64 = 5.0;
/// `Call worker load`: under a quarter of one core.
pub const WORKER_SHARE: f64 = 0.25;
/// `Call video paint`: under 4 ms of UI thread per paint, at the 95th percentile.
pub const PAINT_P95_MS: f64 = 4.0;
/// `Call client proofs on Android`: nine videos reach the canvas at 30 fps.
pub const CANVAS_FPS: f64 = 30.0;
/// `Call client proofs on iOS`: the phone decodes the nine videos at 25 fps.
pub const DECODE_FPS: f64 = 25.0;
/// `Call videos forwarded to one receiver`: nine videos.
pub const VIDEOS: usize = 9;
/// The width of the top size of the call video row, 720p.
pub const TOP_WIDTH: u64 = 1280;
/// The width of the lowest size of the call video row, 180p.
pub const LOW_WIDTH: u64 = 320;
