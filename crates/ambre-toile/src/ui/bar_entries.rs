//! What the floating bar shows over a selection of elements, in order, as
//! plain values. The view gives each value one button that stays while the
//! value does (`TOILE-UI-606`), whatever comes or goes beside it.

use ambre_commands::Reach;
use ambre_core::{Commands, Properties, StaticKey};

use super::arrow;
use super::floatbar::FloatBar;
use super::panel::{self, PanelKind};
use super::style::StyleModel;

/// One entry of the floating bar. Its value is its key: no bar holds it twice.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum BarEntry {
    /// The command that follows a paste, with its label (`TOILE-UI-532`).
    Lead(StaticKey<Commands>),
    /// A control the panel shows too.
    Control(Reach),
    /// The word beside a colour that differs over the selection
    /// (`TOILE-UI-164`).
    Mixed(StaticKey<Properties>),
    /// The line that ends a part.
    Rule(BarPart),
}

/// A part of the bar. A line stands between two of them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum BarPart {
    /// The command that follows a paste.
    Lead,
    /// The kind of line of an arrow.
    Lines,
    /// The heads of an arrow.
    Heads,
    /// What styles or marks the selection.
    Style,
    /// What acts on it.
    Actions,
}

/// The part `reach` stands in, in the bar of `kind`.
fn part(kind: PanelKind, reach: Reach) -> BarPart {
    let one_of = |ids: &[StaticKey<Commands>]| ids.iter().any(|&id| Reach::Command(id) == reach);
    if one_of(&arrow::LINES) {
        BarPart::Lines
    } else if one_of(&arrow::HEADS) {
        BarPart::Heads
    } else if kind
        .bar()
        .iter()
        .take(kind.bar_style())
        .any(|&r| r == reach)
    {
        BarPart::Style
    } else {
        BarPart::Actions
    }
}

/// The entries of `bar` over the selection `model` describes, in order. They
/// are the ones the quick sheet of a phone shows ([`PanelKind::bar_of`]).
#[must_use]
pub fn bar_entries(model: Option<&StyleModel>, bar: &FloatBar) -> Vec<BarEntry> {
    let kind = PanelKind::of(model);
    let mut shown: Vec<BarEntry> = bar.lead.map(BarEntry::Lead).into_iter().collect();
    let mut open = bar.lead.map(|_| BarPart::Lead);
    for reach in PanelKind::bar_of(model, bar.locks) {
        let next = part(kind, reach);
        if let Some(ended) = open.replace(next).filter(|&ended| ended != next) {
            shown.push(BarEntry::Rule(ended));
        }
        shown.push(BarEntry::Control(reach));
        let mixed = match reach {
            Reach::Property(panel::FILL) => bar.mixed.fill.is_mixed(),
            Reach::Property(panel::STROKE) => bar.mixed.stroke.is_mixed(),
            _ => false,
        };
        if let Reach::Property(id) = reach
            && mixed
        {
            shown.push(BarEntry::Mixed(id));
        }
    }
    shown
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "bar_entries_tests.rs"]
mod tests;
