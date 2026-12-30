//! The command dispatcher, undo and redo, the selection aggregates and the
//! plumbing that turns a write into an outcome.
//!
//! **Phase 0 scope.** Element / connector / stroke lifecycle, z-order, groups
//! frame membership, local undo/redo, clipboard
//! selection stats, viewport-culled `DisplayViewport` derivation, and
//! the remote-apply / snapshot paths. Rich text (`EditText`, blocked on Prose's
//! shared `TextDelta`), find and nested-doc editing are subsequent slices; every
//! command handled here is complete.

use ambre_bus::interop::{Direction, InteropAnswer, InteropError, InteropRequest};
use ambre_core::crdt::CrdtName as _;
use ambre_core::hash::HashSet;
use ambre_core::id::{Connector, Element, Frame, Id};
use ambre_core::{Count, HistoryStep};
use kurbo::Rect;
use loro::{ExportMode, LoroValue, VersionVector};

use super::layout_solve::Settled;
use super::{Root, ToileState, codec, elements, import};
use crate::logic::command::{
    SelectionStats, StatsRequestKind, ToileCommand, ToileError, ToileEvent, ToileOutcome,
};
use crate::logic::document::values::ElementKind;
use crate::message::MediaResolution;
use crate::message::{Elements, ToileExport, ToileImport, ToileImportFormat};

impl ToileState {
    // -- command dispatch ------------------------------------------------------

    /// Handle a UI command and return a typed outcome.
    ///
    /// Any command that produced a CRDT delta also moved the undo history, so the chrome's Undo/Redo affordances must be refreshed
    /// (`UNDO-006`). Undo and Redo already append their own `UndoState`; skip
    /// the duplicate.
    /// A command that wrote also announces [`BoardChanged`](ToileEvent::BoardChanged),
    /// ahead of that refresh.
    ///
    /// A command that writes or reads the board waits for a running import to
    /// land whole first (`TOILE-IO-028`). Its delta then carries the rest of
    /// the import, and the import stays one undo step. A camera move does not
    /// wait.
    pub fn handle_command(&mut self, cmd: ToileCommand) -> ToileOutcome {
        let landed = if waits_for_import(&cmd) {
            self.finish_running_import()
        } else {
            Vec::new()
        };
        let outcome = self.dispatch_command(cmd);
        self.answer(landed, outcome)
    }

    /// `outcome`, with what the write moved around it, and after `landed`, what
    /// a running import told before.
    pub(super) fn answer(
        &mut self,
        landed: Vec<ToileEvent>,
        mut outcome: ToileOutcome,
    ) -> ToileOutcome {
        if self.wrote_elements() && self.settle_layouts() == Settled::Moved {
            for event in &mut outcome.display {
                if matches!(event, ToileEvent::ViewportData(_)) {
                    *event = self.viewport_event();
                }
            }
        }
        // A local command keeps the caches in step itself, so what its commits
        // noted is dropped here. The set would otherwise grow with every edit
        // until the next refresh, and that refresh would pay for it.
        self.forget_touched();
        if !landed.is_empty() {
            outcome.display.splice(0..0, landed);
            if outcome.update.is_none() {
                outcome.update = self.flush_delta();
            }
        }
        // First, so the undo state stays the answer's last event (`UNDO-006`).
        if let Some(gone) = self.arrows_gone() {
            outcome.display.insert(0, gone);
        }
        self.announce_write(outcome)
    }

    /// Land a running import whole, now, and answer its last delta
    /// (`TOILE-IO-028`). For the exports the Logic thread serves itself, which
    /// never reach [`handle_command`](Self::handle_command).
    pub fn settle(&mut self) -> ToileOutcome {
        let mut display = self.finish_running_import();
        display.extend(self.arrows_gone());
        let outcome = self.emit_with_update(display);
        self.announce_write(outcome)
    }

    /// Append [`BoardChanged`](ToileEvent::BoardChanged) and the undo state to
    /// an outcome that wrote the board.
    pub(super) fn announce_write(&self, mut outcome: ToileOutcome) -> ToileOutcome {
        if outcome.update.is_none() {
            return outcome;
        }
        match outcome.display.pop() {
            Some(last @ ToileEvent::UndoState { .. }) => {
                outcome.display.push(ToileEvent::BoardChanged);
                outcome.display.push(last);
            }
            last => {
                outcome.display.extend(last);
                outcome.display.push(ToileEvent::BoardChanged);
                outcome.display.push(self.undo_state_event());
            }
        }
        outcome
    }

    /// Execute one command and return its raw outcome, before the central
    /// [`UndoState`](ToileEvent::UndoState) refresh applied by
    /// [`handle_command`](Self::handle_command).
    fn dispatch_command(&mut self, cmd: ToileCommand) -> ToileOutcome {
        match cmd {
            ToileCommand::CreateElement {
                kind,
                at,
                size,
                content,
                fill,
                correlate,
            } => self.create_element(kind, at, size, content, fill, correlate),
            ToileCommand::MoveElements { ids, delta } => self.move_elements(&ids, delta),
            ToileCommand::AlignElements { ids, op } => self.align_elements(&ids, op),
            ToileCommand::ResizeElement { id, new } => self.resize_element(&id, new),
            ToileCommand::RotateElement { id, radians } => self.rotate_element(&id, radians),
            ToileCommand::PlaceElement { id, field } => self.place_element(&id, field),
            ToileCommand::RestyleElements { ids, edits } => self.restyle_elements(&ids, &edits),
            ToileCommand::DeleteElements { ids } => self.delete_elements(&ids),
            ToileCommand::CutElements { ids } => self.cut_elements(&ids),
            ToileCommand::SetText { id, base, text } => self.set_text(&id, &base, &text),
            ToileCommand::FormatText { ids, edit } => self.format_text(&ids, &edit),
            ToileCommand::SwitchText { ids, edit } => self.switch_text(&ids, &edit),
            ToileCommand::LockElements { ids, lock } => self.lock_elements(&ids, lock),
            ToileCommand::ReorderAll { nodes, to } => self.reorder(&nodes, to),
            ToileCommand::GroupElements { ids } => self.group_elements(&ids),
            ToileCommand::UngroupElements { groups } => self.ungroup_elements(&groups),
            ToileCommand::SetFrameChildren { frame, add, remove } => {
                self.set_frame_children(&frame, &add, &remove)
            }
            ToileCommand::RemoveFromFrames { ids } => self.remove_from_frames(&ids),
            ToileCommand::RenameFrame { frame, name } => self.rename_frame(&frame, &name),
            ToileCommand::SetDocumentLocale { locale } => self.set_document_locale(&locale),
            ToileCommand::SeedDocumentLocale { locale } => self.seed_document_locale(&locale),
            ToileCommand::SeedNewDocument => self.seed_new_document(),
            ToileCommand::EditBoard(edit) => self.edit_board(edit),
            ToileCommand::SetSlideOrder { order } => self.set_slide_order(&order),
            ToileCommand::AddSlide { near, at, format } => {
                self.add_slide(near.as_ref(), at, format)
            }
            ToileCommand::DrawShape {
                shape,
                area,
                correlate,
            } => self.draw_shape(shape, area, correlate),
            ToileCommand::DrawFrame { area, correlate } => self.draw_frame(area, correlate),
            ToileCommand::NextSlide => self.next_slide(),
            ToileCommand::PrevSlide => self.prev_slide(),
            ToileCommand::GotoSlide(idx) => self.goto_slide(idx),
            ToileCommand::EnterPresent => self.enter_present(),
            ToileCommand::EnterPresentAt(frame) => self.enter_present_at(&frame),
            ToileCommand::ExitPresent => self.exit_present(),
            ToileCommand::SetPresentBroadcast(on) => self.set_present_broadcast(on),
            ToileCommand::SetLiveStart(live) => self.set_live_start(live),
            ToileCommand::FollowPresenter(who) => self.follow_presenter(who),
            ToileCommand::EditNotes { frame, base, delta } => {
                self.edit_notes(&frame, &base, &delta)
            }
            ToileCommand::EditChart { id, write } => self.edit_chart(&id, write),
            ToileCommand::EditLayout { frame, edit } => self.edit_layout(&frame, edit),
            ToileCommand::StepInLayout { id, step } => self.step_in_layout(&id, step),
            ToileCommand::ToggleReaction { targets, kind } => self.toggle_reaction(&targets, kind),
            ToileCommand::CreateComment { anchor, body, ts } => {
                self.create_comment(&anchor, &body, ts)
            }
            ToileCommand::ReplyComment { thread, body, ts } => {
                self.reply_comment(&thread, &body, ts)
            }
            ToileCommand::EditComment {
                thread,
                message,
                delta,
                ts,
            } => self.edit_comment(&thread, message, &delta, ts),
            ToileCommand::ResolveThread { thread, state } => self.resolve_thread(&thread, state),
            ToileCommand::ReadComments { thread } => self.read_comments(thread.as_ref()),
            ToileCommand::BooleanOp { op, ids, correlate } => self.boolean_op(op, &ids, correlate),
            ToileCommand::ReadDeck => self.read_deck(),
            ToileCommand::WatchNotes(id) => self.watch_notes(id.as_ref()),
            // The Logic thread's registry serves it: the page walk needs the
            // base font faces it holds, and the converter thread rasterizes.
            // A caller driving the state directly gets no picture.
            ToileCommand::PictureSlides { .. } => ToileOutcome::display_only(Vec::new()),
            // One answer per address the document resolves. An address it does
            // not carry earns no answer, so the element keeps the placeholder it
            // already paints (`toile-media`).
            ToileCommand::RequestMedia {
                hashes,
                resolution: MediaResolution::Thumbnail,
            } => ToileOutcome::display_only(
                hashes
                    .iter()
                    .filter_map(|h| {
                        self.decoded_thumbnail(h)
                            .map(|decoded| ToileEvent::MediaDecoded {
                                hash: h.clone(),
                                size: decoded.size,
                                pixels: decoded.pixels,
                                resolution: MediaResolution::Thumbnail,
                            })
                    })
                    .collect(),
            ),
            // The stored file, fetched and decoded off this thread
            // (`TOILE-IO-208`).
            ToileCommand::RequestMedia {
                hashes,
                resolution: MediaResolution::Full,
            } => self.request_full(&hashes),
            ToileCommand::Undo => self.apply_history(HistoryStep::Undo),
            ToileCommand::Redo => self.apply_history(HistoryStep::Redo),
            ToileCommand::CreateConnector {
                from,
                from_anch,
                to,
                to_anch,
                path_type,
                arrows,
            } => self.create_connector(from, from_anch, to, to_anch, path_type, arrows),
            ToileCommand::RetargetConnector {
                id,
                endpoint,
                to,
                anch,
            } => self.retarget_connector(id, endpoint, to, anch),
            ToileCommand::DeleteNodes { nodes } => self.delete_nodes(nodes),
            ToileCommand::SetLink { id, link } => self.set_link(&id, link),
            ToileCommand::RestyleConnectors { ids, edits } => self.restyle_connectors(&ids, &edits),
            ToileCommand::EditWires { ids, edit } => self.edit_wires(&ids, edit),
            ToileCommand::SetConnectorLabel { id, base, text } => {
                self.set_connector_label(id, &base, &text)
            }
            ToileCommand::CommitStroke { points, style } => self.commit_stroke(points, style),
            ToileCommand::CopyElements { ids, ticket } => self.copy_elements(&ids, ticket),
            // The markup module reads it, so the file jobs serve it. A module
            // that did not load leaves the plain letters.
            ToileCommand::ReadPastedText { .. } => ToileOutcome::display_only(Vec::new()),
            // A page waits on the markup module, so the file jobs serve it.
            // What reaches here holds its letters alone.
            ToileCommand::PasteForeign {
                content,
                at,
                correlate,
            } => self.paste_unconverted(
                content,
                at,
                correlate,
                ambre_core::StopCause::ConverterUnavailable,
            ),
            ToileCommand::SplitNote { id } => self.split_note(&id),
            ToileCommand::PasteElements { payload, at } => self.paste_elements(payload, at),
            ToileCommand::DuplicateElements { ids, delta } => self.duplicate_elements(&ids, delta),
            ToileCommand::Find {
                query,
                from,
                direction,
            } => self.find(query.as_ref(), from.as_ref(), direction),
            ToileCommand::RequestSelectionStats { ids, kind } => self.selection_stats(&ids, kind),
            ToileCommand::RequestSelectionData { ids } => self.selection_data(&ids),
            ToileCommand::RequestBoardIds => self.board_ids(),
            // A file past the bound of a file is refused before any work
            // (`INTEROP-029`).
            ToileCommand::Interop(InteropRequest::Import(ToileImport { ref data, .. }))
                if data.len() > ambre_convert::FILE_MAX_SIZE =>
            {
                Self::interop_failed(Direction::Import, InteropError::TooLarge(data.len()))
            }
            ToileCommand::Interop(InteropRequest::Import(ToileImport { format, data, at })) => {
                match format {
                    ToileImportFormat::Svg => {
                        // The images module read the file first
                        // (`handle_file_converted`). A caller that reaches this
                        // arm with nothing read is answered by name.
                        let _ = data;
                        let read = match self.converted.take() {
                            Some(import::ConvertedFile::Drawing(read)) => read,
                            _ => Err(InteropError::Stopped(
                                ambre_core::StopCause::ConverterUnavailable,
                            )),
                        };
                        self.import_svg_drawing(read, at)
                    }
                    // A WebP picture arrives decoded by the images module
                    // (`handle_file_converted`) and lands as PNG; any other
                    // picture is read here, as it came.
                    ToileImportFormat::Image(_) => match self.converted.take() {
                        Some(import::ConvertedFile::Picture(Ok(pixels))) => {
                            match crate::logic::interop::png_of(&pixels) {
                                Ok(png) => self.import_image_bytes(&png, at),
                                Err(e) => Self::interop_failed(Direction::Import, e.interop()),
                            }
                        }
                        Some(import::ConvertedFile::Picture(Err(error))) => {
                            Self::interop_failed(Direction::Import, error)
                        }
                        _ => self.import_image_bytes(&data, at),
                    },
                    // The boards module read the export first
                    // (`handle_conversion`), as it reads an SVG file.
                    ToileImportFormat::Board => {
                        let read = match self.converted.take() {
                            Some(import::ConvertedFile::Board(read)) => read,
                            _ => Err(InteropError::Stopped(
                                ambre_core::StopCause::ConverterUnavailable,
                            )),
                        };
                        self.import_board_file(read, at)
                    }
                    // The Office module read the deck first
                    // (`handle_conversion`), as the images module reads an
                    // SVG drawing. A PowerPoint file and an OpenDocument
                    // presentation answer one deck, and one map lays both.
                    ToileImportFormat::Pptx | ToileImportFormat::Odp => {
                        let _ = data;
                        let read = match self.converted.take() {
                            Some(import::ConvertedFile::Deck(read)) => read,
                            _ => Err(InteropError::Stopped(
                                ambre_core::StopCause::ConverterUnavailable,
                            )),
                        };
                        let file = match format {
                            ToileImportFormat::Odp => ambre_bus::interop::FileFormat::Odp,
                            _ => ambre_bus::interop::FileFormat::Pptx,
                        };
                        self.import_deck_file(read, file, at)
                    }
                }
            }
            ToileCommand::Interop(InteropRequest::Export(format)) => match format {
                // The Logic thread serves both with its base faces. A board with
                // a chart, whose letters need them, answers a refusal here.
                ToileExport::Svg => self.export_svg_document(None),
                // The page leaves the boundary on this gesture alone, never as
                // a side effect of another export (`TOILE-IO-096`).
                ToileExport::Showcase => self.export_showcase_document(None),
                // Served by the Logic thread, which holds the base font faces
                // the render walk needs (`toile-pdf-export`, `TOILE-IO-029`).
                // Its dispatcher intercepts the command before the document
                // lookup. Only a caller driving `ToileState` directly therefore
                // lands here, and this arm answers rather than falling silent.
                ToileExport::Pdf => Self::interop_failed(
                    Direction::Export,
                    InteropError::Stopped(ambre_core::StopCause::Misrouted),
                ),
                // The writer runs in the Office module, which reaches the board
                // through `handle_conversion` alone, on the converter thread. A caller driving the
                // state without a module lands here, and learns why.
                ToileExport::Pptx => Self::interop_failed(
                    Direction::Export,
                    InteropError::Stopped(ambre_core::StopCause::Misrouted),
                ),
                // Served by the Logic thread for a different reason: the
                // container's header carries the document's identity, which a
                // board does not know (`ambre-spec-docfile.md`). A silent arm
                // is indistinguishable from a gesture that never arrived.
                // Served by the Logic thread too: the page walk needs the
                // base font faces, and the converter thread rasterizes it
                // (`TOILE-IO-017`).
                ToileExport::Png(_) => Self::interop_failed(
                    Direction::Export,
                    InteropError::Stopped(ambre_core::StopCause::Misrouted),
                ),
                ToileExport::Picture(picture) => super::chart_picture::picture_stopped(
                    picture.to,
                    ambre_core::StopCause::Misrouted,
                ),
                ToileExport::Ambre | ToileExport::AmbreSealed { .. } => Self::interop_failed(
                    Direction::Export,
                    InteropError::Stopped(ambre_core::StopCause::Misrouted),
                ),
            },
            ToileCommand::SetViewport(vp) => {
                self.viewport = vp;
                self.viewport_version = self.viewport_version.next();
                ToileOutcome::display_only(vec![self.viewport_event()])
            }
            ToileCommand::Presence { payload, now } => self.broadcast_presence(&payload, now),
        }
    }
}

impl ToileState {
    // -- undo / redo --------------------------------------------------

    /// Apply one undo or redo step. The history writes the inverse ops. The
    /// commit lands them under the replay origin, so they record no step. This
    /// method then refreshes the caches of what the step wrote and broadcasts
    /// the delta like any structural edit. A no-op (empty stack) only reports availability.
    fn apply_history(&mut self, step: HistoryStep) -> ToileOutcome {
        self.replay(|state| {
            match state.history.write(&state.doc, step) {
                ambre_crdt::history::Replayed::Nothing => return None,
                ambre_crdt::history::Replayed::Step => {}
            }
            state
                .doc
                .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Recorded.as_str());
            state.doc.commit();
            Some(())
        })
        .map_or_else(
            || ToileOutcome::display_only(Vec::new()),
            |(outcome, ())| outcome,
        )
    }

    /// Run `write`, which commits a step the caches know nothing of, then bring
    /// them in step and answer its events. `None` when it wrote nothing.
    pub(super) fn replay<T>(
        &mut self,
        write: impl FnOnce(&mut Self) -> Option<T>,
    ) -> Option<(ToileOutcome, T)> {
        // Read before the step: the deck and the notes come off the document,
        // which the step has already moved once it returns.
        let deck_before = self.slide_order();
        let notes_before = self.active_notes();
        let dangling_before = self.dangling_connectors();
        // An empty stack changes nothing, so it refreshes nothing
        // (`UNDO-009`).
        self.doc.commit();
        // The local command before this step kept the caches in step itself,
        // so the refresh reads only what the step's own commit writes.
        self.forget_touched();
        let written = write(self)?;
        // The document's events name what the step wrote, as for a remote
        // change (`UNDO-005`, `TOILE-292`).
        let touched = self.refresh_caches_naming();
        // A step that restores a deleted element writes a new map, and an
        // empty body does not come back with it. This peer minted that map, so
        // it seeds the body as a birth does (`TOILE-313`).
        if elements::seed_bodies_of(&self.doc, touched.as_ref()) {
            self.doc
                .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Recorded.as_str());
            self.doc.commit();
            self.forget_touched();
        }
        // `undo_state_event` last, so the central refresh in `handle_command`
        // sees it and skips the duplicate (`UNDO-006`).
        let mut events = vec![self.viewport_event()];
        events.extend(self.deck_change(&deck_before));
        events.extend(self.notes_change(&notes_before));
        events.extend(self.newly_dangling(&dangling_before));
        events.push(self.undo_state_event());
        Some((self.emit_with_update(events), written))
    }

    /// `DeckChanged` when the deck is no longer `before` (`toile-presentation`).
    /// Every write that can move the deck without naming it calls this: a
    /// history step, a remote delta, a deleted frame. The panel holds no
    /// authoritative state, and it would otherwise show a deck nobody has.
    pub(super) fn deck_change(&self, before: &[Id<Frame>]) -> Option<ToileEvent> {
        (self.slide_order() != before).then_some(ToileEvent::DeckChanged)
    }

    /// One `DanglingConnector` per connector that was whole before this write
    /// and is not any more (`TOILE-165`). Every write that can strand an arrow
    /// without naming it calls this: a remote delta, a history step, a peer's
    /// deletion. The re-aim path announces its own.
    pub(super) fn newly_dangling(&self, before: &HashSet<Id<Connector>>) -> Vec<ToileEvent> {
        let mut fresh: Vec<Id<Connector>> = self
            .dangling_connectors()
            .into_iter()
            .filter(|id| !before.contains(id))
            .collect();
        // The board is a set, so the order it walks is the engine's, not the
        // document's. Sorted, two peers announce the same arrows in one order.
        fresh.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        fresh
            .into_iter()
            .map(ToileEvent::DanglingConnector)
            .collect()
    }

    /// The speaker notes on screen, read before a write this viewer did not
    /// make. The show reads the slide's (`TOILE-UI-316`), and the board the
    /// watched frame's (`TOILE-UI-491`). `None` when neither resolves.
    pub(super) fn active_notes(&self) -> Option<(Id<Frame>, String)> {
        let frame = if self.present.is_presenting() {
            self.slide_order()
                .get(self.playback.active.to_index()?)
                .cloned()?
        } else {
            self.watched_notes.clone()?
        };
        // A slide with no notes yet reads as empty ones.
        let notes = self.notes(&frame).unwrap_or_default();
        Some((frame, notes))
    }

    /// `NotesChanged` when the note on screen is no longer `before`
    /// (`TOILE-UI-316`). Every write that can move it without naming it calls
    /// this: a remote delta, a history step. The editor is otherwise seeded by
    /// the slide event alone, so a co-author's writing stays invisible until
    /// the slide changes.
    pub(super) fn notes_change(&self, before: &Option<(Id<Frame>, String)>) -> Option<ToileEvent> {
        let (frame, notes) = self.active_notes()?;
        match before {
            Some((f, n)) if *f == frame && *n == notes => None,
            _ => Some(ToileEvent::NotesChanged { frame, notes }),
        }
    }

    pub(super) fn undo_state_event(&self) -> ToileEvent {
        ToileEvent::UndoState {
            undo: self.history.can_undo(),
            redo: self.history.can_redo(),
        }
    }

    // -- selection aggregates -----------------------------------

    fn selection_stats(&self, ids: &[Id<Element>], kind: StatsRequestKind) -> ToileOutcome {
        let mut union: Option<Rect> = None;
        let mut count = Count::<Elements>::ZERO;
        // Empty ids = whole-board extent: the union of every element's bounds.
        // Used by the View -> Fit action (`toile-viewport`), which needs
        // the full board rect the UI does not hold (it sees only the culled
        // viewport). A non-empty selection keeps the per-selection aggregate the
        // status bar consumes.
        if ids.is_empty() {
            for r in self.bounds.values() {
                union = Some(match union {
                    Some(u) => u.union(*r),
                    None => *r,
                });
                count = count.incremented();
            }
            return ToileOutcome::display_only(vec![ToileEvent::SelectionStats(SelectionStats {
                count,
                bounds: union,
                kind,
            })]);
        }
        for id in ids {
            if let Some(r) = self.bounds.get(id) {
                union = Some(match union {
                    Some(u) => u.union(*r),
                    None => *r,
                });
                count = count.incremented();
            }
        }
        ToileOutcome::display_only(vec![ToileEvent::SelectionStats(SelectionStats {
            count,
            bounds: union,
            kind,
        })])
    }

    /// The full display data of the requested ids, off-screen included
    /// (`toile-menus`, `toile-styles`). The UI thread asks here because the
    /// culled viewport omits the selection past the edge (`TOILE-UI-070`,
    /// `TOILE-UI-134`). It also names the ids a frame holds, which the menu
    /// cannot read off a box (`TOILE-UI-384`). Last, it names the ids the board
    /// no longer holds, which the view drops from its selection (`TOILE-UI-385`).
    fn selection_data(&self, ids: &[Id<Element>]) -> ToileOutcome {
        let elements = ids
            .iter()
            .filter_map(|id| self.display_element(id))
            .collect();
        let framed = self.framed_among(ids);
        // Read from the element map, not from the display answer: an element
        // the board holds is never reported gone (`TOILE-UI-385`).
        let missing = ids
            .iter()
            .filter(|id| self.element_map(id).is_none())
            .cloned()
            .collect();
        ToileOutcome::display_only(vec![ToileEvent::SelectionData {
            elements,
            framed,
            missing,
            own: self.own_reactions(ids),
            texts: self
                .grouped_texts(ids)
                .iter()
                .filter_map(|id| self.display_element(id))
                .collect(),
        }])
    }

    /// Every element id on the board, off-screen included, for select-all
    /// (`toile-selection`, `TOILE-UI-033`). A pick excludes a locked element
    /// and a group node (`TOILE-UI-006`, `TOILE-UI-224`); select-all obeys the
    /// same exclusions (`TOILE-UI-241`).
    fn board_ids(&self) -> ToileOutcome {
        // The element map, never the `layers` order: an element the order omits
        // is on the board, and the paint walk already draws it (`TOILE-058`).
        // Reading the order here would leave select-all short of exactly the
        // elements that fallback exists for.
        let elems = self.doc.get_map(Root::Elements.as_str());
        let LoroValue::Map(entries) = elems.get_value() else {
            return ToileOutcome::display_only(vec![ToileEvent::BoardIds(Vec::new())]);
        };
        let mut ids: Vec<Id<Element>> = entries
            .keys()
            .filter_map(|key| {
                let id = Id::<Element>::from_text(key.to_string());
                let em = self.element_map(&id)?;
                (!codec::has_type(&em, ElementKind::Group)).then_some(id)
            })
            .collect();
        let held = self.under_lock(&ids);
        ids.retain(|id| !held.contains(id));
        // By id, so every peer answers the same list (`TOILE-121`). The map's
        // own iteration order carries no such promise.
        ids.sort_unstable();
        ToileOutcome::display_only(vec![ToileEvent::BoardIds(ids)])
    }

    // -- outcome plumbing ------------------------------------------------------

    /// Wrap the current export delta (since `exported_vv`) into the outcome.
    /// Every mutating command routes through here.
    /// The answer to a conversion that produced nothing: the board is as it
    /// was, and the user reads why (`INTEROP-011`).
    pub(super) fn interop_failed(direction: Direction, error: InteropError) -> ToileOutcome {
        ToileOutcome::display_only(vec![ToileEvent::Interop(InteropAnswer::failed(
            direction, error,
        ))])
    }

    pub(super) fn emit_with_update(&mut self, display: Vec<ToileEvent>) -> ToileOutcome {
        ToileOutcome {
            display,
            update: self.flush_delta(),
            ephemeral: None,
            requests: Vec::new(),
        }
    }

    /// Export every operation since the export cursor, and advance the cursor
    /// only if that export succeeded (`TOILE-090`).
    ///
    /// An export that fails leaves the cursor where it is, so the next flush
    /// offers the same range again. Advancing regardless, which is what
    /// swallowing the error with `.ok()` did, dropped those operations for good.
    /// No later export would ever carry them, and the two peers stayed apart
    /// until someone sent a full snapshot. This is the shape Trame's
    /// `flush_delta` already had (`features/ambre-spec-trame-engine.md`).
    pub(super) fn flush_delta(&mut self) -> Option<ambre_core::Payload<ambre_core::DeltaBytes>> {
        let current = self.doc.oplog_vv();
        if current == self.exported_vv {
            return None;
        }
        // The registry entry alone is no edit: it waits for the first one and
        // travels with it (`AUTHOR-009`).
        if let Some(end) = self.entry_end {
            if current.get(&self.peer.get()) == Some(&end.get()) {
                return None;
            }
            self.entry_end = None;
        }
        let exported = self
            .doc
            .export(ExportMode::updates(&self.exported_vv))
            .map(ambre_core::Payload::<ambre_core::DeltaBytes>::new);
        Self::take_delta(&mut self.exported_vv, current, exported)
    }

    /// Take the export cursor past `current` -- and every operation the board
    /// holds up to it -- **only** on a successful export (`TOILE-090`).
    ///
    /// Split out of [`flush_delta`](Self::flush_delta) so a test can drive the
    /// rule against a failure. Loro's exporter has no seam a test can break. A
    /// rule about error handling is worth nothing when no test can reach the
    /// error. An empty successful export still advances the cursor:
    /// the range held nothing to broadcast, which is not a failure.
    pub(super) fn take_delta<E: std::fmt::Debug>(
        cursor: &mut VersionVector,
        current: VersionVector,
        exported: Result<ambre_core::Payload<ambre_core::DeltaBytes>, E>,
    ) -> Option<ambre_core::Payload<ambre_core::DeltaBytes>> {
        match exported {
            Ok(delta) => {
                *cursor = current;
                (!delta.is_empty()).then_some(delta)
            }
            Err(e) => {
                tracing::error!(
                    "Toile: export failed, the range is kept for the next flush: {e:?}"
                );
                None
            }
        }
    }

    /// Take the export cursor past everything the board now holds, keeping this
    /// peer's own counter where it was.
    ///
    /// Called after an import (a peer's delta, a history replay, a restore). The
    /// imported operations are not ours to broadcast. The cursor must clear
    /// them, or the next local edit would send a peer its own work back.
    ///
    /// * Our own counter is the exception, and Trame learned it the hard way
    ///   (`features/ambre-spec-trame-engine.md`). Every board opens by
    ///   committing its scaffolding under a fresh random peer id, and the first
    ///   import lands before any flush.
    /// * Swallowing those genesis operations here would make the next local
    ///   delta depend, causally, on operations no other peer holds. A peer that
    ///   cannot resolve a dependency keeps the edit pending forever rather than
    ///   showing it.
    pub(super) fn absorb_imported(&mut self) {
        let ours = self.exported_vv.get(&self.peer.get()).copied();
        self.exported_vv = self.doc.oplog_vv();
        match ours {
            Some(counter) => {
                self.exported_vv.insert(self.peer.get(), counter);
            }
            None => {
                self.exported_vv.remove(&self.peer.get());
            }
        }
    }

    pub(super) fn err_no_element(&self, id: &Id<Element>) -> ToileOutcome {
        ToileOutcome::display_only(vec![ToileEvent::Error(ToileError::NoSuchElement(
            id.clone(),
        ))])
    }

    pub(super) fn err_no_connector(&self, id: &Id<Connector>) -> ToileOutcome {
        ToileOutcome::display_only(vec![ToileEvent::Error(ToileError::NoSuchConnector(
            id.clone(),
        ))])
    }
}

/// Whether a command must wait for a running import to land whole
/// (`TOILE-IO-028`). Only a camera move, a cursor and slide navigation pass:
/// they read nothing the import is still writing. Every other command writes
/// the board or reads it, and a half-applied import would answer it wrongly.
pub(super) fn waits_for_import(cmd: &ToileCommand) -> bool {
    !matches!(
        cmd,
        ToileCommand::SetViewport(_)
            | ToileCommand::Presence { .. }
            | ToileCommand::NextSlide
            | ToileCommand::PrevSlide
            | ToileCommand::GotoSlide(_)
    )
}
