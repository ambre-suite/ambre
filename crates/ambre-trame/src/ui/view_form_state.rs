// ambre-trame/src/ui/view_form_state.rs
// ============================================================================
// The form state of the filter views of the context panel
// (`features/ambre-spec-trame-shared-filter.md` section 4, `CHROME-693`).
//
// The section lists the saved views of the sheet. A press opens or leaves one.
// A user who writes renames or deletes it. A name typed under the list
// saves what the sheet shows. The view is `chrome::views_panel`.
// ============================================================================

use ambre_core::Id;
use ambre_core::id::FilterView;

use super::data_forms::ViewList;
use super::data_tools::ViewOpen;
use crate::message::TrameCommand;

/// What the section decides from.
#[derive(Clone, Default, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct State {
    listed: ViewList,
    /// The name of the view to save, as typed under the list.
    new_name: String,
    renamed: Option<Draft>,
}

/// The view being renamed.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Draft {
    pub id: Id<FilterView>,
    pub name: String,
    pub refused: Refused,
}

/// Why the last Save renamed nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It did, or nobody pressed Save yet.
    No,
    /// The name is blank.
    Blank,
    /// Another user deleted the view meanwhile.
    Gone,
}

/// What happened to the section.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum Msg {
    /// The Logic thread told the views of a sheet.
    Listed(ViewList),
    /// The eye of a view: open it, or leave it when it is the one open.
    ShowPressed(Id<FilterView>),
    DeletePressed(Id<FilterView>),
    RenamePressed(Id<FilterView>),
    NameTyped(String),
    RenameSaved,
    RenameCancelled,
    NewNameTyped(String),
    NewSaved,
}

/// One row of the section.
#[derive(Clone, PartialEq, Eq, Hash)]
#[cfg_attr(test, derive(Debug))]
pub enum Row {
    Line {
        id: Id<FilterView>,
        name: String,
        open: ViewOpen,
    },
    /// The field that renames a view, in its place, or last once it is gone.
    Rename,
}

impl State {
    /// Take `msg` in, and answer the command it asks for.
    pub fn update(&mut self, msg: Msg) -> Option<TrameCommand> {
        match msg {
            Msg::Listed(listed) => {
                if self.listed.sheet_id != listed.sheet_id {
                    *self = Self::default();
                }
                self.listed = listed;
            }
            Msg::ShowPressed(id) => return self.listed.toggle(&id),
            Msg::DeletePressed(view_id) => {
                if self.renamed.as_ref().is_some_and(|d| d.id == view_id) {
                    self.renamed = None;
                }
                return Some(TrameCommand::DeleteFilterView { view_id });
            }
            Msg::RenamePressed(id) => {
                let view = self.listed.views.iter().find(|v| v.id == id)?;
                self.renamed = Some(Draft {
                    name: view.name.clone(),
                    id,
                    refused: Refused::No,
                });
            }
            Msg::NameTyped(name) => {
                let draft = self.renamed.as_mut()?;
                draft.name = name;
                draft.refused = Refused::No;
            }
            Msg::RenameSaved => return self.rename(),
            Msg::RenameCancelled => self.renamed = None,
            Msg::NewNameTyped(name) => self.new_name = name,
            Msg::NewSaved => {
                let command = self.listed.save(&self.new_name)?;
                self.new_name.clear();
                return Some(command);
            }
        }
        None
    }

    /// The command that renames the view, whose field then closes. A name that
    /// did not change sends nothing. A blank one, or a view another user
    /// deleted, keeps the field open and says so (`CHROME-695`).
    fn rename(&mut self) -> Option<TrameCommand> {
        let draft = self.renamed.as_mut()?;
        let name = draft.name.trim().to_owned();
        let held = self.listed.views.iter().find(|v| v.id == draft.id);
        draft.refused = match held {
            None => Refused::Gone,
            Some(_) if name.is_empty() => Refused::Blank,
            Some(_) => Refused::No,
        };
        if draft.refused != Refused::No {
            return None;
        }
        let same = held.is_some_and(|v| v.name == name);
        let view_id = self.renamed.take()?.id;
        (!same).then_some(TrameCommand::RenameFilterView { view_id, name })
    }

    /// The rows of the section, in the order the workbook lists its views.
    #[must_use]
    pub fn rows(&self) -> Vec<Row> {
        let renamed = self.renamed.as_ref().map(|d| &d.id);
        let mut rows: Vec<Row> = self
            .listed
            .views
            .iter()
            .map(|view| match renamed {
                Some(id) if *id == view.id => Row::Rename,
                _ => Row::Line {
                    id: view.id.clone(),
                    name: view.name.clone(),
                    open: if self.listed.active.as_ref() == Some(&view.id) {
                        ViewOpen::Open
                    } else {
                        ViewOpen::Closed
                    },
                },
            })
            .collect();
        if renamed.is_some() && !rows.contains(&Row::Rename) {
            rows.push(Row::Rename);
        }
        rows
    }

    /// The view being renamed, if any.
    #[must_use]
    pub const fn renamed(&self) -> Option<&Draft> {
        self.renamed.as_ref()
    }

    /// The name typed under the list.
    #[must_use]
    pub fn new_name(&self) -> &str {
        &self.new_name
    }
}

#[cfg(test)]
#[path = "view_form_state_tests.rs"]
mod tests;
