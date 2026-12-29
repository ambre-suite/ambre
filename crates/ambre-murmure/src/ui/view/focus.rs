//! The rows a key or a pointer targets, and the focus of the list with its
//! move and its reveal. The rows marked read and the retry of a failed row
//! sit here too.

use super::{
    AT_FRACTION, CHANNEL_CANVAS, ListOf, MurmureView, Press, REVEAL_SLACK, Repaint, Rest, RestRow,
    Reveal, THREAD_CANVAS, down, on_screen,
};
use crate::message::LogicCommand;
use crate::message::{MessageAt, MessageView, MurmureCommand};
use crate::ui::commands::{
    EDIT, FromThread, MessageAction, MessageTarget, PendingEdit, REPLY, Writer, message_action,
};
use crate::ui::composer::DraftOf;
use crate::ui::list::{ListRow, Row, RowKey, row_of};
use crate::ui::paint::{Painted, RowBounds};
use crate::{MessageRef, MurmurePane, Region};
use ambre_core::id::{Channel, Document, Id};
use ambre_core::index::{Delta, IdxVec, Pos};
use ambre_core::{Css, Px, View};
use ambre_draw::wheel::WheelDeltaMode;
use std::rc::Rc;

impl MurmureView {
    /// The message under `(x, y)` at the last paint, as the target of its
    /// actions. A [`Press::Held`] keeps the point, where a long press opens
    /// them. `None` on a band, between rows, or on the control to the latest.
    pub(super) fn target_at(
        &self,
        at: ambre_core::Point<Px<View>>,
        press: Press,
    ) -> Option<MessageTarget> {
        if self.on_jump(on_screen(at)) || self.in_composer(at.y) {
            return None;
        }
        let i = self.last.as_ref()?.row_at(at.y)?;
        let mut target = self.target_of_row(i)?;
        target.pressed = (press == Press::Held).then_some(at);
        Some(target)
    }

    /// The message of the row `i` of the list on screen, as the target of
    /// its actions. `None` on a band.
    pub(super) fn target_of_row(&self, i: Pos<ListRow>) -> Option<MessageTarget> {
        let pane = (self.reads.pane)();
        let lists = self.lists.borrow();
        let list = self.shown(&lists.conversations, pane)?;
        let message = list.rows().get(i)?.message()?;
        let (channel, at) = match (self.region, pane) {
            (Region::Thread, MurmurePane::Thread { channel, root }) => {
                (channel, MessageAt::Thread(root.message))
            }
            (Region::Channel, pane) => (
                pane.shown_channel()?,
                MessageAt::Segment(list.segment_of(message.id)?),
            ),
            (Region::Thread, _) => return None,
        };
        Some(self.target_of(channel, at, message))
    }

    /// `message`, lying at `at` in `channel`, as the target of its actions.
    fn target_of(
        &self,
        channel: Id<Channel>,
        at: MessageAt,
        message: &MessageView,
    ) -> MessageTarget {
        MessageTarget {
            channel,
            at,
            message: message.id,
            author: message.author,
            text: message.text.clone(),
            mentions: message.mentions.clone(),
            styles: message.styles.clone(),
            writer: if message.notice.is_some() {
                Writer::Channel
            } else {
                Writer::Member
            },
            deleted: message.deleted,
            pressed: None,
            canvas: match self.region {
                Region::Channel => CHANNEL_CANVAS,
                Region::Thread => THREAD_CANVAS,
            },
            from_thread: message
                .also_in_thread
                .map(|thread| self.root_of(channel, thread)),
            call: message.call.clone(),
        }
    }

    /// A press on the thread summary of the row `i`, or on the line of a
    /// copy, runs the reply action of its message (`MURMURE-941`).
    pub(super) fn press_thread(&self, i: Pos<ListRow>) {
        let Some(target) = self.target_of_row(i) else {
            return;
        };
        match message_action(REPLY, &target, (self.reads.me)()) {
            Some(MessageAction::Open(pane)) => (self.reads.open)(pane),
            Some(MessageAction::Send(command)) => self.send(command),
            _ => {}
        }
    }

    /// Where the root of `thread` lies in the list of `channel`, so the
    /// reply action on its copy opens it (`MURMURE-533`).
    fn root_of(&self, channel: Id<Channel>, thread: Id<Document>) -> FromThread {
        let lists = self.lists.borrow();
        let Some(list) = lists.conversations.channel(channel) else {
            return FromThread::Unloaded(thread);
        };
        let rows = list.rows();
        rows.iter()
            .filter_map(|row| row.message())
            .find(|message| {
                message
                    .thread
                    .as_ref()
                    .is_some_and(|t| t.document == thread)
            })
            .and_then(|root| {
                let segment = list.segment_of(root.id)?;
                Some(FromThread::Root(MessageRef {
                    segment,
                    message: root.id,
                }))
            })
            .unwrap_or(FromThread::Unloaded(thread))
    }

    /// The edit of the latest message of the member in the channel or the
    /// thread `of`, that the edit action takes, `None` with none. Another
    /// member's message, a notice and a deleted message are passed over
    /// (`MURMURE-179`). In a thread, the latest reply (`MURMURE-527`).
    pub(super) fn last_own_edit(&self, of: DraftOf) -> Option<PendingEdit> {
        let me = (self.reads.me)()?;
        let lists = self.lists.borrow();
        let talks = &lists.conversations;
        let list = match of {
            DraftOf::Channel(channel) => talks.channel(channel)?,
            DraftOf::Thread(channel, root) => talks.thread(channel, root)?,
        };
        let rows = list.rows();
        rows.iter()
            .rev()
            .filter_map(|row| row.message())
            .filter(|message| message.author == me)
            .find_map(|message| {
                let at = match of {
                    DraftOf::Channel(_) => MessageAt::Segment(list.segment_of(message.id)?),
                    DraftOf::Thread(_, root) => MessageAt::Thread(root),
                };
                let target = self.target_of(of.channel(), at, message);
                match message_action(EDIT, &target, Some(me)) {
                    Some(MessageAction::Edit(edit)) => Some(edit),
                    _ => None,
                }
            })
    }

    /// Mark the channel on screen read, as Escape in its list asks
    /// (`MURMURE-522`). `false` in the thread's region, which leaves the key.
    pub(super) fn mark_shown_read(&self) -> bool {
        let Some(channel_id) = self.composer_channel() else {
            return false;
        };
        self.send(LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::MarkRead,
        });
        true
    }

    /// Close the thread the thread's region shows, back to its channel at
    /// the root, and mark nothing read (`MURMURE-528`, `MURMURE-529`).
    /// Answers whether a thread closed.
    pub(super) fn close_thread(&self) -> bool {
        let shown = matches!((self.reads.pane)(), MurmurePane::Thread { .. });
        if self.region != Region::Thread || !shown {
            return false;
        }
        (self.reads.back)();
        true
    }

    /// Bring the list to the message the unread line sits above, a quarter
    /// down, in a channel or a thread (`MURMURE-175`). With no line, the list
    /// stays.
    pub(super) fn rest_at_first_unread(&mut self) {
        let Some(message) = self
            .list_of((self.reads.pane)())
            .and_then(|list| self.unread_line.held(list))
        else {
            return;
        };
        self.rest = Rest::Row {
            key: RowKey::Message(message),
            anchor_y: self.list_height() * AT_FRACTION,
        };
        self.pending = RestRow::Listed;
        self.kinetic.stop();
        self.dirty = Repaint::Due;
    }

    /// Run what the row under `y` at the last paint offers, when it is no
    /// message. Answers whether it offered anything.
    pub(super) fn press_row(&self, y: Px<View>) -> bool {
        let Some(i) = self.last.as_ref().and_then(|painted| painted.row_at(y)) else {
            return false;
        };
        self.run_row(|_| Some(i))
    }

    /// Run what the focused row offers, when it is no message.
    pub(super) fn run_focus(&self) -> bool {
        let Some(focus) = self.focus else {
            return false;
        };
        self.run_row(|keys| row_of(keys, focus))
    }

    /// Run what the row `pick` finds among the keys of the list shown offers.
    /// A band whose cause may clear asks for its segment again
    /// (`MURMURE-513`), and a copy thrown away shows its details
    /// (`MURMURE-1003`). Only the channel region shows either.
    fn run_row(&self, pick: impl Fn(&IdxVec<ListRow, RowKey>) -> Option<Pos<ListRow>>) -> bool {
        let pane = (self.reads.pane)();
        let Some(channel_id) = pane
            .shown_channel()
            .filter(|_| self.region == Region::Channel)
        else {
            return false;
        };
        let lists = self.lists.borrow();
        let Some(list) = self.shown(&lists.conversations, pane) else {
            return false;
        };
        let keys = list.keys();
        let Some(i) = pick(&keys) else {
            return false;
        };
        match (keys.get(i).copied(), list.rows().get(i).copied()) {
            (Some(RowKey::Band(segment)), Some(Row::Band(band))) if band.retries() => {
                self.send(LogicCommand::Channel {
                    channel_id,
                    command: MurmureCommand::Retry { segment },
                });
                true
            }
            (_, Some(Row::Refused(copy))) if self.names(copy) => {
                (self.reads.show_refused)(*copy);
                true
            }
            _ => false,
        }
    }

    /// Whether the page names who made `copy`, so its line offers the details.
    fn names(&self, copy: &crate::ui::list::RefusedCopy) -> bool {
        copy.author
            .is_some_and(|who| (self.reads.name_of)(who).is_some())
    }

    /// The focused message as the target of its actions, held at the foot
    /// of its row, where the menu opens below it (`MURMURE-511`). The row
    /// is found by its key, never by the last paint, so rows that arrived
    /// since that paint do not move the target (`MURMURE-590`). `None`
    /// with no focus on screen, or on a band.
    pub(super) fn target_of_focus(&self) -> Option<MessageTarget> {
        let key = self.focus?;
        let RowBounds { bottom, .. } = self.last.as_ref()?.focus?;
        let i = {
            let lists = self.lists.borrow();
            let list = self.shown(&lists.conversations, (self.reads.pane)())?;
            row_of(&list.keys(), key)?
        };
        let mut target = self.target_of_row(i)?;
        target.pressed = Some(ambre_core::Point::new(Px::<View>::ZERO, bottom));
        Some(target)
    }

    /// The row that holds the focus, `None` before Up or Down.
    pub fn focused(&self) -> Option<RowKey> {
        self.focus
    }

    /// Move the focus by `by` rows, towards the latest for a positive one,
    /// and announce the row it reaches (`MURMURE-205`, `MURMURE-207`). A
    /// focus off screen starts again from the last row on screen. No read
    /// cursor moves: only a paint that shows a message reads it
    /// (`MURMURE-206`).
    pub(super) fn move_focus(&mut self, by: Delta<ListRow>) {
        let lists = Rc::clone(&self.lists);
        let lists = lists.borrow();
        let Some(list) = self.shown(&lists.conversations, (self.reads.pane)()) else {
            return;
        };
        let keys = list.keys();
        // A focus just moved is on its way into view.
        let on_screen = self.reveal == Reveal::Due
            || self
                .last
                .as_ref()
                .is_some_and(|painted| painted.focus.is_some());
        let from = self.focus.and_then(|key| row_of(&keys, key));
        let last = keys.len().last();
        let at = match from {
            Some(i) if on_screen => i
                .checked_offset(by)
                .filter(|&next| next < keys.len().as_end())
                .unwrap_or(i),
            _ => match (self.last.as_ref().and_then(|painted| painted.bottom), last) {
                (Some(bottom), Some(last)) => bottom.min(last),
                (Some(_), None) => Pos::<ListRow>::ZERO,
                (None, _) => return,
            },
        };
        let (Some(&key), Some(row)) = (keys.get(at), list.rows().get(at).copied()) else {
            return;
        };
        self.focus = Some(key);
        self.reveal = Reveal::Due;
        self.dirty = Repaint::Due;
        self.bar_focuses();
        (self.reads.announce)(&row.announcement(&*self.reads.name_of, &*self.reads.time_of));
    }

    /// Bring the focused row into view, once the paint placed it. A row off
    /// screen comes to rest at the top, and the next paint checks it again.
    pub(super) fn reveal_focus(
        &mut self,
        painted: &Painted,
        at: Option<Pos<ListRow>>,
        keys: &IdxVec<ListRow, RowKey>,
    ) {
        let Some(key) = at.and_then(|i| keys.get(i).copied()) else {
            self.reveal = Reveal::Settled;
            return;
        };
        let Some(RowBounds { top, bottom }) = painted.focus else {
            self.rest = Rest::Row {
                key,
                anchor_y: ambre_core::Px::<ambre_core::View>::ZERO,
            };
            self.pending = RestRow::Listed;
            self.dirty = Repaint::Due;
            return;
        };
        self.reveal = Reveal::Settled;
        let over = if top < -REVEAL_SLACK {
            top
        } else if bottom > self.list_height() + REVEAL_SLACK {
            (bottom - self.list_height()).min(top)
        } else {
            return;
        };
        let now = (self.reads.now)();
        let step = self.kinetic.wheel(
            down(over.on_page(Px::<Css>::ZERO)),
            WheelDeltaMode::Page,
            now,
        );
        self.scroll_by(step);
    }
}

impl MurmureView {
    /// The channel on screen in the channel's region, `None` in the thread's
    /// region or with no channel on screen.
    pub(super) fn composer_channel(&self) -> Option<Id<Channel>> {
        let pane = (self.reads.pane)();
        pane.shown_channel()
            .filter(|_| self.region == Region::Channel)
    }

    /// The draft the composer of this region shows: the channel's, or the
    /// thread's in the panel. `None` with nothing on screen. `None` too in a
    /// call that fills the channel region of a phone, where the round call
    /// controls take the place of the composer (`MURMURE-832`). `None` as well in
    /// a direct message nobody else reads (`MURMURE-990`).
    pub(super) fn writes_in(&self) -> Option<DraftOf> {
        if self.shut.is_some() {
            return None;
        }
        match self.list_of((self.reads.pane)())? {
            ListOf::Channel(_)
                if self
                    .stage
                    .as_ref()
                    .is_some_and(crate::ui::call_videos::covers_composer) =>
            {
                None
            }
            ListOf::Channel(channel) => Some(DraftOf::Channel(channel)),
            ListOf::Thread(channel, root) => Some(DraftOf::Thread(channel, root)),
        }
    }

    /// Whether the height `y` falls in the composer's band.
    pub(super) fn in_composer(&self, y: Px<View>) -> bool {
        self.composer.band() > Px::<View>::ZERO && y >= self.list_height()
    }
}
