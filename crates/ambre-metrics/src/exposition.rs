//! The Prometheus text format: the header of a metric, its samples and the
//! escapes of a text.

use std::fmt::Write as _;

use ambre_core::{KeyKind, MetricNames, StaticKey};

use crate::label::Label;

/// The text of a scrape, built metric by metric.
#[derive(Default)]
pub struct Exposition {
    pub(super) text: String,
}

impl Exposition {
    /// An empty exposition.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The whole text, as the scrape route answers it.
    #[must_use]
    pub fn into_text(self) -> String {
        self.text
    }

    /// The two comment lines that open a metric.
    pub(super) fn header(
        &mut self,
        name: StaticKey<MetricNames>,
        help: StaticKey<MetricNames>,
        kind: Kind,
    ) {
        let name = name.as_str();
        let _ = writeln!(self.text, "# HELP {name} {}", escaped(help, Quote::Off));
        let _ = writeln!(self.text, "# TYPE {name} {}", kind.word());
    }

    /// One sample: the metric name, an optional suffix, the labels, the value.
    pub(super) fn sample<L: Label>(
        &mut self,
        name: StaticKey<MetricNames>,
        suffix: Suffix,
        label: L,
        value: &dyn std::fmt::Display,
    ) {
        let _ = write!(self.text, "{}{}", name.as_str(), suffix.text());
        if let Some(key) = L::KEY {
            let _ = write!(
                self.text,
                "{{{}=\"{}\"}}",
                key.as_str(),
                escaped(label.value(), Quote::On)
            );
        }
        let _ = writeln!(self.text, " {value}");
    }
}

/// The kind a `# TYPE` line names.
#[derive(Clone, Copy)]
pub(super) enum Kind {
    Counter,
    Gauge,
    Histogram,
}

impl Kind {
    /// The word of the text format.
    const fn word(self) -> &'static str {
        match self {
            Self::Counter => "counter",
            Self::Gauge => "gauge",
            Self::Histogram => "histogram",
        }
    }
}

/// The suffix a sample of a histogram adds to the metric name.
#[derive(Clone, Copy)]
pub(super) enum Suffix {
    None,
    Sum,
    Count,
}

impl Suffix {
    /// The text of the suffix.
    const fn text(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Sum => "_sum",
            Self::Count => "_count",
        }
    }
}

/// Whether a text sits between double quotes, where a quote is escaped too.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Quote {
    Off,
    On,
}

/// The spelling of `key` with the escapes of the text format: a backslash
/// and a line feed, and a double quote inside a label value.
pub(super) fn escaped<K: KeyKind>(key: StaticKey<K>, quote: Quote) -> String {
    let text = key.as_str();
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '"' if quote == Quote::On => out.push_str("\\\""),
            c => out.push(c),
        }
    }
    out
}
