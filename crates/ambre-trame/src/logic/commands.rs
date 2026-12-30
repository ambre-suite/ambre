// ambre-trame/src/logic/commands.rs.rs
// Command dispatch, undo/redo history
//
// Part of the `TrameState` impl, split out of the original logic.rs by concern.
// Submodule of `logic`, so it reaches the private fields/helpers of the parent
// module through the `use super::*` glob.

use super::find::Replacement;
use super::pivot::After;
use super::structural::InsertSide;
use super::*;
use crate::logic::formula::rename::Renaming;
use crate::message::{TrameExport, TrameImport};
use ambre_bus::interop::{Direction, InteropAnswer, InteropError, InteropRequest};
use ambre_core::HistoryStep;

impl TrameState {
    /// Handle a UI command and return a typed outcome.
    ///
    /// Must complete in < 50 ms (P2); scroll requests in < 10 ms (P1).
    pub fn handle_command(&mut self, cmd: TrameCommand) -> TrameOutcome {
        if let TrameCommand::Shows { layout } = cmd {
            return self.take_shown(layout);
        }
        // A command names the cells it changed, and no command before it.
        self.engine.changed.clear();
        let cmd = match self.on_shown_lines(cmd) {
            Ok(cmd) => cmd,
            Err(refusal) => return refusal,
        };
        if let Some(refusal) = self.shut_out(&cmd) {
            return refusal;
        }
        if let Some(refusal) = self.shut_by_pivot(&cmd) {
            return refusal;
        }
        if takes_figures(&cmd) {
            self.settle_whole_pivots();
        }
        let writes = if matches!(cmd, TrameCommand::Undo | TrameCommand::Redo) {
            After::Other
        } else {
            After::OwnEdit
        };
        self.answer(writes, |state| state.run_command(cmd))
    }

    /// Run `write`, then tell the views what it changed around it: the pivot
    /// tables, the floating objects, the cells of the peers. `writes` says
    /// whether the pivot tables follow it as an edit of the user.
    pub(super) fn answer(
        &mut self,
        writes: After,
        write: impl FnOnce(&mut Self) -> TrameOutcome,
    ) -> TrameOutcome {
        let before = self.before_own_edit();
        let sent = self.last_exported_vv.clone();
        let mut outcome = write(self);
        // The undo state stays the last event of an answer.
        let undo = outcome
            .display
            .pop_if(|e| matches!(e, TrameEvent::UndoState { .. }));
        let after = if outcome.update.is_some() {
            writes
        } else {
            After::Other
        };
        self.follow_pivots(&mut outcome.display, after);
        // What the tables wrote after the command leaves with it.
        if after == After::OwnEdit && self.doc.oplog_vv() != self.last_exported_vv {
            self.last_exported_vv = sent;
            outcome.update = self.flush_delta();
        }
        self.tell_floating(&mut outcome.display);
        self.tell_tidy(&mut outcome.display);
        // An own edit, or another sheet, puts other lines under the cell of a
        // peer and under the active one.
        outcome.display.extend(self.cursors_moved());
        if outcome.ephemeral.is_none() {
            outcome.ephemeral = self.follow_active();
        }
        outcome.display.extend(undo);
        self.after_own_edit(before, &mut outcome.display);
        outcome
    }

    /// Run a command whose positions name the lines of now.
    fn run_command(&mut self, cmd: TrameCommand) -> TrameOutcome {
        // A scroll during an Excel import is served at once, and seals no
        // step. The import stays one undo step, and the grid moves under it
        // (`TRAME-IO-013`). Any other command lands the import whole
        // first, so it never lands inside the import's step.
        // A sweep runs between commands, each slice a commit of its own, so
        // a command never waits on it.
        if self.xlsx_job.is_some() {
            if matches!(cmd, TrameCommand::ScrollViewport { .. }) {
                return self.dispatch_unsealed(cmd);
            }
            let mut settled = self.settle_xlsx();
            let mut outcome = self.dispatch_command(cmd);
            settled.append(&mut outcome.display);
            outcome.display = settled;
            if outcome.update.is_none() {
                outcome.update = self.flush_delta();
            }
            return self.report_undo(outcome);
        }
        let outcome = self.dispatch_command(cmd);
        self.report_undo(outcome)
    }

    /// `outcome`, with the undo state it changed. Any command that produced a
    /// CRDT delta also moved the `UndoManager` stacks, so the chrome's
    /// Undo/Redo affordances must be refreshed. Undo and Redo already append
    /// their own `UndoState`; skip the duplicate.
    pub(super) fn report_undo(&self, mut outcome: TrameOutcome) -> TrameOutcome {
        // The undo state stays the last event of an answer.
        let reported = outcome
            .display
            .pop_if(|e| matches!(e, TrameEvent::UndoState { .. }));
        self.report_selection(&mut outcome.display);
        if reported.is_some() || outcome.update.is_some() {
            outcome.display.push(self.undo_state_event());
        }
        outcome
    }

    /// Describe the selection again when `display` says the content under it
    /// changed, for the surfaces that ask only when the selection moves.
    ///
    /// A changed cell may be the active one, whose look the toolbar shows. A
    /// whole repaint may also have moved the lines. So the data rules and the
    /// columns the filter views name are read again (`TRAME-UI-251`). An event
    /// `display` already carries is not sent twice.
    pub(super) fn report_selection(&self, display: &mut Vec<TrameEvent>) {
        let whole = display.iter().any(|e| matches!(e, TrameEvent::DataReset));
        let cells = whole
            || display
                .iter()
                .any(|e| matches!(e, TrameEvent::CellsChanged { .. }));
        if cells
            && !display
                .iter()
                .any(|e| matches!(e, TrameEvent::StyleApplied { .. }))
        {
            display.push(self.style_state_event());
        }
        if !whole {
            return;
        }
        if !display
            .iter()
            .any(|e| matches!(e, TrameEvent::DataRules { .. }))
        {
            display.push(self.data_rules_event());
        }
        if !display
            .iter()
            .any(|e| matches!(e, TrameEvent::FilterViews { .. }))
        {
            display.push(self.filter_view_list(&self.active_sheet));
        }
        // A structural edit moves the cells of a name (`TRAME-403`).
        display.push(self.names_event());
    }

    /// Execute one command and return its raw outcome, before the central
    /// [`UndoState`](TrameEvent::UndoState) refresh applied by [`handle_command`].
    pub(super) fn dispatch_command(&mut self, cmd: TrameCommand) -> TrameOutcome {
        // Every commit a command makes joins one step of the history. The cell
        // write and its derived commits, such as a filtered-column recompute,
        // are one undo item (`TRAME-017`).
        self.seal_history();
        self.dispatch_unsealed(cmd)
    }

    /// [`dispatch_command`](Self::dispatch_command) without the seal that
    /// opens a step of the history.
    fn dispatch_unsealed(&mut self, cmd: TrameCommand) -> TrameOutcome {
        match cmd {
            TrameCommand::SetActiveCell {
                row,
                col,
                corner_row,
                corner_col,
                extra,
                kind,
            } => {
                self.active = CellPos::new(row, col);
                // Store the whole selection: the far corner, every committed
                // disjoint rectangle, and the band kind. The readers resolve the
                // live rectangle and the used range from these.
                self.selection = TrackedSelection {
                    corner: CellPos::new(corner_row, corner_col),
                    extra,
                    kind,
                };
                let rules = self.report_view_selection();
                // The resolved style drives the buttons of the toolbar.
                let mut told = vec![self.style_state_event()];
                told.extend(rules);
                TrameOutcome {
                    ephemeral: self.sample_active(),
                    ..TrameOutcome::display_only(told)
                }
            }
            TrameCommand::Shows { layout } => self.take_shown(layout),
            TrameCommand::CommitEdit => {
                // Cell exit: the fallback seal at the top of `dispatch_command`
                // has already closed the edit group, so the whole edit is now one
                // undo item. No CRDT delta of its own (`trame-cell-editing`).
                TrameOutcome::display_only(vec![])
            }
            TrameCommand::BeginCellEdit {
                session,
                row,
                col,
                seen,
            } => self.begin_cell_edit(session, CellPos::new(row, col), seen),
            TrameCommand::CommitCellEdit { session, text } => {
                tracing::info!(
                    "[Logic] CommitCellEdit session={session} text of {} chars",
                    text.chars().count()
                );
                if let Some(refused) = self.refuse_stale_edit(session, &text) {
                    return refused;
                }
                self.commit_cell_edit(session, &text)
            }
            TrameCommand::FillCellEdit {
                session,
                cells,
                text,
            } => {
                tracing::info!("[Logic] FillCellEdit session={session}");
                if let Some(refused) = self.refuse_stale_edit(session, &text) {
                    return refused;
                }
                self.fill_cell_edit(session, &cells, &text)
            }
            TrameCommand::EndCellEdit { session } => self.end_cell_edit(session),
            TrameCommand::SetCellsBatch { cells } => {
                tracing::info!("[Logic] SetCellsBatch {} cells", cells.len());
                self.write_cells(cells)
            }
            TrameCommand::ClearSelection => {
                let cells = self.selected_cells().into_iter();
                self.write_cells(cells.map(|at| (at, String::new())).collect())
            }
            TrameCommand::SetCellStyle { patch } => self.set_cell_style(patch),
            TrameCommand::ToggleCellStyle { toggle } => self.toggle_cell_style(toggle),
            TrameCommand::SetCellLink { link } => self.set_cell_link(link),
            TrameCommand::ScrollViewport {
                version,
                row_start,
                row_end,
                col_start,
                col_end,
            } => {
                // Clamp to grid bounds.
                let row_end = row_end.min(crate::LAST_ROW);
                let col_end = col_end.min(crate::LAST_COL);

                if row_start > row_end || col_start > col_end {
                    return TrameOutcome::display_only(vec![]);
                }

                // Synchronous recomputation of any dirty cells before serving
                // the viewport. Ensures the UI displays up-to-date formula results.
                let indices = self.engine_indices();
                self.engine.compute_all_dirty(&indices);

                let window = CellRect::spanning(
                    CellPos::new(row_start, col_start),
                    CellPos::new(row_end, col_end),
                );
                self.measure_window(window.rows());
                let mut cells = self.pack_cells(window);
                let frozen = self.frozen_view(window, &mut cells);
                self.served_version = version;

                // Per-axis metric slices for the requested window: the UI feeds
                // them straight into its variable-metric GridLayout
                // (`trame-resize`).
                let col_widths = window
                    .cols()
                    .into_iter()
                    .map(|c| self.col_width(c))
                    .collect();
                let row_heights = window
                    .rows()
                    .into_iter()
                    .map(|r| self.row_height(r))
                    .collect();

                let mut display = vec![TrameEvent::ViewportData {
                    version,
                    row_start,
                    col_start,
                    cells,
                    col_widths,
                    row_heights,
                    frozen,
                    filtered: self.shown_filter_col(),
                }];
                // Hydrate the tab strip on the first viewport request of the
                // session (the UI has no separate sheet-list fetch command).
                if !self.sheet_list_sent {
                    self.sheet_list_sent = true;
                    display.push(self.sheet_list_event());
                }
                // A sort, a move, a sheet switch or a peer's change moves
                // the threads with the window it refreshes (`TRAME-UI-223`).
                display.extend(self.sheet_comments_if_moved());
                TrameOutcome::display_only(display)
            }
            TrameCommand::MoveRow { from, to } => self.move_axis(from, to),
            TrameCommand::MoveColumn { from, to } => self.move_axis(from, to),
            TrameCommand::ResizeCol {
                version: _,
                sheet_id,
                col,
                width,
            } => self.resize_col(&sheet_id, col, width),
            TrameCommand::ResizeRow {
                version: _,
                sheet_id,
                row,
                height,
            } => self.resize_row(&sheet_id, row, height),
            TrameCommand::FitRow { sheet_id, row } => self.fit_row(&sheet_id, row),
            // -- Parameterless structural intents (grid context menu). Geometry
            // comes from the tracked active cell / selection (`SetActiveCell`).
            TrameCommand::InsertRowAbove => self.insert_beside::<Row>(InsertSide::Before),
            TrameCommand::InsertRowBelow => self.insert_beside::<Row>(InsertSide::After),
            TrameCommand::InsertColLeft => self.insert_beside::<Col>(InsertSide::Before),
            TrameCommand::InsertColRight => self.insert_beside::<Col>(InsertSide::After),
            TrameCommand::DeleteSelectedRows => self.delete_selected_axis::<Row>(),
            TrameCommand::DeleteSelectedCols => self.delete_selected_axis::<Col>(),
            TrameCommand::MergeSelection => self.merge_selection(None),
            TrameCommand::MergeSelectionLines { lines } => self.merge_selection(Some(lines)),
            TrameCommand::SizeSelection { size } => self.size_selection(size),
            TrameCommand::UnmergeActive => self.unmerge_selection(),
            // Single-column shared sort over the tracked selection
            // (`trame-sort`). Reference column = the range's first column
            // (`sort_col = 0`), no header row. The active sheet is the only
            // sortable one (see
            // `sort_range`).
            TrameCommand::SortSelectionAsc => self.sort_selection(SortOrder::Ascending),
            TrameCommand::SortSelectionDesc => self.sort_selection(SortOrder::Descending),
            // Whole-sheet sort by the active column (whole-column selection,
            // `trame-sort`): sorts the used range, ref column = active column.
            TrameCommand::SortSheetAsc => self.sort_sheet(SortOrder::Ascending),
            TrameCommand::SortSheetDesc => self.sort_sheet(SortOrder::Descending),
            // Multi-column sort over the tracked selection (the "Sort range..."
            // dialog, `trame-sort`): geometry + active sheet resolved by Logic.
            TrameCommand::SortSelectionMulti { sort_keys, header } => {
                self.sort_selection_multi(&sort_keys, header)
            }
            TrameCommand::Undo => self.step_history(HistoryStep::Undo),
            TrameCommand::Redo => self.step_history(HistoryStep::Redo),
            TrameCommand::DefineName { name, reference } => {
                match self.name_target(&name, &reference) {
                    Ok(target) => self.define_name(&name, &target),
                    Err(refusal) => refusal,
                }
            }
            TrameCommand::RenameName { from, to } => self.rename_name(Renaming {
                from: &from,
                to: &to,
            }),
            TrameCommand::DeleteName { name } => self.delete_name(&name),
            TrameCommand::CountNameUses { name } => self.count_name_uses(name),
            TrameCommand::TryPattern { pattern } => self.try_pattern(pattern),
            TrameCommand::GoTo(to) => self.go_to(&to),
            TrameCommand::ActivateSheet { sheet_id } => self.activate_sheet(&sheet_id),
            TrameCommand::CreateSheet { name } => self.create_sheet(&name),
            TrameCommand::RenameSheet { sheet_id, name } => self.rename_sheet(&sheet_id, &name),
            TrameCommand::SetDocumentLocale { locale } => self.set_document_locale(&locale),
            TrameCommand::SeedDocumentLocale { locale } => self.seed_document_locale(&locale),
            TrameCommand::SetPageSetup { sheet_id, patch } => self.set_page_setup(sheet_id, patch),
            TrameCommand::Freeze(intent) => self.freeze(intent),
            TrameCommand::AddComment { text, now } => self.add_comment(&text, now),
            TrameCommand::ReplyComment { thread, text, now } => {
                self.reply_comment(&thread, &text, now)
            }
            TrameCommand::EditReply {
                thread,
                reply,
                text,
                now,
            } => self.edit_reply(&thread, reply, &text, now),
            TrameCommand::SetCommentState { thread, state } => {
                self.set_comment_state(&thread, state)
            }
            TrameCommand::DeleteComment { thread } => self.delete_comment(&thread),
            TrameCommand::SetReaderLocale { reader } => self.set_reader_locale(reader),
            TrameCommand::SetLanguage { language } => self.set_language(language),
            TrameCommand::MoveSheet { sheet_id, to_index } => self.move_sheet(&sheet_id, to_index),
            TrameCommand::DeleteSheet { sheet_id } => self.delete_sheet(&sheet_id),
            TrameCommand::SetSheetVisibility {
                sheet_id,
                visibility,
            } => self.set_sheet_visibility(&sheet_id, visibility),
            // Parameterless siblings: geometry resolved against the tracked active
            // cell / active sheet (`trame-shared-filter`), like the sorts above.
            TrameCommand::RequestActiveColumnValues => self.active_column_values(),
            TrameCommand::RequestSortRange => self.sort_range_query(),
            TrameCommand::Pivot { write } => self.write_pivot(write),
            TrameCommand::TryTidy(ask) => self.try_tidy(ask),
            TrameCommand::Tidy { seen } => self.tidy(*seen),
            TrameCommand::RequestPivotSource => self.propose_pivot_source(),
            TrameCommand::RequestPivotLabels { id, column } => self.pivot_labels(&id, &column),
            TrameCommand::RequestUsedRange => self.used_range_query(),
            TrameCommand::RequestContentEnd { within, from, mode } => {
                self.content_end_query(within, from, mode)
            }
            TrameCommand::RequestColumnContent { col } => self.column_content(col),
            TrameCommand::InsertPictures(files) => {
                let at = crate::message::PictureSpot {
                    cell: self.active,
                    inset: ambre_core::Point::default(),
                };
                self.write_floating(crate::message::FloatingWrite::AddPictures { at, files })
            }
            TrameCommand::WantPictures(files) => self.want_pictures(&files),
            TrameCommand::RequestSelectionStats => self.selection_stats(),
            // Authoritative copy: serialize the tracked selection from the
            // document (never viewport-culled), replied via `Clipboard`.
            TrameCommand::CopyRange(ticket) => self.copy_range(ticket),
            TrameCommand::CopyChart(ticket, chart) => self.copy_chart(ticket, &chart),
            TrameCommand::CutRange(ticket) => self.cut_range(ticket),
            TrameCommand::ApplyFilterToActiveColumn { kind } => {
                let sheet = self.active_sheet.clone();
                self.apply_filter(&sheet, self.active.col, kind)
            }
            TrameCommand::ClearActiveFilter => {
                let sheet = self.active_sheet.clone();
                self.clear_filter(&sheet)
            }
            TrameCommand::PasteRange {
                target_row,
                target_col,
                payload,
            } => self.paste_range(CellPos::new(target_row, target_col), payload),
            TrameCommand::PastePart {
                part,
                target,
                payload,
            } => self.paste_part(part, target, payload),
            TrameCommand::PasteCut {
                ticket,
                target,
                payload,
            } => self.paste_cut(ticket, target, payload),
            TrameCommand::FillRange {
                sheet_id,
                src,
                dest,
                mode,
            } => self.fill_range(&sheet_id, src, dest, mode),

            TrameCommand::FindNext { query, direction } => match query {
                Some(query) => self.find_step(&query.text, query.options, direction),
                None => Self::find_nothing(),
            },
            TrameCommand::ReplaceAll { query, replacement } => match query {
                Some(query) => {
                    self.replace_all(&query.text, &Replacement::new(replacement), query.options)
                }
                None => Self::replace_nothing(),
            },
            // Served through the converter module, which the Logic thread
            // loads and hands to `handle_conversion`. This arm is reached
            // only by a caller driving `TrameState` without one. It answers
            // rather than falling silent.
            TrameCommand::Interop(
                command @ (InteropRequest::Import(
                    TrameImport::Csv(_) | TrameImport::Xlsx(_) | TrameImport::Ods(_),
                )
                | InteropRequest::Export(
                    TrameExport::Csv { .. }
                    | TrameExport::Xlsx
                    | TrameExport::Ods
                    | TrameExport::Pdf(_),
                )),
            ) => TrameOutcome::display_only(vec![TrameEvent::Interop(InteropAnswer::failed(
                command.direction(),
                InteropError::Stopped(ambre_core::StopCause::Misrouted),
            ))]),
            // The same, and it ends the copy that waits for the picture.
            TrameCommand::Interop(InteropRequest::Export(TrameExport::Picture(picture))) => {
                let cause = ambre_core::StopCause::Misrouted;
                TrameOutcome::display_only(crate::message::export_stopped(Some(picture.to), cause))
            }
            // Served by the Logic thread: the container's header carries the
            // document's identity, which a workbook does not know
            // (`ambre-spec-docfile.md`). Its dispatcher intercepts the command
            // before the document lookup, so this arm is reached only by a
            // caller driving `TrameState` directly. It answers rather than
            // falling silent.
            TrameCommand::Interop(InteropRequest::Export(
                TrameExport::Ambre | TrameExport::AmbreSealed { .. },
            )) => TrameOutcome::display_only(vec![TrameEvent::Interop(InteropAnswer::failed(
                Direction::Export,
                InteropError::Stopped(ambre_core::StopCause::Misrouted),
            ))]),

            TrameCommand::ReplaceOne { query, replacement } => match query {
                Some(query) => {
                    self.replace_one(&query.text, &Replacement::new(replacement), query.options)
                }
                None => Self::replace_nothing(),
            },

            TrameCommand::WriteValidation { form } => self.write_validation(form),
            TrameCommand::RemoveValidation { sheet_id, range } => {
                self.remove_validation(&sheet_id, range)
            }
            TrameCommand::AddCondFormat {
                sheet_id,
                range,
                rule,
                style,
            } => self.add_cond_format(&sheet_id, range, &rule, style),
            TrameCommand::UpdateCondFormat {
                sheet_id,
                id,
                range,
                rule,
                style,
            } => self.update_cond_format(&sheet_id, &id, range, &rule, style),
            TrameCommand::MoveCondFormat {
                sheet_id,
                id,
                side,
                other,
            } => self.move_cond_format(&sheet_id, &id, side, &other),
            TrameCommand::RemoveCondFormat { sheet_id, id } => {
                self.remove_cond_format(&sheet_id, &id)
            }
            TrameCommand::SaveFilterView {
                name,
                sheet_id,
                criterion,
            } => self.save_filter_view(name, &sheet_id, criterion),
            TrameCommand::ActivateFilterView { view_id } => self.activate_filter_view(&view_id),
            TrameCommand::OpenTemporaryView {
                sheet_id,
                criterion,
            } => self.open_temporary_view(&sheet_id, criterion),
            TrameCommand::LeaveFilterView { sheet_id } => self.leave_filter_view(&sheet_id),
            TrameCommand::RenameFilterView { view_id, name } => {
                self.rename_filter_view(&view_id, name)
            }
            TrameCommand::DeleteFilterView { view_id } => self.delete_filter_view(&view_id),
            TrameCommand::RequestDataRules { scope } => self.data_rules(scope),
            TrameCommand::RequestCellList => self.cell_list(),
            TrameCommand::RequestFilterViews { sheet_id } => {
                TrameOutcome::display_only(vec![self.filter_view_list(&sheet_id)])
            }
            TrameCommand::Protection(write) => self.write_protection(write),
            TrameCommand::Floating { sheet_id, write } => {
                if sheet_id == self.active_sheet {
                    self.write_floating(write)
                } else {
                    TrameOutcome::display_only(vec![TrameEvent::Error {
                        refusal: crate::message::TrameRefusal::RuleOffScreen,
                    }])
                }
            }
        }
    }

    /// Apply one undo or redo step from Loro's `UndoManager`, for a managed
    /// step of the history (`step_history`). Then bring
    /// every derived cache to the new CRDT state, and broadcast the inverse
    /// ops (`trame-undo`).
    ///
    /// `undo()` / `redo()` commit the inverse of a past local commit as fresh
    /// ops, which a subscription notes as it notes an import. The tail then
    /// carries the engine by what the step wrote, as after a remote batch
    /// (`TRAME-285`). A step the carried path cannot follow rebuilds every
    /// cache, as a structural op with no walk does. Returns the same
    /// `DataReset` + active-cell state the UI needs to repaint, plus an
    /// [`UndoState`] reporting the new stack availability. When the
    /// requested stack is empty the call is a no-op and reports nothing: the
    /// availability the chrome holds is still true (`UNDO-009`).
    ///
    /// [`UndoState`]: crate::message::TrameEvent::UndoState
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(super) fn apply_history(&mut self, step: HistoryStep) -> TrameOutcome {
        // An undo can take back the sheet the user is on, an import's above
        // all. The reader then lands where a deletion leaves them (`TRAME-075`).
        let order = self.sheet_order_ids();
        drop(self.take_imported());
        self.engine.changed.clear();
        self.note_local(super::remote::LocalNote::Noted);
        let changed = match step {
            HistoryStep::Undo => self.oracle.undo(),
            HistoryStep::Redo => self.oracle.redo(),
        }
        .unwrap_or(false);
        self.note_local(super::remote::LocalNote::Ignored);
        let written = self.take_imported();

        if !changed {
            return TrameOutcome::display_only(Vec::new());
        }

        match step {
            HistoryStep::Undo => self.after_undo(&written, &order),
            HistoryStep::Redo => self.after_redo(&written, &order),
        }
    }

    /// The tail of an undo, under its own name, so a profile reads it apart
    /// from the step before it and from a redo. Never inlined, so the name
    /// survives the build.
    #[inline(never)]
    pub(super) fn after_undo(
        &mut self,
        written: &super::remote::Imported,
        order: &[Id<Sheet>],
    ) -> TrameOutcome {
        self.after_history(HistoryStep::Undo, written, order)
    }

    /// The tail of a redo, counted by its own name as
    /// [`after_undo`](Self::after_undo) is.
    #[inline(never)]
    pub(super) fn after_redo(
        &mut self,
        written: &super::remote::Imported,
        order: &[Id<Sheet>],
    ) -> TrameOutcome {
        self.after_history(HistoryStep::Redo, written, order)
    }

    /// The tail of an undo or a redo that changed the document: every cache,
    /// the engine step, the delta and the events. `written` is what the step
    /// wrote, and `order` the tab order before it.
    ///
    /// `step` names the step in the log. It also keeps the two callers apart
    /// in the build, which would otherwise fold their equal bodies into one.
    pub(super) fn after_history(
        &mut self,
        step: HistoryStep,
        written: &super::remote::Imported,
        order: &[Id<Sheet>],
    ) -> TrameOutcome {
        self.leave_an_unshown_sheet(order);
        let carries = self.history_carries(written);
        tracing::debug!("[Logic] {step:?} applied, carried: {carries}");
        let mut outcome = if carries {
            let (mut display, _) = self.carry_imported(
                written,
                super::remote::Readers::Always,
                crate::logic::formula::engine::Removal::Park,
            );
            // The step may move a value the active view tests (`TRAME-FEAT-088`).
            self.overlay_filter_view();
            display.push(TrameEvent::DataReset);
            TrameOutcome {
                display,
                update: self.flush_delta(),
                ephemeral: None,
            }
        } else {
            self.after_structural(None)
        };
        // An undone rule or view reaches the panel (`TRAME-FEAT-093`,
        // `TRAME-FEAT-099`).
        if written.rules_of(&self.active_sheet) {
            outcome.display.push(self.data_rules_event());
        }
        if written.views_of(&self.active_sheet) {
            outcome.display.extend(self.filter_views_moved());
        }
        outcome.display.push(self.sheet_list_event());
        outcome.display.push(self.style_state_event());
        // The step may take back a change of the locale (`LOCALE-008`).
        outcome.display.push(self.locale_state_event());
        outcome.display.push(self.undo_state_event());
        outcome
    }

    /// Current undo/redo availability, for the chrome's Undo/Redo affordances.
    pub(super) fn undo_state_event(&self) -> TrameEvent {
        TrameEvent::UndoState {
            undo: self.can_undo(),
            redo: self.can_redo(),
        }
    }
}

/// Whether `cmd` takes the figures of a pivot table away, or acts on them, so
/// each one is worked out before it runs (`PIVOT-018`).
const fn takes_figures(cmd: &TrameCommand) -> bool {
    matches!(
        cmd,
        TrameCommand::CopyRange(_)
            | TrameCommand::CutRange(_)
            | TrameCommand::FindNext { .. }
            | TrameCommand::ReplaceAll { .. }
            | TrameCommand::ReplaceOne { .. }
            | TrameCommand::ApplyFilterToActiveColumn { .. }
            | TrameCommand::Interop(_)
    )
}
