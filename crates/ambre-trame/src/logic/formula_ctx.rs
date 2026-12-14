//! The resolution context the formula engine reads: a sheet name or id to its
//! engine index, and a defined name to its target.

use crate::DefinedName;
use crate::logic::formula::{EngineSheet, FormulaCtx, NameTarget};
use crate::logic::hash::HashMap;
use crate::message::{SheetName, SheetNameKey};
use ambre_core::Validated;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::Pos;

/// Resolution context handed to the formula engine: maps a sheet *display name*
/// to its local engine index and a defined name to its target. Borrows the
/// derived caches on [`TrameState`], so it can be built at a call site without
/// borrowing the whole state. The engine, a sibling field, is mutated in the
/// same call.
pub(super) struct TrameCtx<'a> {
    pub(super) engine_sheet_by_name: &'a HashMap<SheetNameKey, Pos<EngineSheet>>,
    pub(super) engine_sheet_by_id: &'a HashMap<Id<Sheet>, Pos<EngineSheet>>,
    pub(super) named: &'a HashMap<Validated<DefinedName>, NameTarget>,
}

impl FormulaCtx for TrameCtx<'_> {
    /// A qualifier resolves whatever its case, as uniqueness ignores case
    /// (`TRAME-236`).
    fn resolve_sheet(&self, name: &SheetName) -> Option<Pos<EngineSheet>> {
        self.engine_sheet_by_name.get(&name.key()).copied()
    }
    fn resolve_sheet_id(&self, id: &Id<Sheet>) -> Option<Pos<EngineSheet>> {
        self.engine_sheet_by_id.get(id).copied()
    }
    fn resolve_name(&self, name: &Validated<DefinedName>) -> Option<NameTarget> {
        self.named.get(name).cloned()
    }
}
