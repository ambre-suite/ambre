//! What the view paints: the plan of a repaint, the content of the canvas,
//! the overlay, the marks, and the video band.
use super::{AtLatest, MurmureView, Press, Repaint, Rest, RestRow, Reveal};
use crate::message::LogicCommand;
use crate::message::{MurmureCommand, ReplyEcho};
use crate::ui::composer::{BarPress, DraftOf, EDITING_LINE, typing_line};
use crate::ui::list::{JUMP_HINT, MessageList, OnScreen, row_of};
use crate::ui::paint::{Pen, Pictured, Shown, paint_jump, paint_list};
use crate::ui::select::Selecting;
use crate::{MurmurePane, Region};
use ambre_bus::Instant;
use ambre_canvas::{ContentRepaint, FrameStats, LayerRepaint, RepaintPlan, TextCache};
use ambre_core::{Flag as _, PageLoad};
use ambre_core::{Px, Size, View};
use ambre_draw::{DrawSurface, FontContext, Point, Rect};
use std::rc::Rc;

impl MurmureView {
    pub fn plan_repaint(
        &mut self,
        now: Instant<PageLoad>,
        _hud_tick: ambre_canvas::HudTick,
    ) -> RepaintPlan {
        self.flush_outbox();
        let theme = self.theme_ctl.get();
        if theme != self.theme {
            self.theme = theme;
            self.dirty = Repaint::Due;
        }
        let shown = ((self.reads.pane)(), self.lists.borrow().revision);
        let moved = shown.0 != self.painted.0;
        if moved && !self.keeps_place(self.painted.0, shown.0) {
            // Another list looks for the message of the link again.
            self.linked = None;
            self.rest_on(shown.0);
        }
        self.follow_linked();
        if shown != self.painted {
            self.painted = shown;
            self.dirty = Repaint::Due;
        } else {
            // The last paint drew these lists, so its rows name them.
            self.follow_bar(now);
        }
        // A picture on screen reached its next frame (`MURMURE-136`).
        if self.next_frame.is_some_and(|at| now >= at) {
            self.dirty = Repaint::Due;
        }
        // Rows read back after a reload, or a loss, change what the composer
        // shows: the next paint reads the shelf (`MURMURE-210`).
        let shelved = self.reads.drafts.version();
        if shelved != self.shelf_seen {
            self.shelf_seen = shelved;
            self.dirty = Repaint::Due;
        }
        // The channel region shows the call on its overlay, and each paint draws the current
        // picture of each video. So the overlay repaints at each frame while it shows a video.
        // It repaints once more at each change of the call, a voice or a mute included. The
        // list repaints only when the band changes its height (`MURMURE-620`, `MURMURE-621`).
        let stage = match self.region {
            Region::Channel if shown.0.shown_channel().is_some() => (self.reads.call)(),
            Region::Channel | Region::Thread => None,
        };
        let shows_video = |stage: &Option<crate::ui::call_videos::CallStage>| {
            stage.as_ref().is_some_and(|s| {
                s.screen.is_some()
                    || s.own.video.is_some()
                    || s.others.iter().any(|p| p.video.is_some())
            })
        };
        let overlay = if stage == self.stage && !shows_video(&stage) {
            LayerRepaint::Reuse
        } else {
            LayerRepaint::Redraw
        };
        let before = self.list_top();
        self.stage = stage;
        // A banner over the top of the channel region pushes the list under it
        // (`MURMURE-872`).
        self.covered = match self.region {
            Region::Channel => (self.reads.covered_top)(),
            Region::Thread => Px::<View>::ZERO,
        };
        // The line of a direct message nobody else reads takes the place of the
        // composer (`MURMURE-990`).
        let shut = (self.reads.shut)(self.region);
        let shuts = shut != self.shut;
        self.shut = shut;
        if self.list_top() != before || shuts {
            self.dirty = Repaint::Due;
        }
        if let Some(step) = self.kinetic.tick(now)
            && step.y() != Px::<View>::ZERO
        {
            self.scroll_by(step);
        }
        if let Some(at) = self.kinetic.held(now) {
            // A finger held still: the actions of its message open where it
            // went down (`MURMURE-423`).
            (self.reads.act_on)(self.target_at(at, Press::Held));
        }
        self.tick();
        // An edit asked from the actions of a message loads the channel's
        // composer, or the thread's for a reply, which takes the keys
        // (`MURMURE-203`, `MURMURE-526`).
        if let Some(edit) = (self.reads.take_edit)(self.region) {
            self.composer.start_edit(edit);
            self.reads.pipe.focus();
            self.dirty = Repaint::Due;
        }
        // A click in the `@` list picks its entry, and the keys stay in the
        // composer (`MURMURE-555`).
        if let Some(index) = (self.reads.take_pick)(self.region)
            && let Some(of) = self.writes_in()
        {
            self.composer.pick(of, index);
            self.typed();
            self.dirty = Repaint::Due;
        }
        // An emoji picked for the composer lands at its caret, as a paste
        // does, and the keys come back to it (`MURMURE-139`).
        if let Some(emoji) = (self.reads.take_emoji)(self.region)
            && let Some(of) = self.writes_in()
        {
            self.composer.text(of, emoji.as_str());
            self.reads.pipe.focus();
            self.typed();
            self.dirty = Repaint::Due;
        }
        // A press on mention types `@` and gives the composer the keys; one
        // on send sends as Enter does (`MURMURE-792`, `MURMURE-793`).
        if let Some(press) = (self.reads.take_bar)(self.region)
            && let Some(of) = self.writes_in()
        {
            match press {
                BarPress::Mention => {
                    self.composer.text(of, "@");
                    self.reads.pipe.focus();
                    self.typed();
                }
                BarPress::Send => self.composer.ask_send(of),
            }
            self.dirty = Repaint::Due;
        }
        // A press on the format bar toggles its style as its chord does, and
        // the keys stay in the composer (`MURMURE-432`).
        if let Some(style) = (self.reads.take_press)(self.region)
            && let Some(of) = self.writes_in()
        {
            self.composer.toggle(of, style);
            self.typed();
            self.dirty = Repaint::Due;
        }
        // A file dropped on the canvas uploads, and joins the draft once
        // the relay answers (`MURMURE-132`).
        self.upload_files();
        // A cancelled `@channel` gives its draft back, mentions and all
        // (`MURMURE-558`).
        if let Some(asked) = (self.reads.take_returned)(self.region) {
            let of = match &asked.held.reply {
                Some(reply) => DraftOf::Thread(asked.channel, reply.root),
                None => DraftOf::Channel(asked.channel),
            };
            let also = asked
                .held
                .reply
                .as_ref()
                .map_or(ReplyEcho::ThreadOnly, |r| r.also_in_channel);
            let mut held = asked.held;
            self.composer
                .uploads_mut()
                .restore(of, std::mem::take(&mut held.attachments));
            if self.composer.restore(of, held.draft, also) {
                self.reads.pipe.focus();
                self.dirty = Repaint::Due;
            }
        }
        // A send the storage cap refused gives its draft back to the
        // channel's composer, once that holds no other (`MURMURE-862`).
        if self.region == Region::Channel {
            self.take_capped();
        }
        let dirty = std::mem::take(&mut self.dirty);
        RepaintPlan {
            content: match dirty {
                Repaint::Due => ContentRepaint::Full,
                Repaint::Clean => ContentRepaint::Reuse,
            },
            content_strip: None,
            overlay,
            backdrop: self.theme.palette().content_bg,
        }
    }

    /// Paint the list this region shows, and move the read cursor once its
    /// latest message shows (`MURMURE-115`, `MURMURE-497`).
    pub fn paint_content<S: DrawSurface>(
        &mut self,
        surface: &mut S,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
        _strip: Option<Rect>,
    ) {
        let pane = (self.reads.pane)();
        let writes_in = self.writes_in();
        let (size, palette) = (self.below(), self.theme.palette());
        // A draft kept on the device comes back on its paint, and the draft
        // painted is kept (`MURMURE-210`, `MURMURE-212`).
        self.composer.unshelve(writes_in, &self.reads.drafts);
        if self.region == Region::Channel {
            let held = (self.reads.cap_line)(self.composer.frame_band());
            self.composer
                .hold(held.map(|(channel, room)| (DraftOf::Channel(channel), room)));
        }
        let sent = self.composer.flush(font_cx, writes_in, size, palette);
        self.composer.shelve(&self.reads.drafts);
        // A second Enter came before this paint: the next one sends it.
        if self.composer.sends() {
            self.dirty = Repaint::Due;
        }
        if let Some(sent) = sent {
            if let Some(DraftOf::Channel(channel)) = sent.message_to() {
                (self.reads.cap_sent)(channel);
            }
            // The view stamps the time of the message or the edit
            // (`MURMURE-199`, `MURMURE-203`).
            let now = self.now();
            self.send(sent.command(now));
        }
        // The draft is drawn, so what the last key did is said
        // (`MURMURE-571` to `MURMURE-574`).
        if let Some(text) = self.composer.take_said() {
            (self.reads.announce)(&text);
        }
        let list_size = Size::new(self.size.width, self.list_height());
        // The list and the composer lie under the video region (`MURMURE-620`).
        surface.push_transform(ambre_draw::Affine::translate((
            0.0,
            f64::from(self.list_top().get()),
        )));
        // Pictures and text draw over every fill, the composer's band too. So
        // the clip keeps a row inside the list (`MURMURE-934`).
        surface.push_clip(crate::ui::paint::view_rect(
            Px::<View>::ZERO,
            Px::<View>::ZERO,
            list_size.width,
            list_size.height,
        ));
        let lists = Rc::clone(&self.lists);
        let lists = lists.borrow();
        let empty = MessageList::default();
        let list = self.shown(&lists.conversations, pane).unwrap_or(&empty);
        // A thread shows its root at the head of its replies (`MURMURE-806`).
        let root = match (self.region, pane) {
            (Region::Thread, MurmurePane::Thread { channel, root }) => lists
                .conversations
                .channel(channel)
                .and_then(|list| list.message(root.message)),
            _ => None,
        };
        let unread = self
            .unread_line
            .above(self.list_of(pane), &lists.conversations);
        let keys = list.keys();
        let anchor = match self.rest {
            Rest::Row { key, anchor_y } => row_of(&keys, key).map(|i| (i, anchor_y)),
            Rest::Latest => None,
        };
        self.pending = if matches!(self.rest, Rest::Row { .. }) && anchor.is_none() {
            RestRow::Awaited
        } else {
            RestRow::Listed
        };
        let at_bottom = self.rest == Rest::Latest;
        let focus = self.focus.and_then(|key| row_of(&keys, key));
        if focus.is_none() {
            self.focus = None;
        }
        self.pictures.borrow_mut().begin_paint(self.region);
        let shelf = Rc::clone(&self.pictures);
        let shelf = shelf.borrow();
        let faces = Rc::clone(&self.faces);
        let faces = faces.borrow();
        let pen = Pen {
            surface: &mut *surface,
            font_cx: &mut *font_cx,
            cache: &mut *text_cache,
            palette: self.theme.palette(),
        };
        let painted = paint_list(
            pen,
            Shown {
                list,
                unread,
                anchor,
                focus,
                linked: self.marked_row(&keys),
                selecting: self.selecting,
                me: (self.reads.me)(),
                pictures: Some(Pictured {
                    shelf: &shelf,
                    faces: &faces,
                    now: (self.reads.now)(),
                    motion: (self.reads.motion)(),
                }),
                theme: self.theme,
                calendar: Some(crate::ui::paint::Calendar {
                    now: self.now(),
                    day_of: &*self.reads.day_of,
                }),
                root,
            },
            list_size,
            &*self.reads.name_of,
            &*self.reads.time_of,
        );
        surface.pop_clip();
        drop(shelf);
        self.show_pictures(pane, &painted);
        self.last = Some(painted.clone());
        // A link whose text names another host asks first; any other
        // opens at once (`MURMURE-898`).
        if let Some(link) = &painted.link {
            match crate::ui::links::check(&link.shown, &link.address) {
                Some(check) => (self.reads.check_link)(check),
                None => (self.reads.open_link)(&link.address),
            }
        }
        if let Some((i, emoji)) = painted.chip.clone() {
            self.press_chip(i, emoji);
        }
        if let Some(file) = painted.file.clone() {
            self.fetch_file(pane, file);
        }
        if let Some((i, call)) = painted.join
            && let Some(target) = self.target_of_row(i)
        {
            (self.reads.join_call)(call, target.channel);
        }
        if let Some(i) = painted.thread {
            self.press_thread(i);
        }
        // A selection moves no read cursor: only what the paint shows does
        // (`MURMURE-427`).
        self.selecting = Selecting {
            selection: painted.selection,
            ..Selecting::default()
        };
        self.settle(&painted, &keys);
        if self.reveal == Reveal::Due {
            self.reveal_focus(&painted, focus, &keys);
        }
        let latest_shown = painted.latest_shown == OnScreen::Shown;
        // A filled call leaves the list no height, and so no control back to its latest message.
        let higher_up = !latest_shown && !list.is_empty() && list_size.height > Px::<View>::ZERO;
        let palette = self.theme.palette();
        let shown_before = self.jump.is_some();
        self.jump = higher_up.then(|| paint_jump(surface, font_cx, text_cache, list_size, palette));
        // Who types where this region writes, by name: the channel, or the
        // thread (`MURMURE-517`, `MURMURE-537`).
        let names: Vec<Option<ambre_core::Validated<ambre_core::DisplayName>>> = match writes_in {
            Some(DraftOf::Channel(channel)) => lists.conversations.typing(channel, None),
            Some(DraftOf::Thread(channel, root)) => lists.conversations.typing(channel, Some(root)),
            None => &[],
        }
        .iter()
        .map(|user| (self.reads.name_of)(*user))
        .collect();
        // An edit names itself in the strip, and how to leave it.
        let typing = match writes_in {
            Some(of) if self.composer.editing(of) => {
                Some(ambre_commands::shown(&EDITING_LINE).to_owned())
            }
            _ => typing_line(&names),
        };
        let pen = Pen {
            surface,
            font_cx,
            cache: text_cache,
            palette,
        };
        // An empty composer of a channel names it (`MURMURE-787`), and the
        // box of a thread names its channel (`MURMURE-801`).
        let name = match writes_in {
            Some(DraftOf::Channel(channel) | DraftOf::Thread(channel, _)) => {
                (self.reads.channel_name)(channel)
            }
            None => None,
        };
        let words = crate::ui::composer::channel_hint(name.as_ref());
        let also = crate::ui::composer::also_words(name.as_ref());
        let hint = crate::ui::composer::Hint {
            words: &words,
            also: &also,
            ink: self.theme.chrome_palette().text_faint,
        };
        let caret = self
            .composer
            .paint(pen, writes_in, typing.as_deref(), hint, size);
        surface.pop_transform();
        // The caret, the mention list and the format bar sit in the region, under the video
        // region.
        let top = self.list_top();
        let caret = caret.map(|mut caret| {
            caret.at = ambre_core::Point::new(caret.at.x, caret.at.y + top);
            caret
        });
        if let Some(caret) = caret {
            // The input method opens where the caret is (`MURMURE-430`).
            self.reads
                .pipe
                .set_caret(caret.at, caret.tall.max(Px::<View>::new(1.0)));
        }
        self.list_mentions(caret.map(|caret| caret.at));
        // The format bar hangs over a selection, and leaves with it.
        let bar = caret
            .zip(writes_in)
            .and_then(|(caret, of)| self.composer.mark_bar(of, caret.at, self.region));
        if bar != self.barred {
            self.barred.clone_from(&bar);
            (self.reads.show_bar)(self.region, bar);
        }
        if higher_up && !shown_before {
            // The control shows: End reaches it from the keyboard
            // (`MURMURE-509`).
            (self.reads.announce)(ambre_commands::shown(&JUMP_HINT));
        }
        let rest = AtLatest::from_bool(at_bottom && latest_shown);
        self.hear_latest(self.list_of(pane), list, rest);
        if self.region == Region::Channel
            && painted.oldest_shown == OnScreen::Shown
            && let Some((channel, oldest)) = pane.shown_channel().zip(list.oldest_segment())
            && self.asked_older.replace(oldest) != Some(oldest)
        {
            // The oldest row is on screen: the segment before it loads, once
            // per segment (`MURMURE-191`).
            self.send(LogicCommand::Channel {
                channel_id: channel,
                command: MurmureCommand::LoadOlder { segment: oldest },
            });
        }
        let Some(latest) = list
            .latest()
            .map(|m| m.id)
            // A link the page followed reads nothing (`MURMURE-354`).
            .filter(|_| latest_shown && self.linked.is_none())
        else {
            return;
        };
        let command = match (self.region, pane) {
            (Region::Channel, pane) => pane
                .shown_channel()
                .and_then(|channel| self.marks.drawn(channel, latest)),
            (Region::Thread, MurmurePane::Thread { channel, root }) => lists
                .conversations
                .thread_document(channel, root.message)
                .and_then(|thread| self.marks.thread_drawn(channel, thread, latest)),
            (Region::Thread, _) => None,
        };
        if let Some(command) = command {
            self.send(command);
        }
    }

    pub fn paint_overlay<S: DrawSurface>(
        &mut self,
        surface: &mut S,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
        _stats: &FrameStats,
    ) {
        // The video region of the call, which the list gave up (`MURMURE-620`).
        let faces = Rc::clone(&self.faces);
        let faces = faces.borrow();
        let mut pen = crate::ui::call_videos::Pen {
            font_cx,
            cache: text_cache,
            palette: self.theme.palette(),
            chrome: self.theme.chrome_palette(),
            faces: Some(&faces),
        };
        crate::ui::call_videos::paint(
            surface,
            &mut pen,
            self.stage.as_ref(),
            self.band(),
            &*self.reads.name_of,
        );
    }

    /// Paint the marks of the video region over the pictures the render runtime drew. They are
    /// the name chips, the mark of a mute, the ring of a speaker and the arrows of the pages
    /// (`MURMURE-651`, `CALL-015`).
    pub fn paint_marks<S: DrawSurface>(
        &mut self,
        surface: &mut S,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
    ) {
        let mut pen = crate::ui::call_videos::Pen {
            font_cx,
            cache: text_cache,
            palette: self.theme.palette(),
            chrome: self.theme.chrome_palette(),
            faces: None,
        };
        crate::ui::call_videos::paint_marks(
            surface,
            &mut pen,
            self.stage.as_ref(),
            self.band(),
            &*self.reads.name_of,
            self.call_hover,
        );
    }

    /// Where the video region lies: at the top of the channel region, above the list.
    fn band(&self) -> crate::ui::call_videos::Band {
        crate::ui::call_videos::Band {
            top: Px::<View>::ZERO,
            height: self.video_band(),
            width: self.size.width,
        }
    }

    /// The video of each slot the region shows, in its tile, for the render runtime to draw
    /// over the overlay (`MURMURE-620`, `CALL-015`). Empty while no video arrives.
    pub fn video_tiles(&self) -> Vec<crate::ui::call_videos::Picture> {
        self.placed()
            .map(|placed| crate::ui::call_videos::videos(&placed))
            .unwrap_or_default()
    }

    /// Where each tile of the call lies, `None` out of a call.
    pub(super) fn placed(&self) -> Option<crate::ui::call_videos::Placed> {
        let stage = self.stage.as_ref()?;
        Some(crate::ui::call_videos::place(self.band(), stage))
    }

    /// What a press at `at` asks of the call. An arrow turns the page, and the pin button of a
    /// participant's tile pins it (`MURMURE-654`, `MURMURE-668`).
    pub(super) fn call_press(&self, at: Point) -> Option<crate::ui::call_videos::CallPress> {
        self.placed()?.press_at(at)
    }
}
