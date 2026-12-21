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
        let Some(doc) = self.docs.get_mut(&document_id) else {
            tracing::warn!("Logic: no live document {document_id} for app command");
            return;
        };

        // Role gate (architecture): a read-only caller never reaches the
        // engine with a mutating command, so we do not offer an edit the server
        // would reject. UX only -- the server re-checks every write and stays the
        // sole authority. Read-only and ephemeral commands still pass, so a
        // viewer keeps scrolling, selecting, copying and showing a cursor.
        if command.is_mutating() && !doc.role.can_write_document() {
            tracing::warn!(
                "Logic: dropping mutating command on doc {document_id}: role {:?} is not writable",
                doc.role,
            );
            return;
        }
        // No edit before the session identity (`AUTHOR-002`): it would be
        // written under a PeerID no delta of this session may carry
        // (`AUTHOR-008`). Sync issues the identity as it handles the open, and
        // the edit is applied under it then (`AUTHOR-026`, `AUTHOR-029`).
        if command.is_mutating() && doc.identity.is_none() {
            if ambre_core::Count::of(doc.held_edits.len()) < HELD_EDITS_LIMIT {
                doc.held_edits.push(command);
            } else {
                tracing::warn!(
                    "Logic: dropping mutating command on doc {document_id}: {HELD_EDITS_LIMIT} \
                     edits already wait for the session identity"
                );
            }
            return;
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
                self.dispatch_outcome(
                    document_id,
                    outcome.display.into_iter().map(AppEvent::Toile).collect(),
                    outcome.update,
                    outcome.ephemeral,
                    outcome.requests,
                );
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
}

impl LogicState {
    /// The page landed `document_id` from a file and showed it
    /// (`AUTHOR-045`). The history of the file is kept once the local copy
    /// has landed, since that copy holds the file. A history kept before it
    /// would name none of the file's sessions.
    pub(crate) fn landed_from_file(&mut self, document_id: Id<Document>) {
        if let Some(doc) = self.docs.get_mut(&document_id) {
            doc.landed = crate::live_doc::Landing::Waiting;
        }
        self.keep_landed_history(document_id);
    }

    /// Keep the history of the file `document_id` was landed from, once its
    /// local copy has landed (`AUTHOR-045`). A Prose document keeps it, so
    /// its opener reads the authors of the file, marked as not verified.
    /// Another application keeps nothing, and reads those authors as before.
    pub(crate) fn keep_landed_history(&mut self, document_id: Id<Document>) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        if doc.landed != crate::live_doc::Landing::Waiting
            || doc.local != crate::live_doc::LocalCopy::Landed
        {
            return;
        }
        doc.landed = crate::live_doc::Landing::Absent;
        if matches!(doc.state, DocState::Prose(_)) {
            self.handle_app_command(
                document_id,
                AppCommand::Prose(ambre_prose::message::ProseCommand::KeepFileHistory),
            );
        }
    }
}
