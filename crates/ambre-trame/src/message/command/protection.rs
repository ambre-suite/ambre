//! The writes of a range protection.

use crate::message::*;
use ambre_core::id::{Id, Sheet, User};

/// One write to the protections of a sheet (`trame-cell-editing`, Post-MVP).
#[derive(Clone)]
pub enum ProtectionWrite {
    /// Protect `range` of `sheet_id` so only `allowed_user_ids` (plus the owner)
    /// may edit it. Soft client-side enforcement: an official client respects
    /// it, the Blind Relay cannot. Empty `allowed_user_ids` means owner-only.
    /// Identified by stable [`Id<User>`](Id), not `pub_key` (survives key
    /// rotation).
    Set {
        sheet_id: Id<Sheet>,
        range: CellRect,
        allowed_user_ids: Vec<Id<User>>,
        description: String,
    },

    /// Remove the protection covering `range` on `sheet_id`. A no-op if none
    /// is set there.
    Remove {
        sheet_id: Id<Sheet>,
        range: CellRect,
    },
}

// The description is a text of the user, so it prints its length alone.
impl std::fmt::Debug for ProtectionWrite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Set {
                sheet_id,
                range,
                allowed_user_ids,
                description,
            } => f
                .debug_struct("Set")
                .field("sheet_id", sheet_id)
                .field("range", range)
                .field("allowed_user_ids", allowed_user_ids)
                .field("description", &ambre_core::RedactedChars::of(description))
                .finish(),
            Self::Remove { sheet_id, range } => f
                .debug_struct("Remove")
                .field("sheet_id", sheet_id)
                .field("range", range)
                .finish(),
        }
    }
}
