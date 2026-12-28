//! A number pattern tried on the active cell. It reads the document and
//! writes nothing (`TRAME-426`).

use ambre_core::Redacted;

use super::TrameState;
use super::number_format::{check_pattern, format_custom};
use crate::TrameOutcome;
use crate::message::{PatternShown, PatternTry, TrameEvent};

impl TrameState {
    /// What the active cell would show under `pattern`, in the forms of this
    /// reader.
    pub(super) fn try_pattern(&self, pattern: Redacted<String>) -> TrameOutcome {
        let at = self.merge_master(self.active);
        let text = self.cell_text(at);
        let shown = match check_pattern(pattern.as_str()) {
            Err(why) => PatternShown::Refused(why),
            Ok(()) if text.is_empty() => PatternShown::Nothing,
            Ok(()) => match crate::logic::formula::types::finite_number(&text) {
                Some(value) => PatternShown::Number(Redacted::new(format_custom(
                    value,
                    pattern.as_str(),
                    &self.shown_forms(),
                ))),
                None => PatternShown::Word(Redacted::new(text)),
            },
        };
        TrameOutcome::display_only(vec![TrameEvent::PatternTried(PatternTry {
            pattern,
            at,
            shown,
        })])
    }
}

/// The unit tests of the tried pattern.
#[cfg(test)]
#[path = "try_pattern_tests.rs"]
mod tests;
