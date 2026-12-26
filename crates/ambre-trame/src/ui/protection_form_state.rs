// ambre-trame/src/ui/protection_form_state.rs
// ============================================================================
// The form state of the protection section of the context panel
// (`features/ambre-spec-trame-cell-editing.md` section 3, `CHROME-693`).
//
// The section lists the protections of the sheet. The author of one, or an
// owner of the document, opens it, names its cells, its reason and who else
// writes. The view is `chrome::protection_panel`.
// ============================================================================

use ambre_bus::CellRect;
use ambre_core::Id;
use ambre_core::id::{Protection, Sheet, User};

use super::data_forms::a1;
use super::typed_range::typed_range;
use crate::message::{
    DocumentMember, ProtectionEntry, ProtectionHold, ProtectionTerms, ProtectionWrite,
    SheetProtections,
};

/// What the section decides from.
#[derive(Clone, Default, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct State {
    sheet: Option<Id<Sheet>>,
    listed: SheetProtections,
    draft: Option<Draft>,
}

/// The protection being written.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub struct Draft {
    /// The protection it changes, `None` for a new one.
    pub id: Option<Id<Protection>>,
    pub cells: String,
    pub reason: String,
    pub allowed: Vec<Id<User>>,
    pub cells_read: CellsRead,
}

/// Whether the text of the cells names a range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellsRead {
    /// It does, or nobody pressed Save on it yet.
    Fine,
    /// Save was pressed on a text that names none.
    Unreadable,
}

/// What happened to the section.
#[derive(Clone, PartialEq)]
#[cfg_attr(test, derive(Debug))]
pub enum Msg {
    /// The Logic thread answered the protections of a sheet.
    Listed(Option<Id<Sheet>>, SheetProtections),
    /// A new protection over this range.
    AddPressed(CellRect),
    EditPressed(Id<Protection>),
    RemovePressed(Id<Protection>),
    CellsTyped(String),
    ReasonTyped(String),
    /// A member may write, or no longer may.
    MemberToggled(Id<User>),
    SavePressed,
    CancelPressed,
}

impl State {
    /// Take `msg` in, and answer the write it asks for.
    pub fn update(&mut self, msg: Msg) -> Option<ProtectionWrite> {
        match msg {
            Msg::Listed(sheet, listed) => {
                if self.sheet != sheet {
                    self.draft = None;
                }
                // A peer removed the protection being changed. What the user
                // typed stays, and a save makes a new one (`CHROME-695`).
                if let Some(draft) = &mut self.draft
                    && !listed
                        .entries
                        .iter()
                        .any(|e| Some(&e.id) == draft.id.as_ref())
                {
                    draft.id = None;
                }
                self.sheet = sheet;
                self.listed = listed;
            }
            Msg::AddPressed(range) => {
                self.draft = Some(Draft {
                    id: None,
                    cells: a1(range),
                    reason: String::new(),
                    allowed: Vec::new(),
                    cells_read: CellsRead::Fine,
                });
            }
            Msg::EditPressed(id) => {
                let entry = self.listed.entries.iter().find(|e| e.id == id)?;
                self.draft = Some(Draft {
                    id: Some(id),
                    cells: a1(entry.range),
                    reason: entry.terms.description.clone(),
                    allowed: entry.terms.allowed.clone(),
                    cells_read: CellsRead::Fine,
                });
            }
            Msg::RemovePressed(id) => {
                if self
                    .draft
                    .as_ref()
                    .is_some_and(|d| d.id.as_ref() == Some(&id))
                {
                    self.draft = None;
                }
                return Some(ProtectionWrite::Remove {
                    sheet_id: self.sheet.clone()?,
                    id,
                });
            }
            Msg::CellsTyped(cells) => {
                let draft = self.draft.as_mut()?;
                draft.cells = cells;
                draft.cells_read = CellsRead::Fine;
            }
            Msg::ReasonTyped(reason) => self.draft.as_mut()?.reason = reason,
            Msg::MemberToggled(user) => {
                let allowed = &mut self.draft.as_mut()?.allowed;
                match allowed.iter().position(|held| *held == user) {
                    Some(at) => drop(allowed.remove(at)),
                    None => allowed.push(user),
                }
            }
            Msg::SavePressed => return self.save(),
            Msg::CancelPressed => self.draft = None,
        }
        None
    }

    /// The write of the draft, which then closes. A text that names no cells
    /// keeps it open and says so.
    fn save(&mut self) -> Option<ProtectionWrite> {
        let sheet_id = self.sheet.clone()?;
        let draft = self.draft.as_mut()?;
        let Some(range) = typed_range(&draft.cells) else {
            draft.cells_read = CellsRead::Unreadable;
            return None;
        };
        let draft = self.draft.take()?;
        let terms = ProtectionTerms {
            allowed: draft.allowed,
            description: draft.reason.trim().to_owned(),
        };
        Some(match draft.id {
            Some(id) => ProtectionWrite::Update {
                sheet_id,
                id,
                range,
                terms,
            },
            None => ProtectionWrite::Add {
                sheet_id,
                range,
                terms,
            },
        })
    }

    /// The protection being written, if any.
    #[must_use]
    pub const fn draft(&self) -> Option<&Draft> {
        self.draft.as_ref()
    }

    /// The lines of the section, in the order of the store, without the one
    /// being changed.
    #[must_use]
    pub fn lines(&self) -> Vec<Line> {
        let open = self.draft.as_ref().and_then(|d| d.id.as_ref());
        self.listed
            .entries
            .iter()
            .filter(|e| Some(&e.id) != open)
            .map(|e| Line {
                id: e.id.clone(),
                cells: a1(e.range),
                reason: e.terms.description.clone(),
                writers: self.writers(e),
                hold: e.hold,
            })
            .collect()
    }

    /// The members a draft may let write: those who may write in the document
    /// and do not write in the range already, as its author or as an owner.
    #[must_use]
    pub fn candidates(&self) -> Vec<DocumentMember> {
        let author = self.draft.as_ref().and_then(|draft| {
            let entry = self
                .listed
                .entries
                .iter()
                .find(|e| Some(&e.id) == draft.id.as_ref());
            entry.map(|e| e.author)
        });
        self.listed
            .members
            .iter()
            .filter(|m| m.role.can_write_document() && m.role != ambre_core::Role::Owner)
            .filter(|m| Some(m.user_id) != author.or(self.listed.me))
            .cloned()
            .collect()
    }

    /// The names of the author and of the users `entry` lets write, without
    /// those the relay lists no member for.
    fn writers(&self, entry: &ProtectionEntry) -> Vec<String> {
        std::iter::once(&entry.author)
            .chain(&entry.terms.allowed)
            .filter_map(|user| {
                let member = self.listed.members.iter().find(|m| m.user_id == *user)?;
                Some(member.name.as_str().to_owned())
            })
            .collect()
    }
}

/// One protection, as the section lists it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Line {
    pub id: Id<Protection>,
    pub cells: String,
    pub reason: String,
    /// The names of who writes in the range, the author first.
    pub writers: Vec<String>,
    /// Whether this user changes and removes it (`TRAME-FEAT-105`).
    pub hold: ProtectionHold,
}

#[cfg(test)]
#[path = "protection_form_state_tests.rs"]
pub(super) mod tests;
