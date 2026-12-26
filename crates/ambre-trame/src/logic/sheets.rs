// ambre-trame/src/logic/sheets.rs.rs
// Sheet lifecycle: create, rename, reorder, delete and activate
//
// Part of the `TrameState` impl, split out of the original logic.rs by concern.
// Submodule of `logic`, so it reaches the private fields/helpers of the parent
// module through the `use super::*` glob.

use super::*;
use crate::message::SheetVisibility;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::Pos;

impl TrameState {
    // -------------------------------------------------------------------------
    // Sheet lifecycle (create / rename / reorder / delete / activate) --
    // `trame-sheets`
    // -------------------------------------------------------------------------

    /// Every sheet's name as the user reads it, keyed by id, no two alike
    /// whatever their case (`TRAME-078`). A create and a rename never store a
    /// taken name, but two peers can store one concurrently. The sheet with
    /// the smaller id then keeps the stored name, and the other reads it with
    /// the first free ` (n)` suffix. The result depends on the document alone,
    /// so every peer reads the same.
    ///
    /// A stored name the rule of a rename refuses reads as `Sheet<n>`, `n` the
    /// position of its tab. The document keeps what it holds until a rename
    /// (`TRAME-235`). The stored names claim first, then the fallbacks,
    /// then the clashes. A value that is not text reads as the sheet id.
    pub(super) fn sheet_names(&self) -> HashMap<Id<Sheet>, SheetName> {
        let mut stored: Vec<(Id<Sheet>, SheetName)> =
            match self.doc.get_map(Root::Sheets.as_str()).get_value() {
                LoroValue::Map(sheets) => sheets
                    .iter()
                    .map(|(id, name)| {
                        let name = match name {
                            LoroValue::String(s) => s.to_string(),
                            _ => id.clone(),
                        };
                        (Id::<Sheet>::from_text(id.clone()), SheetName::stored(name))
                    })
                    .collect(),
                _ => Vec::new(),
            };
        // A workbook with no stored sheet reads the default one (`TRAME-022`).
        if stored.is_empty() {
            stored.push((default_sheet(), SheetName::default()));
        }
        stored.sort_unstable();
        let (stored, refused): (Vec<_>, Vec<_>) =
            stored.into_iter().partition(|(_, name)| name.obeyed());
        let mut taken: HashSet<SheetNameKey> = HashSet::default();
        let mut names =
            HashMap::with_capacity_and_hasher(stored.len() + refused.len(), Default::default());
        // Stored names claim first, so neither a fallback nor a suffixed name
        // takes one a later sheet stores as is.
        let mut clashing = Vec::new();
        for (id, name) in stored {
            if taken.insert(name.key()) {
                names.insert(id, name);
            } else {
                clashing.push((id, name));
            }
        }
        if !refused.is_empty() {
            let order = self.sheet_order_ids();
            for (id, _) in refused {
                let position = order.iter().position(|o| *o == id).unwrap_or(order.len());
                let fallback = SheetName::numbered(position + 1);
                if taken.insert(fallback.key()) {
                    names.insert(id, fallback);
                } else {
                    clashing.push((id, fallback));
                }
            }
        }
        for (id, name) in clashing {
            let unique = name.free_variant(|key| taken.contains(key));
            taken.insert(unique.key());
            names.insert(id, unique);
        }
        names
    }

    /// `wanted`, or the first ` (n)` variant of it no sheet carries, for a create
    /// whose name is taken, case ignored (`TRAME-078`).
    pub(super) fn free_sheet_name(&self, wanted: &SheetName) -> SheetName {
        let taken: HashSet<SheetNameKey> =
            self.sheet_names().values().map(SheetName::key).collect();
        if taken.contains(&wanted.key()) {
            wanted.free_variant(|key| taken.contains(key))
        } else {
            wanted.clone()
        }
    }

    /// Every live sheet id, unordered. It is each id the `sheets` CRDT map
    /// holds. A map with none reads the default sheet, so the workbook always
    /// has one (`TRAME-022`).
    pub(super) fn all_sheet_ids(&self) -> Vec<Id<Sheet>> {
        let stored = self.stored_sheet_ids();
        if stored.is_empty() {
            return vec![default_sheet()];
        }
        stored
    }

    /// Every sheet id the `sheets` CRDT map holds, unordered.
    fn stored_sheet_ids(&self) -> Vec<Id<Sheet>> {
        match self.doc.get_map(Root::Sheets.as_str()).get_value() {
            LoroValue::Map(sheets) => sheets.keys().cloned().map(Id::<Sheet>::from_text).collect(),
            _ => Vec::new(),
        }
    }

    /// The sheets whose tab the strip leaves out (`TRAME-IO-015`,
    /// `TRAME-344`). Two peers can each hide one of the last two shown
    /// sheets. The first tab of the order then reads shown, so the strip
    /// keeps one tab. Every peer reads the same, and the merge writes
    /// nothing (`TRAME-348`).
    pub(super) fn hidden_sheet_ids(&self) -> HashSet<Id<Sheet>> {
        let mut hidden: HashSet<Id<Sheet>> =
            match self.doc.get_map(Root::HiddenSheets.as_str()).get_value() {
                LoroValue::Map(hidden) => {
                    hidden.keys().cloned().map(Id::<Sheet>::from_text).collect()
                }
                _ => HashSet::default(),
            };
        if hidden.is_empty() {
            return hidden;
        }
        let order = self.sheet_order_ids();
        if order.iter().all(|id| hidden.contains(id))
            && let Some(first) = order.first()
        {
            hidden.remove(first);
        }
        hidden
    }

    /// The sheets the strip shows, in tab order. It is never empty.
    fn shown_sheet_ids(&self) -> Vec<Id<Sheet>> {
        let hidden = self.hidden_sheet_ids();
        self.sheet_order_ids()
            .into_iter()
            .filter(|id| !hidden.contains(id))
            .collect()
    }

    /// Mint a fresh, peer-scoped sheet id, `{peer:016x}_{counter:08x}`
    /// (`trame-sheets`). `None` once the session has minted its last counter:
    /// a repeated id would make two sheets one.
    pub(super) fn mint_sheet_id(&mut self) -> Option<Id<Sheet>> {
        let Some(counter) = self.sheet_counter else {
            tracing::warn!("[Logic] the session has no fresh sheet id; sheet not added");
            return None;
        };
        self.sheet_counter = counter.next();
        Some(Id::<Sheet>::mint_from(
            ambre_core::PeerId::new(self.doc.peer_id()),
            counter,
        ))
    }

    /// Store the default sheet when the map holds no sheet. Two peers that
    /// delete the last two sheets at once leave an empty map, and each reads
    /// the default sheet without a write (`TRAME-077`). The first local write
    /// stores it, so a sheet added next to it does not hide it. Two peers
    /// storing it at once write one key with one value. It returns whether it
    /// wrote, and the caller commits.
    pub(super) fn hold_default_sheet(&mut self) -> bool {
        if !self.stored_sheet_ids().is_empty() {
            return false;
        }
        let _ = self
            .doc
            .get_map(Root::Sheets.as_str())
            .insert(default_sheet().as_str(), SheetName::default().as_str());
        true
    }

    /// Canonical tab-strip order, deterministic on every peer. The implicit
    /// default sheet comes first. Then any sheet not yet present in
    /// `sheet_order`, sorted by id -- which covers a create whose order op has
    /// not merged. Then the explicit `sheet_order` entries that still correspond
    /// to a live sheet.
    pub(super) fn sheet_order_ids(&self) -> Vec<Id<Sheet>> {
        let listed: Vec<Id<Sheet>> = match self
            .doc
            .get_movable_list(Root::SheetOrder.as_str())
            .get_value()
        {
            LoroValue::List(items) => items
                .iter()
                .filter_map(|v| match v {
                    LoroValue::String(s) => Some(Id::<Sheet>::from_text(s.to_string())),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        // Two peers materializing the order at once can both list one id: the
        // first occurrence is its position, every later one is ignored.
        let mut seen = HashSet::default();
        let listed: Vec<Id<Sheet>> = listed
            .into_iter()
            .filter(|id| seen.insert(id.clone()))
            .collect();
        let in_list: HashSet<&Id<Sheet>> = listed.iter().collect();
        let mut unlisted: Vec<Id<Sheet>> = self
            .all_sheet_ids()
            .into_iter()
            .filter(|id| !in_list.contains(id))
            .collect();
        // Default sheet first, the rest by id for a stable, peer-independent order.
        let default = default_sheet();
        unlisted.sort_by(|a, b| {
            let a_def = *a == default;
            let b_def = *b == default;
            b_def.cmp(&a_def).then_with(|| a.cmp(b))
        });
        let existing: HashSet<Id<Sheet>> = self.all_sheet_ids().into_iter().collect();
        drop(in_list);
        unlisted
            .into_iter()
            .chain(listed.into_iter().filter(|id| existing.contains(id)))
            .collect()
    }

    /// Build the [`TrameEvent::SheetList`] the tab strip consumes, in canonical
    /// order with the active sheet flagged.
    pub(super) fn sheet_list_event(&self) -> TrameEvent {
        let mut names = self.sheet_names();
        let hidden_ids = self.hidden_sheet_ids();
        // A hidden sheet keeps its cells and its references, and the strip
        // leaves its tab out (`TRAME-IO-015`). The tab menu names it, so it
        // travels apart (`TRAME-UI-215`).
        let (hidden, sheets): (Vec<SheetTab>, Vec<SheetTab>) = self
            .sheet_order_ids()
            .into_iter()
            .map(|id| {
                // A sheet whose document holds no name shows its id, verbatim.
                let name = names.remove(&id).unwrap_or_else(|| SheetName::of_id(&id));
                SheetTab { id, name }
            })
            .partition(|tab| hidden_ids.contains(&tab.id));
        TrameEvent::SheetList {
            sheets,
            hidden,
            active: self.active_sheet.clone(),
            page: self.stored_page_setup(&self.active_sheet),
            frozen: self.stored_frozen_pane(&self.active_sheet),
        }
    }

    /// Rebuild every active-sheet derived cache (index, merges, formula engine,
    /// formatting) from the current CRDT state. Used when the active sheet
    /// changes (switch or delete fallback) -- no CRDT mutation, no delta.
    /// Returns merge-conflict events from the rebuild.
    pub(super) fn reseed_active_sheet(&mut self) -> Vec<TrameEvent> {
        self.rebuild_index();
        let conflicts = self.rebuild_merges();
        self.reseed_engine();
        self.reseed_styles();
        self.rebuild_filter();
        self.reseed_metrics();
        conflicts
    }

    /// Switch the active sheet and re-derive its caches (`trame-sheets`). A no-op
    /// if the id
    /// is unknown or already active.
    pub(super) fn activate_sheet(&mut self, sheet_id: &Id<Sheet>) -> TrameOutcome {
        if *sheet_id == self.active_sheet || !self.all_sheet_ids().contains(sheet_id) {
            return TrameOutcome::display_only(vec![]);
        }
        self.leave_edit_sheet();
        self.active_sheet = sheet_id.to_owned();
        let mut display = self.reseed_active_sheet();
        display.push(TrameEvent::DataReset);
        display.push(self.sheet_list_event());
        display.push(self.style_state_event());
        TrameOutcome::display_only(display)
    }

    /// Add a sheet with a freshly minted peer-scoped id (`trame-sheets`). The new
    /// sheet is
    /// empty; its containers are created lazily on first write. Does not switch
    /// the active sheet (the UI sends [`TrameCommand::ActivateSheet`] for that).
    pub(super) fn create_sheet(&mut self, name: &SheetName) -> TrameOutcome {
        // Mint before the first write: a spent counter refuses the sheet with
        // the document untouched.
        let Some(id) = self.mint_sheet_id() else {
            return TrameOutcome::display_only(vec![sheet_ids_exhausted()]);
        };
        self.hold_default_sheet();
        let name = self.free_sheet_name(name);
        let _ = self
            .doc
            .get_map(Root::Sheets.as_str())
            .insert(id.as_str(), name.as_str());
        let _ = self
            .doc
            .get_movable_list(Root::SheetOrder.as_str())
            .push(id.as_str());
        self.doc.commit();
        // The new id sorts among the existing ones, so the engine index of
        // every sheet after it moves up. A compiled reference holds the old
        // index, so the engine is fed again under the new one, as a rename does.
        self.reseed_engine();
        let update = self.flush_delta();
        TrameOutcome {
            display: vec![self.sheet_list_event()],
            update,
            ephemeral: None,
        }
    }

    /// Rename a sheet's display label (LWW on the name). The stable id is
    /// untouched. The name -> index map changes, so reseed to recompile any
    /// cross-sheet reference (the display-name binding is the `trame-sheets` MVP
    /// gap).
    /// A no-op if the id is unknown. The name already obeys the rule, as
    /// [`SheetName::new`] is the only way to give one (`TRAME-160`,
    /// `TRAME-234`).
    pub(super) fn rename_sheet(&mut self, sheet_id: &Id<Sheet>, name: &SheetName) -> TrameOutcome {
        if !self.all_sheet_ids().iter().any(|id| id == sheet_id) {
            return TrameOutcome::display_only(vec![]);
        }
        // A taken name leaves two tabs no reader can tell apart, and two names
        // that differ only in case are one name (`TRAME-078`).
        let key = name.key();
        if self
            .sheet_names()
            .iter()
            .any(|(id, taken)| id != sheet_id && taken.key() == key)
        {
            return TrameOutcome::display_only(vec![TrameEvent::Error {
                refusal: crate::message::TrameRefusal::SheetNameTaken(name.clone()),
            }]);
        }
        let _ = self
            .doc
            .get_map(Root::Sheets.as_str())
            .insert(sheet_id.as_str(), name.as_str());
        self.doc.commit();
        self.reseed_engine();
        let update = self.flush_delta();
        TrameOutcome {
            display: vec![self.sheet_list_event(), TrameEvent::DataReset],
            update,
            ephemeral: None,
        }
    }

    /// Move a sheet to `to_index` in the tab strip (`trame-sheets`). Pure
    /// presentation, no
    /// recompute. Materializes the canonical order into `sheet_order` first (the
    /// implicit default and unmerged entries are otherwise absent) so positions
    /// are well-defined, then issues one move op. A no-op if the id is unknown or
    /// already at the target position.
    pub(super) fn move_sheet(
        &mut self,
        sheet_id: &Id<Sheet>,
        to_index: Pos<TabStrip>,
    ) -> TrameOutcome {
        let order = self.sheet_order_ids();
        let Some(from) = order.iter().position(|id| id == sheet_id) else {
            return TrameOutcome::display_only(vec![]);
        };
        let to = to_index.to_usize().min(order.len().saturating_sub(1));
        if from == to {
            return TrameOutcome::display_only(vec![]);
        }
        let list = self.doc.get_movable_list(Root::SheetOrder.as_str());
        // Bring the list to the canonical order if it diverges, so `mov` operates
        // on the positions the tab strip shows. The elements already listed are
        // kept: a concurrent move needs their identity to land (`TRAME-074`).
        let current: Vec<Option<Id<Sheet>>> = match list.get_value() {
            LoroValue::List(items) => items
                .iter()
                .map(|v| match v {
                    LoroValue::String(s) => Some(Id::<Sheet>::from_text(s.to_string())),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        if current.iter().flatten().ne(order.iter()) || current.iter().any(Option::is_none) {
            // Drop, from the end, each entry naming no live sheet or repeating
            // an earlier one, as `sheet_order_ids` ignores them.
            let live: HashSet<Id<Sheet>> = self.all_sheet_ids().into_iter().collect();
            let mut seen = HashSet::default();
            let stale: Vec<usize> = current
                .iter()
                .enumerate()
                .filter(|(_, id)| match id {
                    Some(id) => !live.contains(id) || !seen.insert(id.clone()),
                    None => true,
                })
                .map(|(pos, _)| pos)
                .collect();
            for pos in stale.into_iter().rev() {
                let _ = list.delete(pos, 1);
            }
            // The ids the list lacks lead the canonical order: insert them first.
            let unlisted = order.iter().filter(|id| !seen.contains(*id));
            for (pos, id) in unlisted.enumerate() {
                let _ = list.insert(pos, id.as_str());
            }
        }
        let _ = list.mov(from, to);
        self.doc.commit();
        let update = self.flush_delta();
        TrameOutcome {
            display: vec![self.sheet_list_event()],
            update,
            ephemeral: None,
        }
    }

    /// Delete a sheet and its per-sheet containers (`trame-sheets`). Rejected
    /// locally if it
    /// is the last remaining sheet. If the active sheet is deleted, the active
    /// sheet falls back to the previous tab (else the first remaining). The sheet
    /// set changed, so a full reseed remaps engine indices and lets cross-sheet
    /// formulas targeting the gone id surface `#REF!`.
    pub(super) fn delete_sheet(&mut self, sheet_id: &Id<Sheet>) -> TrameOutcome {
        let ids = self.all_sheet_ids();
        if !ids.iter().any(|id| id == sheet_id) {
            return TrameOutcome::display_only(vec![]);
        }
        if ids.len() <= 1 {
            return TrameOutcome::display_only(vec![TrameEvent::Error {
                refusal: crate::message::TrameRefusal::LastSheet,
            }]);
        }
        // Pick the fallback active sheet from the pre-delete order.
        let order = self.sheet_order_ids();
        let list = self.doc.get_movable_list(Root::SheetOrder.as_str());
        if let LoroValue::List(items) = list.get_value()
            && let Some(pos) = items
                .iter()
                .position(|v| matches!(v, LoroValue::String(s) if s.as_str() == sheet_id.as_str()))
        {
            let _ = list.delete(pos, 1);
        }
        let _ = self
            .doc
            .get_map(Root::Sheets.as_str())
            .delete(sheet_id.as_str());
        // A peer may have hidden the sheet as it went (`TRAME-076`).
        let _ = self
            .doc
            .get_map(Root::HiddenSheets.as_str())
            .delete(sheet_id.as_str());
        self.drop_sheet_containers(sheet_id);
        self.doc.commit();

        if self.active_sheet == *sheet_id {
            self.active_sheet = self.fallback_sheet(&order);
        }

        let mut display = self.reseed_active_sheet();
        display.push(self.sheet_list_event());
        display.push(TrameEvent::DataReset);
        let update = self.flush_delta();
        TrameOutcome {
            display,
            update,
            ephemeral: None,
        }
    }

    /// The sheet a reader lands on when the active sheet is deleted or hidden
    /// (`TRAME-075`, `TRAME-346`). It is the nearest shown tab before it in
    /// `order`, else the first shown tab. `order` is the tab order before
    /// the change.
    fn fallback_sheet(&self, order: &[Id<Sheet>]) -> Id<Sheet> {
        let live = self.shown_sheet_ids();
        let pos = order
            .iter()
            .position(|id| *id == self.active_sheet)
            .unwrap_or(0);
        order
            .iter()
            .take(pos)
            .rev()
            .find(|id| live.contains(id))
            .cloned()
            .or_else(|| live.first().cloned())
            .unwrap_or_else(default_sheet)
    }

    /// Leave the active sheet when a merge deleted it or hid it (`TRAME-075`,
    /// `TRAME-346`). `order` is the tab order before the merge. The caller
    /// reseeds after.
    pub(super) fn leave_an_unshown_sheet(&mut self, order: &[Id<Sheet>]) {
        if !self.shown_sheet_ids().contains(&self.active_sheet) {
            self.active_sheet = self.fallback_sheet(order);
        }
    }

    /// Hide or show a sheet's tab (`TRAME-344`, `TRAME-347`). A no-op if the
    /// id is unknown or already in that state. The tab order, the cells and
    /// the formulas stay as they are (`TRAME-349`, `TRAME-350`).
    pub(super) fn set_sheet_visibility(
        &mut self,
        sheet_id: &Id<Sheet>,
        visibility: SheetVisibility,
    ) -> TrameOutcome {
        if !self.all_sheet_ids().contains(sheet_id) {
            return TrameOutcome::display_only(vec![]);
        }
        let shown = self.shown_sheet_ids();
        let is_shown = shown.contains(sheet_id);
        let map = self.doc.get_map(Root::HiddenSheets.as_str());
        match visibility {
            SheetVisibility::Hidden => {
                if !is_shown {
                    return TrameOutcome::display_only(vec![]);
                }
                // A strip with no tab leaves the reader no sheet to open
                // (`TRAME-345`).
                if shown.len() <= 1 {
                    return TrameOutcome::display_only(vec![TrameEvent::Error {
                        refusal: crate::message::TrameRefusal::LastShownSheet,
                    }]);
                }
                let _ = map.insert(sheet_id.as_str(), true);
            }
            SheetVisibility::Shown => {
                if is_shown {
                    return TrameOutcome::display_only(vec![]);
                }
                let _ = map.delete(sheet_id.as_str());
            }
        }
        self.doc.commit();
        let update = self.flush_delta();
        let order = self.sheet_order_ids();
        let before = self.active_sheet.clone();
        match visibility {
            // The reader asked for that sheet by its name (`TRAME-347`).
            SheetVisibility::Shown => self.active_sheet = sheet_id.clone(),
            SheetVisibility::Hidden => self.leave_an_unshown_sheet(&order),
        }
        let mut display = Vec::new();
        if self.active_sheet != before {
            display = self.reseed_active_sheet();
            display.push(TrameEvent::DataReset);
            display.push(self.sheet_list_event());
            display.push(self.style_state_event());
        } else {
            display.push(self.sheet_list_event());
        }
        TrameOutcome {
            display,
            update,
            ephemeral: None,
        }
    }

    /// The implicit default sheet, when it holds nothing a user put there.
    /// Another sheet exists, and the default one keeps its own name. It
    /// holds no cell, style, merge, size or filter. An import into a new
    /// workbook leaves it so, and an export leaves it out (`TRAME-IO-082`).
    pub(super) fn untouched_default_sheet(&self) -> Option<Id<Sheet>> {
        let id = default_sheet();
        let ids = self.all_sheet_ids();
        if ids.len() < 2 || !ids.contains(&id) {
            return None;
        }
        let named = self
            .sheet_names()
            .get(&id)
            .is_none_or(|name| *name == SheetName::default());
        let empty = SHEET_DATA.iter().all(|root| {
            match self
                .doc
                .get_map(SheetContainer::of(*root, &id).as_str())
                .get_value()
            {
                LoroValue::Map(entries) => entries.is_empty(),
                _ => true,
            }
        });
        (named && empty).then_some(id)
    }

    /// Empty every per-sheet container of `sheet_id` the schema builds. They are
    /// the cells, the styles, the merges, the metrics, the filter, its hidden
    /// rows, and the two axes. A deleted sheet leaves none of its data in the
    /// document (`TRAME-076`).
    pub(super) fn drop_sheet_containers(&mut self, sheet_id: &Id<Sheet>) {
        for root in SHEET_DATA {
            let map = self
                .doc
                .get_map(SheetContainer::of(root, sheet_id).as_str());
            if let LoroValue::Map(entries) = map.get_value() {
                let keys: Vec<String> = entries.keys().cloned().collect();
                for key in keys {
                    let _ = map.delete(&key);
                }
            }
        }
        crate::logic::document::Axes::of(&self.doc, sheet_id).clear();
    }
}

/// The per-sheet containers that hold what a user puts in a sheet. The two
/// axes are not among them: they hold the order of rows and columns alone.
const SHEET_DATA: [SheetRoot; 8] = [
    SheetRoot::Cells,
    SheetRoot::CellStyle,
    SheetRoot::Links,
    SheetRoot::Merges,
    SheetRoot::ColWidths,
    SheetRoot::RowHeights,
    SheetRoot::Filters,
    SheetRoot::FilterHidden,
];

/// The notice for a sheet create after the session minted its last sheet id.
/// A reopened document mints under a new PeerID.
pub(super) fn sheet_ids_exhausted() -> TrameEvent {
    TrameEvent::Error {
        refusal: crate::message::TrameRefusal::SheetIdsExhausted,
    }
}

/// Whether a stored cell value is a formula: text that opens on `=`.
pub(super) fn is_formula(value: &LoroValue) -> bool {
    matches!(value, LoroValue::String(text) if text.starts_with('='))
}

/// The unit tests of hiding and showing a sheet.
#[cfg(test)]
#[path = "sheets_tests.rs"]
mod tests;
