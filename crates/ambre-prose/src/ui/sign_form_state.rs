//! The form state of the picker of a special character
//! (`features/ambre-spec-prose-special-characters.md section 4`,
//! `CHROME-693`).
//!
//! The user picks a group or types a name, and moves over the signs. The
//! view is `chrome::ProseSignPicker`, which draws this state and does what it
//! asks.

use ambre_client_core::{LastSigns, Sign};
use ambre_core::index::{Axis, Len, Pos};

use super::signs::{SignGroup, code_of, name_of, search};

/// The place of a sign in the list the picker shows.
#[derive(PartialEq, Eq)]
pub enum SignPlace {}

impl Axis for SignPlace {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SignPlace");
}

/// The columns of the grid. A phone shows fewer.
#[derive(PartialEq, Eq)]
pub enum SignColumn {}

impl Axis for SignColumn {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SignColumn");
}

/// The columns a space takes, whose name stands in place of a drawing: half
/// a row.
#[must_use]
pub const fn half(columns: Len<SignColumn>) -> Len<SignColumn> {
    Len::new(columns.get() / 2)
}

/// A tab of the picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignTab {
    LastUsed,
    Group(SignGroup),
}

/// Where an arrow key goes in the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignStep {
    Before,
    After,
    /// The row above, in a grid of this many columns.
    Above(Len<SignColumn>),
    Below(Len<SignColumn>),
}

/// What the picker decides from. The query is what the user typed, so it has
/// no `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct State {
    /// The last signs used, as they were when the picker opened: the list
    /// keeps its order while the user picks from it.
    last: LastSigns,
    tab: SignTab,
    query: String,
    at: Pos<SignPlace>,
    /// The sign just inserted, until the user moves to another.
    inserted: Option<Sign>,
}

/// What happened to the picker. It holds what the user typed, so it has no
/// `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub enum Msg {
    Typed(String),
    TabPicked(SignTab),
    Stepped(SignStep),
    /// The pointer came over a sign.
    Pointed(Pos<SignPlace>),
    /// A press on a sign.
    Pressed(Pos<SignPlace>),
    /// Enter, or a press on Insert.
    Confirmed,
    /// Undo, pressed in the field.
    UndoPressed,
    /// Escape, or a press outside.
    Dismissed,
}

/// What the view does for the picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Put the sign at the caret. The picker stays open.
    Insert(Sign),
    /// Undo the last change of the document.
    Undo,
    Close,
}

impl State {
    /// The picker as it opens: on the last signs used, or on the first group
    /// for a user who has none.
    #[must_use]
    pub fn new(last: LastSigns) -> Self {
        let tab = if last.iter().next().is_none() {
            SignTab::Group(SignGroup::Punctuation)
        } else {
            SignTab::LastUsed
        };
        Self {
            last,
            tab,
            query: String::new(),
            at: Pos::ZERO,
            inserted: None,
        }
    }

    pub fn update(&mut self, msg: Msg) -> Option<Ask> {
        match msg {
            Msg::Typed(text) => {
                self.query = text;
                self.go(Pos::ZERO);
                None
            }
            Msg::TabPicked(tab) => {
                self.tab = tab;
                self.go(Pos::ZERO);
                None
            }
            Msg::Stepped(step) => {
                self.go(self.stepped(step));
                None
            }
            Msg::Pointed(at) => {
                if at != self.at {
                    self.go(at);
                }
                None
            }
            Msg::Pressed(at) => {
                self.at = at;
                self.insert()
            }
            Msg::Confirmed => self.insert(),
            // With text in the field, the key undoes the typing there.
            Msg::UndoPressed => self.query.is_empty().then_some(Ask::Undo),
            Msg::Dismissed => Some(Ask::Close),
        }
    }

    fn go(&mut self, at: Pos<SignPlace>) {
        self.at = at;
        self.inserted = None;
    }

    fn insert(&mut self) -> Option<Ask> {
        let sign = self.current()?;
        self.inserted = Some(sign);
        Some(Ask::Insert(sign))
    }

    /// Whether the user searches: the tabs leave, and the grid holds what
    /// the query finds.
    #[must_use]
    pub fn searches(&self) -> bool {
        !self.query.trim().is_empty()
    }

    #[must_use]
    pub const fn tab(&self) -> SignTab {
        self.tab
    }

    /// The signs of the grid, in order.
    #[must_use]
    pub fn shown(&self) -> Vec<Sign> {
        if self.searches() {
            return search(&self.query);
        }
        match self.tab {
            SignTab::LastUsed => self.last.iter().collect(),
            SignTab::Group(group) => group.signs().iter().map(|named| named.sign).collect(),
        }
    }

    #[must_use]
    pub const fn at(&self) -> Pos<SignPlace> {
        self.at
    }

    /// The sign Enter inserts, `None` while the grid is empty.
    #[must_use]
    pub fn current(&self) -> Option<Sign> {
        self.shown().get(self.at.to_usize()).copied()
    }

    /// The line under the grid: the name of the sign, with its code when the
    /// code found it, and whether it was just inserted.
    #[must_use]
    pub fn name(&self) -> Option<String> {
        let sign = self.current()?;
        let name = name_of(sign);
        if self.inserted == Some(sign) {
            return Some(ambre_commands::trf!("{name}, inserted", name = &name));
        }
        let code = code_of(sign);
        if self.searches() && Sign::of_code(&self.query) == Some(sign) && name != code {
            return Some(format!("{name}, {code}"));
        }
        Some(name)
    }

    /// The place an arrow goes to, over the grid as the page draws it. A
    /// space takes half a row. A sign with no room left starts the next row.
    fn stepped(&self, step: SignStep) -> Pos<SignPlace> {
        let shown = self.shown();
        let last = shown.len().saturating_sub(1);
        let at = self.at.to_usize().min(last);
        let (columns, down) = match step {
            SignStep::Before => return Pos::from_usize(at.saturating_sub(1)),
            SignStep::After => return Pos::from_usize((at + 1).min(last)),
            SignStep::Above(columns) => (columns, false),
            SignStep::Below(columns) => (columns, true),
        };
        let cells = cells(&shown, columns);
        let Some(&(row, column)) = cells.get(at) else {
            return Pos::ZERO;
        };
        let aim = if down {
            Some(row + 1)
        } else {
            row.checked_sub(1)
        };
        // The last sign of that row that starts at the column or before it.
        let found = cells
            .iter()
            .rposition(|&(r, c)| Some(r) == aim && c <= column);
        Pos::from_usize(found.unwrap_or(at))
    }
}

/// The row and the column each sign of the grid starts at.
fn cells(signs: &[Sign], columns: Len<SignColumn>) -> Vec<(usize, usize)> {
    let room = columns.to_usize().max(1);
    let (mut row, mut column) = (0, 0);
    signs
        .iter()
        .map(|sign| {
            let width = if is_blank(*sign) {
                half(columns).to_usize().max(1)
            } else {
                1
            };
            if column + width > room {
                (row, column) = (row + 1, 0);
            }
            let cell = (row, column);
            column += width;
            cell
        })
        .collect()
}

/// Whether a sign draws nothing, so its name stands in its place.
#[must_use]
pub fn is_blank(sign: Sign) -> bool {
    sign.get().is_whitespace()
}

/// The unit tests of the form state.
#[cfg(test)]
#[path = "sign_form_state_tests.rs"]
mod tests;
