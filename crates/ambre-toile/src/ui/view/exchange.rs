//! The bridges of the import and export, the links, the clipboard and the
//! document switch (`toile-import-export`).

use super::*;

impl ToileView {
    // -- Interop bridge (`toile-import-export`) ----------------------------

    /// Drain the file the shell read for us this frame (`TOILE-IO-020`). The
    /// shell owns the file dialog and the drop listener. The view owns the
    /// camera, so it is the one place that can say where the drop landed in the
    /// world (`TOILE-IO-023`). Wasm-only; a host no-op keeps `update`
    /// cfg-agnostic.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn drain_dropped_file(&mut self) {
        let Some(file) = self.dropped_file.get_untracked() else {
            return;
        };
        self.dropped_file.set(None);
        // A file with no drop point came from the picker: it lands in the middle
        // of what the viewer is looking at, never off screen.
        let screen = file.at.unwrap_or(Point::new(
            self.cam.size.width / 2.0,
            self.cam.size.height / 2.0,
        ));
        let at = self.cam.screen_to_world() * screen;
        use crate::message::ToileImportFormat;
        let cmd = match file.mime.as_str() {
            "image/svg+xml" => ToileCommand::import(ToileImportFormat::Svg, file.bytes, at),
            // A Figma or a Miro export: the images module tells the two apart.
            "application/json" => ToileCommand::import(ToileImportFormat::Board, file.bytes, at),
            crate::ui::interop::PPTX_TYPE => {
                ToileCommand::import(ToileImportFormat::Pptx, file.bytes, at)
            }
            crate::ui::interop::ODP_TYPE => {
                ToileCommand::import(ToileImportFormat::Odp, file.bytes, at)
            }
            m if m.starts_with("image/") => ToileCommand::import(
                ToileImportFormat::Image(ambre_core::MediaType::from(m)),
                file.bytes,
                at,
            ),
            // The shell asks `ui::interop::accepts` before it reads a file. A
            // type reaching here at all is a bug on that side, not a user error.
            // Drop it rather than send the board something no converter reads.
            other => {
                tracing::warn!("Toile: no converter reads {other}");
                return;
            }
        };
        self.send_edit(cmd);
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn drain_dropped_file(&mut self) {}

    /// Drain the embed the shell resolved for us this frame (`TOILE-086`,
    /// `TOILE-087`). The address has already been through
    /// [`WebAddress`](crate::message::WebAddress) on the
    /// shell's side. The dialog refuses what it cannot accept. The user learns
    /// of a bad address while it is still on screen, rather than after a box
    /// lands on the board. Placing writes a reference and nothing else, so it
    /// never touches the document it points at (`TOILE-225`). Wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn drain_placed_embed(&mut self) {
        let Some(placed) = self.placed_embed.get_untracked() else {
            return;
        };
        self.placed_embed.set(None);
        self.send_edit(super::embed::placement(placed, &self.cam));
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn drain_placed_embed(&mut self) {}

    /// Drain a link edit the inspector emitted and apply it to the single
    /// selection as one `SetLink` (`toile-links`). A link is a property of one
    /// element: a chooser cannot mean "these five all point here". A
    /// multi-selection is ignored rather than fanned out. Wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn drain_set_link(&mut self) {
        let Some(edit) = self.set_link.get_untracked() else {
            return;
        };
        self.set_link.set(None);
        let [id] = self.selection.as_slice() else {
            return;
        };
        self.send_edit(ToileCommand::SetLink {
            id: id.clone(),
            link: edit.into_inner(),
        });
        self.needs_full = true;
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn drain_set_link(&mut self) {}

    /// Hand an outbound navigation to the shell. Wasm-only; on the host the
    /// board simply has nowhere to hand it.
    #[cfg(target_arch = "wasm32")]
    fn publish_shell_nav(&self, nav: super::link::ShellNav) {
        self.followed_link.set(Some(nav));
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn publish_shell_nav(&self, _nav: super::link::ShellNav) {}

    /// Follow a link (`toile-links`). Writes nothing to the document
    /// (`TOILE-063`) and enters no undo history (`TOILE-115`). A jump asks the
    /// board for the frame's box and fits the camera to the answer, and the two
    /// outbound kinds go to the shell.
    ///
    /// The frame is *asked for* rather than read off the painted element. A link
    /// to a frame exists to reach one that is off screen, and an off-screen
    /// element is not in the culled frame. A frame the board no longer holds
    /// answers no bounds, and the fit then does nothing, which is the silent
    /// refusal `TOILE-064` asks for.
    pub(super) fn follow_link(&mut self, action: LinkAction) {
        match action {
            LinkAction::GoToFrame(frame) => {
                self.pending_fit = true;
                self.send_edit(ToileCommand::RequestSelectionStats {
                    ids: vec![frame],
                    kind: StatsRequestKind::Fit,
                });
            }
            other => {
                if let Some(nav) = other.shell_nav() {
                    self.publish_shell_nav(nav);
                }
            }
        }
    }

    /// The linked element whose badge `screen` lands on, if any. The badge is a
    /// screen-space square outside the element's top-right corner, so the test
    /// runs in screen space too.
    pub(super) fn badge_at(&self, screen: Point) -> Option<LinkTarget> {
        link::linked(&self.display)
            .find(|e| link::badge_rect(world_rect_to_screen(e.bounds, &self.cam)).contains(screen))
            .and_then(|e| e.link.clone())
    }

    /// Resolve a copy/cut synchronously inside the native clipboard event
    /// (`toile-clipboard`). The clipboard is authoritative. With a non-empty
    /// selection we emit [`ToileCommand::CopyElements`] and return
    /// [`CopyOutcome::Deferred`]; Logic builds the id-free payload from the whole
    /// board and replies with `ToileEvent::Clipboard`. The payload is mirrored to
    /// the OS clipboard next frame by [`poll_clipboard`](Self::poll_clipboard). A
    /// cut appends [`ToileCommand::CutElements`] on the same selection
    /// immediately after -- queue order guarantees Logic captured the payload
    /// before the delete. An empty selection returns [`CopyOutcome::Nothing`].
    ///
    /// [`CopyOutcome::Deferred`]: ambre_bus::CopyOutcome::Deferred
    /// [`CopyOutcome::Nothing`]: ambre_bus::CopyOutcome::Nothing
    pub fn clipboard_write(&mut self, write: ClipboardWrite) -> ambre_bus::CopyOutcome {
        // An open inline edit takes precedence over the board selection: copy /
        // cut act on the text selection, not the elements (`toile-text-editing`).
        // `selected_text` is font-free, so it resolves synchronously here; a cut
        // queues a font-bound `DeleteSelection` intent applied at the next paint
        // flush.
        if let Some(ed) = self.editor.as_mut() {
            let Some(text) = ed.selected_text() else {
                return ambre_bus::CopyOutcome::Nothing;
            };
            // The looks travel with the letters (`TOILE-UI-509`).
            let outcome = match ed.selected_body() {
                Some(body) => {
                    ambre_bus::CopyOutcome::Rich(Box::new(crate::ui::text_clip::blob(body)))
                }
                None => ambre_bus::CopyOutcome::Text(text),
            };
            if write == ClipboardWrite::Cut {
                ed.push(EditIntent::DeleteSelection);
                self.edit_dirty = true;
            }
            return outcome;
        }
        // The whole board is what the user copies, and its ids are on their
        // way (`TOILE-UI-541`).
        if self.awaits_select_all() {
            self.hold(super::landing::Held::Clipboard(write));
            return ambre_bus::CopyOutcome::Deferred;
        }
        if self.selection.is_empty() {
            return ambre_bus::CopyOutcome::Nothing;
        }
        let ids = self.selection.clone();
        // A copy that went nowhere is no copy, and its cut deletes nothing
        // (`UI-THREAD-045`).
        if !self.send_edit(ToileCommand::CopyElements {
            ids: ids.clone(),
            ticket: None,
        }) {
            return ambre_bus::CopyOutcome::Nothing;
        }
        if write == ClipboardWrite::Cut {
            self.send_edit(ToileCommand::CutElements { ids });
            self.selection.clear();
            self.needs_full = true;
        }
        ambre_bus::CopyOutcome::Deferred
    }

    /// Drain the clipboard blob built from the last `ToileEvent::Clipboard` reply.
    /// The host can then mirror it to the OS clipboard within the transient user
    /// activation window (`toile-clipboard`). Yields the blob at most once per
    /// copy.
    pub fn poll_clipboard(&mut self) -> Option<ambre_bus::ClipboardBlob> {
        self.copies.publish()
    }

    /// What a paste inserts now: an open inline editor takes its text alone.
    pub fn paste_intake(&self) -> ambre_bus::PasteIntake {
        match self.editor {
            Some(_) => ambre_bus::PasteIntake::TextAlone,
            None => ambre_bus::PasteIntake::Richest,
        }
    }

    /// Service a paste from the shared [`ClipboardBlob`](ambre_bus::ClipboardBlob)
    /// transport (`toile-clipboard`). An `Own` source still carries the synchronous
    /// ownership token. It prefers the copy kept in memory at
    /// full fidelity, whatever the asynchronous OS write did. Otherwise it
    /// decodes the blob's Ambre bytes. Either way,
    /// `PasteElements` lands the id-free payload at the cursor's world position.
    /// What another application copied lands as a note or a picture
    /// (`TOILE-366`, `TOILE-356`).
    pub fn paste_clipboard(&mut self, blob: ambre_bus::ClipboardBlob, from: PasteSource) {
        // An open inline edit consumes the paste as text at the caret
        // (`toile-clipboard`). An Ambre element payload is meaningless inside a
        // text field, so route the plain-text mirror through the same insertion
        // path as typing.
        if self.editor.is_some() {
            self.paste_text(blob);
            return;
        }
        let source = ambre_bus::ClipboardBlob::source(self.copies.kept(), &blob, from);
        // A plain paste is `TOILE-260`, which no code lands yet.
        if source.form != ambre_core::PasteForm::Plain {
            let paste = crate::ui::paste::read(source);
            self.paste_on_board(paste);
        }
    }

    /// Paste `blob` into the text under edit. The bytes of a copy made in a
    /// text land with their looks now (`TOILE-UI-509`). HTML lands its plain
    /// text now, and its looks once the markup module read them
    /// (`TOILE-UI-510`).
    fn paste_text(&mut self, blob: ambre_bus::ClipboardBlob) {
        let rich = blob.form != ambre_core::PasteForm::Plain;
        let own = crate::ui::text_clip::body(&blob).filter(|_| rich);
        let Some(ed) = self.editor.as_mut() else {
            return;
        };
        self.edit_dirty = true;
        let dressed = ed.dressed().is_some();
        match (own, blob.html.filter(|_| rich && dressed)) {
            _ if blob.text.is_empty() => {}
            (Some(body), _) => ed.paste(body),
            (None, Some(html)) => {
                let token = self.next_paste_token;
                self.next_paste_token = token.next();
                ed.paste_plain(blob.text, token);
                self.send_edit(ToileCommand::ReadPastedText { token, html });
            }
            (None, None) => ed.push(EditIntent::Insert(blob.text)),
        }
    }

    /// Whether the board shows the answer to its first viewport
    /// (`CHROME-673`).
    pub fn shows_content(&self) -> bool {
        self.accepted_version > ambre_core::Seq::ZERO
    }

    /// Swap the active document in place (SPA route change): reset document-scoped
    /// state, keep the plumbing and canvas size, and re-fetch the viewport.
    pub fn set_document(&mut self, document_id: Id<Document>) {
        if self.document_id == document_id {
            return;
        }
        // Closing the board closes every child immediately, no debounce
        // (`toile-embeds`). The embeds belong to the board we are leaving, and
        // holding their sessions open for 5 s past a route change would leak
        // them.
        self.close_all_embeds();
        self.document_id = document_id;
        self.display = DisplayViewport {
            version: ambre_core::Seq::ZERO,
            grid_unit: super::grid::BASE_GRID,
            ground: crate::message::BoardGround::Theme,
            reactions: Default::default(),
            pins: Vec::new(),
            slides: Default::default(),
            viewport: Viewport::default(),
            nodes: Vec::new(),
        };
        self.selection.clear();
        self.group_scope = None;
        self.preview = None;
        self.find_hits.clear();
        self.find_focus = None;
        self.pending_find_focus = None;
        self.pending_recentre = None;
        self.clear_comments();
        self.clear_deck();
        self.editor = None;
        self.edit_pending_open = None;
        self.edit_open_on_create = None;
        self.select_on_create = None;
        self.edit_typed.clear();
        self.edit_closing = false;
        self.edit_dirty = false;
        self.edit_pointer_down = false;
        self.machine.cancel();
        self.presence.clear();
        self.presence_out.reset();
        self.present = PresentMode::Editing;
        self.transition = None;
        self.anim_overrides.clear();
        self.gesture_overrides.clear();
        self.gesture_commit_pending = false;
        self.forget_landing();
        self.initial_viewport_sent = false;
        self.pending_viewport = None;
        self.accepted_version = ambre_core::Seq::ZERO;
        self.needs_full = true;
        // Keep the transparent text pipe focused so the keyboard works on the
        // freshly-routed board without a click.
        self.text_input.focus();
    }
}
