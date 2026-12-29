//! The palette, the message menu and the confirmations the relay answers.

use crate::Region;
use crate::chrome::MurmureRelay;
use crate::chrome::channel_list::GroupWords;
use crate::message::LogicCommand;
use crate::message::{MessageAt, MurmureCommand};
use crate::ui::commands::{
    AskedAll, COMMANDS, COPY_LINK, MessageAction, PIN_MESSAGE, PendingEdit, UNPIN_MESSAGE,
    message_action, message_actions,
};
use crate::ui::pins::Pinning;
use ambre_bus::{Authored, Instant, RestCommand};
use ambre_chrome::{MenuEntry, PaletteEntry, PaletteKey};
use ambre_core::Validated;
use ambre_core::id::{Channel, Id};
use ambre_core::{Commands, StaticKey};
use leptos::prelude::*;

impl MurmureRelay {
    /// The menu of the target: one entry per action it offers, each a
    /// command of the table (`MURMURE-419`). Empty with no target.
    pub fn menu_entries(&self) -> Signal<Vec<MenuEntry>> {
        let relay = *self;
        Signal::derive(move || {
            let me = relay.me.get();
            relay.target.with(|target| {
                let Some(target) = target else {
                    return Vec::new();
                };
                let mut ids = message_actions(target, me);
                let pin = match relay.pinning(target) {
                    Pinning::Closed => None,
                    Pinning::Pin => Some(PIN_MESSAGE),
                    Pinning::Unpin => Some(UNPIN_MESSAGE),
                };
                if let Some(pin) = pin {
                    let after = ids.iter().position(|id| *id == COPY_LINK);
                    ids.insert(after.map_or(ids.len(), |link| link + 1), pin);
                }
                ids.into_iter()
                    .filter_map(|id| ambre_commands::find(COMMANDS, id))
                    .map(|command| MenuEntry::command(command, &ambre_chrome::language()))
                    .collect()
            })
        })
    }

    /// What the action `id` does on the target, which the menu closes on.
    /// `None` with no target, or for an id it does not offer.
    pub fn act(&self, id: StaticKey<Commands>) -> Option<MessageAction> {
        let target = self.target.get_untracked()?;
        let action = message_action(id, &target, self.me.get_untracked())?;
        self.target.set(None);
        Some(action)
    }

    /// The pin or the unpin `id` asks of the target, stamped `now`, and the
    /// menu closed. `None` with no target, or for one that takes neither.
    pub(in crate::chrome) fn act_on_pin(
        &self,
        id: StaticKey<Commands>,
        now: Instant<Authored>,
    ) -> Option<LogicCommand> {
        let target = self.target.get_untracked()?;
        let MessageAt::Segment(segment) = target.at else {
            return None;
        };
        let command = match (id, untrack(|| self.pinning(&target))) {
            (PIN_MESSAGE, Pinning::Pin) => MurmureCommand::Pin {
                segment,
                message: target.message,
                now,
            },
            (UNPIN_MESSAGE, Pinning::Unpin) => MurmureCommand::Unpin {
                message: target.message,
            },
            _ => return None,
        };
        self.target.set(None);
        Some(LogicCommand::Channel {
            channel_id: target.channel,
            command,
        })
    }

    /// The command of the deletion the member confirmed, stamped `now`, and
    /// the dialog closed (`MURMURE-512`). `None` with none asked.
    pub fn confirm_delete(&self, now: Instant<Authored>) -> Option<LogicCommand> {
        let pending = self.deleting.get_untracked()?;
        self.deleting.set(None);
        Some(pending.command(now))
    }

    /// The send the author confirmed, stamped `now`, and the dialog closed
    /// (`MURMURE-557`). `None` with none asked.
    pub fn confirm_all(&self, now: Instant<Authored>) -> Option<LogicCommand> {
        let asked = self.asking_all.get_untracked()?;
        self.asking_all.set(None);
        Some(asked.command(now))
    }

    /// The erasure the owner confirmed, and the dialog closed
    /// (`MURMURE-738`). `None` with none asked.
    pub fn confirm_unproven(&self) -> Option<LogicCommand> {
        let (channel_id, threads) = self.unproven.get_untracked()?;
        self.unproven.set(None);
        Some(LogicCommand::Channel {
            channel_id,
            command: MurmureCommand::EraseUnproven { threads },
        })
    }

    /// The author cancelled the send: the dialog closes, and the draft waits
    /// for its region to take it back (`MURMURE-558`).
    pub fn cancel_all(&self) {
        if let Some(asked) = self.asking_all.get_untracked() {
            self.asking_all.set(None);
            self.returned.set(Some(asked));
        }
    }

    /// The cancelled send, which one region takes once: the thread's region
    /// a reply, the channel's region a message (`MURMURE-558`).
    pub fn take_returned(&self, region: Region) -> Option<AskedAll> {
        let asked = self.returned.get_untracked()?;
        if asked.region() != region {
            return None;
        }
        self.returned.set(None);
        Some(asked)
    }

    /// The draft the storage cap sent back, which the channel's region takes
    /// once (`MURMURE-862`).
    pub fn take_capped(&self) -> Option<(Id<Channel>, crate::message::HeldSend)> {
        let held = self.capped_draft.get_untracked()?;
        self.capped_draft.set(None);
        Some(held)
    }

    /// A send left `channel`: its draft no longer reads as held
    /// (`MURMURE-863`).
    pub fn cap_sent(&self, channel: Id<Channel>) {
        if self
            .capped
            .get_untracked()
            .is_some_and(|(held, _)| held == channel)
        {
            self.capped.set(None);
        }
    }

    /// The edit the member asked for, which one region takes once
    /// (`MURMURE-203`). The thread's region takes a reply, and the channel's
    /// region the rest (`MURMURE-526`). `None` with none asked there.
    pub fn take_edit(&self, region: Region) -> Option<PendingEdit> {
        let pending = self.editing.get_untracked()?;
        if matches!(pending.at, MessageAt::Thread(_)) != (region == Region::Thread) {
            return None;
        }
        self.editing.set(None);
        Some(pending)
    }

    /// What the palette lists before the commands. The channels come first, in
    /// sidebar order, each named as the sidebar names it (`MURMURE-172`), with
    /// those the user hid at the end (`MURMURE-982`). Then come the other
    /// members of the space of the shown channel (`MURMURE-452`).
    pub fn palette_entries(&self) -> Signal<Vec<PaletteEntry>> {
        let (sidebar, members, me) = (self.sidebar, self.shown_members(), self.me);
        Signal::derive(move || {
            let mut entries: Vec<PaletteEntry> = sidebar.with(|s| {
                let hidden = crate::SidebarSection {
                    group: crate::SidebarGroup::Hidden,
                    title: None,
                    entries: s.hidden(),
                };
                s.sections()
                    .into_iter()
                    .chain(std::iter::once(hidden))
                    .flat_map(|section| {
                        let words = GroupWords::of(section.group);
                        section.entries.into_iter().map(move |entry| PaletteEntry {
                            key: PaletteKey::Channel(entry.channel),
                            label: entry
                                .name
                                .map_or_else(|| words.unnamed.to_owned(), Validated::into_string),
                            hint: Some(words.hint),
                        })
                    })
                    .collect()
            });
            let me = me.get();
            members.with(|members| {
                entries.extend(
                    members
                        .iter()
                        .filter(|member| Some(member.user_id) != me)
                        .map(|member| PaletteEntry {
                            key: PaletteKey::Member(member.user_id),
                            label: member.display_name.as_str().to_owned(),
                            hint: Some(ambre_commands::tr!("Member")),
                        }),
                );
            });
            entries
        })
    }

    /// Choose the palette entry of `key`. A channel opens as a click on the
    /// sidebar opens it (`MURMURE-173`). A member's key is fetched for the
    /// check of the pin, which opens the direct message of the two
    /// (`MURMURE-455`). A member who left, or the user themself, opens
    /// nothing.
    pub fn choose(&self, key: PaletteKey) -> Option<LogicCommand> {
        match key {
            PaletteKey::Channel(channel) => self.select(channel),
            PaletteKey::Member(user_id) => {
                let other =
                    self.member_name(user_id).is_some() && self.me.get_untracked() != Some(user_id);
                other.then(|| {
                    self.inviting.set(None);
                    LogicCommand::Rest {
                        id: ambre_bus::next_request(),
                        cmd: RestCommand::FetchMemberKey { user_id },
                    }
                })
            }
        }
    }
}
