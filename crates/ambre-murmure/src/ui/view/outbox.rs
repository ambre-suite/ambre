//! What the view sends to the Logic thread, and when: the outbox, the clock
//! tick, the latest message heard, and the mentions listed.
use super::{AtLatest, ListOf, MurmureView, Repaint};
use crate::logic::watchers::TICK_PERIOD;
use crate::message::{LogicCommand, MurmureCommand, ReplyEcho};
use crate::ui::composer::DraftOf;
use crate::ui::list::MessageList;
use crate::ui::mention_list::MentionList;
use ambre_bus::{Authored, Instant, LossyOutcome, SendOutcome};
use ambre_canvas::BusyLevel;
use ambre_core::{Px, View};

impl MurmureView {
    /// Announce a message newer than the latest one this region heard. Only
    /// a list at rest on its latest row announces, as `rest` says
    /// (`MURMURE-208`). The first list a channel shows is not news, and the
    /// focus stays where it was (`MURMURE-209`).
    pub(super) fn hear_latest(&mut self, of: Option<ListOf>, list: &MessageList, rest: AtLatest) {
        let at_bottom = rest == AtLatest::Resting;
        let latest = list.latest().map(|m| (m.id, m.ts));
        let (heard_in, heard) = std::mem::replace(&mut self.heard, (of, latest));
        let news = match (heard, latest) {
            (Some((old, old_ts)), Some((new, ts))) => old != new && ts >= old_ts,
            _ => false,
        };
        if !(news && at_bottom && heard_in == of) {
            return;
        }
        let rows = list.rows();
        let Some(row) = rows.iter().rev().find(|row| row.message().is_some()) else {
            return;
        };
        (self.reads.announce)(&row.announcement(&*self.reads.name_of, &*self.reads.time_of));
    }

    /// Offer the open `@` list the members of its channel, and hand the page
    /// what changed of it, hung from the `caret` (`MURMURE-551`,
    /// `MURMURE-555`). The entry chosen is said to a screen reader.
    pub(super) fn list_mentions(&mut self, caret: Option<ambre_core::Point<Px<View>>>) {
        if let Some(channel) = self.composer.asks_members_of() {
            let members = (self.reads.members_of)(channel);
            self.composer.offer(&members, (self.reads.me)());
        }
        let list = caret.and_then(|at| self.composer.mention_list(at, self.region));
        if list == self.listed {
            return;
        }
        let chosen = |list: &Option<MentionList>| {
            list.as_ref().and_then(|l| l.entries.get(l.chosen).cloned())
        };
        let said = chosen(&list);
        if let Some(entry) = &said
            && said != chosen(&self.listed)
        {
            (self.reads.announce)(&entry.written);
        }
        self.listed.clone_from(&list);
        (self.reads.show_mentions)(self.region, list);
    }

    /// Give the draft the storage cap sent back to the composer of its
    /// channel with its files. A composer that holds a draft typed since
    /// keeps it, and the one sent back waits until it empties
    /// (`MURMURE-862`).
    pub(super) fn take_capped(&mut self) {
        let Some((channel, mut held)) = self.capped.take().or_else(|| (self.reads.take_capped)())
        else {
            return;
        };
        let of = DraftOf::Channel(channel);
        if !self.composer.blank(of) {
            self.capped = Some((channel, held));
            return;
        }
        self.composer
            .uploads_mut()
            .restore(of, std::mem::take(&mut held.attachments));
        self.composer.restore(of, held.draft, ReplyEcho::ThreadOnly);
        self.reads.pipe.focus();
        self.dirty = Repaint::Due;
    }

    /// Hand a lossless `command` to the Logic thread. A full channel holds
    /// it in the outbox for a later frame (`BUS-011`), and the page refuses
    /// input until the channel drains (`BUS-022`).
    pub(super) fn send(&self, command: LogicCommand) {
        let Some(outbox) = &self.outbox else {
            return;
        };
        match outbox.borrow_mut().send(command) {
            SendOutcome::Sent => {}
            SendOutcome::Held => tracing::warn!("Murmure: the Logic channel is full, command held"),
            SendOutcome::Refused => tracing::error!("Murmure: the outbox is full, command refused"),
            // A channel is written by its own commands, never through the role
            // of a document.
            SendOutcome::ReadOnly => {}
            SendOutcome::Disconnected => tracing::error!("Murmure: the Logic channel is gone"),
        }
    }

    /// Hand a lossy `command` to the Logic thread. A full channel drops it,
    /// and the view offers it again on a later tick or key (`BUS-024`).
    pub(super) fn send_lossy(&self, command: LogicCommand) {
        let Some(outbox) = &self.outbox else {
            return;
        };
        match outbox.borrow().send_lossy(command) {
            LossyOutcome::Sent => {}
            LossyOutcome::Dropped => tracing::warn!("Murmure: the Logic channel is full, dropped"),
            LossyOutcome::Refused => {
                tracing::error!("Murmure: a lossless command was offered to the lossy class");
            }
            LossyOutcome::Disconnected => tracing::error!("Murmure: the Logic channel is gone"),
        }
    }

    /// Whether the outbox holds a command the Logic thread has not taken.
    pub(super) fn busy(&self) -> bool {
        self.outbox
            .as_ref()
            .is_some_and(|outbox| outbox.borrow().is_busy())
    }

    /// Offer the held commands to the channel, then publish the level the
    /// shell reads (`BUS-016`).
    pub(super) fn flush_outbox(&self) {
        let Some(outbox) = &self.outbox else {
            return;
        };
        let mut outbox = outbox.borrow_mut();
        if outbox.flush() == SendOutcome::Disconnected {
            tracing::error!("Murmure: the Logic channel is gone");
        }
        self.busy_pub
            .publish(BusyLevel::from_busy(outbox.is_busy()));
    }

    /// The wall clock, as the engine dates a sample or a message.
    pub(super) fn now(&self) -> Instant<Authored> {
        (self.reads.wall_clock)()
    }

    /// Tick the channel on screen once per tick period: the engine sends
    /// the user's watching sample and drops the samples past their expiry
    /// (`MURMURE-516`). A channel new on screen ticks at once.
    pub(super) fn tick(&mut self) {
        let Some(channel_id) = self.composer_channel() else {
            self.ticked = None;
            return;
        };
        let now = (self.reads.now)();
        let due = self.ticked.is_none_or(|(ticked, at)| {
            ticked != channel_id || now - at >= TICK_PERIOD.to_fractional()
        });
        if due {
            self.ticked = Some((channel_id, now));
            let now = self.now();
            self.send_lossy(LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::Tick { now },
            });
        }
    }
}
