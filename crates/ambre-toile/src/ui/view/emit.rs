//! The commands a view sends to the Logic thread, and its presence.

use super::*;

impl ToileView {
    // -- Command emission ------------------------------------------------------

    /// Ask the Logic thread for the pixels of every picture the new display list
    /// names and this view does not hold (`toile-media`).
    ///
    /// Driven from the viewport reply rather than from the render walk. The walk
    /// takes the store by shared reference and paints. A paint that sends
    /// commands is a paint that can change what the next paint does. The display
    /// list holds only what survived the cull, so a board of two hundred
    /// photographs transfers the ones on screen.
    pub(super) fn request_missing_media(&mut self) {
        let wanted = super::super::sharp::missing_media(
            &self.display.nodes,
            &self.images,
            &self.media_requested,
        );
        // Mark the requests in flight only once they left: a dropped request
        // that stayed marked is a picture nothing ever asks for again
        // (`BUS-024`). A dropped one goes out again on the next frame.
        if !wanted.is_empty() {
            if self.send_lossy(ToileCommand::RequestMedia {
                hashes: wanted.clone(),
                resolution: MediaResolution::Thumbnail,
            }) {
                for h in wanted {
                    self.media_requested.insert(h);
                }
            } else {
                self.media_retry = true;
            }
        }
        self.request_sharp_media();
    }

    /// Ask for the stored file of each picture drawn larger than its
    /// thumbnail (`TOILE-IO-207`). A picture no longer drawn so gets its
    /// thumbnail back (`TOILE-IO-210`).
    pub(super) fn request_sharp_media(&mut self) {
        let settled = self
            .sharp
            .settle(&self.display.nodes, self.cam.zoom, &mut self.images);
        if settled.repaint == crate::ui::sharp::Repaint::Due {
            self.data_dirty = true;
            self.needs_full = true;
        }
        if settled.ask.is_empty() {
            return;
        }
        if self.send_lossy(ToileCommand::RequestMedia {
            hashes: settled.ask.clone(),
            resolution: MediaResolution::Full,
        }) {
            self.sharp.asked(&settled.ask);
        } else {
            self.media_retry = true;
        }
    }

    /// Offer one lossy command to the Logic thread (`BUS-023`).
    ///
    /// Returns whether the command reached the queue. A full one drops it and
    /// nothing holds it. The caller offers the request again on a later frame
    /// (`BUS-024`), or undoes what it recorded for it. Every drop is logged: a
    /// board that stops re-culling leaves no trace of why (`TOILE-UI-313`). The
    /// bus gate refuses a command `ToileCommand::traffic` leaves lossless, so
    /// an edit offered here stops instead of dropping. Never blocks the UI
    /// thread.
    pub(super) fn send_lossy(&self, cmd: ToileCommand) -> bool {
        if self.fatal {
            return false;
        }
        let msg = LogicCommand::App {
            document_id: self.document_id,
            command: cmd,
        };
        match self.outbox.send_lossy(msg) {
            LossyOutcome::Sent => true,
            LossyOutcome::Dropped => {
                tracing::warn!("Toile: UI->Logic channel full, the lossy request was dropped");
                false
            }
            LossyOutcome::Refused => {
                tracing::error!("Toile: a lossless command was offered to the lossy class");
                false
            }
            LossyOutcome::Disconnected => {
                tracing::error!("Toile: UI->Logic channel disconnected");
                false
            }
        }
    }

    /// Send a mutating command (edits) through the lossless outbox.
    ///
    /// On a full queue the outbox holds the command for a later frame
    /// (`BUS-011`), and the board refuses input until the queue drains
    /// (`BUS-016`). The return says whether the command is on its way, so
    /// a caller mirroring it into the view state can decline (`BUS-018`).
    pub(super) fn send_edit(&mut self, mut cmd: ToileCommand) -> bool {
        if self.fatal {
            return false;
        }
        // Every copy, from a chord or from a menu, carries a ticket of its own,
        // so its answer settles no other (`UI-THREAD-087`).
        let copy = if let ToileCommand::CopyElements { ticket, .. } = &mut cmd {
            *ticket = Some(self.copies.ticket());
            *ticket
        } else {
            None
        };
        if matches!(
            cmd,
            ToileCommand::DuplicateElements { .. } | ToileCommand::PasteElements { .. }
        ) {
            self.copied_over = Some(self.selection.clone());
        }
        if cmd.is_mutating() {
            self.paste_step(crate::ui::paste::PasteStep::Edited);
        }
        let msg = LogicCommand::App {
            document_id: self.document_id,
            command: cmd,
        };
        let left = match self.outbox.send(msg) {
            SendOutcome::Sent => true,
            SendOutcome::Held => {
                tracing::warn!("Toile: UI->Logic channel full, edit held for a later frame");
                true
            }
            SendOutcome::Refused => {
                tracing::error!("Toile: the outbox is full, edit refused");
                false
            }
            // The shell tells the user (`BUS-050`).
            SendOutcome::ReadOnly => false,
            SendOutcome::Disconnected => {
                tracing::error!("Toile: UI->Logic channel disconnected");
                false
            }
        };
        if let Some(ticket) = copy.filter(|_| left) {
            self.copies.asked(ticket);
        }
        left
    }

    /// Offer the held lossless commands to the queue, then publish the busy
    /// level the chrome shows and the input gate reads (`BUS-016`).
    ///
    /// Called from the frame hook. A disconnected queue is fatal here as
    /// everywhere else: the Logic thread is gone, and it answers nothing.
    pub(super) fn flush_outbox(&mut self) {
        if self.fatal {
            return;
        }
        if self.outbox.flush() == SendOutcome::Disconnected {
            self.signal_fatal(ambre_commands::tr!("Logic thread disconnected"));
            return;
        }
        if self
            .busy_pub
            .publish(BusyLevel::from_busy(self.outbox.is_busy()))
            && !self.outbox.is_busy()
        {
            tracing::info!("Toile: the UI->Logic channel cleared, input resumes");
        }
    }

    /// Whether the board is refusing input because the outbox holds an edit.
    pub fn is_busy(&self) -> bool {
        self.outbox.is_busy()
    }

    /// Queue a coalesced `SetViewport` for the current camera (flushed in `update`).
    pub(super) fn queue_viewport(&mut self) {
        self.pending_viewport = Some(self.cam.to_bus_viewport());
        self.viewport_changed = true;
    }

    pub(super) fn signal_fatal(&mut self, message: &str) {
        self.forget_landing();
        if !self.fatal {
            self.fatal = true;
            ambre_canvas::signal_fatal(message);
        }
    }
}

impl ToileView {
    // -- Presence (`toile-presence`) ---------------------------------------

    /// Build this peer's presence sample from live view state: the pointer in
    /// world space, the selection, the in-flight freehand stroke and the
    /// highlighter point. The sample replaces the peer's presence whole on every
    /// receiver, so a field that is over reads as absent rather than as stale
    /// (`TOILE-178`).
    fn presence_sample(&self) -> PresencePayload {
        PresencePayload {
            // The name is stamped by the Logic thread, which holds the session
            // (`TOILE-UI-076`).
            name: None,
            cursor: Some(self.cam.screen_to_world() * self.last_pointer),
            selection: self.selection.clone(),
            // The tail alone: a sample rides the wire on every gesture frame,
            // and a long stroke would resend its whole history each time. What
            // a peer needs is where the pen is now; the finished stroke arrives
            // as a delta when it commits.
            live_stroke: self.machine.live_stroke().map(|pts| {
                pts.iter()
                    .rev()
                    .take(LIVE_STROKE_TAIL)
                    .rev()
                    .cloned()
                    .collect()
            }),
            laser: self.machine.laser().or_else(|| self.show_laser()),
            // The presentation broadcast rides its own sample, emitted by the
            // Logic thread on a slide change (`toile-presentation`).
            present_slide: None,
        }
    }

    /// Send this peer's sample if it changed or the heartbeat is due
    /// (`TOILE-UI-073`). Lossy: a dropped sample is corrected by the next one,
    /// and presence must never displace an edit on a full queue.
    pub(super) fn broadcast_presence(&mut self, now: Instant<PageLoad>) {
        if let Some(payload) = self.presence_out.due(self.presence_sample(), now) {
            // A dropped sample is not re-offered: the next one carries a fresher
            // pointer, and a queue of stale samples is worse than a gap.
            let _ = self.send_lossy(ToileCommand::Presence { payload, now });
        }
    }
}
