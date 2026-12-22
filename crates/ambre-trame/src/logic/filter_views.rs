// ambre-trame/src/logic/filter_views.rs
// The personal filter views (`trame-shared-filter`, section 3).
//
// A view is a filter one user keeps for themselves, held in the Logic state
// and never in the document. No command of a view emits a CRDT delta or
// enters the undo history (`TRAME-FEAT-014`, `TRAME-FEAT-016`). While active,
// it replaces the shared filter in what its user sees (`TRAME-FEAT-111`).

use super::*;
use crate::message::{FilterViewEntry, TrameRefusal};
use ambre_core::id::{FilterView, Id, Sheet};
use ambre_core::index::{Len, Pos, Span};

/// The most personal filter views a sheet keeps. A view costs one predicate
/// pass over the rows when it is activated, and nothing while it waits.
pub(super) const FILTER_VIEW_MAX: usize = 64;

/// The personal filter views of the session, and the one active per sheet.
#[derive(Default)]
pub(super) struct FilterViews {
    saved: Vec<SavedView>,
    active: HashMap<Id<Sheet>, Id<FilterView>>,
}

/// One saved view. Its column is named by identity, so the view follows an
/// insert or a sort.
struct SavedView {
    id: Id<FilterView>,
    name: String,
    sheet: Id<Sheet>,
    col: Uid,
    kind: FilterKind,
}

impl FilterViews {
    fn find(&self, id: &Id<FilterView>) -> Option<&SavedView> {
        self.saved.iter().find(|v| v.id == *id)
    }

    /// The view active on `sheet`, if any.
    fn active_on(&self, sheet: &Id<Sheet>) -> Option<&SavedView> {
        self.find(self.active.get(sheet)?)
    }

    /// Leave the view active on `sheet`; whether one was.
    pub(super) fn leave(&mut self, sheet: &Id<Sheet>) -> bool {
        self.active.remove(sheet).is_some()
    }
}

impl TrameState {
    /// Save a personal view of column `col` of the active sheet
    /// (`TRAME-FEAT-014`). It is kept, not entered.
    pub(super) fn save_filter_view(
        &mut self,
        name: String,
        sheet_id: &Id<Sheet>,
        col: Pos<Col>,
        kind: FilterKind,
    ) -> TrameOutcome {
        if *sheet_id != self.active_sheet {
            return refused(TrameRefusal::FilterOffScreen);
        }
        let Some(col) = self.index.col_id(col) else {
            return refused(TrameRefusal::NothingToFilter);
        };
        let held = self
            .filter_views
            .saved
            .iter()
            .filter(|v| v.sheet == *sheet_id)
            .count();
        if held >= FILTER_VIEW_MAX {
            return refused(TrameRefusal::TooManyFilterViews);
        }
        let Some(uid) = self.mint_uid() else {
            return TrameOutcome::display_only(vec![super::cells::ids_exhausted()]);
        };
        let id = Id::<FilterView>::mint_from(uid.peer, uid.counter);
        self.filter_views.saved.push(SavedView {
            id: id.clone(),
            name,
            sheet: sheet_id.clone(),
            col,
            kind,
        });
        TrameOutcome::display_only(vec![
            TrameEvent::FilterViewSaved { view_id: id },
            self.filter_view_list(sheet_id),
        ])
    }

    /// Enter the view `id` on its sheet, its rows tested against the
    /// document as it stands (`TRAME-FEAT-015`). An unknown view changes
    /// nothing. A view of another sheet, or whose column is gone, is refused
    /// (`TRAME-FEAT-113`).
    pub(super) fn activate_filter_view(&mut self, id: &Id<FilterView>) -> TrameOutcome {
        let Some(view) = self.filter_views.find(id) else {
            return TrameOutcome::display_only(vec![]);
        };
        if view.sheet != self.active_sheet {
            return refused(TrameRefusal::FilterOffScreen);
        }
        let Some(col) = self.index.col_pos(&view.col) else {
            return refused(TrameRefusal::NothingToFilter);
        };
        let sheet = view.sheet.clone();
        self.filter_views.active.insert(sheet.clone(), id.clone());
        self.overlay_filter_view();
        TrameOutcome::display_only(vec![
            TrameEvent::FilterApplied {
                hidden_row_count: Len::<Row>::of(self.hidden_rows.len()),
                col,
            },
            TrameEvent::DataReset,
            self.filter_view_list(&sheet),
        ])
    }

    /// Leave the view active on `sheet_id`: the shared filter shows again
    /// (`TRAME-FEAT-111`). A no-op when none is active.
    pub(super) fn leave_filter_view(&mut self, sheet_id: &Id<Sheet>) -> TrameOutcome {
        if !self.filter_views.leave(sheet_id) {
            return TrameOutcome::display_only(vec![self.filter_view_list(sheet_id)]);
        }
        let mut display = Vec::new();
        if *sheet_id == self.active_sheet {
            self.rebuild_filter();
            display.push(match self.load_active_filter() {
                Some((col, _)) => TrameEvent::FilterApplied {
                    hidden_row_count: Len::<Row>::of(self.hidden_rows.len()),
                    col: self.index.col_pos(&col).unwrap_or(Pos::<Col>::ZERO),
                },
                None => TrameEvent::FilterCleared,
            });
            display.push(TrameEvent::DataReset);
        }
        display.push(self.filter_view_list(sheet_id));
        TrameOutcome::display_only(display)
    }

    /// Forget the view `id`, leaving it first when active. A no-op when
    /// unknown.
    pub(super) fn delete_filter_view(&mut self, id: &Id<FilterView>) -> TrameOutcome {
        let Some(sheet) = self.filter_views.find(id).map(|v| v.sheet.clone()) else {
            return TrameOutcome::display_only(vec![]);
        };
        let mut out = if self.filter_views.active.get(&sheet) == Some(id) {
            self.leave_filter_view(&sheet)
        } else {
            TrameOutcome::display_only(vec![])
        };
        self.filter_views.saved.retain(|v| v.id != *id);
        out.display
            .retain(|e| !matches!(e, TrameEvent::FilterViews { .. }));
        out.display.push(self.filter_view_list(&sheet));
        out
    }

    /// The views of `sheet_id` and the one active (`TRAME-FEAT-114`).
    pub(super) fn filter_view_list(&self, sheet_id: &Id<Sheet>) -> TrameEvent {
        TrameEvent::FilterViews {
            sheet_id: sheet_id.clone(),
            views: self
                .filter_views
                .saved
                .iter()
                .filter(|v| v.sheet == *sheet_id)
                .map(|v| FilterViewEntry {
                    id: v.id.clone(),
                    name: v.name.clone(),
                })
                .collect(),
            active: self.filter_views.active.get(sheet_id).cloned(),
        }
    }

    /// Replace the hidden rows of the active sheet with those its active
    /// view hides, tested now (`TRAME-FEAT-111`, `TRAME-FEAT-112`). The
    /// engine keeps the shared marks, so no formula reads the view
    /// (`TRAME-FEAT-116`). A view whose column is gone is left. The formula
    /// cache is brought up to date first, and only when a view is active.
    pub(super) fn overlay_filter_view(&mut self) {
        if self.filter_views.active_on(&self.active_sheet).is_none() {
            return;
        }
        let indices = self.engine_indices();
        self.engine.compute_all_dirty(&indices);
        let Some(view) = self.filter_views.active_on(&self.active_sheet) else {
            return;
        };
        let Some(col) = self.index.col_pos(&view.col) else {
            let sheet = self.active_sheet.clone();
            self.filter_views.leave(&sheet);
            return;
        };
        let kind = view.kind.clone();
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
}

/// An outcome that answers `why` and changes nothing.
fn refused(why: TrameRefusal) -> TrameOutcome {
    TrameOutcome::display_only(vec![TrameEvent::Error { refusal: why }])
}
