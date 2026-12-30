// ambre-trame/src/chrome/relay.rs
// ============================================================================
// What Trame's chrome learns from its events, and what its panels ask of the
// sheet (`ARCH-018`).
//
// The launcher hands every event from the Logic thread here and names no
// variant. The sheet tabs, the status band, the filter popover and the sort
// dialog read the signals this fills. The canvas view gets the same events on
// its own queue, and publishes what it keeps of them (`UI-THREAD-003`).
//
// The other way, a panel's intent becomes a `TrameCommand` here. The launcher
// only sends it to the routed document.
// ============================================================================

use crate::message::{
    FilterKind, SheetName, SheetTab, SheetVisibility, StylePatch, TrameCommand, TrameEvent,
};
use ambre_bus::{Embed, UiEvent};
use ambre_core::id::{Id, Sheet};
use leptos::prelude::*;

use crate::ui::pivot_form_state::Msg;
use crate::ui::tidy_form_state::Msg as TidyMsg;

use super::popovers::FilterPopoverState;
use super::sheet_tabs::ReorderSheet;
use super::sort_dialog::{SortApply, SortDialogState};
use super::status::SelStats;

/// What one of Trame's panels asks of the sheet.
pub enum TrameIntent {
    /// Restyle the selection from the format bar (`trame-cell-styles`).
    Style(StylePatch),
    /// Set the link of the active cell, or take it off with `None`
    /// (`trame-cell-links`).
    Link(Option<ambre_core::LinkUrl>),
    /// Filter the active column from the popover (`trame-shared-filter`).
    Filter(FilterKind),
    /// Filter this sheet for this user alone (`TRAME-UI-328`).
    FilterOwn(Id<Sheet>, crate::message::ViewCriterion),
    /// Sort the selection on the dialog's levels (`trame-sort`).
    Sort(SortApply),
    /// Show this sheet (`trame-sheets`).
    ActivateSheet(Id<Sheet>),
    /// Add a sheet after the last one.
    CreateSheet,
    /// Rename a sheet, as `(id, name)`.
    RenameSheet(Id<Sheet>, SheetName),
    /// Delete a sheet.
    DeleteSheet(Id<Sheet>),
    /// Hide or show a sheet's tab.
    SetSheetVisibility(Id<Sheet>, SheetVisibility),
    /// Move a sheet to another position.
    ReorderSheet(ReorderSheet),
    /// Write a size on each line of the selection (`CHROME-650`).
    Size(crate::message::LineSize),
}

/// The chrome signals Trame's events fill. Each is `Copy`, so the relay is too.
#[derive(Clone, Copy)]
pub struct TrameRelay {
    /// The sort dialog, opened over the range a sort would order
    /// (`trame-sort`).
    pub sort_dialog: RwSignal<Option<SortDialogState>>,
    /// The filter popover, pinned to the column its values came from.
    pub filter_popover: RwSignal<Option<FilterPopoverState>>,
    /// The active column's distinct values (`trame-shared-filter`).
    pub filter_values: RwSignal<Vec<String>>,
    /// The sheet tabs, in strip order (`trame-sheets`). The active sheet, the
    /// filter flag and the find counter are the view's to publish: it keeps
    /// each of them (`UI-THREAD-003`).
    pub sheets: RwSignal<Vec<SheetTab>>,
    /// The hidden sheets, in tab order, which the tab menu offers to show
    /// (`TRAME-UI-215`).
    pub hidden_sheets: RwSignal<Vec<SheetTab>>,
    /// The aggregates of a multi-cell selection (`trame-status-bar`).
    pub sel_stats: RwSignal<Option<SelStats>>,
    /// The workbook's locale and the reader's half, which the status bar and
    /// the formula bar read (`LOCALE-021`, `LOCALE-022`).
    pub locale: RwSignal<Option<crate::ui::locale::LocaleView>>,
    /// The comment threads of the active sheet, which the comments section
    /// keeps those of the active cell of (`TRAME-UI-222`).
    pub threads: RwSignal<Vec<crate::message::CellThread>>,
    /// The data rules over the selection and the filter views of the sheet,
    /// which the data sections show (`TRAME-UI-239`).
    pub data: super::data_panel::DataSignals,
}

impl TrameRelay {
    /// The command `intent` becomes. The Logic thread resolves the geometry
    /// from the selection it tracks, and answers with the events above.
    pub fn command(&self, intent: TrameIntent) -> TrameCommand {
        match intent {
            TrameIntent::Style(patch) => TrameCommand::SetCellStyle { patch },
            TrameIntent::Link(link) => TrameCommand::SetCellLink { link },
            TrameIntent::Filter(kind) => TrameCommand::ApplyFilterToActiveColumn { kind },
            TrameIntent::FilterOwn(sheet_id, criterion) => TrameCommand::OpenTemporaryView {
                sheet_id,
                criterion,
            },
            // The dialog's snapshotted bounds only label its column picker, so
            // the keys are range-relative, as the Logic thread reads them.
            TrameIntent::Sort(req) => TrameCommand::SortSelectionMulti {
                sort_keys: req.sort_keys,
                header: req.header,
            },
            TrameIntent::ActivateSheet(sheet_id) => TrameCommand::ActivateSheet { sheet_id },
            // The `+` of the tab strip and Add a sheet send one command
            // (`CHROME-457`).
            TrameIntent::CreateSheet => self
                .sheets
                .with_untracked(|tabs| crate::ui::commands::add_sheet_command(tabs)),
            TrameIntent::RenameSheet(sheet_id, name) => {
                TrameCommand::RenameSheet { sheet_id, name }
            }
            TrameIntent::DeleteSheet(sheet_id) => TrameCommand::DeleteSheet { sheet_id },
            TrameIntent::SetSheetVisibility(sheet_id, visibility) => {
                TrameCommand::SetSheetVisibility {
                    sheet_id,
                    visibility,
                }
            }
            TrameIntent::ReorderSheet(req) => TrameCommand::MoveSheet {
                sheet_id: req.id,
                to_index: req.to_index,
            },
            TrameIntent::Size(size) => TrameCommand::SizeSelection { size },
        }
    }

    /// The command a press of the comments section becomes, stamped with the
    /// clock of the page. A blank text becomes none (`TRAME-UI-224`).
    pub fn comment(&self, intent: crate::ui::comments::CommentIntent) -> Option<TrameCommand> {
        let now = ambre_core::Instant::<ambre_core::Authored>::new(js_sys::Date::now() as u64);
        intent.command(now)
    }

    /// Fill the chrome from `ev`. Any event not Trame's is a no-op.
    pub fn absorb<S: Embed<TrameEvent>, P: ambre_bus::ChannelPlane>(&self, ev: &UiEvent<S, P>) {
        let Some(te) = ev.viewport_event::<TrameEvent>() else {
            return;
        };
        if self
            .data
            .rules
            .try_update(|r| r.absorb(te))
            .unwrap_or(false)
            || self
                .data
                .views
                .try_update(|v| v.absorb(te))
                .unwrap_or(false)
            || self
                .data
                .names
                .try_update(|n| n.absorb(te))
                .unwrap_or(false)
            || self.data.list.try_update(|l| l.absorb(te)).unwrap_or(false)
        {
            return;
        }
        match te {
            // A band selection has no extent the canvas knows. This reply to
            // `RequestSortRange` is what opens the dialog.
            TrameEvent::SortRange { r1, c1, r2, c2 } => {
                self.sort_dialog.set(Some(SortDialogState {
                    r1: *r1,
                    c1: *c1,
                    r2: *r2,
                    c2: *c2,
                }));
            }
            // The popover was opened on a provisional column. The reply pins
            // it to the real one.
            TrameEvent::ColumnValues { col, values } => {
                self.filter_values.set(values.clone());
                self.filter_popover.update(|st| {
                    if let Some(st) = st {
                        st.col = *col;
                    }
                });
            }
            // The columns the dialog and the popover name follow their lines
            // (`TRAME-UI-286`). One whose range is no longer one block closes.
            TrameEvent::LinesMoved { rows, cols, .. } => {
                self.sort_dialog.update(|st| {
                    *st = st.take().and_then(|st| st.followed(rows, cols));
                });
                self.filter_popover.update(|st| {
                    *st = st.take().and_then(|mut st| {
                        st.col = cols.kept(st.col)?;
                        Some(st)
                    });
                });
            }
            // A filter took effect, or was cleared: the popover closes either
            // way. The view publishes the flag.
            TrameEvent::FilterApplied { .. } | TrameEvent::FilterCleared => {
                self.filter_popover.set(None);
            }
            TrameEvent::Pivots(tables) => self.data.tell_pivot(Msg::Listed((**tables).clone())),
            TrameEvent::PivotLabels(labels) => {
                self.data.tell_pivot(Msg::Labels((**labels).clone()))
            }
            TrameEvent::PivotProposed(source) => {
                self.data.tell_pivot(Msg::Proposed(source.clone()));
            }
            TrameEvent::Tidy(view) => {
                let view = view.as_deref().cloned();
                self.data.tell_tidy(TidyMsg::Told(view));
            }
            TrameEvent::Tidied(done) => self.data.tell_tidy(TidyMsg::Done(*done)),
            TrameEvent::CellsChanged { .. } => self.data.tell_pivot(Msg::CellsMoved),
            TrameEvent::PatternTried(answer) => self.data.pattern.set(Some(answer.clone())),
            TrameEvent::SheetComments(threads) => self.threads.set(threads.clone()),
            // The view publishes the active sheet it adopts.
            TrameEvent::SheetList { sheets, hidden, .. } => {
                self.sheets.set(sheets.clone());
                self.hidden_sheets.set(hidden.clone());
            }
            TrameEvent::LocaleState { document, reader } => {
                self.locale.set(Some(crate::ui::locale::LocaleView {
                    document: document.clone(),
                    reader: reader.clone(),
                }));
            }
            // The view clears the band on a single cell. The Logic thread's
            // totals fill it here.
            TrameEvent::SelectionStats { count, numbers } => self.sel_stats.set(Some(SelStats {
                count: *count,
                numbers: *numbers,
            })),
            _ => {}
        }
    }
}
