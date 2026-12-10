//! The marks and the measures the view writes on the page performance timeline.

/// A mark the view drops on the browser's Performance panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PerfMark {
    /// A key or a text input reached the view.
    Input,
}

// Only the browser reads the names: a native build has no panel.
#[cfg(target_arch = "wasm32")]
impl PerfMark {
    /// The name the Performance panel shows.
    fn name(self) -> &'static str {
        match self {
            Self::Input => "ambre:input",
        }
    }
}

/// A measure the view draws on the browser's Performance panel, from the
/// mark it starts at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PerfMeasure {
    /// From an input to the frame that drew its caret.
    InputToCaret,
}

#[cfg(target_arch = "wasm32")]
impl PerfMeasure {
    /// The name the Performance panel shows.
    fn name(self) -> &'static str {
        match self {
            Self::InputToCaret => "ambre:input-to-caret",
        }
    }

    /// The mark the measure starts at.
    fn start(self) -> PerfMark {
        match self {
            Self::InputToCaret => PerfMark::Input,
        }
    }
}

/// Drop `mark` on the browser's Performance panel. A native build has no
/// panel.
pub(super) fn performance_mark(mark: PerfMark) {
    #[cfg(target_arch = "wasm32")]
    if let Some(perf) = web_sys::window().and_then(|w| w.performance()) {
        let _ = perf.mark(mark.name());
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = mark;
}

/// Draw `measure` from its start mark on the browser's Performance panel. A
/// native build has no panel.
pub(super) fn performance_measure(measure: PerfMeasure) {
    #[cfg(target_arch = "wasm32")]
    if let Some(perf) = web_sys::window().and_then(|w| w.performance()) {
        let _ = perf.measure_with_start_mark(measure.name(), measure.start().name());
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = measure;
}
