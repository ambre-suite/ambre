//! The attributes of an element and the cell the walk is building.

use quick_xml::events::BytesStart;

use crate::model::{ErrorValue, Value};
use crate::xml::XmlError;

/// One attribute of a start tag: its prefix, its local name and its value.
pub(super) struct Attr {
    prefix: String,
    pub(super) local: String,
    pub(super) value: String,
}

pub(super) fn attributes(e: &BytesStart<'_>) -> Result<Vec<Attr>, XmlError> {
    e.attributes()
        .map(|a| {
            let a = a?;
            let prefix = a
                .key
                .prefix()
                .map(|p| AsRef::<str>::as_ref(&p).to_owned())
                .unwrap_or_default();
            let local = AsRef::<str>::as_ref(&a.key.local_name()).to_owned();
            let value = a
                .normalized_value(quick_xml::XmlVersion::Explicit1_0)?
                .into_owned();
            Ok(Attr {
                prefix,
                local,
                value,
            })
        })
        .collect()
}

pub(super) fn get<'a>(attrs: &'a [Attr], local: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|a| a.local == local && a.prefix != "calcext")
        .map(|a| a.value.as_str())
}

pub(super) fn count_of(attrs: &[Attr], local: &str) -> u64 {
    get(attrs, local)
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(1)
}

/// The cell being read: its attributes, then its text.
#[derive(Default)]
pub(super) struct PendingCell {
    pub(super) col: u64,
    pub(super) repeat: u64,
    pub(super) style: Option<String>,
    value_type: Option<String>,
    error: bool,
    value: Option<String>,
    date: Option<String>,
    time: Option<String>,
    boolean: Option<String>,
    string: Option<String>,
    pub(super) formula: Option<String>,
    pub(super) span: (u64, u64),
    pub(super) matrix: (u64, u64),
    pub(super) text: String,
    pub(super) paragraphs: usize,
    /// Raw white space waiting to collapse into one space.
    pending_space: bool,
    pub(super) rich: bool,
}

impl PendingCell {
    pub(super) fn open(e: &BytesStart<'_>, col: u64) -> Result<Self, XmlError> {
        let attrs = attributes(e)?;
        let pair = |a: &str, b: &str| (count_of(&attrs, a), count_of(&attrs, b));
        Ok(Self {
            col,
            repeat: count_of(&attrs, "number-columns-repeated"),
            style: get(&attrs, "style-name").map(str::to_owned),
            value_type: get(&attrs, "value-type").map(str::to_owned),
            error: attrs
                .iter()
                .any(|a| a.prefix == "calcext" && a.local == "value-type" && a.value == "error"),
            value: get(&attrs, "value").map(str::to_owned),
            date: get(&attrs, "date-value").map(str::to_owned),
            time: get(&attrs, "time-value").map(str::to_owned),
            boolean: get(&attrs, "boolean-value").map(str::to_owned),
            string: get(&attrs, "string-value").map(str::to_owned),
            formula: get(&attrs, "formula").map(str::to_owned),
            span: pair("number-columns-spanned", "number-rows-spanned"),
            matrix: pair(
                "number-matrix-columns-spanned",
                "number-matrix-rows-spanned",
            ),
            ..Self::default()
        })
    }

    /// Note that the cell's text carries formatting runs, which the read
    /// drops and reports.
    pub(super) fn mark_rich(&mut self) {
        self.rich = true;
    }

    pub(super) fn start_paragraph(&mut self) {
        if self.paragraphs > 0 {
            self.text.push('\n');
        }
        self.paragraphs += 1;
        self.pending_space = false;
    }

    /// Append raw text. Each run of white space reads as one space. None
    /// reads at the start or the end of a paragraph (ODF 1.3 part 3, 6.1.2).
    pub(super) fn push_raw(&mut self, raw: &str) {
        for c in raw.chars() {
            if matches!(c, ' ' | '\t' | '\n' | '\r') {
                let at_start = self.text.is_empty() || self.text.ends_with('\n');
                if !at_start {
                    self.pending_space = true;
                }
            } else {
                self.flush_space();
                self.text.push(c);
            }
        }
    }

    /// Append text that keeps its every character: a spaces element, a tab,
    /// a character reference.
    pub(super) fn push_kept(&mut self, kept: &str) {
        self.flush_space();
        self.text.push_str(kept);
    }

    fn flush_space(&mut self) {
        if self.pending_space {
            self.text.push(' ');
            self.pending_space = false;
        }
    }

    /// The value the cell holds.
    pub(super) fn value(&self) -> Value {
        let number = |text: &Option<String>| {
            text.as_deref()
                .and_then(|t| t.trim().parse::<f64>().ok())
                .filter(|n| n.is_finite())
                .map_or(Value::Empty, Value::Number)
        };
        if self.error {
            return ErrorValue::from_code(self.text.trim()).map_or(Value::Empty, Value::Error);
        }
        match self.value_type.as_deref() {
            Some("float" | "percentage" | "currency") => number(&self.value),
            Some("date") => self
                .date
                .as_deref()
                .and_then(|d| crate::read::iso_to_serial(d.trim()))
                .map_or(Value::Empty, |at| Value::Number(at.get())),
            Some("time") => self
                .time
                .as_deref()
                .and_then(duration_value)
                .unwrap_or(Value::Empty),
            Some("boolean") => match self.boolean.as_deref().map(str::trim) {
                Some("true") => Value::Boolean(true),
                Some("false") => Value::Boolean(false),
                _ => Value::Empty,
            },
            Some("string") => Value::Text(self.string.clone().unwrap_or_else(|| self.text.clone())),
            _ => Value::Empty,
        }
    }
}

/// The cell value of an ISO 8601 duration such as `PT12H30M00S`: the days
/// it spans, as a time cell holds them.
pub(super) fn duration_value(text: &str) -> Option<Value> {
    let text = text.trim();
    let (sign, text) = match text.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, text),
    };
    let text = text.strip_prefix('P')?;
    let (days_part, time_part) = text.split_once('T').unwrap_or((text, ""));
    let mut seconds = 0.0;
    if let Some(days) = days_part.strip_suffix('D') {
        seconds += days.parse::<f64>().ok()? * 86_400.0;
    } else if !days_part.is_empty() {
        return None;
    }
    let mut rest = time_part;
    for (unit, scale) in [('H', 3600.0), ('M', 60.0), ('S', 1.0)] {
        if let Some((number, tail)) = rest.split_once(unit) {
            seconds += number.parse::<f64>().ok()? * scale;
            rest = tail;
        }
    }
    rest.is_empty()
        .then_some(sign * seconds / 86_400.0)
        .filter(|d| d.is_finite())
        .map(Value::Number)
}
