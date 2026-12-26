//! The bridges to the comments panel and the deck panel.

use super::*;

/// What the comments panel and the deck panel show, for a host test. The
/// browser build holds the same answers in signals. Without this double a
/// host test cannot see a panel that keeps a stale answer (`TOILE-UI-500`).
/// Every panel starts closed, so a test that opens none reads nothing.
#[cfg(all(test, not(target_arch = "wasm32")))]
#[derive(Default)]
pub(super) struct HostPanels {
    pub(super) comments: PanelState,
    pub(super) threads: Vec<crate::message::CommentSummary>,
    pub(super) thread: Option<crate::message::CommentThread>,
    pub(super) deck: PanelState,
    /// Whether the context panel shows, which holds the frames section
    /// (`CHROME-251`).
    pub(super) frames: PanelState,
    pub(super) deck_view: crate::message::DeckView,
    pub(super) notes: Option<(Id<ambre_core::id::Frame>, String)>,
}

impl ToileView {
    // -- Comments bridge (`toile-comments`) --------------------------------

    /// Open `thread` in the panel: ask Logic for it whole (the board carries no
    /// body, `TOILE-205`) and show the panel (`TOILE-UI-082`).
    pub(super) fn open_thread(&mut self, thread: Id<Thread>) {
        self.show_comments_panel();
        self.send_edit(ToileCommand::ReadComments {
            thread: Some(thread),
        });
    }

    /// Re-read what the panel shows after `thread` changed (`TOILE-UI-310`):
    /// the board-wide list always, and the open thread when it is that one. The
    /// panel keeps no answer of its own (`TOILE-UI-023`).
    #[cfg(target_arch = "wasm32")]
    pub(super) fn reread_comments(&mut self, thread: &Id<Thread>) {
        let panel = self.comments.panel.get_untracked();
        let showing = self.comments.open.get_untracked().map(|t| t.id);
        self.reread_comments_shown(panel, showing.as_ref(), thread);
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn reread_comments(&mut self, _thread: &Id<Thread>) {
        #[cfg(test)]
        {
            let panel = self.host.comments;
            let showing = self.host.thread.as_ref().map(|t| t.id.clone());
            self.reread_comments_shown(panel, showing.as_ref(), _thread);
        }
    }

    /// The re-read itself, over what the panel shows: whether it is open, and
    /// the thread it shows whole. A closed panel reads nothing. The list waits
    /// for the next frame, so a peer's delta that names many threads reads it
    /// once and never fills the outbox.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn reread_comments_shown(
        &mut self,
        panel: PanelState,
        showing: Option<&Id<Thread>>,
        thread: &Id<Thread>,
    ) {
        if !panel.is_open() {
            return;
        }
        self.comment_list = super::state::CommentList::Stale;
        if showing == Some(thread) {
            self.send_edit(ToileCommand::ReadComments {
                thread: Some(thread.clone()),
            });
        }
    }

    /// Show the panel and refresh its board-wide list.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn show_comments_panel(&mut self) {
        self.comments.panel.set(PanelState::Open);
        self.send_edit(ToileCommand::ReadComments { thread: None });
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn show_comments_panel(&mut self) {}

    /// Publish the board-wide list the panel renders.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn publish_comment_list(&mut self, list: Vec<crate::message::CommentSummary>) {
        self.comments.list.set(list);
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn publish_comment_list(&mut self, _list: Vec<crate::message::CommentSummary>) {
        #[cfg(test)]
        {
            self.host.threads = _list;
        }
    }

    /// Publish the one thread the panel shows whole.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn publish_comment_thread(&mut self, thread: crate::message::CommentThread) {
        self.comments.open.set(Some(thread));
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn publish_comment_thread(&mut self, _thread: crate::message::CommentThread) {
        #[cfg(test)]
        {
            self.host.thread = Some(_thread);
        }
    }

    /// Open the composer the comment tool dropped (`TOILE-UI-307`).
    #[cfg(target_arch = "wasm32")]
    pub(super) fn open_composer(&mut self, draft: CommentDraft) {
        self.comments.draft.set(Some(draft));
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn open_composer(&mut self, _draft: CommentDraft) {}

    /// Drop everything the panel shows: a route change leaves the board whose
    /// threads these are.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn clear_comments(&mut self) {
        self.comments.panel.set(PanelState::Closed);
        self.comments.list.set(Vec::new());
        self.comments.open.set(None);
        self.comments.draft.set(None);
        self.comments.intent.set(None);
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn clear_comments(&mut self) {}

    /// Drop everything the deck panel shows: a closed document leaves no deck.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn clear_deck(&mut self) {
        self.deck.panel.set(PanelState::Closed);
        self.deck.view.set(Default::default());
        self.deck.intent.set(None);
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn clear_deck(&mut self) {}

    /// Drain the intent the panel or the composer emitted this frame. The DOM
    /// names no camera and holds no command queue, so the view carries each
    /// one out (`TOILE-UI-023`). Wasm-only; a host no-op keeps `update`
    /// cfg-agnostic.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn drain_comment_intent(&mut self) {
        let Some(intent) = self.comments.intent.get_untracked() else {
            return;
        };
        self.comments.intent.set(None);
        match intent {
            CommentIntent::Post(body) => {
                // An empty post is not a thread: leave the composer open rather
                // than close it on a stray Enter.
                if body.is_empty() {
                    return;
                }
                let Some(draft) = self.comments.draft.get_untracked() else {
                    return;
                };
                self.comments.draft.set(None);
                self.send_edit(ToileCommand::CreateComment {
                    anchor: draft.anchor,
                    body,
                    ts: wall_clock(),
                });
            }
            CommentIntent::Discard => self.comments.draft.set(None),
            CommentIntent::Reply { thread, body } => {
                if body.is_empty() {
                    return;
                }
                self.send_edit(ToileCommand::ReplyComment {
                    thread,
                    body,
                    ts: wall_clock(),
                });
            }
            CommentIntent::Edit {
                thread,
                message,
                delta,
            } => {
                self.send_edit(ToileCommand::EditComment {
                    thread,
                    message,
                    delta,
                    ts: wall_clock(),
                });
            }
            CommentIntent::Resolve { thread, state } => {
                self.send_edit(ToileCommand::ResolveThread { thread, state });
            }
            CommentIntent::Focus { thread, anchor } => {
                self.focus_thread(&anchor);
                self.open_thread(thread);
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn drain_comment_intent(&mut self) {}

    // -- Deck bridge (`toile-presentation`) --------------------------------

    /// Show the deck panel and read the board's frames into it.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn show_deck_panel(&mut self) {
        self.deck.panel.set(PanelState::Open);
        self.send_edit(ToileCommand::ReadDeck);
    }
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(super) fn show_deck_panel(&mut self) {}

    /// Ask the chrome for the presenter view's window (`TOILE-UI-487`).
    #[cfg(target_arch = "wasm32")]
    pub(super) fn open_presenter_view(&mut self) {
        self.deck.presenter_view.set(PanelState::Open);
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn open_presenter_view(&mut self) {
        self.presenter_view_asked = crate::ui::PanelState::Open;
    }

    /// Read the deck on entering the show, for the strip of the presenter
    /// view (`TOILE-UI-487`). The host build holds no panel to fill.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn read_show_deck(&mut self) {
        self.send_edit(ToileCommand::ReadDeck);
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn read_show_deck(&mut self) {}

    /// Re-read the deck after it changed, while the panel is open.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn reread_deck(&mut self) {
        self.reread_deck_shown(self.deck.panel.get_untracked());
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn reread_deck(&mut self) {
        #[cfg(test)]
        self.reread_deck_shown(self.host.deck);
    }

    /// The re-read itself, over whether the panel is open
    /// (`TOILE-FEAT-098`). A closed panel reads nothing.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn reread_deck_shown(&mut self, panel: PanelState) {
        if panel.is_open() {
            self.send_edit(ToileCommand::ReadDeck);
        }
    }

    /// Read the board's frames when a surface lists them (`TOILE-FEAT-098`,
    /// `CHROME-251`).
    #[cfg(target_arch = "wasm32")]
    pub(super) fn reread_frames(&mut self) {
        self.reread_frames_shown(self.deck.panel.get_untracked(), PanelState::Open);
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn reread_frames(&mut self) {
        #[cfg(test)]
        self.reread_frames_shown(self.host.deck, self.host.frames);
    }

    /// The re-read itself. Two surfaces list the frames: the deck panel, and
    /// the frames section the context panel shows with nothing selected.
    #[cfg(any(target_arch = "wasm32", test))]
    pub(super) fn reread_frames_shown(&mut self, deck: PanelState, context: PanelState) {
        let section = context.is_open() && self.selection.is_empty() && self.arrows.is_empty();
        if deck.is_open() || section {
            self.send_edit(ToileCommand::ReadDeck);
        }
    }

    /// Ask for the notes of a lone selected element, which the board answers
    /// for a frame alone, and stop watching any other selection
    /// (`TOILE-UI-491`). The panel drops the notes it showed until the answer
    /// lands, so it never shows one frame's notes under another.
    pub(super) fn watch_notes(&mut self) {
        let lone = match self.selection.as_slice() {
            [one] => Some(one.clone()),
            _ => None,
        };
        if lone == self.watched_notes {
            return;
        }
        self.clear_frame_notes();
        self.watched_notes = lone.clone();
        self.send_edit(ToileCommand::WatchNotes(lone));
    }

    /// Publish the notes of the watched frame, and drop an answer about any
    /// other: the selection may have moved on since the ask.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn publish_frame_notes(&mut self, frame: Id<ambre_core::id::Frame>, text: String) {
        let watched = self.watched_notes.as_ref().map(Id::as_str);
        if watched == Some(frame.as_str()) {
            self.deck.notes.set(Some(deck::FrameNotes { frame, text }));
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn publish_frame_notes(&mut self, _frame: Id<ambre_core::id::Frame>, _text: String) {
        #[cfg(test)]
        if self.watched_notes.as_ref().map(Id::as_str) == Some(_frame.as_str()) {
            self.host.notes = Some((_frame, _text));
        }
    }

    /// Drop the notes the panel shows.
    #[cfg(target_arch = "wasm32")]
    fn clear_frame_notes(&mut self) {
        if self.deck.notes.get_untracked().is_some() {
            self.deck.notes.set(None);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn clear_frame_notes(&mut self) {
        #[cfg(test)]
        {
            self.host.notes = None;
        }
    }

    /// Keep the frames the show plays, whose pictures the chrome draws
    /// (`TOILE-UI-495`). A changed list is drawn once the board settles, and
    /// a show in progress draws its current and next slide at once.
    pub(super) fn picture_deck(&mut self, view: &crate::message::DeckView) {
        let rows: Vec<_> = view.show.iter().map(|row| row.id.clone()).collect();
        if rows != self.pictured {
            self.pictured = rows;
            self.picture_clock.arm(self.frame_now);
            self.ask_stage_pictures();
        }
    }

    /// Ask for the pictures of every slide once the board has settled
    /// (`TOILE-UI-495`). The converter thread draws them, one job a frame.
    pub(super) fn draw_pictures(&mut self, now: ambre_core::Instant<ambre_core::PageLoad>) {
        if self.picture_clock.fire(now) {
            self.ask_thumbnails();
        }
    }

    /// Ask for the thumbnail of every slide, in the theme of the page.
    fn ask_thumbnails(&mut self) {
        if !self.pictured.is_empty() {
            self.send_edit(ToileCommand::PictureSlides {
                frames: self.pictured.clone(),
                size: crate::message::SlidePictureSize::Thumb,
                theme: self.page_theme(),
            });
        }
    }

    /// The page changed theme: read the pictures of that theme, and draw
    /// them again at once (`TOILE-UI-495`). The other theme's pictures are
    /// the ones drawn last.
    pub(super) fn picture_theme(&mut self) {
        self.show_picture_theme();
        self.ask_thumbnails();
        self.ask_stage_pictures();
    }

    /// The theme of the page, as the Logic thread reads it.
    fn page_theme(&self) -> crate::message::PageTheme {
        match self.theme {
            ambre_canvas::Theme::Dark => crate::message::PageTheme::Dark,
            ambre_canvas::Theme::Light => crate::message::PageTheme::Light,
        }
    }

    /// Tell the chrome which theme's pictures to show.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn show_picture_theme(&mut self) {
        let theme = self.page_theme();
        self.deck.pictures.update(|held| held.show(theme));
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn show_picture_theme(&mut self) {}

    /// Ask for the stage pictures of the current slide and the next one,
    /// which the presenter view shows large (`TOILE-UI-495`).
    pub(super) fn ask_stage_pictures(&mut self) {
        if !self.present.is_presenting() {
            return;
        }
        let frames = crate::ui::deck::stage_frames(&self.pictured, self.show_at.index());
        if !frames.is_empty() {
            self.send_edit(ToileCommand::PictureSlides {
                frames,
                size: crate::message::SlidePictureSize::Stage,
                theme: self.page_theme(),
            });
        }
    }

    /// Hold a picture of a slide where the chrome reads it (`TOILE-UI-495`).
    #[cfg(target_arch = "wasm32")]
    pub(super) fn publish_slide_picture(
        &mut self,
        frame: &Id<ambre_core::id::Frame>,
        picture: (crate::message::SlidePictureSize, crate::message::PageTheme),
        png: ambre_core::Payload<ambre_client_core::FileBytes>,
    ) {
        let png = deck::SlidePng::new(png);
        self.deck
            .pictures
            .update(|held| held.insert(frame, picture, png));
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn publish_slide_picture(
        &mut self,
        _frame: &Id<ambre_core::id::Frame>,
        _picture: (crate::message::SlidePictureSize, crate::message::PageTheme),
        _png: ambre_core::Payload<ambre_client_core::FileBytes>,
    ) {
    }

    /// Publish the frames the panel renders.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn publish_deck(&mut self, view: crate::message::DeckView) {
        // A frame that left the show takes its pictures with it.
        self.deck.pictures.update(|held| held.retain(&view.show));
        self.deck.view.set(view);
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn publish_deck(&mut self, _view: crate::message::DeckView) {
        #[cfg(test)]
        {
            self.host.deck_view = _view;
        }
    }

    /// Drain the intent the deck panel emitted this frame. Each edit answers
    /// with the whole new order, which is the only shape `SetSlideOrder` takes.
    /// An edit the model refuses (a frame already on the deck, a rank past its
    /// end) sends nothing, so it costs no undo item.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn drain_deck_intent(&mut self) {
        let Some(intent) = self.deck.intent.get_untracked() else {
            return;
        };
        self.deck.intent.set(None);
        // Each edit is over the order the show plays. With none written, the
        // show plays every frame in reading order, so the first edit writes
        // that order whole (`TOILE-FEAT-117`).
        let view = self.deck.view.get_untracked();
        let order: Vec<Id<ambre_core::id::Frame>> =
            deck::rows(&view).iter().map(|f| f.id.clone()).collect();
        let next = match intent {
            DeckIntent::Add(frame) => deck::add(&order, &frame),
            DeckIntent::Remove(at) => deck::remove(&order, at),
            DeckIntent::Shift(at, to) => deck::shift(&order, at, to),
            DeckIntent::MoveTo(from, to) => deck::move_to(&order, from, to),
            // An empty order plays every frame in reading order. A board with
            // no order written has nothing to drop.
            DeckIntent::ByPosition => (!view.slides.is_empty()).then(Vec::new),
            DeckIntent::EditNotes { frame, base, delta } => {
                self.send_edit(ToileCommand::EditNotes { frame, base, delta });
                return;
            }
            DeckIntent::NewSlide(format) => {
                self.add_slide(format);
                return;
            }
            DeckIntent::Goto(at) => {
                self.send_edit(ToileCommand::GotoSlide(at));
                return;
            }
            // The engine refuses a non-frame and a name that changed nothing,
            // so the panel sends what was typed and reads the answer back
            // (`TOILE-250`, `TOILE-251`).
            DeckIntent::Rename(frame, name) => {
                self.send_edit(ToileCommand::RenameFrame {
                    frame: frame.into(),
                    name,
                });
                return;
            }
            // The frames section selects the frame, as a click on its title
            // does (`CHROME-251`).
            DeckIntent::Select(frame) => {
                self.arrows.clear();
                self.selection = vec![frame.into()];
                self.overlay_dirty = true;
                return;
            }
        };
        if let Some(order) = next {
            self.send_edit(ToileCommand::SetSlideOrder { order });
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn drain_deck_intent(&mut self) {}

    /// Run the grid or laser press the control bar of the show emitted this
    /// frame, as its key would (`TOILE-UI-473`).
    #[cfg(target_arch = "wasm32")]
    pub(super) fn drain_show_intent(&mut self) {
        let Some(intent) = self.deck.show_intent.get_untracked() else {
            return;
        };
        self.deck.show_intent.set(None);
        if !self.present.is_presenting() {
            return;
        }
        let key = match intent {
            crate::ui::show::ShowIntent::Grid => ambre_commands::KeyChar::G,
            crate::ui::show::ShowIntent::Laser => ambre_commands::KeyChar::L,
        };
        let _ = self.show_key(
            ambre_commands::Key::Char(key),
            ambre_commands::ModifierKeys::NONE,
        );
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn drain_show_intent(&mut self) {}

    /// Publish what the control bar of the show draws pressed.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn publish_show_bar(&self) {
        let bar = self.show.bar();
        if self.deck.show_bar.get_untracked() != bar {
            self.deck.show_bar.set(bar);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn publish_show_bar(&self) {}

    /// Bring the camera to a thread's anchor (`TOILE-UI-309`). A point anchor is
    /// its own target. An element anchor may sit outside the culled set. The
    /// view asks Logic for its bounds and recentres when the answer lands, the
    /// same round trip as the find focus.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub(super) fn focus_thread(&mut self, anchor: &CommentAnchor) {
        match anchor {
            CommentAnchor::Point(at) => {
                self.cam.center = *at;
                self.needs_full = true;
                self.queue_viewport();
            }
            CommentAnchor::Element(id) => {
                self.recentre_on(id.clone());
            }
        }
    }

    /// Bring `id` to the middle of the view once Logic answers its box, and
    /// leave the zoom as it is.
    pub(super) fn recentre_on(&mut self, id: Id<Element>) {
        self.pending_recentre = Some(id.clone());
        self.send_edit(ToileCommand::RequestSelectionStats {
            ids: vec![id],
            kind: StatsRequestKind::Recentre,
        });
    }
}
