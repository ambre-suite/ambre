// ambre-trame/src/logic/filter_views.rs
// The filter views of a sheet (`trame-shared-filter`, section 3).
//
// A saved view belongs to the workbook, as in Google Sheets. Saving, renaming
// and deleting one is a document write: one delta, one undo item, and every
// member sees it (`TRAME-FEAT-090`). Which view a user has open is theirs
// alone. It lives in the Logic state, never in the document, and opening or
// leaving one emits no delta and no undo item (`TRAME-FEAT-014`,
// `TRAME-FEAT-016`). While open, a view replaces the shared filter in what
// its user sees (`TRAME-FEAT-087`). A temporary view is open and never
// saved, so a member who cannot write may still filter for themselves.

use super::*;
use crate::message::{FilterViewEntry, TrameRefusal, ViewCriterion};
use ambre_core::id::{FilterView, Id, Sheet};
use ambre_core::index::{Len, Pos, Span};

/// The most saved views a sheet keeps. A view costs one predicate pass over
/// the rows when it is opened, and nothing while it waits. A peer writes the
/// map, so a read stops at the same bound on every peer.
pub(super) const FILTER_VIEW_MAX: usize = 64;

/// The view each sheet has open for this user, in this session.
#[derive(Default)]
pub(super) struct FilterViews {
    open: HashMap<Id<Sheet>, OpenView>,
}

/// A view open on one sheet.
enum OpenView {
    /// A view the workbook keeps, named by its id: a rename or a delete by
    /// any member reaches it.
    Saved(Id<FilterView>),
    /// A view never saved. Its column is named by identity, so it follows an
    /// insert or a sort.
    Temporary { col: Uid, kind: FilterKind },
}

impl FilterViews {
    /// Leave the view open on `sheet`; whether one was.
    pub(super) fn leave(&mut self, sheet: &Id<Sheet>) -> bool {
        self.open.remove(sheet).is_some()
    }
}

impl TrameState {
    /// Save a view of the active sheet into the workbook (`TRAME-FEAT-090`).
    /// Without a criterion, it keeps what the sheet shows: the open view, else
    /// the shared filter (`TRAME-FEAT-097`). A temporary view saved so is the
    /// one open from then on (`TRAME-FEAT-112`). Any other save opens nothing.
    pub(super) fn save_filter_view(
        &mut self,
        name: String,
        sheet_id: &Id<Sheet>,
        criterion: Option<ViewCriterion>,
    ) -> TrameOutcome {
        if *sheet_id != self.active_sheet {
            return refused(TrameRefusal::FilterOffScreen);
        }
        let keeps_open = criterion.is_none()
            && matches!(
                self.filter_views.open.get(sheet_id),
                Some(OpenView::Temporary { .. })
            );
        let shown = match criterion {
            Some(c) => self.index.col_id(c.col).map(|col| (col, c.kind)),
            None => self
                .open_criterion(sheet_id)
                .or_else(|| self.load_active_filter()),
        };
        let Some((col, kind)) = shown else {
            return refused(TrameRefusal::NothingToFilter);
        };
        if self.saved_views(sheet_id).len() >= FILTER_VIEW_MAX {
            return refused(TrameRefusal::TooManyFilterViews);
        }
        let Some(uid) = self.mint_uid() else {
            return TrameOutcome::display_only(vec![super::cells::ids_exhausted()]);
        };
        let id = Id::<FilterView>::mint_from(uid.peer, uid.counter);
        self.write_view(sheet_id, &id, &FilterViewRecord { name, col, kind });
        self.doc.commit();
        if keeps_open {
            self.filter_views
                .open
                .insert(sheet_id.clone(), OpenView::Saved(id.clone()));
        }
        TrameOutcome {
            display: vec![
                TrameEvent::FilterViewSaved { view_id: id },
                self.filter_view_list(sheet_id),
            ],
            update: self.flush_delta(),
            ephemeral: None,
        }
    }

    /// Open the saved view `id` on its sheet, its rows tested against the
    /// document as it stands (`TRAME-FEAT-015`). An unknown view changes
    /// nothing. A view of another sheet, or whose column is gone, is refused
    /// (`TRAME-FEAT-089`).
    pub(super) fn activate_filter_view(&mut self, id: &Id<FilterView>) -> TrameOutcome {
        let Some((sheet, record)) = self.find_view(id) else {
            return TrameOutcome::display_only(vec![]);
        };
        if sheet != self.active_sheet {
            return refused(TrameRefusal::FilterOffScreen);
        }
        if self.index.col_pos(&record.col).is_none() {
            return refused(TrameRefusal::NothingToFilter);
        }
        self.filter_views
            .open
            .insert(sheet.clone(), OpenView::Saved(id.clone()));
        self.entered_view(&sheet, record.col)
    }

    /// Open a view of the active sheet that is never saved
    /// (`TRAME-FEAT-098`). Local: a member who cannot write may filter for
    /// themselves.
    pub(super) fn open_temporary_view(
        &mut self,
        sheet_id: &Id<Sheet>,
        criterion: ViewCriterion,
    ) -> TrameOutcome {
        if *sheet_id != self.active_sheet {
            return refused(TrameRefusal::FilterOffScreen);
        }
        let Some(col) = self.index.col_id(criterion.col) else {
            return refused(TrameRefusal::NothingToFilter);
        };
        self.filter_views.open.insert(
            sheet_id.clone(),
            OpenView::Temporary {
                col,
                kind: criterion.kind,
            },
        );
        self.entered_view(sheet_id, col)
    }

    /// The answer to a view just opened on `sheet`, the active one.
    fn entered_view(&mut self, sheet: &Id<Sheet>, col: Uid) -> TrameOutcome {
        self.overlay_filter_view();
        TrameOutcome::display_only(vec![
            TrameEvent::FilterApplied {
                hidden_row_count: Len::<Row>::of(self.hidden_rows.len()),
                col: self.index.col_pos(&col).unwrap_or(Pos::<Col>::ZERO),
            },
            TrameEvent::DataReset,
            self.filter_view_list(sheet),
        ])
    }

    /// Leave the view open on `sheet_id`: the shared filter shows again
    /// (`TRAME-FEAT-087`). A no-op when none is open.
    pub(super) fn leave_filter_view(&mut self, sheet_id: &Id<Sheet>) -> TrameOutcome {
        if !self.filter_views.leave(sheet_id) {
            return TrameOutcome::display_only(vec![self.filter_view_list(sheet_id)]);
        }
        let mut display = self.shared_filter_shown(sheet_id);
        display.push(self.filter_view_list(sheet_id));
        TrameOutcome::display_only(display)
    }

    /// What the grid shows once its user left a view of `sheet`: the shared
    /// filter again, when `sheet` is the active one.
    fn shared_filter_shown(&mut self, sheet: &Id<Sheet>) -> Vec<TrameEvent> {
        if *sheet != self.active_sheet {
            return Vec::new();
        }
        self.rebuild_filter();
        let filter = match self.load_active_filter() {
            Some((col, _)) => TrameEvent::FilterApplied {
                hidden_row_count: Len::<Row>::of(self.hidden_rows.len()),
                col: self.index.col_pos(&col).unwrap_or(Pos::<Col>::ZERO),
            },
            None => TrameEvent::FilterCleared,
        };
        vec![filter, TrameEvent::DataReset]
    }

    /// Rename the saved view `id` (`TRAME-FEAT-090`). A no-op when unknown.
    pub(super) fn rename_filter_view(&mut self, id: &Id<FilterView>, name: String) -> TrameOutcome {
        let Some((sheet, record)) = self.find_view(id) else {
            return TrameOutcome::display_only(vec![]);
        };
        self.write_view(&sheet, id, &FilterViewRecord { name, ..record });
        self.doc.commit();
        TrameOutcome {
            display: vec![self.filter_view_list(&sheet)],
            update: self.flush_delta(),
            ephemeral: None,
        }
    }

    /// Delete the saved view `id` from the workbook, leaving it first when
    /// open (`TRAME-FEAT-090`). A no-op when unknown.
    pub(super) fn delete_filter_view(&mut self, id: &Id<FilterView>) -> TrameOutcome {
        let Some((sheet, _)) = self.find_view(id) else {
            return TrameOutcome::display_only(vec![]);
        };
        let _ = self.view_map(&sheet).delete(id.as_str());
        self.doc.commit();
        let mut display = self.leave_vanished_view(&sheet);
        display.push(self.filter_view_list(&sheet));
        TrameOutcome {
            display,
            update: self.flush_delta(),
            ephemeral: None,
        }
    }

    /// What a member's save, rename or delete of a view of the active sheet
    /// shows, after a merge or an undo (`TRAME-FEAT-099`). A user whose open
    /// view is gone sees the shared filter again.
    pub(super) fn filter_views_moved(&mut self) -> Vec<TrameEvent> {
        let sheet = self.active_sheet.clone();
        let mut display = self.leave_vanished_view(&sheet);
        display.push(self.filter_view_list(&sheet));
        display
    }

    /// Leave the saved view open on `sheet` when the workbook no longer
    /// holds it, and say what the sheet shows then.
    fn leave_vanished_view(&mut self, sheet: &Id<Sheet>) -> Vec<TrameEvent> {
        let Some(OpenView::Saved(id)) = self.filter_views.open.get(sheet) else {
            return Vec::new();
        };
        if self.view_record(sheet, id).is_some() {
            return Vec::new();
        }
        self.filter_views.leave(sheet);
        self.shared_filter_shown(sheet)
    }

    /// The saved views of `sheet_id` and the one open (`TRAME-FEAT-090`).
    pub(super) fn filter_view_list(&self, sheet_id: &Id<Sheet>) -> TrameEvent {
        let criterion = |col: &Uid, kind: &FilterKind| {
            self.index.col_pos(col).map(|col| ViewCriterion {
                col,
                kind: kind.clone(),
            })
        };
        let (active, temporary) = match self.filter_views.open.get(sheet_id) {
            Some(OpenView::Saved(id)) => (Some(id.clone()), None),
            Some(OpenView::Temporary { col, kind }) => (None, criterion(col, kind)),
            None => (None, None),
        };
        TrameEvent::FilterViews {
            sheet_id: sheet_id.clone(),
            views: self
                .saved_views(sheet_id)
                .into_iter()
                .map(|(id, record)| FilterViewEntry {
                    criterion: criterion(&record.col, &record.kind),
                    id,
                    name: record.name,
                })
                .collect(),
            active,
            temporary,
        }
    }

    /// Replace the hidden rows of the active sheet with those its open view
    /// hides, tested now (`TRAME-FEAT-087`, `TRAME-FEAT-088`). The engine
    /// keeps the shared marks, so no formula reads the view
    /// (`TRAME-FEAT-092`). A view whose column is gone is left. The formula
    /// cache is brought up to date first, and only when a view is open.
    pub(super) fn overlay_filter_view(&mut self) {
        let sheet = self.active_sheet.clone();
        if !self.filter_views.open.contains_key(&sheet) {
            return;
        }
        let indices = self.engine_indices();
        self.engine.compute_all_dirty(&indices);
        let Some((col, kind)) = self
            .open_criterion(&sheet)
            .and_then(|(col, kind)| Some((self.index.col_pos(&col)?, kind)))
        else {
            // Its column, or the view itself, is gone: the shared filter
            // shows again.
            self.filter_views.leave(&sheet);
            self.rebuild_filter();
            return;
        };
        self.hidden_rows = Span::<Row>::from_len(Pos::<Row>::ZERO, self.index.row_len())
            .into_iter()
            .filter(|&row| {
                let value = self
                    .engine
                    .evaluated_value(self.active_cell_id(CellPos::new(row, col)))
                    .unwrap_or(CellValue::Empty);
                !filter_pass(&kind, &value)
            })
            .collect();
    }

    /// The column whose header draws the funnel: the one the open view tests,
    /// or else the one the shared filter tests.
    pub(crate) fn shown_filter_col(&self) -> Option<Pos<Col>> {
        let (col, _) = self
            .open_criterion(&self.active_sheet)
            .or_else(|| self.load_active_filter())?;
        self.index.col_pos(&col)
    }

    /// The column and the condition of the view open on `sheet`, if any.
    fn open_criterion(&self, sheet: &Id<Sheet>) -> Option<(Uid, FilterKind)> {
        match self.filter_views.open.get(sheet)? {
            OpenView::Saved(id) => self
                .view_record(sheet, id)
                .map(|record| (record.col, record.kind)),
            OpenView::Temporary { col, kind } => Some((*col, kind.clone())),
        }
    }

    /// The map of the saved views of `sheet`.
    fn view_map(&self, sheet: &Id<Sheet>) -> loro::LoroMap {
        self.sheet_map(SheetRoot::FilterViews, sheet)
    }

    /// Write `record` under `id`, uncommitted.
    fn write_view(&self, sheet: &Id<Sheet>, id: &Id<FilterView>, record: &FilterViewRecord) {
        let Ok(bytes) = postcard::to_allocvec(record) else {
            return;
        };
        let _ = self
            .view_map(sheet)
            .insert(id.as_str(), LoroValue::Binary(bytes.into()));
    }

    /// The saved views of `sheet`, in ascending id order, the first
    /// [`FILTER_VIEW_MAX`] alone. An entry no build writes is said and
    /// skipped (`SCHEMA-003`).
    fn saved_views(&self, sheet: &Id<Sheet>) -> Vec<(Id<FilterView>, FilterViewRecord)> {
        let LoroValue::Map(entries) = self.view_map(sheet).get_value() else {
            return Vec::new();
        };
        let mut keys: Vec<&String> = entries.keys().collect();
        keys.sort_unstable();
        keys.into_iter()
            .take(FILTER_VIEW_MAX)
            .filter_map(|key| {
                let record = self.decode_view(entries.get(key)?)?;
                Some((Id::<FilterView>::from_text(key.clone()), record))
            })
            .collect()
    }

    /// The name, the grid column and the condition of the saved view `key`
    /// of `sheet`, as the reading belt reads them back.
    #[cfg(test)]
    pub(in crate::logic) fn saved_view_reading(
        &self,
        sheet: &Id<Sheet>,
        key: &str,
    ) -> Option<(String, Pos<Col>, FilterKind)> {
        let record = self.view_record(sheet, &Id::<FilterView>::from_text(key.to_owned()))?;
        Some((record.name, self.index.col_pos(&record.col)?, record.kind))
    }

    /// The saved view `id` of `sheet`, if the workbook holds it.
    fn view_record(&self, sheet: &Id<Sheet>, id: &Id<FilterView>) -> Option<FilterViewRecord> {
        let LoroValue::Map(entries) = self.view_map(sheet).get_value() else {
            return None;
        };
        self.decode_view(entries.get(id.as_str())?)
    }

    /// The sheet and the record of the saved view `id`, wherever it is.
    fn find_view(&self, id: &Id<FilterView>) -> Option<(Id<Sheet>, FilterViewRecord)> {
        self.sheet_order_ids()
            .into_iter()
            .find_map(|sheet| Some((sheet.clone(), self.view_record(&sheet, id)?)))
    }

    /// One register of the map, decoded.
    fn decode_view(&self, value: &LoroValue) -> Option<FilterViewRecord> {
        let LoroValue::Binary(bytes) = value else {
            return None;
        };
        let record = postcard::from_bytes(bytes).ok();
        if record.is_none() {
            self.note_undecodable(bytes);
        }
        record
    }
}

/// An outcome that answers `why` and changes nothing.
pub(super) fn refused(why: TrameRefusal) -> TrameOutcome {
    TrameOutcome::display_only(vec![TrameEvent::Error { refusal: why }])
}
