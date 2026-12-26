// ambre-trame/src/ui/filter_form_state.rs
// ============================================================================
// The form state of the shared filter popover
// (`features/ambre-spec-trame-shared-filter.md` section 4, `CHROME-693`).
//
// The user picks the values to keep, or writes one condition. The Logic thread
// answers with the values of the column, and a peer may move that column while
// the popover is open. The view is `chrome::popovers::filter`.
// ============================================================================

use std::collections::BTreeSet;

use ambre_bus::Col;
use ambre_core::index::Pos;
use ambre_core::{Css, Point, Px};

use crate::message::{FilterKind, FilterOp};

/// Open state of the shared filter popover: which grid column it targets and the
/// viewport (client-space) anchor point under which it is drawn. `None` means
/// closed. The launcher derives the anchor from the active cell's published
/// screen position (the active cell is in the filtered column).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterPopoverState {
    /// Grid column (0-based) the filter targets.
    pub col: Pos<Col>,
    /// The popover's top-left on the page.
    pub at: Point<Px<Css>>,
}

/// Which of the two kinds of filter the popover offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilterMode {
    /// The rows whose value is checked in a list.
    #[default]
    Values,
    /// The rows whose value meets one condition.
    Condition,
}

/// Whose rows the filter hides (`TRAME-UI-320`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audience {
    /// Every member sees the filter: it is a write of the workbook.
    Everyone,
    /// A temporary view, seen by this user alone (`TRAME-FEAT-098`).
    Me,
}

/// What the popover decides from.
///
/// It holds cell text, so it derives no `Debug` outside the tests, and no log
/// can print it.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct State {
    /// Where the popover last opened, `None` while it is closed. The shell holds
    /// the column (`UI-THREAD-059`).
    anchor: Option<Point<Px<Css>>>,
    /// The distinct values of the column, as the Logic thread last sent them.
    listed: Vec<String>,
    /// The listed values the user takes out. A new list starts with none.
    unchecked: BTreeSet<String>,
    mode: FilterMode,
    op: FilterOp,
    operand: String,
}

/// What happened to the popover.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum Msg {
    /// The outside opened, moved or closed the popover.
    Placed(Option<FilterPopoverState>),
    /// The values of the column came, or were taken back for a new request.
    Listed(Vec<String>),
    ModePicked(FilterMode),
    /// The box of one value changed.
    ValueToggled(String),
    OperatorPicked(FilterOp),
    OperandTyped(String),
    ApplyPressed(Audience),
    ClearPressed,
    CancelPressed,
}

/// What the view does for the popover.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum Ask {
    /// Filter the column by this, for them.
    Apply(Audience, FilterKind),
    /// Remove the filter of the column.
    Clear,
    /// Close the popover.
    Close,
}

impl Default for State {
    fn default() -> Self {
        Self {
            anchor: None,
            listed: Vec::new(),
            unchecked: BTreeSet::new(),
            mode: FilterMode::default(),
            op: FilterOp::Eq,
            operand: String::new(),
        }
    }
}

impl State {
    /// The state of a popover mounted at `place`.
    #[must_use]
    pub fn placed(place: Option<FilterPopoverState>) -> Self {
        let mut state = Self::default();
        state.update(Msg::Placed(place));
        state
    }

    pub fn update(&mut self, msg: Msg) -> Vec<Ask> {
        match msg {
            Msg::Placed(place) => {
                // A new anchor is a new request: a peer moves the column alone.
                let anchor = place.map(|place| place.at);
                if anchor.is_some() && anchor != self.anchor {
                    self.unchecked.clear();
                    self.op = FilterOp::Eq;
                    self.operand.clear();
                }
                self.anchor = anchor;
            }
            Msg::Listed(values) => {
                if values != self.listed {
                    self.listed = values;
                    self.unchecked.clear();
                }
            }
            Msg::ModePicked(mode) => self.mode = mode,
            Msg::ValueToggled(value) => {
                if !self.unchecked.remove(&value) && self.listed.contains(&value) {
                    self.unchecked.insert(value);
                }
            }
            Msg::OperatorPicked(op) => self.op = op,
            Msg::OperandTyped(text) => self.operand = text,
            Msg::ApplyPressed(audience) => {
                return vec![Ask::Apply(audience, self.kind()), Ask::Close];
            }
            Msg::ClearPressed => return vec![Ask::Clear, Ask::Close],
            Msg::CancelPressed => return vec![Ask::Close],
        }
        Vec::new()
    }

    #[must_use]
    pub fn listed(&self) -> &[String] {
        &self.listed
    }

    #[must_use]
    pub fn is_checked(&self, value: &str) -> bool {
        !self.unchecked.contains(value)
    }

    #[must_use]
    pub const fn mode(&self) -> FilterMode {
        self.mode
    }

    #[must_use]
    pub const fn op(&self) -> FilterOp {
        self.op
    }

    #[must_use]
    pub fn operand(&self) -> &str {
        &self.operand
    }

    /// The filter the popover shows. The values keep the order of a sorted set,
    /// so two users who check the same ones write the same filter.
    fn kind(&self) -> FilterKind {
        match self.mode {
            FilterMode::Values => {
                let kept: BTreeSet<&String> =
                    self.listed.iter().filter(|v| self.is_checked(v)).collect();
                FilterKind::Values(kept.into_iter().cloned().collect())
            }
            FilterMode::Condition => FilterKind::Condition {
                op: self.op,
                value: self.operand.clone(),
            },
        }
    }
}

#[cfg(test)]
#[path = "filter_form_state_tests.rs"]
mod tests;
