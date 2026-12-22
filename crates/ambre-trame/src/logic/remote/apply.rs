//! The remote apply of a delta, carried by what its import changed.

use super::super::line_cells::{self, KeyChange, LineSink};
use super::super::repaint::{Repaint, whole_sheet};
use super::super::sheets::is_formula;
use super::super::*;
use super::batch::{
    BatchLayout, added_cells, gone_cells, left_under, moved_cells, restored_texts, shown_text,
    text_under,
};
use crate::logic::document::{
    CellKey, HiddenEdit, HidingKey, Kept, LayoutChange, LineRead, ListAxis, SlotEdit, axis_list,
    parse_register, slot_edits,
};
use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::formula::engine::Removal;
use crate::logic::formula::text::{CellText, StoredForm};
use crate::logic::hash::{HashMap, HashSet};
use ambre_core::crdt::FoundationRoot;
use ambre_core::id::{Id, Sheet};
use loro::event::{ContainerDiff, Diff, DiffEvent};
use loro::{ContainerID, EventTriggerKind, LoroDoc, Subscription};
use std::sync::{Arc, Mutex, PoisonError};

ambre_core::define_flag! {
    /// Whether the imports since the last take wrote only where the carried
    /// path can follow.
    pub(in crate::logic) enum Reach {
        /// Every change landed in a container the note places.
        Placed,
        /// A change landed where the note cannot follow it. That is the sheet
        /// list, the tab order, a defined name or the schema register. A
        /// container no family names, or a nested one, counts too.
        Whole,
    }
}

/// What the imports since the last take wrote, by container.
#[derive(Debug)]
pub(in crate::logic) struct Imported {
    /// The cell keys each sheet's cell map gained, changed or lost.
    cells: HashMap<Id<Sheet>, HashSet<CellKey>>,
    /// The sheets whose row or column order changed.
    axes: HashSet<Id<Sheet>>,
    /// The diffs each sheet's row list reported, one per import, in order.
    rows: HashMap<Id<Sheet>, Vec<Vec<SlotEdit>>>,
    /// The diffs each sheet's column list reported, one per import, in order.
    cols: HashMap<Id<Sheet>, Vec<Vec<SlotEdit>>>,
    /// Whether a list diff held a value no build writes, or came in another
    /// shape. The layout is then read from the lists.
    lines: LineRead,
    /// The sheets whose merge map changed.
    merges: HashSet<Id<Sheet>>,
    /// The sheets whose style map changed.
    styles: HashSet<Id<Sheet>>,
    /// The cell keys each sheet's style map gained, changed or lost.
    styled: HashMap<Id<Sheet>, HashSet<CellKey>>,
    /// The cell keys each sheet's link map gained, changed or lost
    /// (`trame-cell-links`). No cache holds a link: each such cell repaints.
    linked: HashMap<Id<Sheet>, HashSet<CellKey>>,
    /// The sheets whose width or height map changed.
    sizes: HashSet<Id<Sheet>>,
    /// The sheets whose filter or hidden-row map changed.
    filters: HashSet<Id<Sheet>>,
    /// The sheets whose validations or conditional formats changed, whose
    /// panel lists them again (`TRAME-FEAT-117`).
    rules: HashSet<Id<Sheet>>,
    /// The sheets whose saved filter views changed (`TRAME-FEAT-123`).
    views: HashSet<Id<Sheet>>,
    /// Whether a cell key arrived that no build writes (`TRAME-248`).
    keys: LineRead,
    reach: Reach,
    /// The hiding registers each sheet gained or lost, in order
    /// (`TRAME-303`).
    hidden: HashMap<Id<Sheet>, Vec<HiddenEdit>>,
    /// The sheets whose comment threads changed (`TRAME-UI-223`). No cache
    /// holds a thread: the tail sends the threads of the active sheet again.
    comments: HashSet<Id<Sheet>>,
}

impl Default for Imported {
    fn default() -> Self {
        Self {
            cells: HashMap::default(),
            axes: HashSet::default(),
            rows: HashMap::default(),
            cols: HashMap::default(),
            lines: LineRead::Clean,
            merges: HashSet::default(),
            styles: HashSet::default(),
            styled: HashMap::default(),
            linked: HashMap::default(),
            sizes: HashSet::default(),
            filters: HashSet::default(),
            rules: HashSet::default(),
            views: HashSet::default(),
            keys: LineRead::Clean,
            reach: Reach::Placed,
            hidden: HashMap::default(),
            comments: HashSet::default(),
        }
    }
}

impl Imported {
    /// Whether the validations or the conditional formats of `sheet` moved.
    pub(in crate::logic) fn rules_of(&self, sheet: &Id<Sheet>) -> bool {
        self.rules.contains(sheet)
    }

    /// Whether the saved filter views of `sheet` moved.
    pub(in crate::logic) fn views_of(&self, sheet: &Id<Sheet>) -> bool {
        self.views.contains(sheet)
    }

    /// The cell keys of `sheet` the batch gained, changed or lost.
    pub(in crate::logic) fn cells_of(&self, sheet: &Id<Sheet>) -> Vec<CellKey> {
        self.cells
            .get(sheet)
            .map(|keys| keys.iter().cloned().collect())
            .unwrap_or_default()
    }
}

ambre_core::define_flag! {
    /// Whether the subscription notes a local commit as it notes an import.
    pub(in crate::logic) enum LocalNote {
        /// A local commit keeps the caches on its own path.
        Ignored,
        /// An undo or a redo runs: its commit is noted, so the tail carries
        /// the engine by what it wrote, as after a remote batch.
        Noted,
    }
}

/// What the subscription writes, and whether it notes a local commit.
#[derive(Debug, Default)]
pub(in crate::logic) struct Note {
    imported: Imported,
    local: LocalNote,
}

/// The shared note a document subscription writes into.
pub(in crate::logic) type ImportSink = Arc<Mutex<Note>>;

/// Subscribe to `doc` once for two notes. The import sink notes what every
/// import writes. A local commit is noted only while an undo or a redo runs
/// ([`LocalNote`]), and a checkout never is. The line sink keeps the keys of
/// each purged map by line, from every event alike (`TRAME-081`). One
/// subscription converts each event once, and parses each key of a purged
/// map once for both notes. The subscription lives as long as the handle.
///
/// Loro emits the events of a commit, an import or a checkout before the call
/// returns. A write not yet committed is therefore absent from the line sink.
/// A purge runs at the start of its command, after the commit of every
/// earlier one, so that write is never one it must find.
pub(in crate::logic) fn watch(doc: &LoroDoc) -> (ImportSink, LineSink, Subscription) {
    let sink: ImportSink = Arc::default();
    let lines: LineSink = Arc::default();
    let into = Arc::clone(&sink);
    let into_lines = Arc::clone(&lines);
    let subscription = doc.subscribe_root(Arc::new(move |event: DiffEvent<'_>| {
        // The one place both sinks are held at once, always in this order.
        let mut held = into.lock().unwrap_or_else(PoisonError::into_inner);
        let mut by_line = line_cells::read(&into_lines);
        let noted = match event.triggered_by {
            EventTriggerKind::Import => true,
            EventTriggerKind::Local => held.local == LocalNote::Noted,
            EventTriggerKind::Checkout => false,
        };
        for change in &event.events {
            match line_cells::purged_keys(change) {
                Some((root, sheet, keys)) => {
                    by_line.note(root, &sheet, &keys);
                    if noted {
                        note_purged(root, sheet, &keys, &mut held.imported);
                    }
                }
                None if noted => note(change, &mut held.imported),
                None => {}
            }
        }
    }));
    (sink, lines, subscription)
}

/// Place in the note the keys a change wrote in a purged map, which
/// [`line_cells::purged_keys`] parsed: the cells or the styles of `sheet`.
fn note_purged(root: SheetRoot, sheet: Id<Sheet>, keys: &[KeyChange<'_>], imported: &mut Imported) {
    match root {
        SheetRoot::Cells => {
            let cells = imported.cells.entry(sheet).or_default();
            for change in keys {
                match change.pair {
                    Some(pair) => {
                        cells.insert(CellKey::of_read(change.key, pair));
                    }
                    None => imported.keys = LineRead::Skipped,
                }
            }
        }
        SheetRoot::Links => {
            imported.linked.entry(sheet).or_default().extend(
                keys.iter()
                    .filter_map(|change| Some(CellKey::of_read(change.key, change.pair?))),
            );
        }
        _ => {
            let styled = imported.styled.entry(sheet.clone()).or_default();
            styled.extend(
                keys.iter()
                    .filter_map(|change| Some(CellKey::of_read(change.key, change.pair?))),
            );
            imported.styles.insert(sheet);
        }
    }
}

/// Place one container change in the note.
fn note(change: &ContainerDiff<'_>, imported: &mut Imported) {
    let ContainerID::Root { name, .. } = change.target else {
        // A thread, its replies and their bodies are the only nested
        // containers of the workbook. Any other a peer wrote.
        match comments_sheet(change) {
            Some(sheet) => {
                imported.comments.insert(sheet);
            }
            None => imported.reach = Reach::Whole,
        }
        return;
    };
    let name = name.as_str();
    // The registry entry of a peer is no content (`AUTHOR-009`).
    if name == FoundationRoot::Peers.as_str() {
        return;
    }
    let Some((root, sheet)) = SheetContainer::parse(name) else {
        imported.reach = Reach::Whole;
        return;
    };
    match root {
        SheetRoot::Cells => {
            let Diff::Map(map) = &change.diff else {
                imported.reach = Reach::Whole;
                return;
            };
            let keys = imported.cells.entry(sheet).or_default();
            for key in map.updated.keys() {
                match CellKey::read(key) {
                    Some(key) => {
                        keys.insert(key);
                    }
                    None => imported.keys = LineRead::Skipped,
                }
            }
        }
        SheetRoot::Merges => {
            imported.merges.insert(sheet);
        }
        SheetRoot::CellStyle => {
            if let Diff::Map(map) = &change.diff {
                let keys = imported.styled.entry(sheet.clone()).or_default();
                keys.extend(map.updated.keys().filter_map(|key| CellKey::read(key)));
            }
            imported.styles.insert(sheet);
        }
        SheetRoot::ColWidths | SheetRoot::RowHeights => {
            imported.sizes.insert(sheet);
        }
        SheetRoot::Filters | SheetRoot::FilterHidden => {
            imported.filters.insert(sheet);
        }
        // No cache holds the page setup, which an export reads when it starts
        // (`TRAME-IO-022`).
        SheetRoot::PageSetup => {}
        SheetRoot::Comments => {
            imported.comments.insert(sheet);
        }
        // A link map's change is a map diff, which the purged path notes.
        SheetRoot::Links => {
            if let Diff::Map(map) = &change.diff {
                let keys = imported.linked.entry(sheet).or_default();
                keys.extend(map.updated.keys().filter_map(|key| CellKey::read(key)));
            }
        }
        // Nor the validations: a write reads them when it reaches the gate.
        // The panel lists them again.
        SheetRoot::Validations => {
            imported.rules.insert(sheet);
        }
        // No cache holds a saved view: the tail lists them again.
        SheetRoot::FilterViews => {
            imported.views.insert(sheet);
        }
        // A frozen pane moves where every cell is drawn: the window
        // re-fetches, and its answer carries the new pane (`TRAME-UI-029`).
        // A conditional format moves no cache but what the window draws:
        // the window re-fetches with the new overrides (`TRAME-FEAT-018`).
        SheetRoot::Frozen => {
            imported.sizes.insert(sheet);
        }
        SheetRoot::CondFormats => {
            imported.sizes.insert(sheet.clone());
            imported.rules.insert(sheet);
        }
        // The axis module alone names a line list (`TRAME-275`).
        other => match axis_list(other) {
            Some(ListAxis::Hidden) => note_hidden(change, sheet, imported),
            Some(axis) => note_lines(change, axis, sheet, imported),
            None => imported.reach = Reach::Whole,
        },
    }
}

/// The sheet whose comment map holds the nested container `change` reached,
/// read from the root its path starts at.
fn comments_sheet(change: &ContainerDiff<'_>) -> Option<Id<Sheet>> {
    let (ContainerID::Root { name, .. }, _) = change.path.first()? else {
        return None;
    };
    match SheetContainer::parse(name.as_str())? {
        (SheetRoot::Comments, sheet) => Some(sheet),
        _ => None,
    }
}

/// Note the hiding registers a change of `sheet` wrote or deleted. A key or a
/// value no build writes leaves the layout to a read of the document.
fn note_hidden(change: &ContainerDiff<'_>, sheet: Id<Sheet>, imported: &mut Imported) {
    imported.axes.insert(sheet.clone());
    let Diff::Map(map) = &change.diff else {
        imported.lines = LineRead::Skipped;
        return;
    };
    let edits = imported.hidden.entry(sheet).or_default();
    for (key, value) in &map.updated {
        let Some(key) = HidingKey::parse(key) else {
            imported.lines = LineRead::Skipped;
            continue;
        };
        let elements = match value {
            None => None,
            Some(loro::ValueOrContainer::Value(LoroValue::Binary(bytes))) => {
                match parse_register(bytes) {
                    Some(elements) => Some(elements),
                    None => {
                        imported.lines = LineRead::Skipped;
                        continue;
                    }
                }
            }
            Some(_) => {
                imported.lines = LineRead::Skipped;
                continue;
            }
        };
        edits.push(HiddenEdit { key, elements });
    }
}

/// Note one diff of a line list of `sheet`.
fn note_lines(
    change: &ContainerDiff<'_>,
    axis: ListAxis,
    sheet: Id<Sheet>,
    imported: &mut Imported,
) {
    if axis == ListAxis::Generations {
        return;
    }
    let edits = match &change.diff {
        Diff::List(diff) => slot_edits(diff),
        _ => None,
    };
    match edits {
        Some(edits) => {
            let lists = match axis {
                ListAxis::Rows => &mut imported.rows,
                ListAxis::Cols | ListAxis::Generations | ListAxis::Hidden => &mut imported.cols,
            };
            lists.entry(sheet.clone()).or_default().push(edits);
        }
        None => imported.lines = LineRead::Skipped,
    }
    imported.axes.insert(sheet);
}

/// The path a remote batch takes, for the test that holds the carried engine
/// against a full rebuild (`TRAME-282`).
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::logic) enum RemotePath {
    /// The engine carried by what the batch wrote.
    Carry,
    /// The reference model: a full reseed after every batch.
    Reseed,
}

ambre_core::define_flag! {
    /// When the carried step compiles again the formulas that read positions.
    pub(in crate::logic) enum Readers {
        /// When the batch moved a line of the sheet on screen.
        OnMove,
        /// Always: an undo or a redo. A local write that adds a line leaves
        /// a formula reading a position the line now holds, which a reseed
        /// would bind to the line. The history step binds it too, so the
        /// engine equals a reseed after it (`TRAME-285`).
        Always,
    }
}

/// What the engine does once a remote batch merged, and the caches are
/// rebuilt.
struct RemoteStep {
    /// The engine cells of the lines the batch removed.
    removed: HashSet<CellId>,
    /// The formulas a structural edit of the batch moves, each with its text.
    reread: Vec<(CellId, CellText<StoredForm>)>,
    /// The cells the batch wrote, each with the text it now shows.
    written: Vec<(CellId, CellText<StoredForm>)>,
    /// The layout after the batch of every sheet but the active one.
    others: HashMap<Pos<EngineSheet>, SheetIndex>,
    /// The stored keys whose formula now places on no cell, by sheet.
    orphaned: Vec<(Id<Sheet>, CellKey)>,
    /// The stored keys that no longer hold a formula placing on no cell.
    placed: Vec<(Id<Sheet>, CellKey)>,
}

impl TrameState {
    /// Take what the imports since the last call wrote, the note cleared.
    pub(in crate::logic) fn take_imported(&self) -> Imported {
        std::mem::take(
            &mut self
                .imported
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .imported,
        )
    }

    /// Note, or stop noting, the local commits, for an undo or a redo.
    pub(in crate::logic) fn note_local(&self, local: LocalNote) {
        self.imported
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .local = local;
    }

    /// Whether the batch that wrote `imported` may move a thread of the
    /// active sheet. It wrote a thread, or moved the lines of a commented
    /// sheet.
    pub(in crate::logic) fn moves_threads(&self, imported: &Imported) -> bool {
        let active = &self.active_sheet;
        imported.comments.contains(active)
            || (imported.axes.contains(active) && self.holds_threads(active))
    }

    /// Whether the engine may carry a batch that wrote `imported`, judged on
    /// the state before any cache is rebuilt. The full reseed answers every
    /// other batch:
    ///
    /// * a change the note cannot place ([`Reach::Whole`]);
    /// * an engine a structural edit cannot carry either: a formula refused
    ///   for a cycle, or a cell the last reseed left out (`TRAME-280`);
    /// * a line order or a merge map of a sheet off the screen. Only the
    ///   active sheet keeps its layout before the batch, which the carried
    ///   step reads.
    pub(in crate::logic) fn carries(&self, imported: &Imported) -> bool {
        #[cfg(test)]
        if self.remote_path == RemotePath::Reseed {
            return false;
        }
        imported.reach == Reach::Placed
            && !self.engine_holds_a_skip()
            && imported
                .axes
                .iter()
                .chain(&imported.merges)
                .all(|sheet| *sheet == self.active_sheet)
    }

    /// The tail of a remote batch the engine carries. It rebuilds the caches
    /// the batch reached, runs the engine step, and answers with the events
    /// of a full reseed. The repaint names the cells the batch changed, or the
    /// whole window when the engine reseeded after all (`TRAME-167`). `imported` is what the batch wrote, and
    /// [`carries`](Self::carries) accepted it.
    pub(in crate::logic) fn carry_after_merge(&mut self, imported: &Imported) -> Vec<TrameEvent> {
        self.adopt_imported_cursor();
        let (conflicts, repaint) = self.carry_imported(imported, Readers::OnMove, Removal::Drop);
        self.merge_events(conflicts, repaint)
    }

    /// Rebuild the caches `imported` reached and run the engine step, with
    /// no event built. Returns the merge conflicts and the repaint. A remote
    /// batch and an undo or a redo share it (`TRAME-285`). `removal` says
    /// whether the formulas of the lines the batch removed stay parked
    /// (`TRAME-300`).
    pub(in crate::logic) fn carry_imported(
        &mut self,
        imported: &Imported,
        readers: Readers,
        removal: Removal,
    ) -> (Vec<TrameEvent>, Repaint) {
        let active = self.active_sheet.clone();
        let moved = imported.axes.contains(&active);
        let layout = if moved {
            self.adopt_batch_layout(imported)
        } else {
            BatchLayout::Kept
        };
        if imported.keys == LineRead::Skipped {
            self.note_unreadable_key();
        }
        // A covered cell a peer wrote is masked: the merges always rebuild,
        // and a masked cell leaves the engine, which only a reseed does.
        let merges_before = self.merges.clone();
        let conflicts = self.rebuild_merges();
        let change = match &layout {
            BatchLayout::Kept => Some(None),
            BatchLayout::Moved(change) => Some(Some(change)),
            BatchLayout::Read => None,
        };
        let step = change
            .filter(|_| self.masked_cells.is_empty())
            .and_then(|change| self.remote_step(imported, change, readers));
        let mut repaint = match step {
            Some(step) => self.carry_remote(step, removal),
            None => {
                self.reseed_engine();
                Repaint::Whole
            }
        };
        repaint = self.take_engine_changes(repaint);
        // A moved line moves every cell after it, and a size, a filter or a
        // merge moves the layout of the whole sheet.
        if let BatchLayout::Moved(change) = &layout {
            repaint = moved_cells(change, &self.index)
                .into_iter()
                .fold(repaint, Repaint::with_rect);
        }
        if [&imported.sizes, &imported.filters, &imported.merges]
            .iter()
            .any(|sheets| sheets.contains(&active))
        {
            repaint = repaint.with_rect(whole_sheet());
        }
        // A merge whose corner line moved or went changes its span, though
        // the merge map is untouched: each block that differs repaints.
        repaint = merges_before
            .iter()
            .filter(|(master, end)| self.merges.get(master) != Some(end))
            .chain(
                self.merges
                    .iter()
                    .filter(|(master, end)| merges_before.get(master) != Some(end)),
            )
            .map(|(master, end)| CellRect::spanning(*master, *end))
            .fold(repaint, Repaint::with_rect);
        // A cell whose style or link changed repaints.
        for keys in [imported.styled.get(&active), imported.linked.get(&active)]
            .into_iter()
            .flatten()
        {
            repaint = keys
                .iter()
                .filter_map(|key| key.place_in(&self.index))
                .map(|(at, _)| at)
                .fold(repaint, Repaint::with);
        }
        if moved || imported.styles.contains(&active) {
            self.reseed_styles();
        }
        if moved || imported.sizes.contains(&active) {
            self.reseed_metrics();
        }
        if moved || imported.filters.contains(&active) {
            self.rebuild_filter();
        } else if !imported.filters.is_empty() {
            // Another sheet's filter moved: its totals of shown rows follow.
            self.sync_engine_filter();
        }
        (conflicts, repaint)
    }

    /// Take the active sheet's layout after the batch as the position cache.
    /// It derives from the list diffs the batch reported, with no read of the
    /// lists ([`SheetIndex::apply`]). It is read from the lists when only a
    /// read can tell. A line the batch removed and added again may sit on
    /// another element: only a reseed then says which keys read where.
    fn adopt_batch_layout(&mut self, imported: &Imported) -> BatchLayout {
        let none: Vec<Vec<SlotEdit>> = Vec::new();
        let rows = imported.rows.get(&self.active_sheet).unwrap_or(&none);
        let cols = imported.cols.get(&self.active_sheet).unwrap_or(&none);
        if imported.lines == LineRead::Clean
            && let Some(mut change) = self.index.apply(rows, cols)
        {
            // The registers after the list diffs: a sweep removes the
            // elements and the register in one commit, and an undo drops a
            // register alone.
            if let Some(edits) = imported.hidden.get(&self.active_sheet) {
                change.fold(self.index.apply_hidden(edits));
            }
            // Each test checks the derived layout against a read of the
            // lists, as the structural path does.
            #[cfg(test)]
            assert_eq!(
                self.index,
                self.axes().index(),
                "the derived layout is the lists'"
            );
            if change.kept() == Kept::Same {
                return BatchLayout::Moved(change);
            }
            return BatchLayout::Read;
        }
        self.rebuild_index();
        BatchLayout::Read
    }

    /// What the engine does after the batch, or `None` when only a reseed can
    /// say. `change` is what the batch did to the active sheet's lines, when
    /// it moved them. Each line it removed and added again kept its element.
    ///
    /// A cell shown under a second key is one no dependency names, as a
    /// reseed would leave it out (`TRAME-279`). So is a masked cell of a sheet
    /// off the screen. Both answer `None`.
    fn remote_step(
        &self,
        imported: &Imported,
        change: Option<&LayoutChange>,
        readers: Readers,
    ) -> Option<RemoteStep> {
        let others = self.other_engine_indices();
        let index_of = |sheet: Pos<EngineSheet>| {
            if sheet == ACTIVE_SHEET {
                Some(&self.index)
            } else {
                others.get(&sheet)
            }
        };
        let removed =
            change.map_or_else(HashSet::default, |change| gone_cells(change, &self.index));
        let mut written: HashMap<CellId, CellText<StoredForm>> = HashMap::default();
        let mut orphaned = Vec::new();
        let mut placed = Vec::new();
        for (sheet, keys) in &imported.cells {
            // A sheet the strip does not carry is fed by no reseed either.
            let Some(&at_sheet) = self.engine_sheet_by_id.get(sheet) else {
                continue;
            };
            let index = index_of(at_sheet)?;
            if *sheet != self.active_sheet && !self.masked_cells_for(sheet, index).is_empty() {
                return None;
            }
            let map = self
                .doc
                .get_map(SheetContainer::of(SheetRoot::Cells, sheet).as_str());
            for key in keys {
                // A key whose line is gone reads nowhere, and a structural
                // edit still walks its formula (`TRAME-280`).
                let Some((at, _)) = key.place_in(index) else {
                    let entry = (sheet.clone(), key.clone());
                    // A cell a register holds is no orphan: an undo shows it
                    // again (`TRAME-304`).
                    if key.is_concealed_in(index) {
                        placed.push(entry);
                        continue;
                    }
                    if map
                        .get(key.as_str())
                        .is_some_and(|value| is_formula(&value.get_deep_value()))
                    {
                        orphaned.push(entry);
                    } else {
                        placed.push(entry);
                    }
                    continue;
                };
                placed.push((sheet.clone(), key.clone()));
                let (row, col) = index.resolve(at)?;
                // With no hidden element, the key placed is the one key of
                // its cell, and the read needs no other key.
                let text = if index.holds_hidden() {
                    shown_text(&map, index, at)?
                } else {
                    text_under(&map, key)
                };
                written.insert(CellId::bound(at_sheet, row, col), text);
            }
        }
        if let Some(change) = change {
            let active = &self.active_sheet;
            let map = self
                .doc
                .get_map(SheetContainer::of(SheetRoot::Cells, active).as_str());
            // A line back on its element places its keys again.
            if let Some(keys) = self.unplaced.get(active) {
                placed.extend(
                    keys.iter()
                        .filter(|key| key.place_in(&self.index).is_some())
                        .map(|key| (active.clone(), key.clone())),
                );
            }
            // A key under a removed element that the batch names nowhere,
            // as one a peer wrote while the line went, places on no cell. A
            // key the batch names was read above, and is not read again.
            let named = imported.cells.get(active);
            orphaned.extend(
                left_under(change, &self.index)
                    .into_iter()
                    .filter(|key| !named.is_some_and(|keys| keys.contains(key)))
                    .filter(|key| {
                        map.get(key.as_str())
                            .is_some_and(|value| is_formula(&value.get_deep_value()))
                    })
                    .map(|key| (active.clone(), key)),
            );
            // An undo of a delete brings a line back on its own element. A key
            // written under it while it was gone reads again, and the batch
            // names no such key. So each cell an added line crosses is read.
            // With no hidden element a cell sits under one key. The index by
            // line then holds its text, so no key is spelled and no map is
            // read (`TRAME-299`).
            if !self.index.holds_hidden() {
                let lines = line_cells::read(&self.lines);
                let by = lines.map(SheetRoot::Cells, &self.active_sheet);
                for (cell, text) in restored_texts(change, &self.index, by) {
                    written.entry(cell).or_insert(text);
                }
            }
            let map = self
                .doc
                .get_map(SheetContainer::of(SheetRoot::Cells, &self.active_sheet).as_str());
            let cells = if self.index.holds_hidden() {
                added_cells(change, &self.index)
            } else {
                Vec::new()
            };
            for cell in cells {
                if written.contains_key(&cell) {
                    continue;
                }
                let (Some(row), Some(col)) = (cell.row_uid(), cell.col_uid()) else {
                    continue;
                };
                let Some(at) = self.index.pos_of(&row, &col) else {
                    continue;
                };
                let text = shown_text(&map, &self.index, at)?;
                if !text.is_empty() {
                    written.insert(cell, text);
                }
            }
        }
        let mut reread = Vec::new();
        if change.is_some() || readers == Readers::Always {
            for cell in self.engine.structural_reach(&removed) {
                // A cell the batch also wrote may hold the text it compiled
                // from, over lines the batch moved or removed. It compiles
                // again all the same, from the text it now shows.
                if let Some(text) = written.remove(&cell) {
                    reread.push((cell, text));
                    continue;
                }
                let Some(index) = index_of(cell.sheet) else {
                    continue;
                };
                let (Some(row), Some(col)) = (cell.row_uid(), cell.col_uid()) else {
                    continue;
                };
                let Some(at) = index.pos_of(&row, &col) else {
                    continue;
                };
                let Some(sheet) = self.sheets_by_idx.get(cell.sheet.to_usize()) else {
                    continue;
                };
                let map = self
                    .doc
                    .get_map(SheetContainer::of(SheetRoot::Cells, sheet).as_str());
                reread.push((cell, shown_text(&map, index, at)?));
            }
        }
        Some(RemoteStep {
            removed,
            reread,
            written: written.into_iter().collect(),
            others,
            orphaned,
            placed,
        })
    }

    /// The layout of every sheet but the active one, keyed by engine index,
    /// as [`engine_indices`](Self::engine_indices) builds them.
    pub(in crate::logic) fn other_engine_indices(&self) -> HashMap<Pos<EngineSheet>, SheetIndex> {
        self.sheets_by_idx
            .iter()
            .enumerate()
            .skip(1)
            .map(|(idx, id)| {
                (
                    Pos::<EngineSheet>::from_usize(idx),
                    self.build_sheet_index(id),
                )
            })
            .collect()
    }

    /// Run the engine step: clear what went, compile again what the batch
    /// moved or wrote, and recompute the dirty closure. The active sheet's
    /// layout is lent to the engine for the call, not copied. A step that
    /// meets a cycle reseeds after all, so the feed order decides which cell
    /// of it is refused.
    fn carry_remote(&mut self, step: RemoteStep, removal: Removal) -> Repaint {
        for (sheet, key) in &step.placed {
            if let Some(keys) = self.unplaced.get_mut(sheet) {
                keys.remove(key);
            }
        }
        for (sheet, key) in step.orphaned {
            self.unplaced.entry(sheet).or_default().insert(key);
        }
        self.unplaced.retain(|_, keys| !keys.is_empty());
        let mut indices = step.others;
        indices.insert(ACTIVE_SHEET, std::mem::take(&mut self.index));
        let ctx = TrameCtx {
            engine_sheet_by_name: &self.engine_sheet_by_name,
            engine_sheet_by_id: &self.engine_sheet_by_id,
            named: &self.named,
        };
        let carried = self.engine.apply_remote(
            &step.removed,
            &step.reread,
            &step.written,
            removal,
            &indices,
            &ctx,
        );
        if let Some(index) = indices.remove(&ACTIVE_SHEET) {
            self.index = index;
        }
        if carried == crate::logic::formula::engine::Carry::CycleMet {
            self.reseed_engine();
            return Repaint::Whole;
        }
        Repaint::Cells(None)
    }
}
