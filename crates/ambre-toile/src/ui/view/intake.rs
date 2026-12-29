//! The intake of the events the Logic thread sends.

use super::*;

impl ToileView {
    // -- Event intake ----------------------------------------------------------

    /// Canvas-side reaction to one `ToileEvent`. Exhaustive: a new variant must
    /// fail the build here rather than be dropped silently.
    pub(super) fn dispatch(&mut self, ev: ToileEvent) {
        self.landing_heard(&ev);
        match ev {
            // The pixels behind an address this view asked for (`toile-media`).
            // They land in the store the render walk consults, and the next
            // frame paints the picture instead of the placeholder. A thumbnail
            // may make its picture worth sharpening, so the view chooses again
            // (`TOILE-IO-207`).
            ToileEvent::MediaDecoded {
                hash,
                size,
                pixels,
                resolution: MediaResolution::Thumbnail,
            } => {
                self.media_requested.remove(&hash);
                self.sharp.thumbnail_arrived(
                    hash,
                    render::DecodedImage { pixels, size },
                    &mut self.images,
                );
                self.data_dirty = true;
                self.needs_full = true;
                self.request_sharp_media();
            }
            // The stored file, in place of the thumbnail while the frame
            // still wants it (`TOILE-IO-035`).
            ToileEvent::MediaDecoded {
                hash,
                size,
                pixels,
                resolution: MediaResolution::Full,
            } => {
                if self.sharp.full_arrived(
                    hash,
                    render::DecodedImage { pixels, size },
                    &mut self.images,
                ) {
                    self.data_dirty = true;
                    self.needs_full = true;
                }
            }
            ToileEvent::ViewportData(dv) => {
                if dv.version < self.accepted_version {
                    return;
                }
                self.accepted_version = dv.version;
                self.display = dv;
                self.data_dirty = true;
                self.request_missing_media();
                // The recomputed frame now carries the committed transform, so drop
                // the optimistic post-release preview (`toile-tools`): the
                // real geometry takes over seamlessly, with no snap-back flicker.
                if self.gesture_commit_pending && !self.machine.is_active() {
                    self.gesture_overrides.clear();
                    self.gesture_commit_pending = false;
                    self.needs_full = true;
                }
            }
            // Authoritative copy reply (`toile-clipboard`): the Logic thread
            // built a self-contained, id-free snapshot of the selection from the
            // whole board (no viewport limit). Stash it in memory for a
            // full-fidelity same-tab paste and mark it pending so the host mirrors
            // it to the OS clipboard next frame. Paste into a foreign app is out of
            // MVP, so the `text/plain` mirror is empty (the private Ambre bytes
            // carry it all).
            ToileEvent::Clipboard(ticket, payload) => {
                let blob = ambre_bus::ClipboardBlob {
                    text: String::new(),
                    html: None,
                    ambre: postcard::to_allocvec(&payload)
                        .ok()
                        .map(ambre_core::Payload::<ambre_core::ClipboardBytes>::new),
                    form: ambre_core::PasteForm::Rich,
                };
                if let Some(ticket) = ticket {
                    self.copies.answered(ticket, blob);
                }
            }
            // The looks of a text pasted into the editor. One that closed
            // meanwhile kept the plain letters.
            ToileEvent::PastedText(token, body) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.pasted_looks(token, body);
                    self.edit_dirty = true;
                }
            }
            // A Sticky / Text tool just created an element: capture its id so the
            // inline editor opens on it once its `DisplayViewport` lands
            // (`toile-text-editing`).
            ToileEvent::ElementCreated { id, correlate } => {
                self.claim_pasted(&id, correlate);
                if correlate.is_some_and(|token| self.edit_open_on_create == Some(token)) {
                    self.edit_open_on_create = None;
                    self.edit_pending_open = Some(id);
                } else if correlate.is_some() && correlate == self.select_on_create {
                    self.select_on_create = None;
                    self.arrows.clear();
                    self.selection = vec![id];
                    self.overlay_dirty = true;
                }
            }
            ToileEvent::ConnectorCreated(id) => {
                if std::mem::take(&mut self.select_new_arrow) {
                    self.selection.clear();
                    self.arrows = vec![id];
                    self.overlay_dirty = true;
                }
            }
            // The user works on the new slide next. So it is selected, and it
            // comes to the middle of the view at the zoom it has.
            ToileEvent::SlideAdded(id) => {
                self.selection = vec![id.clone()];
                self.arrows.clear();
                self.recentre_on(id);
            }
            // Find results (`toile-find`): stash the highlight set, and request
            // the focus element's geometry so the camera can recenter on it.
            // The reply may concern an off-screen match absent from `display`.
            // The panel's counter and step origin are published here.
            ToileEvent::FindResults(fr) => {
                #[cfg(target_arch = "wasm32")]
                self.find.found(&fr);
                self.find_hits = fr.hits;
                self.find_focus = fr.focus.clone();
                if let Some(focus) = fr.focus {
                    self.pending_find_focus = Some(focus.clone());
                    self.send_edit(ToileCommand::RequestSelectionStats {
                        ids: vec![focus],
                        kind: StatsRequestKind::FindFocus,
                    });
                }
                self.needs_full = true;
            }
            // A `SelectionStats` reply names the request it answers
            // (`TOILE-UI-108`). A band refresh never consumes a pending fit,
            // and a fit never centres on a find focus.
            ToileEvent::SelectionStats(stats) => match stats.kind {
                // A pending Fit / Zoom-to-selection consumes the reply and frames
                // the returned bounds (`toile-viewport`).
                StatsRequestKind::Fit => {
                    if std::mem::take(&mut self.pending_fit)
                        && let Some(bounds) = stats.bounds
                    {
                        // A fit lands clear of the palette and the selection
                        // bar the board shows over the canvas, as the chrome
                        // last measured them (`ZOOM-011`).
                        let clear = self.fit_clearance();
                        self.cam
                            .fit_bounds_clear_of(bounds, super::viewport::FIT_PAD, clear);
                        self.needs_full = true;
                        self.queue_viewport();
                    }
                }
                // A find step recenters on its focus element, possibly off-screen
                // (`toile-find`).
                StatsRequestKind::FindFocus => {
                    if self.pending_find_focus.take().is_some()
                        && let Some(bounds) = stats.bounds
                    {
                        self.cam.center = bounds.center();
                        self.needs_full = true;
                        self.queue_viewport();
                    }
                }
                // A thread the panel opened (`TOILE-UI-309`), and a slide just
                // added, come to the middle of the view.
                StatsRequestKind::Recentre => {
                    if self.pending_recentre.take().is_some()
                        && let Some(bounds) = stats.bounds
                    {
                        self.cam.center = bounds.center();
                        self.needs_full = true;
                        self.queue_viewport();
                    }
                }
                // The status bar mirrors the band replies in the shell; the
                // view does nothing with them.
                StatsRequestKind::Band | StatsRequestKind::BoardCount => {}
            },
            // Full display data of the selection, off-screen included
            // (`TOILE-UI-070`, `TOILE-UI-134`): cache it for the menu scope, the
            // style surfaces and the inline editor.
            ToileEvent::SelectionData {
                mut elements,
                framed,
                missing,
                own,
                texts,
            } => {
                // An element a peer deleted leaves the selection, so no later
                // command names it (`TOILE-UI-385`).
                super::tool::drop_missing(&mut self.selection, &missing);
                self.drop_lost_editor(&missing);
                // The frame whose title is under edit is not selected: its
                // data is the editor's alone (`TOILE-UI-390`).
                if let Some(frame) = self
                    .editor
                    .as_ref()
                    .and_then(|ed| ed.target().frame_title())
                    && !self.selection.contains(frame)
                    && let Some(at) = elements.iter().position(|e| &e.id == frame)
                {
                    self.edit_frame = Some(elements.remove(at));
                }
                // The lock of the lone selected element is part of its words,
                // so a change of it is heard (`TOILE-UI-537`).
                let relocked = matches!(
                    (&self.selection_data[..], &elements[..]),
                    ([was], [now]) if was.id == now.id && was.locked != now.locked
                );
                self.selection_data = elements;
                self.selection_framed = framed;
                self.selection_own = own;
                self.selection_texts = texts;
                self.needs_full = true;
                if std::mem::take(&mut self.announce_next_data) || relocked {
                    self.announce_selection();
                }
            }
            // Arrows the board lost. A selected arrow leaves the selection and
            // a caption editor on one closes; an arrow merely culled from the
            // frame keeps both (`TOILE-UI-386`, `TOILE-UI-388`).
            ToileEvent::ArrowsGone(gone) => {
                let held = self.arrows.len();
                self.arrows.retain(|c| !gone.contains(c));
                if self.arrows.len() < held {
                    self.arrow_drag = None;
                    self.needs_full = true;
                }
                self.drop_lost_caption_editor(&gone);
            }
            ToileEvent::NoteSplit(notes) => self.claim_split(notes),
            ToileEvent::Copied(copies) => self.claim_copies(copies),
            ToileEvent::Regrouped { from, into } => self.claim_regrouped(&from, into),
            // Every element id on the board, for select-all (`TOILE-UI-033`).
            ToileEvent::BoardIds(ids) => {
                if std::mem::take(&mut self.select_all_pending) {
                    self.arrows.clear();
                    self.selection = ids;
                    self.overlay_dirty = true;
                }
            }
            // The selection's data may now be stale: its lock, its box, its
            // frame. `update` asks again once (`TOILE-UI-384`).
            ToileEvent::BoardChanged => {
                // The pictures of the slides may show what changed: draw
                // them again once the board settles (`TOILE-UI-495`).
                self.picture_clock.arm(self.frame_now);
                self.selection_stale = !self.selection.is_empty();
                self.board_count_stale = self.selection.is_empty();
                // The deck panel and the frames section list the frames, their
                // names and their items (`TOILE-FEAT-098`, `CHROME-251`).
                self.reread_frames();
                // The frame under a title editor may have moved or gone: ask
                // again, so a peer's delete closes the editor (`TOILE-UI-390`).
                if let Some(frame) = self
                    .editor
                    .as_ref()
                    .and_then(|ed| ed.target().frame_title())
                    .cloned()
                {
                    self.send_edit(ToileCommand::RequestSelectionData { ids: vec![frame] });
                }
            }
            // Remote presence (`toile-presence`): adopt the whole live set, so
            // the overlay drops a peer absent from it with no departure signal
            // (`PRESENCE-009`, `TOILE-UI-075`). The sender's canonical `Id<User>`
            // keys each entry (spoof-proof, `TOILE-177`).
            ToileEvent::PeerPresence(peers) => {
                self.presence.adopt(peers, self.frame_now);
                self.data_dirty = true;
            }
            ToileEvent::Error(
                e @ (ToileError::NoFrameToPresent
                | ToileError::PictureNotCopied
                | ToileError::PictureTooLarge
                | ToileError::PictureNotStored
                | ToileError::BooleanEmpty
                | ToileError::NoOverlap),
            ) => {
                self.notices.publish(ambre_commands::shown(match e {
                    ToileError::PictureNotCopied => &super::driver::PICTURE_NOT_COPIED,
                    ToileError::PictureTooLarge => &super::driver::PICTURE_TOO_LARGE,
                    ToileError::PictureNotStored => &super::driver::PICTURE_NOT_STORED,
                    ToileError::BooleanEmpty => &super::driver::NOTHING_LEFT,
                    ToileError::NoOverlap => &super::driver::NO_OVERLAP,
                    _ => &super::driver::NO_FRAME_TO_PRESENT,
                }));
            }
            ToileEvent::Error(e) => {
                tracing::warn!("Toile rejected: {e}");
                self.notice_refused_edit(&e);
                self.notice_refused_paste(&e);
                // A rejected transform never yields a new frame; drop the
                // optimistic preview so the object reverts to its real (unchanged)
                // geometry.
                if self.gesture_commit_pending {
                    self.gesture_overrides.clear();
                    self.gesture_commit_pending = false;
                    self.needs_full = true;
                }
            }
            // A slide change (`toile-presentation`): start
            // a transition that glides the camera to the active frame and Smart
            // Animates its content. The camera target is the fitted frame rect; a
            // slide with no resolvable frame keeps the camera where it is
            // (index-only move). Advanced each `plan_repaint` against the frame
            // clock.
            ToileEvent::SlideChanged(change) => {
                self.show_at = change.position;
                self.show_geo.from = self.show_geo.frame.take();
                self.show_geo.frame = change.to_rect;
                self.show_geo.deck.clone_from(&change.deck);
                self.ask_stage_pictures();
                let cam_from = self.cam;
                // The length rides the event: the deck's own `transition_ms`,
                // read off the document by the Logic thread (`TOILE-FEAT-028`).
                // Reduced motion cuts to the slide (`TOILE-UI-474`).
                #[cfg(target_arch = "wasm32")]
                {
                    self.motion = self.deck.motion.get_untracked();
                }
                let dur = self.motion.transition(change.transition);
                // The show fits the frame edge to edge: the letterbox is the
                // margin, and no neighbour shows in it (`TOILE-UI-470`).
                let pad = if self.present.is_presenting() {
                    0.0
                } else {
                    super::viewport::FIT_PAD
                };
                let (to_center, to_zoom) = change
                    .to_rect
                    .and_then(|r| self.cam.fit_target(r, pad))
                    .unwrap_or((self.cam.center, self.cam.zoom));
                self.transition = Some(Transition::new(
                    cam_from,
                    to_center,
                    to_zoom,
                    change.from,
                    change.to,
                    dur,
                ));
                self.needs_full = true;
            }
            // Present (focus) mode toggled (`toile-presentation`): the
            // content pass hides the grid while `present`. Leaving it drops any
            // in-flight transition so the board returns to its plain camera +
            // full-opacity content. The mode is published for the presenter
            // panel and the editing surfaces.
            ToileEvent::PresentModeChanged(mode) => {
                #[cfg(target_arch = "wasm32")]
                self.present_mode.set(mode);
                self.present = mode;
                self.show.reset();
                *self.show_geo = Default::default();
                if mode.is_presenting() {
                    self.leave_editing();
                    // The presenter view lists the slides the show plays
                    // (`TOILE-UI-487`).
                    self.read_show_deck();
                } else {
                    self.transition = None;
                    self.anim_overrides.clear();
                }
                self.needs_full = true;
            }
            // A local reaction changed the count (`toile-reactions`).
            // The count rides in `DisplayViewport.reactions`, derived on the
            // Logic thread, so the view requests a fresh viewport for the
            // current camera. The resulting `ViewportData` carries the updated
            // badges. (Remote reactions already push a fresh `ViewportData`
            // via `apply_remote`.)
            ToileEvent::ReactionsUpdated(_) => self.queue_viewport(),
            // "Follow presenter" role changes (`toile-presentation`) are
            // chrome-panel state, not camera-pass state: the presenter panel
            // reflects them via its own signals. The WebGPU view has nothing to
            // repaint for these.
            ToileEvent::PresentBroadcastChanged(_)
            | ToileEvent::LiveStartChanged(_)
            | ToileEvent::FollowingChanged(_) => {}
            // An arrow lost an end (`TOILE-044`). It is not painted any more
            // (`TOILE-166`), so the board itself cannot show it. The shell
            // raises the notice from this same event.
            ToileEvent::DanglingConnector(_) | ToileEvent::UndoState { .. } => {}
            // A foreign-file import landed (`toile-import-export`). The
            // accompanying `ViewportData` already triggered the repaint; log the
            // lossy-import summary so a dropped construct is visible in
            // diagnostics. UI toasts are the app shell's job.
            ToileEvent::Interop(InteropAnswer::ImportCompleted { report }) => {
                tracing::info!("Toile import: {:?}", report.entries());
            }
            // A slice landed; its `ViewportData` repaints, and the shell draws
            // the bar.
            ToileEvent::Interop(InteropAnswer::Progress(_)) => {}
            ToileEvent::Interop(InteropAnswer::Failed(failure)) => {
                tracing::warn!("Toile conversion failed: {:?}", failure);
            }
            // A thread changed (`toile-comments`). The pins ride the display
            // viewport, so ask for a fresh one. The panel holds no state of its
            // own, so re-read the list and the thread it shows
            // (`TOILE-UI-310`).
            ToileEvent::CommentsUpdated(thread) => {
                self.queue_viewport();
                self.reread_comments(&thread);
            }
            // A thread takes the focus (`toile-comments`): the comment tool
            // just dropped it, or a click landed on its pin. Open the panel on
            // it (`TOILE-UI-082`, `TOILE-UI-307`).
            ToileEvent::CommentThreadOpened(thread) => self.open_thread(thread),
            // The board-wide list, and one whole thread: the answers to a
            // `ReadComments`. Both go straight to the panel's signals, which are
            // the panel's only source (`TOILE-UI-023`).
            ToileEvent::CommentList(list) => self.publish_comment_list(list),
            ToileEvent::CommentThreadData(thread) => self.publish_comment_thread(thread),
            // The board's frames: the answer to a `ReadDeck`. Straight to the
            // deck panel's signals, its only source (`TOILE-FEAT-026`).
            ToileEvent::DeckData(view) => {
                self.picture_deck(&view);
                self.publish_deck(*view);
            }
            // A picture of a slide, the answer to a `PictureSlides`
            // (`TOILE-UI-495`). Straight to the signals the chrome draws.
            ToileEvent::SlidePicture {
                frame,
                size,
                theme,
                png,
            } => {
                self.publish_slide_picture(&frame, (size, theme), png);
            }
            // The deck moved under this viewer (`toile-presentation`): a write,
            // a history step, a remote delta or a deleted frame. Re-read what
            // the panel shows; it keeps no answer of its own.
            ToileEvent::DeckChanged => self.reread_deck(),
            // The note on screen moved under this viewer (`TOILE-UI-316`). The
            // presenter panel is chrome, and the shell mirrors the body into
            // its signal; the board itself draws no note.
            // The notes of the frame the context panel shows, read when it was
            // selected and again on a write this viewer did not make
            // (`TOILE-UI-491`).
            ToileEvent::NotesChanged { frame, notes } => self.publish_frame_notes(frame, notes),
            // An export produced a file (`toile-import-export`). The Logic
            // thread holds the board and serialized the bytes; the UI thread
            // owns the DOM, so this arm triggers the download (`TOILE-IO-085`).
            // Nothing on the board changed.
            ToileEvent::Interop(InteropAnswer::ExportReady { file, report }) => {
                // What the file could not express (`TOILE-IO-025`). The board
                // is unchanged; the shell tells the user what left it behind.
                if !report.is_lossless() {
                    tracing::warn!("Toile: the export left out {:?}", report.entries());
                }
                trigger_download(&file.filename, &file.data);
            }
            // Both schema notices are the chrome's to surface (`notify_event`):
            // the canvas has nothing to repaint for either. The board never
            // applied a refused register, so the pixels on screen are already
            // correct. The walk drew an unreadable register with the default
            // style, and redrawing it would produce the same pixels again.
            ToileEvent::DocumentRefused(refusal) => {
                tracing::warn!("Toile: document refused: {refusal:?}");
            }
            ToileEvent::UndecodableRecords => {
                tracing::warn!("Toile: a register could not be decoded");
            }
        }
    }
}
