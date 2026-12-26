// ambre-trame/src/ui/name_form_state.rs
// ============================================================================
// The form state of the names section of the context panel
// (`features/ambre-spec-trame-named-ranges.md` section 4, `CHROME-693`).
//
// The section lists the names of the workbook. The user goes to one, changes
// it, or deletes it once told how many formulas use it. The view is
// `chrome::names_panel`.
// ============================================================================

use ambre_core::{Count, Validated};

use super::data_forms::a1;
use super::names::{NameList, typed_name};
use super::typed_range::typed_range;
use crate::message::{DefinedName, Formulas, GoTo, NameEntry, TrameCommand};

/// What the section decides from.
#[derive(Clone, Default, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct State {
    listed: NameList,
    open: Open,
}

/// What the section has open under its lines.
#[derive(Clone, Default, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum Open {
    #[default]
    Nothing,
    /// A name being written.
    Draft(Draft),
    /// A name the user asked to delete, and the formulas that use it once
    /// they are counted.
    Leaving(Validated<DefinedName>, Option<Count<Formulas>>),
}

/// The name being written.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Draft {
    /// The name it changes as it was listed, `None` for a new one.
    pub from: Option<NameEntry>,
    pub name: String,
    pub cells: String,
    pub refused: Refused,
}

/// Why the last Save wrote nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It did, or nobody pressed Save yet.
    No,
    /// No formula would read the name.
    Name,
    /// Another range has the name.
    Taken,
    /// The text names no cells.
    Cells,
}

/// What happened to the section.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum Msg {
    /// The Logic thread told the names, or counted the uses of one.
    Listed(NameList),
    /// A new name for the cells this text names.
    AddPressed(String),
    EditPressed(Validated<DefinedName>),
    GoPressed(Validated<DefinedName>),
    DeletePressed(Validated<DefinedName>),
    DeleteConfirmed,
    NameTyped(String),
    CellsTyped(String),
    SavePressed,
    CancelPressed,
}

impl State {
    /// Take `msg` in, and answer the commands it asks for, in order.
    pub fn update(&mut self, msg: Msg) -> Vec<TrameCommand> {
        match msg {
            Msg::Listed(listed) => return self.take(listed),
            Msg::AddPressed(cells) => {
                self.open = Open::Draft(Draft {
                    from: None,
                    name: String::new(),
                    cells,
                    refused: Refused::No,
                });
            }
            Msg::EditPressed(name) => {
                if let Some(entry) = self.entry(&name) {
                    self.open = Open::Draft(Draft {
                        name: entry.name.as_str().to_owned(),
                        cells: entry.reference.clone(),
                        from: Some(entry.clone()),
                        refused: Refused::No,
                    });
                }
            }
            Msg::GoPressed(name) => return vec![TrameCommand::GoTo(GoTo::Name(name))],
            Msg::DeletePressed(name) => {
                self.open = Open::Leaving(name.clone(), None);
                return vec![TrameCommand::CountNameUses { name }];
            }
            Msg::DeleteConfirmed => {
                if let Open::Leaving(name, _) = std::mem::take(&mut self.open) {
                    return vec![TrameCommand::DeleteName { name }];
                }
            }
            Msg::NameTyped(text) => {
                if let Open::Draft(draft) = &mut self.open {
                    draft.name = text;
                    draft.refused = Refused::No;
                }
            }
            Msg::CellsTyped(text) => {
                if let Open::Draft(draft) = &mut self.open {
                    draft.cells = text;
                    draft.refused = Refused::No;
                }
            }
            Msg::SavePressed => return self.save(),
            Msg::CancelPressed => self.open = Open::Nothing,
        }
        Vec::new()
    }

    /// Take a new list. A name nobody uses leaves without a question.
    fn take(&mut self, listed: NameList) -> Vec<TrameCommand> {
        let counted = listed.uses.clone();
        self.listed = listed;
        match &mut self.open {
            Open::Nothing => {}
            // A peer deleted the name being changed, or gave it another
            // spelling. What the user typed stays, and a save makes a new one
            // (`CHROME-695`).
            Open::Draft(draft) => {
                let names = &self.listed.names;
                if draft
                    .from
                    .as_ref()
                    .is_some_and(|from| !names.iter().any(|entry| entry.name == from.name))
                {
                    draft.from = None;
                }
            }
            Open::Leaving(name, uses) => {
                if !self.listed.names.iter().any(|entry| entry.name == *name) {
                    self.open = Open::Nothing;
                } else if let Some((counted, formulas)) = counted
                    && counted == *name
                {
                    *uses = Some(formulas);
                    if formulas == Count::ZERO {
                        return self.update(Msg::DeleteConfirmed);
                    }
                }
            }
        }
        Vec::new()
    }

    /// The commands the draft asks for, which then closes. A draft that reads
    /// as no name or no cells stays open and says why.
    fn save(&mut self) -> Vec<TrameCommand> {
        let Open::Draft(draft) = &mut self.open else {
            return Vec::new();
        };
        let from = draft.from.as_ref();
        let Some(name) = typed_name(&draft.name) else {
            draft.refused = Refused::Name;
            return Vec::new();
        };
        let renamed = from.is_none_or(|from| from.name != name);
        if renamed && self.listed.names.iter().any(|entry| entry.name == name) {
            draft.refused = Refused::Taken;
            return Vec::new();
        }
        let cells = draft.cells.trim();
        let moved = from.is_none_or(|from| from.reference != cells);
        // The Logic thread reads a reference to another sheet.
        let reference = match typed_range(cells) {
            Some(range) => a1(range),
            None if cells.contains('!') || !moved => cells.to_owned(),
            None => {
                draft.refused = Refused::Cells;
                return Vec::new();
            }
        };
        let mut commands = Vec::new();
        if let Some(from) = from.filter(|_| renamed) {
            commands.push(TrameCommand::RenameName {
                from: from.name.clone(),
                to: name.clone(),
            });
        }
        if moved {
            commands.push(TrameCommand::DefineName { name, reference });
        }
        self.open = Open::Nothing;
        commands
    }

    fn entry(&self, name: &Validated<DefinedName>) -> Option<&NameEntry> {
        self.listed.names.iter().find(|entry| entry.name == *name)
    }

    /// What is open under the lines.
    #[must_use]
    pub const fn open(&self) -> &Open {
        &self.open
    }

    /// The name being written, if any.
    #[must_use]
    pub const fn draft(&self) -> Option<&Draft> {
        match &self.open {
            Open::Draft(draft) => Some(draft),
            Open::Nothing | Open::Leaving(..) => None,
        }
    }

    /// The names the section lists, without the one being changed.
    #[must_use]
    pub fn lines(&self) -> Vec<NameEntry> {
        let from = self.draft().and_then(|draft| draft.from.as_ref());
        self.listed
            .names
            .iter()
            .filter(|entry| from.is_none_or(|from| from.name != entry.name))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
#[path = "name_form_state_tests.rs"]
mod tests;
