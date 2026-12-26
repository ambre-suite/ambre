// ambre-trame/src/ui/validation_form_state.rs
// ============================================================================
// The form state of the validation section of the context panel
// (`features/ambre-spec-trame-cell-editing.md` section 3, `CHROME-693`).
//
// The user picks a kind of rule, writes its values and says what an invalid
// entry meets. The Logic thread answers with the rule over the selection. The
// view is `chrome::data_panel`.
// ============================================================================

use ambre_bus::CellRect;
use ambre_commands::TitleWords;

use super::data_forms::form_texts;
use super::data_tools::rule_kind;
use crate::message::{RuleKind, ValidationEntry, ValidationForm, ValidationOnInvalid};

/// What an invalid entry may meet, and the labels, in the order of the list
/// (`TRAME-UI-305`).
pub const ON_INVALID: [(ValidationOnInvalid, TitleWords); 3] = [
    (
        ValidationOnInvalid::Reject,
        ambre_commands::words!("Refuse it"),
    ),
    (
        ValidationOnInvalid::Warn,
        ambre_commands::words!("Show a warning"),
    ),
    (
        ValidationOnInvalid::Info,
        ambre_commands::words!("Show a message"),
    ),
];

/// What the section decides from.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct State {
    /// The selection and the rule the Logic thread last answered.
    listed: (Option<CellRect>, Option<ValidationEntry>),
    /// The form as the last answer or the last save left it.
    settled: ValidationForm,
    form: ValidationForm,
}

/// What happened to the section.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum Msg {
    /// The Logic thread answered the rule over a selection.
    Listed(Option<CellRect>, Option<ValidationEntry>),
    KindPicked(RuleKind),
    FirstTyped(String),
    SecondTyped(String),
    OnInvalidPicked(ValidationOnInvalid),
    MessageTyped(String),
    SavePressed,
}

/// What the view does for the section.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum Ask {
    /// Write this rule over the selection.
    Save(ValidationForm),
}

impl Default for State {
    fn default() -> Self {
        Self {
            listed: (None, None),
            settled: blank(),
            form: blank(),
        }
    }
}

impl State {
    pub fn update(&mut self, msg: Msg) -> Option<Ask> {
        match msg {
            // A new selection starts from its own rule. Over the same one, a
            // form the user changed keeps what they entered (`CHROME-695`).
            Msg::Listed(selection, stored) => {
                let listed = (selection, stored);
                if listed != self.listed {
                    let told = listed.1.as_ref().map_or_else(blank, filled);
                    if listed.0 != self.listed.0 || self.form == self.settled {
                        self.form = told.clone();
                    }
                    self.settled = told;
                    self.listed = listed;
                }
            }
            Msg::KindPicked(kind) => self.form.kind = kind,
            Msg::FirstTyped(text) => self.form.first = text,
            Msg::SecondTyped(text) => self.form.second = text,
            Msg::OnInvalidPicked(on_invalid) => self.form.on_invalid = on_invalid,
            Msg::MessageTyped(text) => self.form.message = text,
            Msg::SavePressed => {
                self.settled = self.form.clone();
                return Some(Ask::Save(self.form.clone()));
            }
        }
        None
    }

    /// The rule as the section shows it.
    #[must_use]
    pub const fn form(&self) -> &ValidationForm {
        &self.form
    }
}

/// The form over a selection with no rule.
fn blank() -> ValidationForm {
    ValidationForm {
        kind: RuleKind::List,
        first: String::new(),
        second: String::new(),
        on_invalid: ValidationOnInvalid::Reject,
        message: String::new(),
    }
}

/// The form of a stored rule.
fn filled(entry: &ValidationEntry) -> ValidationForm {
    let [first, second] = form_texts(&entry.kind);
    ValidationForm {
        kind: rule_kind(&entry.kind).unwrap_or(RuleKind::List),
        first,
        second,
        on_invalid: entry.on_invalid,
        message: entry.message.clone(),
    }
}

#[cfg(test)]
#[path = "validation_form_state_tests.rs"]
mod tests;
