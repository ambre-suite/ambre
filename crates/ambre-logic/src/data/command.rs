//! The routing of a typed application command to its document's state, behind
//! the role gate.

use super::*;

impl LogicState {
    /// Route a typed application command to its document's state, send display
    /// events to the UI Thread, and forward CRDT/ephemeral payloads to Sync.
    ///
    /// The registry is **flat**. A document embedded in a Toile via a `doc_embed`
    /// is an ordinary entry here, keyed by its own `Id<Document>`. Its commands
    /// arrive addressed straight to it. Nesting adds no routing step. The child's
    /// view holds the child's id and emits through the same queue, so a command
    /// never travels through the parent.
    pub(crate) fn handle_app_command(&mut self, document_id: Id<Document>, command: AppCommand) {
        // The store refuses an unsent change: an edit taken now could be lost
        // with it (`RESID-018`). Reading, selecting and scrolling still pass.
        if command.is_mutating() && self.edits_paused() {
            tracing::warn!("Logic: dropping an edit on doc {document_id}: the local store is full");
            self.refuse_write(document_id, command);
            return;
        }
        // A running sheet export lets a scroll and a selection through. Any
        // other command could change what a page shows, so the export lands
        // whole first (`ARCH-031`).
        if let AppCommand::Trame(cmd) = &command
            && !cmd.lets_print_run()
        {
            self.settle_trame_print(document_id);
        }
        // A word added to the personal dictionary goes to the reader's
        // settings, never to the document (`SETTINGS-071`).
        if let AppCommand::Prose(ambre_prose::ProseCommand::Spelling(
            ambre_prose::message::SpellingCommand::AddToDictionary { block_id, range },
        )) = &command
        {
            self.add_to_dictionary(document_id, *block_id, *range);
            return;
        }
        let Some(doc) = self.docs.get_mut(&document_id) else {
            tracing::warn!("Logic: no live document {document_id} for app command");
            return;
        };

        // Role gate (architecture): a read-only caller never reaches the
        // engine with a mutating command, so we do not offer an edit the server
        // would reject. UX only -- the server re-checks every write and stays the
        // sole authority. Read-only and ephemeral commands still pass, so a
        // viewer keeps scrolling, selecting, copying and showing a cursor.
        // The page refuses such a command itself (`BUS-050`): what arrives here
        // left before the page heard of the role.
        if command.is_mutating() && doc.edits() == Edits::Refused {
            tracing::warn!(
                "Logic: dropping mutating command on doc {document_id}: role {:?}, {:?}",
                doc.role,
                doc.standing,
            );
            self.refuse_write(document_id, command);
            return;
        }
        // No edit before the session identity (`AUTHOR-002`): it would be
        // written under a PeerID no delta of this session may carry
        // (`AUTHOR-008`). Sync issues the identity as it handles the open, and
        // the edit is applied under it then (`AUTHOR-026`, `AUTHOR-029`).
        if command.is_mutating() && doc.identity.is_none() {
            if doc.hold(command) == Hold::Full {
                tracing::warn!(
                    "Logic: dropping mutating command on doc {document_id}: {HELD_EDITS_LIMIT} \
                     edits already wait for the session identity"
                );
            }
            return;
        }
        // The page shown now takes this command, and the page rebuilt under the
        // identity takes it again, between the edits it stood between.
        if doc.identity.is_none() && command.places_edits() {
            let _ = doc.hold(command.clone());
        }
        // A command that reads or writes a file runs through the converter
        // module of its family. This thread loads it on the first such command
        // (`ARCH-081`). The deck's PDF export also needs the base font
        // faces the Main thread fetched at boot, which live here
        // (`toile-pdf-export`).
        if let Some(family) = converting::needs_converter(&command) {
            self.convert_for(family, document_id, command);
            return;
        }
        // The PNG export records its page here, beside the base font faces,
        // and the converter thread rasterizes it (`toile-import-export`). Its job
        // asks for the module itself, so no command waits on it.
        if let AppCommand::Toile(ToileCommand::Interop(InteropRequest::Export(ToileExport::Png(
            scope,
        )))) = command
        {
            self.export_toile_png(document_id, &scope);
            return;
        }
        if let AppCommand::Toile(ToileCommand::Interop(InteropRequest::Export(
            ToileExport::Picture(picture),
        ))) = command
        {
            self.start_board_picture(document_id, &picture);
            return;
        }
        // A drawing of the board holds its charts, whose letters need the base
        // faces.
        if let AppCommand::Toile(ToileCommand::Interop(InteropRequest::Export(
            export @ (ToileExport::Svg | ToileExport::Showcase),
        ))) = &command
        {
            self.export_toile_drawing(document_id, export);
            return;
        }
        // A picture of a slide takes the same road, and answers the view
        // alone (`toile-presentation`).
        if let AppCommand::Toile(ToileCommand::PictureSlides {
            frames,
            size,
            theme,
        }) = command
        {
            self.picture_slides(document_id, &frames, (size, theme));
            return;
        }
        // The native file is the same operation whichever engine owns the
        // document, so the two variants are intercepted together rather than
        // implemented twice (`DOCFILE-007`).
        if matches!(
            command,
            AppCommand::Toile(ToileCommand::Interop(InteropRequest::Export(
                ToileExport::Ambre
            ))) | AppCommand::Trame(ambre_trame::message::TrameCommand::Interop(
                InteropRequest::Export(ambre_trame::message::TrameExport::Ambre)
            )) | AppCommand::Prose(ambre_prose::message::ProseCommand::Interop(
                InteropRequest::Export(ambre_prose::message::ExportFormat::Ambre)
            ))
        ) {
            self.export_ambre_file(document_id);
            return;
        }
        // The sealed file is the same operation once more, and intercepted in
        // the same place for the same reason (`DOCFILE-007`, `DOCFILE-014`).
        // Matched by value rather than by discriminant: this moves the
        // passphrase out of the command and sends it no further than Sync.
        let command = match command {
            AppCommand::Toile(ToileCommand::Interop(InteropRequest::Export(
                ToileExport::AmbreSealed { passphrase },
            )))
            | AppCommand::Trame(ambre_trame::message::TrameCommand::Interop(
                InteropRequest::Export(ambre_trame::message::TrameExport::AmbreSealed {
                    passphrase,
                }),
            )) => {
                self.export_ambre_file_sealed(document_id, passphrase);
                return;
            }
            other => other,
        };
        let doc = &mut doc.state;

        // Each arm produces the same triple: display events, an optional CRDT
        // `update`, an optional `ephemeral` payload. The fan-out to UI / Sync /
        // persist is therefore factored into `dispatch_outcome`. That keeps the
        // arms to the single differing line (which `state` and which `AppEvent`
        // wrap).
        match (doc, command) {
            (DocState::Trame(state), AppCommand::Trame(cmd)) => {
                let outcome = state.handle_command(cmd);
                self.dispatch_outcome(
                    document_id,
                    outcome.display.into_iter().map(AppEvent::Trame).collect(),
                    outcome.update,
                    outcome.ephemeral,
                    // Trame issues no service-plane requests (no interop plane).
                    Vec::new(),
                );
            }
            (DocState::Toile(state), AppCommand::Toile(cmd)) => {
                let outcome = state.handle_command(cmd);
                let copied = state.take_copied_pictures();
                self.dispatch_outcome(
                    document_id,
                    outcome.display.into_iter().map(AppEvent::Toile).collect(),
                    outcome.update,
                    outcome.ephemeral,
                    outcome.requests,
                );
                // The first answer left above: it serves this board, and the
                // files the others need come after it (`toile-clipboard`).
                if let Some(copy) = copied {
                    self.fetch_copied(document_id, media::Copying::Toile(Box::new(copy)));
                }
            }
            (DocState::Prose(state), AppCommand::Prose(cmd)) => {
                let outcome = state.handle_view_command(cmd);
                self.dispatch_outcome(
                    document_id,
                    outcome.display.into_iter().map(AppEvent::Prose).collect(),
                    outcome.update,
                    outcome.ephemeral,
                    // Prose's own media requests leave with the pass's
                    // answers (`flush_prose_media`).
                    Vec::new(),
                );
                self.owe_layout(document_id);
            }
            // A mismatched (state, command) pair is impossible by routing. The
            // `document_id` selects a single `DocState`, and the UI only ever
            // sends the matching `AppCommand` variant for that document.
            (state, command) => tracing::warn!(
                "Logic: mismatched (state, command) pair for doc {document_id}: {:?} / {:?}",
                std::mem::discriminant(state),
                std::mem::discriminant(&command),
            ),
        }
    }

    /// Answer a write the gate dropped, so its view takes back what it drew
    /// ahead (`BUS-051`). A sheet and a board are drawn whole again.
    fn refuse_write(&mut self, document_id: Id<Document>, command: AppCommand) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        let events = match (&mut doc.state, command) {
            (DocState::Prose(state), AppCommand::Prose(command)) => state
                .refuse_view_command(command)
                .display
                .into_iter()
                .map(AppEvent::Prose)
                .collect(),
            (state, _) => state.whole_state(),
        };
        self.dispatch_outcome(document_id, events, None, None, Vec::new());
    }
}
