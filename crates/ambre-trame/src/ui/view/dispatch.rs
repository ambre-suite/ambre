//! TrameView: the dispatch of an event from the Logic thread onto the grid
//! state and the chrome.

use super::*;

impl TrameView {
    /// Canvas-side reaction to a single [`TrameEvent`] (`trame-engine`, the
    /// update from the Logic thread). Exhaustive on purpose: a new variant must
    /// fail the build here rather than be dropped silently. Variants that only
    /// affect the DOM chrome (toasts, formatting toolbar, undo/redo enablement)
    /// are explicit no-ops. They are handled in the switchboard
    /// (`ambre-app`), not here.
    pub(crate) fn dispatch_trame(&mut self, te: TrameEvent) {
        match te {
            // The whole column an auto-fit asked for (`TRAME-UI-128`): measured
            // by the next paint, which owns the font context.
            TrameEvent::ColumnContent { col, cells } => {
                self.pending_column_fit = Some((col, cells));
                self.edit_dirty = true;
            }
            // Cell content batch: merge into the cache and flag data dirty. If a
            // scroll happens the same frame the strip path reads the refreshed
            // cache; otherwise plan_repaint promotes data_dirty to a Full repaint.
            TrameEvent::ViewportData { .. } => {
                self.window = WindowRead::Current;
                if let Some(follow) = self.state.on_viewport_data(te) {
                    self.pending_viewport.coalesce(follow);
                    self.viewport_changed = true;
                    self.needs_full = true;
                }
                #[cfg(target_arch = "wasm32")]
                self.publish_filter();
                self.data_dirty = true;
                // A batch may carry a newly-created merge whose span now covers
                // the active cell (for example the drag-end corner after a merge). Re-home
                // the cursor on the master so typing targets the top-left, not a
                // covered cell (which would reject the write as a conflict). Skip
                // while dragging/editing so an in-progress gesture is not disturbed.
                if !self.selecting_drag
                    && self.editor.is_none()
                    && self.state.snap_active_to_master()
                {
                    // A selection is lossless: the Logic thread resolves range
                    // commands against the cell it tracks. A dropped re-home
                    // would leave it pointing at a covered cell.
                    if let Err(SendError::Refused) =
                        self.send_command_lossless(self.set_active_cmd())
                    {
                        tracing::error!("Trame: the outbox is full, the merge re-home was dropped");
                    }
                    self.needs_full = true;
                }
            }
            // The active sheet may have changed (switch, or delete fallback
            // decided by the Logic thread); adopt it so edits target the right
            // sheet. The tab strip reads it from here (`UI-THREAD-003`). A
            // separate DataReset re-fetches the viewport.
            TrameEvent::SheetList {
                sheets,
                hidden,
                active,
                page,
                frozen,
                editing,
            } => {
                #[cfg(target_arch = "wasm32")]
                {
                    self.active_sheet.set(active.clone());
                    // The context panel shows the setup of the sheet shown.
                    let setup = Some(crate::ui::panel::ActiveSheet { page, frozen });
                    if self.sheet_setup.get_untracked() != setup {
                        self.sheet_setup.set(setup);
                    }
                }
                #[cfg(not(target_arch = "wasm32"))]
                let _ = (page, frozen);
                // A view is open on one sheet: the next sheet starts plain,
                // and its `FilterViews` answer says whether a view is open.
                if self.state.active_sheet != active {
                    self.state.view_open = crate::ui::data_tools::ViewOpen::Closed;
                    self.state.floating.clear();
                }
                let moved = self.state.active_sheet != active;
                self.state.active_sheet = active;
                self.state.active_name = sheets
                    .into_iter()
                    .chain(hidden)
                    .find(|tab| tab.id == self.state.active_sheet)
                    .map(|tab| tab.name);
                if moved {
                    self.leave_sheet_of_edit(editing);
                }
                self.needs_full = true;
            }
            // A rejected lifecycle op (for example deleting the last sheet). The chrome
            // toasts it; here we log it and announce it for a11y.
            TrameEvent::Error { refusal } => {
                let words = refusal.to_string();
                tracing::warn!("[UI] Trame rejected: {words}");
                self.text_input.announce(&words);
                // A refused move leaves the chart where it stood.
                self.state.floating.recall();
                self.needs_full = true;
            }
            // A peer moved the lines of the sheet: every later event names the
            // new ones (`TRAME-UI-282`).
            TrameEvent::LinesMoved {
                from,
                to,
                rows,
                cols,
            } => self.follow_lines(&crate::ui::grid::LinesMoved {
                from,
                to,
                rows,
                cols,
            }),
            // A peer deleted the cell an open session writes to
            // (`TRAME-UI-176`).
            TrameEvent::EditTargetGone { session, text } => self.keep_lost_edit(session, text),
            // The editor opened on an old text (`TRAME-UI-252`). The paint
            // flush settles it, once the buffer holds what was typed.
            TrameEvent::EditSeedStale { session, text } => {
                if let Some(seed) = self.seed.as_mut().filter(|s| s.session == session) {
                    seed.held = Some(text);
                    self.edit_dirty = true;
                }
            }
            // The notice is the chrome's to toast. Announcing it here too puts
            // it on the a11y path, which is the only surface a screen-reader
            // user has for it (`SCHEMA-003`).
            TrameEvent::UndecodableRecords => {
                tracing::warn!("[UI] Trame met a register it cannot decode");
                self.text_input.announce(ambre_commands::tr!(
                    "Some formatting in this workbook could not be read."
                ));
            }
            // Shared filter (`trame-shared-filter`): track the filtered column for the funnel
            // badge, and publish the flag the context menu reads. The
            // accompanying DataReset re-fetches the collapsed rows.
            TrameEvent::FilterApplied { col, .. } => {
                self.state.filtered_col = Some(col);
                #[cfg(target_arch = "wasm32")]
                self.filter_active.set(crate::chrome::SheetFilter::Filtered);
                self.needs_full = true;
            }
            TrameEvent::FilterCleared => {
                self.state.filtered_col = None;
                #[cfg(target_arch = "wasm32")]
                self.filter_active
                    .set(crate::chrome::SheetFilter::Unfiltered);
                self.needs_full = true;
            }
            // The charts and the pictures over the cells of the active sheet.
            TrameEvent::Floating(sheet) => {
                self.take_floating(*sheet);
            }
            // What a tool of `trame-tidy` would do, over the cells
            // (`TRAME-UI-416`).
            TrameEvent::Tidy(view) => {
                self.state.preview = crate::ui::tidy_preview::Preview::of(view.as_deref());
                self.needs_full = true;
            }
            TrameEvent::MediaShown { address, shown } => self.take_media(address, shown),
            // The views of a sheet: the header strips of the active sheet
            // take the grey ground while this reader has a view open
            // (`TRAME-UI-245`). The relay hands the same event to the bar.
            TrameEvent::FilterViews {
                sheet_id,
                active,
                temporary,
                ..
            } => {
                if sheet_id == self.state.active_sheet {
                    self.state.view_open = if active.is_some() || temporary.is_some() {
                        crate::ui::data_tools::ViewOpen::Open
                    } else {
                        crate::ui::data_tools::ViewOpen::Closed
                    };
                    self.needs_full = true;
                }
            }
            // Find & Replace (`trame-find-replace`): highlight the match set and jump the
            // active cell onto the focused match. That reuses the navigation path, so an
            // off-screen match scrolls into view. An empty set clears the highlight
            // without moving the cursor. The panel's counter is published here.
            TrameEvent::FindResult { matches, active } => {
                #[cfg(target_arch = "wasm32")]
                self.find.found(
                    active,
                    Len::<ambre_bus::app::find::Match>::of(matches.len()),
                );
                self.state.find_matches = matches.clone();
                self.needs_full = true;
                if let Some(i) = active
                    && let Some(&at) = i.to_index().and_then(|i| matches.get(i))
                {
                    self.nav_goto(at, ambre_commands::SelectionMode::Move);
                }
            }
            // Wholesale content change: a local snapshot restore (DataReset) or a
            // conditional-formatting rule change (CondFormatsUpdated,
            // `trame-cell-styles`). Both
            // invalidate the cache -- re-fetch the visible region, then full-repaint
            // with the result.
            // A change the Logic thread names cell by cell: re-fetch the part
            // of the window it covers, and nothing else (`TRAME-UI-184`).
            TrameEvent::CellsChanged { version, range } => {
                // The totals of the selection follow a cell it holds
                // (`TRAME-UI-251`).
                if self
                    .state
                    .selection
                    .rects()
                    .any(|held| held.overlaps(range))
                {
                    self.owe_selection_stats();
                }
                if let Some(cmd) = self.state.range_viewport_cmd(range, version) {
                    self.window = WindowRead::Stale;
                    self.pending_viewport.coalesce_cells(cmd);
                }
            }
            TrameEvent::DataReset | TrameEvent::CondFormatsUpdated { .. } => {
                self.needs_full = true;
                self.window = WindowRead::Stale;
                self.owe_selection_stats();
                // Queued rather than sent here, so the one flush below carries
                // it and re-offers it when the queue is full (`BUS-024`). A
                // dropped re-fetch would leave the cache showing the content
                // this event just invalidated.
                self.pending_viewport
                    .coalesce(self.state.scroll_viewport_cmd());
            }
            // Logic asks the canvas to adopt a selection it cannot derive locally.
            // An unmerge is the case: the freed cells stay selected, though the
            // span-defining merge is gone. Active cell collapses to the top-left
            // corner; the anchor sits at the bottom-right so the rectangle renders
            // whole. Mirror the active cell back to Logic and the input pipe.
            TrameEvent::SelectRange { rect } => {
                self.state.select_rect(rect);
                if let Some(scroll) = self.state.scroll_to_rect(rect) {
                    self.pending_viewport.coalesce(scroll);
                }
                self.needs_full = true;
                self.viewport_changed = true;
                if let Err(SendError::Refused) = self.send_command_lossless(self.set_active_cmd()) {
                    tracing::error!("Trame: the outbox is full, SelectRange dropped");
                }
                self.park_input_on(rect.top_left);
                self.announce_active();
            }
            // Interop export (`trame-import-export`): the Logic thread
            // serialized the file bytes; the UI Thread owns the DOM, so the
            // download is triggered here. No canvas state changes.
            TrameEvent::Interop(ambre_bus::interop::InteropAnswer::ExportReady {
                file, ..
            }) => {
                trigger_download(&file.filename, &file.data);
            }
            TrameEvent::Picture(ticket, picture) => {
                let answer = ambre_bus::PictureStep::Answered(ticket, picture);
                self.picture_steps.push(answer);
            }
            // Authoritative copy reply (`trame-clipboard`): the Logic thread
            // serialized the whole tracked selection from the document (no viewport
            // limit). Build the transport blob: TSV for cross-app `text/plain`,
            // and the postcard of the typed payload for the private Ambre type.
            // The HTML table gives the ownership token a carrier where the
            // browser refuses the `web ` types (`TRAME-UI-186`). Stash it in
            // memory for a full-fidelity same-tab paste. Mark it pending so the
            // host mirrors it to the OS clipboard next frame.
            TrameEvent::Clipboard(ticket, payload) => {
                let blob = ambre_bus::ClipboardBlob {
                    text: payload.to_tsv(),
                    html: Some(payload.to_html()),
                    ambre: postcard::to_allocvec(&payload)
                        .ok()
                        .map(ambre_core::Payload::<ambre_core::ClipboardBytes>::new),
                    form: ambre_core::PasteForm::Rich,
                };
                self.copies.answered(ticket, blob);
            }
            // Interop import finished (`trame-import-export`): the accompanying
            // DataReset already re-fetches the populated region, so this is purely
            // informational here (the chrome relay may toast it).
            TrameEvent::Interop(_) => {}
            // The reply to Fit to window: the grid frames the used range, and
            // an empty sheet moves nothing (`CHROME-278`, `ZOOM-009`).
            TrameEvent::UsedRange { range } => {
                if let Some(used) = range {
                    self.fit_to_window(used);
                }
            }
            TrameEvent::ContentEnd { from, mode, at } => self.go_to_content_end(from, mode, at),
            // The threads of the active sheet: the grid marks the cells that
            // hold an open one (`TRAME-UI-221`). The relay hands the same event
            // to the panel.
            TrameEvent::SheetComments(threads) => {
                self.state.on_sheet_comments(&threads);
                self.needs_full = true;
            }
            // The cells of the collaborators lie in the overlay, so the cells
            // are neither read nor drawn again (`TRAME-UI-019`).
            TrameEvent::RemoteCursors { cursors } => {
                self.state.colleagues.adopt(cursors, self.clock.now());
                self.edit_dirty = true;
            }
            // Chrome-only variants: surfaced as toasts / toolbar state / undo-redo
            // enablement by the switchboard (`ambre-app`). No canvas state
            // changes -- the cache is refreshed by the DataReset that accompanies
            // any of these that mutate content.
            // Whether the active cell draws the arrow of a list (`TRAME-UI-246`).
            // The relay hands the same events to the toolbar and the panel.
            TrameEvent::StyleApplied { list, .. }
            | TrameEvent::DataRules {
                list_arrow: list, ..
            } => {
                if self.state.list_arrow != list {
                    self.state.list_arrow = list;
                    self.needs_full = true;
                }
            }
            TrameEvent::MergeRejected { .. }
            | TrameEvent::MergeConflictDetected { .. }
            | TrameEvent::UndoState { .. }
            | TrameEvent::LocaleState { .. }
            | TrameEvent::SortComplete
            | TrameEvent::SortRange { .. }
            | TrameEvent::ColumnValues { .. }
            | TrameEvent::SelectionStats { .. }
            | TrameEvent::ReplaceDone { .. }
            | TrameEvent::PasteRejected
            | TrameEvent::FilterViewSaved { .. }
            | TrameEvent::CellList { .. }
            | TrameEvent::Pivots(_)
            | TrameEvent::PivotLabels(_)
            | TrameEvent::PivotProposed(_)
            | TrameEvent::Tidied(_)
            | TrameEvent::ValidationError { .. }
            | TrameEvent::ValidationWarning { .. }
            | TrameEvent::ProtectionDenied { .. }
            | TrameEvent::Names(_)
            | TrameEvent::NameUses { .. }
            | TrameEvent::PatternTried(_)
            | TrameEvent::ProtectionViolationWarning { .. } => {}
        }
    }
}
