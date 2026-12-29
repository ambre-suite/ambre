//! TrameView: the copy, the cut and the paste of the grid.

use super::*;
use crate::{LAST_COL, LAST_ROW};
use ambre_core::{CellsPart, PasteForm};

impl TrameView {
    /// The selected text inside the open editor (copy / Ctrl+Insert), or `None`
    /// when not editing or the selection is empty. Read synchronously by the
    /// host's `copy`/`cut` listeners to feed `ClipboardEvent.clipboardData`.
    pub fn copy_selection(&self) -> Option<String> {
        let ed = self.editor.as_ref()?;
        let s = ed.selected_text();
        (!s.is_empty()).then(|| s.to_owned())
    }

    /// Like [`copy_selection`], but also deletes the selection (cut / Shift+Del).
    ///
    /// [`copy_selection`]: Self::copy_selection
    pub fn cut_selection(&mut self) -> Option<String> {
        let ed = self.editor.as_mut()?;
        let s = ed.selected_text().to_owned();
        if s.is_empty() {
            return None;
        }
        ed.delete_selection();
        self.reset_blink();
        Some(s)
    }

    /// Whether an in-cell edit session is open (the host routes a paste to the
    /// caret rather than the grid when so).
    pub fn is_editing(&self) -> bool {
        self.editor.is_some()
    }

    /// What a paste inserts now: an open in-cell edit takes its text alone.
    pub fn paste_intake(&self) -> ambre_bus::PasteIntake {
        match self.editor {
            Some(_) => ambre_bus::PasteIntake::TextAlone,
            None => ambre_bus::PasteIntake::NoPicture,
        }
    }

    /// Resolve a copy/cut synchronously inside the native clipboard event
    /// (`trame-clipboard`). An open in-cell text selection wins and returns
    /// its text directly ([`CopyOutcome::Text`](ambre_bus::CopyOutcome::Text)).
    /// Otherwise the grid copy is authoritative: the whole selection is built
    /// Logic-side, with no viewport limit. So we only emit
    /// [`TrameCommand::CopyRange`] or [`TrameCommand::CutRange`], arm the
    /// marching-ants anchor and the cut synchronously, and return
    /// [`CopyOutcome::Deferred`](ambre_bus::CopyOutcome::Deferred). The payload
    /// arrives one frame later via `TrameEvent::Clipboard` and is mirrored to
    /// the OS clipboard by [`poll_clipboard`](Self::poll_clipboard).
    /// [`CopyOutcome::Nothing`](ambre_bus::CopyOutcome::Nothing) means "let the
    /// browser default proceed".
    pub fn clipboard_write(&mut self, write: ClipboardWrite) -> ambre_bus::CopyOutcome {
        use ambre_bus::CopyOutcome;
        // In-cell text selection takes precedence over the grid range.
        if self.editor.is_some() {
            let text = if write == ClipboardWrite::Cut {
                self.cut_selection()
            } else {
                self.copy_selection()
            };
            return match text {
                Some(t) => CopyOutcome::Text(t),
                None => CopyOutcome::Nothing,
            };
        }
        // The cells behind a selected chart stay as they are: a cut would
        // empty cells the user does not see selected (`TRAME-UI-335`).
        if self.state.floating.selected().is_some() {
            return self.clip_chart(write);
        }
        // Copy is authoritative (Logic reads the full doc), so we cannot decide
        // emptiness from the viewport cache without reintroducing the limit. Only
        // the trivial case, a single active cell that is empty in cache, lets the
        // browser default proceed. Any multi-cell selection defers to Logic.
        let bounds = self.state.selection.selected().every_cell();
        if bounds.is_single_cell()
            && self
                .state
                .cell_cache
                .get(&bounds.top_left)
                .is_none_or(|d| d.raw.is_empty())
        {
            return CopyOutcome::Nothing;
        }
        // Authoritative build lives on the Logic thread; the UI holds only the
        // marching-ants anchor and the cut flag (both UI state), set now.
        // A copy that went nowhere arms no cut, so it clears nothing
        // (`UI-THREAD-045`).
        let ticket = self.copies.ticket();
        let command = match write {
            ClipboardWrite::Cut => TrameCommand::CutRange(ticket),
            ClipboardWrite::Copy => TrameCommand::CopyRange(ticket),
        };
        if self.send_command_lossless(command).is_err() {
            tracing::error!("Trame: the copy went nowhere, so the cut is not armed");
            return CopyOutcome::Nothing;
        }
        self.copies.asked(ticket);
        self.chart_held = None;
        self.state.clipboard_anchor = Some(self.state.selection.selected().every_cell());
        self.cut_pending = (write == ClipboardWrite::Cut).then_some(ticket);
        self.edit_dirty = true; // repaint the marching-ants overlay
        CopyOutcome::Deferred
    }

    /// Drain the clipboard blob built from the last `TrameEvent::Clipboard` reply.
    /// The host can then mirror it to the OS clipboard within the transient user
    /// activation window (`trame-clipboard`). Yields the blob at most once per copy.
    pub fn poll_clipboard(&mut self) -> Option<ambre_bus::ClipboardBlob> {
        self.copies.publish()
    }

    /// The steps of the copies of a chart as a picture since the last frame.
    pub fn take_picture_steps(&mut self) -> Vec<ambre_bus::PictureStep> {
        std::mem::take(&mut self.picture_steps)
    }

    /// Service a paste from the shared [`ClipboardBlob`](ambre_bus::ClipboardBlob)
    /// transport (`trame-clipboard`). Fidelity order: an open in-cell edit takes
    /// the plain text to the caret. Else, when the source `Own` says the synchronous
    /// ownership token was still on the clipboard, the copy kept in memory at
    /// full fidelity. That one is immune to the async OS write having failed. Else
    /// the blob's decoded Ambre payload (cross-tab/app internal round-trip), else
    /// the `text/plain` mirror as literal cells.
    pub fn paste_clipboard(&mut self, blob: ambre_bus::ClipboardBlob, from: PasteSource) {
        let part = match blob.form {
            PasteForm::Cells(part) => Some(part),
            PasteForm::Rich | PasteForm::Plain => None,
        };
        if self.is_editing() {
            // A text field takes no format.
            if part == Some(CellsPart::Formats) {
                return;
            }
            // In-cell edit: a typed payload is meaningless inside a text field;
            // route the text through the same insertion path as typing.
            // The paste event already settled its default, so the answer
            // decides nothing.
            let _ = self.handle_input(&InputEvent::Text { text: blob.text });
            return;
        }
        if from == PasteSource::Own
            && blob.form == PasteForm::Rich
            && let Some(ticket) = self.chart_held
        {
            self.paste_chart(ticket);
            return;
        }
        // The cells take the rest, and the user sees which: a chart selected
        // over them would hide the change (`TRAME-UI-335`).
        self.select_floating(None);
        // A lone picture of the clipboard comes as a page with no text.
        if blob.text.is_empty()
            && blob.ambre.is_none()
            && blob.form == PasteForm::Rich
            && from != PasteSource::Own
            && let Some(html) = blob.html
        {
            self.paste_picture(html);
            return;
        }
        // The kept copy serves on this tab's token, whatever the asynchronous
        // OS write did; otherwise the OS blob does (`UI-THREAD-053`).
        let source = ambre_bus::ClipboardBlob::source(self.copies.kept(), &blob, from);
        let payload = source
            .ambre
            .as_ref()
            .filter(|_| source.form != PasteForm::Plain)
            .and_then(|bytes| {
                postcard::from_bytes::<crate::message::ClipboardPayload>(bytes.as_bytes()).ok()
            });
        if let Some(part) = part {
            let text = source.text.clone();
            self.grid_paste_part(part, payload, &text);
            return;
        }
        // The cut moves its block while the clipboard still holds it. A copy
        // taken elsewhere since pastes as a copy (`TRAME-386`).
        let cut = self
            .cut_pending
            .filter(|_| from == PasteSource::Own && blob.form != PasteForm::Plain);
        match payload {
            Some(payload) => self.grid_paste_payload(payload, cut),
            None => self.grid_paste_text(&blob.text),
        }
    }

    /// Paste a typed Ambre payload at the active cell (`trame-clipboard`). The
    /// Logic thread reindexes relative formulas and applies styles. With
    /// `cut`, one command moves the block of that cut (`TRAME-386`): the
    /// source empties in the Logic thread, never from here.
    pub fn grid_paste_payload(
        &mut self,
        payload: crate::message::ClipboardPayload,
        cut: Option<ambre_bus::CopyTicket>,
    ) {
        let at = self.state.active_cell();
        let extent = MergeSpan::new(payload.rows, payload.cols);
        let sent = self.send_command_lossless(match cut {
            Some(ticket) => TrameCommand::PasteCut {
                ticket,
                target: at,
                payload,
            },
            None => TrameCommand::PasteRange {
                target_row: at.row,
                target_col: at.col,
                payload,
            },
        });
        if sent.is_err() {
            // The paste never left, so neither the selection nor the marquee
            // may act as though it had (`BUS-018`, `TRAME-UI-125`).
            tracing::error!("Trame: the paste was refused, the source range is left alone");
            self.needs_full = true;
            return;
        }
        // Select the whole destination rectangle, not just the landing cell, so
        // the pasted block reads back as a single selection (`trame-clipboard`).
        self.select_pasted_region(at, extent);
        self.state.clipboard_anchor = None;
        self.needs_full = true;
    }

    /// Paste one `part` of the copied cells at the active cell
    /// (`TRAME-UI-390`). A text from another application has values alone, and
    /// no format.
    fn grid_paste_part(
        &mut self,
        part: CellsPart,
        copied: Option<crate::message::ClipboardPayload>,
        text: &str,
    ) {
        let target = self.state.active_cell();
        let payload = copied
            .or_else(|| {
                (part != CellsPart::Formats)
                    .then(|| crate::message::ClipboardPayload::of_text(target, text))
                    .flatten()
            })
            // The Logic thread answers why nothing is pasted.
            .unwrap_or_default();
        let extent = (!payload.covers_none()).then(|| match part {
            CellsPart::Turned => crate::message::turned_extent(payload.rows, payload.cols),
            _ => (payload.rows, payload.cols),
        });
        let sent = self.send_command_lossless(TrameCommand::PastePart {
            part,
            target,
            payload,
        });
        if sent.is_err() {
            tracing::error!("Trame: the paste was refused, the selection stays where it was");
        } else if let Some((rows, cols)) = extent {
            self.select_pasted_region(target, MergeSpan::new(rows, cols));
        }
        self.needs_full = true;
    }

    /// Paste external tab-separated text at the active cell (`trame-clipboard`):
    /// each field becomes a literal cell (`src == target`, so no relative-formula
    /// shift). Used when the clipboard carries no Ambre payload.
    pub fn grid_paste_text(&mut self, text: &str) {
        let at = self.state.active_cell();
        let Some(payload) = crate::message::ClipboardPayload::of_text(at, text) else {
            return;
        };
        let extent = MergeSpan::new(payload.rows, payload.cols);
        let sent = self.send_command_lossless(TrameCommand::PasteRange {
            target_row: at.row,
            target_col: at.col,
            payload,
        });
        if sent.is_err() {
            tracing::error!("Trame: the paste was refused, the selection stays where it was");
            self.needs_full = true;
            return;
        }
        // Select the whole destination rectangle (see `grid_paste_payload`).
        self.select_pasted_region(at, extent);
        self.needs_full = true;
    }

    /// Select the rectangle a paste just landed on: top-left at the target cell,
    /// extending over `extent` (the payload's dimensions), clamped to the grid.
    /// A single-cell paste collapses to a plain single selection. The active
    /// corner stays on the top-left so subsequent typing overwrites there, while
    /// the whole pasted block is highlighted (`trame-clipboard`).
    fn select_pasted_region(&mut self, at: CellPos, extent: MergeSpan) {
        let last = extent.last_from(at);
        let last = CellPos::new(last.row.min(LAST_ROW), last.col.min(LAST_COL));
        self.state.select_rect(CellRect::spanning(at, last));
    }
}
