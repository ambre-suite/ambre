//! The subscriber of the Main instance: each event the filter keeps becomes
//! one console line, and in a debug build a timing mark.
//!
//! It replaces the `tracing-subscriber` registry and the `tracing-wasm` layer.
//! The Main instance carried about 20 KB of wasm for one filter and one
//! console call (`ambre-spec-budgets.md` section 5). The line keeps the shape
//! the layer printed: the level, the file and line, the message and its fields.
//! A span is refused by a console line of its own, as `ARCH-092` states: the
//! subscriber keeps no span tree.
//!
//! Each method builds what it prints as a value, and `print` hands that value
//! to the browser. A host test reads the same values from `print` instead, so
//! the native tests drive this subscriber and no copy of it.

use std::fmt::{self, Write as _};
use std::sync::atomic::{AtomicU64, Ordering};

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::subscriber::Interest;
use tracing::{Event, Level, Metadata, Subscriber};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::wasm_bindgen;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = log)]
    fn console_log(line: &str, level_style: &str, origin_style: &str, text_style: &str);
    #[wasm_bindgen(js_namespace = performance, js_name = mark)]
    fn performance_mark(name: &str);
    #[wasm_bindgen(catch, js_namespace = performance, js_name = measure)]
    fn performance_measure(name: &str, start: &str) -> Result<(), wasm_bindgen::JsValue>;
}

/// The build the subscriber runs in, which sets what it prints. A release
/// prints our events up to INFO, with no timing mark. A development build
/// prints them up to DEBUG, each with a timing mark.
pub use ambre_chrome::Build;

/// The subscriber: our crates at the level of the build, every dependency at
/// WARN.
pub struct ConsoleTrace {
    build: Build,
    marks: AtomicU64,
}

/// The target prefix of every crate of the workspace.
const OUR_TARGETS: &str = "ambre";

/// The style of the second segment of a line: the file and line.
#[cfg(target_arch = "wasm32")]
const ORIGIN_STYLE: &str = "color: gray; font-style: italic";

/// The style of the third segment of a line: the message and its fields.
#[cfg(target_arch = "wasm32")]
const TEXT_STYLE: &str = "color: inherit";

/// One console line: the text with its three `%c` directives, and the style of
/// the first segment. The two other segments always take `ORIGIN_STYLE` and
/// `TEXT_STYLE`.
#[derive(Clone, PartialEq, Eq, Debug)]
struct ConsoleLine {
    text: String,
    level_style: &'static str,
}

/// One timing mark: the name of the mark, then the label of the measure that
/// starts at it.
#[derive(Clone, PartialEq, Eq, Debug)]
struct TimingMark {
    mark: String,
    measure: String,
}

impl ConsoleTrace {
    /// The subscriber of `build`.
    pub const fn new(build: Build) -> Self {
        Self {
            build,
            marks: AtomicU64::new(0),
        }
    }

    /// The most verbose level our own events print at.
    const fn ours(&self) -> Level {
        match self.build {
            Build::Release => Level::INFO,
            #[cfg(debug_assertions)]
            Build::Debug => Level::DEBUG,
        }
    }

    /// The most verbose level `meta` may print at. A target matches by its
    /// prefix, as a `Targets` directive does.
    fn ceiling(&self, meta: &Metadata<'_>) -> Level {
        if meta.target().starts_with(OUR_TARGETS) {
            self.ours()
        } else {
            Level::WARN
        }
    }

    /// The timing mark of the next event, or `None` when timings are off. The
    /// mark names count up from `c0`, in hexadecimal, so no two collide.
    fn timing(&self, meta: &Metadata<'_>, text: &Text) -> Option<TimingMark> {
        // Timing marks are a debug aid, so a release build does not stamp them.
        match self.build {
            Build::Release => None,
            #[cfg(debug_assertions)]
            Build::Debug => Some(TimingMark {
                mark: format!("c{:x}", self.marks.fetch_add(1, Ordering::Relaxed)),
                measure: format!(
                    "{} {}{text}",
                    meta.level(),
                    meta.module_path().unwrap_or("...")
                ),
            }),
        }
    }
}

/// The file and line of a callsite, or nothing when tracing has neither.
struct Origin<'a>(&'a Metadata<'a>);

impl fmt::Display for Origin<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.0.file(), self.0.line()) {
            (Some(file), Some(line)) => write!(f, "{file}:{line}"),
            _ => Ok(()),
        }
    }
}

/// The line of an event: the level word, the origin, then the message and the
/// fields, each segment opened by a `%c` directive.
fn event_line(meta: &Metadata<'_>, text: &Text) -> ConsoleLine {
    let level = *meta.level();
    ConsoleLine {
        text: format!("%c{level}%c {}%c{text}", Origin(meta)),
        level_style: level_style(level),
    }
}

/// The line that refuses a span: the word `SPAN` in the colour of a warning,
/// the origin, then the name. It records no field, so a refused span costs
/// no visitor.
fn span_line(meta: &Metadata<'_>) -> ConsoleLine {
    ConsoleLine {
        text: format!("%cSPAN%c {}%c {}: refused", Origin(meta), meta.name()),
        level_style: level_style(Level::WARN),
    }
}

impl Subscriber for ConsoleTrace {
    fn register_callsite(&self, meta: &'static Metadata<'static>) -> Interest {
        if self.enabled(meta) {
            Interest::always()
        } else {
            Interest::never()
        }
    }

    fn enabled(&self, meta: &Metadata<'_>) -> bool {
        meta.level() <= &self.ceiling(meta)
    }

    fn max_level_hint(&self) -> Option<tracing::level_filters::LevelFilter> {
        Some(tracing::level_filters::LevelFilter::from_level(
            self.ours().max(Level::WARN),
        ))
    }

    fn new_span(&self, attrs: &Attributes<'_>) -> Id {
        print_line(&span_line(attrs.metadata()));
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let mut text = Text::default();
        event.record(&mut text);
        let meta = event.metadata();
        print_line(&event_line(meta, &text));
        if let Some(mark) = self.timing(meta, &text) {
            print_mark(&mark);
        }
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

/// Hands a line to the browser console.
#[cfg(target_arch = "wasm32")]
fn print_line(line: &ConsoleLine) {
    console_log(&line.text, line.level_style, ORIGIN_STYLE, TEXT_STYLE);
}

/// Hands a timing mark to the browser profile.
#[cfg(target_arch = "wasm32")]
fn print_mark(mark: &TimingMark) {
    performance_mark(&mark.mark);
    // A measure the browser refuses loses a blip in the profile, and
    // nothing else.
    let _ = performance_measure(&mark.measure, &mark.mark);
}

/// The colour of the level word, as the layer drew it.
const fn level_style(level: Level) -> &'static str {
    match level {
        Level::TRACE => "color: dodgerblue; background: #444",
        Level::DEBUG => "color: lawngreen; background: #444",
        Level::INFO => "color: whitesmoke; background: #444",
        Level::WARN => "color: orange; background: #444",
        Level::ERROR => "color: red; background: #444",
    }
}

/// The message of an event, then each field as `name = value;`, one per line.
#[derive(Default)]
struct Text {
    message: String,
    fields: String,
}

impl Visit for Text {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        // Writing into a `String` cannot fail.
        if field.name() == "message" {
            let _ = write!(self.message, "{value:?}");
        } else {
            let separator = if self.fields.is_empty() { " " } else { "\n" };
            let _ = write!(self.fields, "{separator}{} = {value:?};", field.name());
        }
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The fields open on their own space, so a line without a message
        // keeps one space before them.
        if !self.message.is_empty() {
            write!(f, " {}", self.message)?;
        }
        f.write_str(&self.fields)
    }
}

/// What a host test reads in place of the browser. It holds every line and
/// every mark of one thread, in the order the subscriber printed them.
#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "console_trace_printed_tests.rs"]
mod printed;

#[cfg(all(test, not(target_arch = "wasm32")))]
fn print_line(line: &ConsoleLine) {
    printed::push(printed::Printed::Line(line.clone()));
}

#[cfg(all(test, not(target_arch = "wasm32")))]
fn print_mark(mark: &TimingMark) {
    printed::push(printed::Printed::Mark(mark.clone()));
}

/// The unit tests of this module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "console_trace_tests.rs"]
mod tests;

/// The browser half: the line and the mark reach the two browser APIs. Each
/// test swaps the API it reads for a recorder, then puts it back.
#[cfg(test)]
#[cfg(target_arch = "wasm32")]
#[path = "console_trace_wasm_tests.rs"]
mod wasm_tests;
