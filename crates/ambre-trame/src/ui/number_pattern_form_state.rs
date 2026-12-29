// ambre-trame/src/ui/number_pattern_form_state.rs
// ============================================================================
// The form state of the number pattern the user types
// (`features/ambre-spec-trame-number-formats.md` section 3, `CHROME-693`).
//
// Each key asks the Logic thread what the active cell would show. Nothing is
// written before Apply. The view is `chrome::number_pattern_panel`.
// ============================================================================

use ambre_core::{Availability, Redacted};

use crate::message::{
    CellFormat, CellPos, PatternMarks, PatternShown, PatternTry, StylePatch, TrameCommand,
};

/// The patterns that fill the field, in the order of their buttons and in the
/// stored form.
pub const READY: [&str; 5] = [
    "#,##0.00",
    "0.0%",
    "0\" kg\"",
    "#,##0;(#,##0)",
    "\"No. \"0000",
];

/// What the form decides from.
#[derive(Clone, Default, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct State {
    /// The marks of the document, which the field takes and shows
    /// (`TRAME-436`).
    marks: PatternMarks,
    /// The stored pattern of the active cell, empty for another family.
    cell: String,
    /// What the user wrote and did not apply yet.
    typed: Option<String>,
    answer: Option<PatternTry>,
}

/// What happened to the form.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum Msg {
    /// The document took another locale, whose marks these are.
    MarksShown(PatternMarks),
    /// The active cell moved, or took another format.
    CellShown(CellFormat),
    /// The Logic thread tried a pattern.
    Tried(PatternTry),
    /// A key in the field.
    Typed(String),
    /// A ready pattern, in the stored form.
    ReadyPressed(&'static str),
    ApplyPressed,
    /// Back to no format.
    GeneralPressed,
}

impl State {
    /// Take `msg` in, and answer the command it asks for.
    pub fn update(&mut self, msg: Msg) -> Option<TrameCommand> {
        match msg {
            // What the user wrote keeps its text, and reads in the new marks.
            Msg::MarksShown(marks) => {
                self.marks = marks;
                self.ask()
            }
            Msg::CellShown(format) => {
                self.cell = match format {
                    CellFormat::Custom(pattern) => pattern,
                    _ => String::new(),
                };
                // The cell took what the user applied. Any other change keeps
                // what they wrote (`CHROME-695`).
                if self.typed.is_some() && self.stored() == self.cell {
                    self.typed = None;
                }
                self.ask()
            }
            Msg::Tried(answer) => {
                self.answer = Some(answer);
                None
            }
            Msg::Typed(text) => {
                self.typed = Some(text);
                self.ask()
            }
            Msg::ReadyPressed(pattern) => {
                self.typed = Some(self.marks.shown(pattern));
                self.ask()
            }
            Msg::ApplyPressed => {
                if self.apply() == Availability::Disabled {
                    return None;
                }
                let pattern = self.stored();
                // The active cell has it already, so no new format tells the
                // form that the others took it.
                if pattern == self.cell {
                    self.typed = None;
                }
                Some(gives(CellFormat::Custom(pattern)))
            }
            Msg::GeneralPressed => {
                self.typed = None;
                Some(gives(CellFormat::General))
            }
        }
    }

    /// The question the pattern of the field asks, none while it is blank.
    fn ask(&self) -> Option<TrameCommand> {
        let pattern = self.stored();
        (!pattern.trim().is_empty()).then(|| TrameCommand::TryPattern {
            pattern: Redacted::new(pattern),
        })
    }

    /// The text of the field.
    #[must_use]
    pub fn pattern(&self) -> String {
        match &self.typed {
            Some(typed) => typed.clone(),
            None => self.marks.shown(&self.cell),
        }
    }

    /// The pattern of the field in the form a cell stores.
    fn stored(&self) -> String {
        match &self.typed {
            Some(typed) => self.marks.stored(typed),
            None => self.cell.clone(),
        }
    }

    /// What the active cell would show under the pattern of the field. `None`
    /// while the field is blank or the answer is on its way.
    #[must_use]
    pub fn result(&self) -> Option<(CellPos, &PatternShown)> {
        let asked = self.stored();
        self.answer
            .as_ref()
            .filter(|answer| answer.pattern.as_str() == asked)
            .map(|answer| (answer.at, &answer.shown))
    }

    /// Whether Apply writes the pattern of the field.
    #[must_use]
    pub fn apply(&self) -> Availability {
        if self.pattern().trim().is_empty()
            || matches!(self.result(), Some((_, PatternShown::Refused(_))))
        {
            Availability::Disabled
        } else {
            Availability::Enabled
        }
    }
}

/// The command that gives `format` to the selected cells.
fn gives(format: CellFormat) -> TrameCommand {
    TrameCommand::SetCellStyle {
        patch: StylePatch {
            format: Some(format),
            ..Default::default()
        },
    }
}

#[cfg(test)]
#[path = "number_pattern_form_state_tests.rs"]
mod tests;
