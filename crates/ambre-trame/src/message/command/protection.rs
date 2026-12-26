//! The writes of a range protection.

use crate::message::*;
use ambre_core::id::{Id, Protection, Sheet, User};

/// One write to the protections of a sheet (`trame-cell-editing`). A
/// protection guards against a mistake: an official client respects it, and
/// the Blind Relay cannot check it.
#[derive(Clone, PartialEq, Eq)]
pub enum ProtectionWrite {
    /// Protect `range` of `sheet_id`. The user the session carries becomes its
    /// author (`TRAME-FEAT-024`).
    Add {
        sheet_id: Id<Sheet>,
        range: CellRect,
        terms: ProtectionTerms,
    },

    /// Replace the range and the terms of the protection `id`. Its author
    /// stays.
    Update {
        sheet_id: Id<Sheet>,
        id: Id<Protection>,
        range: CellRect,
        terms: ProtectionTerms,
    },

    /// Remove the protection `id`. A no-op if the sheet holds none.
    Remove {
        sheet_id: Id<Sheet>,
        id: Id<Protection>,
    },
}

/// Who may write in a protected range, and why it is protected.
#[derive(Clone, PartialEq, Eq)]
pub struct ProtectionTerms {
    /// The users who may write beside the author and an owner of the document.
    /// Each is named by its stable id, which outlives a device key.
    pub allowed: Vec<Id<User>>,
    /// The reason, shown to a user the protection refuses.
    pub description: String,
}

// The description is a text of the user, so it prints its length alone.
impl std::fmt::Debug for ProtectionTerms {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProtectionTerms")
            .field("allowed", &self.allowed)
            .field(
                "description",
                &ambre_core::RedactedChars::of(&self.description),
            )
            .finish()
    }
}

impl std::fmt::Debug for ProtectionWrite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Add {
                sheet_id,
                range,
                terms,
            } => f
                .debug_struct("Add")
                .field("sheet_id", sheet_id)
                .field("range", range)
                .field("terms", terms)
                .finish(),
            Self::Update {
                sheet_id,
                id,
                range,
                terms,
            } => f
                .debug_struct("Update")
                .field("sheet_id", sheet_id)
                .field("id", id)
                .field("range", range)
                .field("terms", terms)
                .finish(),
            Self::Remove { sheet_id, id } => f
                .debug_struct("Remove")
                .field("sheet_id", sheet_id)
                .field("id", id)
                .finish(),
        }
    }
}

/// The protections of a sheet, and whom they may name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetProtections {
    /// The user the session carries, whom no box of the panel names.
    pub me: Option<Id<User>>,
    /// Every protection of the sheet, in the order of their ids.
    pub entries: Vec<ProtectionEntry>,
    /// The members of the document, none until the relay listed them.
    pub members: std::sync::Arc<[DocumentMember]>,
}

/// One protection, as the panel lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProtectionEntry {
    pub id: Id<Protection>,
    pub range: CellRect,
    /// The user who protected the range.
    pub author: Id<User>,
    pub terms: ProtectionTerms,
    pub hold: ProtectionHold,
}

/// A member of the document, whom a protection may let write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentMember {
    pub user_id: Id<User>,
    pub name: ambre_core::Validated<ambre_core::DisplayName>,
    pub role: ambre_core::Role,
}

/// What a protection lets this user do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProtectionHold {
    /// The author of the protection or an owner of the document: this user
    /// writes in the range, and changes or removes the protection.
    Edits,
    /// This user writes in the range alone.
    Writes,
    /// This user reads the range alone.
    Reads,
}
