// ambre-trame/src/logic/commands.rs.rs
// Command dispatch, undo/redo history
//
// Part of the `TrameState` impl, split out of the original logic.rs by concern.
// Submodule of `logic`, so it reaches the private fields/helpers of the parent
// module through the `use super::*` glob.

use super::cells::SheetLines;
use super::find::Replacement;
use super::locale::TypedKind;
use super::structural::InsertSide;
use super::*;
use crate::logic::formula::text::CellText;
use crate::message::{FrozenView, TrameExport, TrameImport};
use ambre_bus::interop::{Direction, InteropAnswer, InteropError, InteropRequest};
use ambre_core::Flag as _;
use ambre_core::HistoryStep;
use ambre_core::index::{Len, Pos};

impl TrameState {
    /// Handle a UI command and return a typed outcome.
    ///
    /// Must complete in < 50 ms (P2); scroll requests in < 10 ms (P1).
    pub fn handle_command(&mut self, cmd: TrameCommand) -> TrameOutcome {
        // A command names the cells it changed, and no command before it.
        self.engine.changed.clear();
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
                // Report the new active cell's formatting so the chrome toggle
                // buttons reflect the selection.
                // Resolved style (incl. bold/italic) drives the formatting toolbar.
                TrameOutcome::display_only(vec![self.style_state_event()])
            }
            TrameCommand::CommitEdit => {
                // Cell exit: the fallback seal at the top of `dispatch_command`
                // has already closed the edit group, so the whole edit is now one
                // undo item. No CRDT delta of its own (`trame-cell-editing`).
                TrameOutcome::display_only(vec![])
            }
            TrameCommand::SetCellText { row, col, text } => {
                // The text is document content: the log holds its length alone.
                tracing::info!(
                    "[Logic] SetCellText row={:?} col={:?} text of {} chars",
                    row,
                    col,
                    text.chars().count(),
                );
                let at = CellPos::new(row, col);
                let typed = self.typed_source(CellText::<SourceForm>::new(text));
                self.write_typed(at, &typed)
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
                if let Some(refused) = self.refuse_stale_edit(Some(session), &text) {
                    return refused;
                }
                let typed = self.typed_source(CellText::<SourceForm>::new(text));
                self.commit_cell_edit(session, &typed)
            }
            TrameCommand::EndCellEdit { session } => self.end_cell_edit(session),
            TrameCommand::SetCellsBatch { cells } => {
                tracing::info!("[Logic] SetCellsBatch {} cells", cells.len());
                // A fill travels as a batch while its session is open.
                if let Some((_, text)) = cells.first()
                    && let Some(refused) = self.refuse_stale_edit(None, text)
                {
                    return refused;
                }
                // Pre-materialize every written cell so all the excluded-origin
                // `materialize` commits happen up front. Interleaving them between
                // the value commits would split the batch into one undo item per
                // cell (see `write_cell`). Doing them first leaves the value writes
                // in a single trailing commit -> one undo item for the batch.
                for (at, text) in &cells {
                    if !text.is_empty() {
                        let _ = self.materialize(*at);
                    }
                }
                for (at, text) in cells {
                    let typed = self.typed_source(CellText::<SourceForm>::new(text));
                    if typed.kind == TypedKind::Date {
                        self.format_typed_date(at);
                    }
                    self.write_cell(at, &typed.text);
                }
                self.finish_cell_writes()
            }
            TrameCommand::SetCellStyle { patch } => self.set_cell_style(patch),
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
            TrameCommand::InsertRow { at } => self.insert_lines(at, Len::ONE),
            TrameCommand::DeleteRow { at } => self.delete_axis(at),
            TrameCommand::InsertColumn { at } => self.insert_lines(at, Len::ONE),
            TrameCommand::DeleteColumn { at } => self.delete_axis(at),
            TrameCommand::MoveRow { from, to } => self.move_axis(from, to),
            TrameCommand::MoveColumn { from, to } => self.move_axis(from, to),
            TrameCommand::MergeCells { rect } => self.merge_cells(rect),
            TrameCommand::UnmergeCells { row, col } => self.unmerge_cells(CellPos::new(row, col)),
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
            TrameCommand::MergeSelection => self.merge_cells(self.live_selection_rect()),
            TrameCommand::MergeSelectionLines { lines } => {
                self.merge_lines(self.live_selection_rect(), lines)
            }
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
            TrameCommand::DeleteName { name } => self.delete_name(&name),
            TrameCommand::ActivateSheet { sheet_id } => self.activate_sheet(&sheet_id),
            TrameCommand::CreateSheet { name } => self.create_sheet(&name),
            TrameCommand::RenameSheet { sheet_id, name } => self.rename_sheet(&sheet_id, &name),
            TrameCommand::SetDocumentLocale { locale } => self.set_document_locale(&locale),
            TrameCommand::SetPageSetup { sheet_id, patch } => self.set_page_setup(sheet_id, patch),
            TrameCommand::Freeze(intent) => self.freeze(intent),
            TrameCommand::AddComment { text, now } => self.add_comment(&text, now),
            TrameCommand::ReplyComment { thread, text, now } => {
                self.reply_comment(&thread, &text, now)
            }
            TrameCommand::SetCommentState { thread, state } => {
                self.set_comment_state(&thread, state)
            }
            TrameCommand::DeleteComment { thread } => self.delete_comment(&thread),
            TrameCommand::SetReaderLocale { reader } => self.set_reader_locale(reader),
            TrameCommand::MoveSheet { sheet_id, to_index } => self.move_sheet(&sheet_id, to_index),
            TrameCommand::DeleteSheet { sheet_id } => self.delete_sheet(&sheet_id),
            TrameCommand::SetSheetVisibility {
                sheet_id,
                visibility,
            } => self.set_sheet_visibility(&sheet_id, visibility),
            TrameCommand::SortRange {
                sheet_id,
                rect,
                sort_col,
                order,
                header,
            } => self.sort_range(&sheet_id, rect, sort_col, order, header),
            TrameCommand::SortRangeMulti {
                sheet_id,
                rect,
                sort_keys,
                header,
            } => self.sort_range_multi(&sheet_id, rect, &sort_keys, header),
            TrameCommand::ApplyFilter {
                sheet_id,
                col,
                kind,
            } => self.apply_filter(&sheet_id, col, kind),
            TrameCommand::ClearFilter { sheet_id } => self.clear_filter(&sheet_id),
            // Parameterless siblings: geometry resolved against the tracked active
            // cell / active sheet (`trame-shared-filter`), like the sorts above.
            TrameCommand::RequestActiveColumnValues => self.active_column_values(),
            TrameCommand::RequestSortRange => self.sort_range_query(),
            TrameCommand::RequestUsedRange => self.used_range_query(),
            TrameCommand::RequestColumnContent { col } => self.column_content(col),
            TrameCommand::RequestSelectionStats => self.selection_stats(),
            // Authoritative copy: serialize the tracked selection from the
            // document (never viewport-culled), replied via `Clipboard`.
            TrameCommand::CopyRange(ticket) => self.copy_range(ticket),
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
            TrameCommand::PasteText { text } => self.paste_text(&text),
            TrameCommand::PasteClipboardAtActive { payload } => {
                self.paste_range(self.active, payload)
            }
            TrameCommand::FillRange {
                sheet_id,
                src,
                dest,
                mode,
            } => self.fill_range(&sheet_id, src, dest, mode),

            TrameCommand::FindNext { query } => match query {
                Some(query) => self.find_next(&query.text, query.options),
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

            // Deferred feature surface (`trame-engine`): the command vocabulary
            // is complete and typed. These handlers land in later phases
            // (personal views / multi-sort -> Phase 2, conditional formatting &
            // validation -> Phase 2/3, protection -> Post-MVP). Until then each
            // is an explicit no-op: no CRDT delta, no display event, so an early
            // UI build can issue them harmlessly.
            TrameCommand::AddValidation {
                sheet_id,
                range,
                kind,
                on_invalid,
                message,
            } => self.add_validation(&sheet_id, range, kind, on_invalid, message),
            TrameCommand::WriteValidation { form } => self.write_validation(form),
            TrameCommand::RemoveValidation { sheet_id, range } => {
                self.remove_validation(&sheet_id, range)
            }
            TrameCommand::AddCondFormat {
                sheet_id,
                range,
                rule,
                style,
                priority,
            } => self.add_cond_format(&sheet_id, range, &rule, style, priority),
            TrameCommand::UpdateCondFormat {
                sheet_id,
                id,
                range,
                rule,
                style,
                priority,
            } => self.update_cond_format(&sheet_id, &id, range, &rule, style, priority),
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
            TrameCommand::Protection(_) => TrameOutcome::display_only(vec![]),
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
    fn after_history(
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

    /// Whether the engine may carry the history step that wrote `written`,
    /// as it carries a remote batch. The reference model of the structural
    /// path rebuilds every cache instead.
    fn history_carries(&self, written: &super::remote::Imported) -> bool {
        #[cfg(test)]
        if self.structural_path == super::structural::StructuralPath::Reseed {
            return false;
        }
        self.carries(written)
    }

    /// Current undo/redo availability, for the chrome's Undo/Redo affordances.
    pub(super) fn undo_state_event(&self) -> TrameEvent {
        TrameEvent::UndoState {
            undo: self.can_undo(),
            redo: self.can_redo(),
        }
    }
}

impl TrameState {
    /// The display cells of `window`, as the viewport serves them: computed
    /// text through its number format, the raw text, and the resolved style.
    /// The formula cache must be current.
    /// The frozen pane of the active sheet for an answer over `window`. The
    /// cells of each frozen band outside the window join `cells`, so a band
    /// stays on screen however far the window scrolls (`TRAME-UI-192`). The
    /// sizes of the frozen lines before the window ride with the pane.
    fn frozen_view(&self, window: CellRect, cells: &mut Vec<DisplayCell>) -> FrozenView {
        let pane = self.frozen_pane(&self.active_sheet);
        let (first, last) = (window.top_left, window.bottom_right);
        // The frozen lines the window does not already hold.
        let rows_before = pane.rows.min(first.row.len_from(Pos::<Row>::ZERO));
        let cols_before = pane.cols.min(first.col.len_from(Pos::<Col>::ZERO));
        let band = |top: CellPos, rows: Option<Pos<Row>>, cols: Option<Pos<Col>>| {
            Some(CellRect::spanning(top, CellPos::new(rows?, cols?)))
        };
        let origin = CellPos::new(Pos::<Row>::ZERO, Pos::<Col>::ZERO);
        let bands = [
            band(
                CellPos::new(Pos::<Row>::ZERO, first.col),
                rows_before.last(),
                Some(last.col),
            ),
            band(
                CellPos::new(first.row, Pos::<Col>::ZERO),
                Some(last.row),
                cols_before.last(),
            ),
            band(origin, rows_before.last(), cols_before.last()),
        ];
        for rect in bands.into_iter().flatten() {
            cells.extend(self.pack_cells(rect));
        }
        FrozenView {
            pane,
            row_heights: rows_before
                .span()
                .into_iter()
                .map(|r| self.row_height(r))
                .collect(),
            col_widths: cols_before
                .span()
                .into_iter()
                .map(|c| self.col_width(c))
                .collect(),
        }
    }

    pub(super) fn pack_cells(&self, window: CellRect) -> Vec<DisplayCell> {
        let mut cells = Vec::with_capacity(
            window.row_count().get() as usize * window.col_count().get() as usize,
        );
        // One set of sheet layouts for the whole window: a cross-sheet formula
        // builds its sheet's index once, not once per cell.
        let lines = self.sheet_lines();
        // The forms this reader sees, read once for the window.
        let forms = self.shown_forms();
        // The link map, reached once for the window (`trame-cell-links`).
        let links = self.links_map(&self.active_sheet);
        // The conditional formats that meet the window, each parsed once.
        let conditions = self.cond_tests(window);

        for at in window.cells() {
            let CellPos { row, col } = at;
            // A merge master carries its span; a covered cell renders
            // blank (swallowed by the master). Both flag `is_merged`.
            let merge_span = self
                .merges
                .get(&at)
                .map(|&end| CellRect::spanning(at, end).extent());
            let is_covered = self.covered.contains(&at);
            let style = self
                .styles
                .get(&at)
                .cloned()
                .unwrap_or_else(|| self.style_base.clone());
            let text = if is_covered {
                String::new()
            } else {
                // Apply the cell's number format to its computed value
                // (`trame-number-formats`): a `General` cell is verbatim.
                self.format_display(at, self.cell_text(at), &style, &forms)
            };
            // A matching rule overrides the stored style at display time
            // alone (`TRAME-FEAT-018`, `TRAME-FEAT-028`).
            let condition = (!is_covered)
                .then(|| conditions.style_at(at, &text))
                .flatten();
            let bold = self.bold.contains(&at) || condition.is_some_and(|c| c.bold == Weight::Bold);
            let kind = CellValueKind::from_bool(!is_covered && self.cell_is_numeric(at));
            cells.push(DisplayCell {
                row,
                col,
                text,
                raw: self.edit_text(at, &lines),
                bold: Weight::from_bool(bold),
                italic: Slant::from_bool(self.italic.contains(&at)),
                underline: style.underline,
                strikethrough: style.strikethrough,
                h_align: style.h_align,
                numeric: kind,
                overwide: style.format.overwide(kind),
                v_align: style.v_align,
                wrap: style.wrap,
                fg: condition.and_then(|c| c.fg).or(style.fg),
                bg: condition.and_then(|c| c.bg).or(style.bg),
                font: style.font.clone(),
                size: style.size,
                borders: style.borders,
                is_merged: Merge::from_bool(merge_span.is_some() || is_covered),
                merge_span,
                is_filtered: RowFilter::from_bool(self.hidden_rows.contains(&row)),
                link: if is_covered {
                    None
                } else {
                    Self::link_in(&links, &self.index, at)
                },
            });
        }
        cells
    }

    /// The text an editor opens on at `at`. A cell a merge covers holds none.
    ///
    /// It takes the positions back from the stored lines, and the cross-sheet
    /// qualifiers from the stable id to the display name (`TRAME-228`,
    /// `trame-sheets`).
    pub(super) fn edit_text(&self, at: CellPos, lines: &SheetLines<'_>) -> String {
        if self.covered.contains(&at) {
            return String::new();
        }
        self.edit_bar_text(self.formula_display(&self.cell_raw(at), &self.active_sheet, lines))
            .into_string()
    }

    /// Every non-empty cell of grid column `col`, all rows, for an auto-fit
    /// (`TRAME-UI-128`). The viewport cache holds only the loaded window, so the
    /// canvas cannot measure a column whose content lies outside it.
    pub(super) fn column_content(&mut self, col: Pos<Col>) -> TrameOutcome {
        let indices = self.engine_indices();
        self.engine.compute_all_dirty(&indices);
        let cells = match Row::len(&self.index).last() {
            None => Vec::new(),
            Some(last) => self
                .pack_cells(CellRect::spanning(
                    CellPos::new(Pos::<Row>::ZERO, col),
                    CellPos::new(last, col),
                ))
                .into_iter()
                .filter(|cell| !cell.text.is_empty())
                .collect(),
        };
        TrameOutcome::display_only(vec![TrameEvent::ColumnContent { col, cells }])
    }
}
