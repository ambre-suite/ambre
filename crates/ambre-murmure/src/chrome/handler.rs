//! The command handler of the shell: the palette, the menu and the keys
//! routed to Murmure.

use super::MurmureRelay;
use crate::SpaceRanks;
use crate::message::LogicCommand;
use crate::ui::commands::{
    KEYS, MARK_ALL_READ, MessageAction, NEXT_ACTIVITY, PALETTE, PREVIOUS_ACTIVITY, Picking, SEARCH,
    SHOW_SPACE,
};
use ambre_bus::{Authored, Instant};
use ambre_chrome::{CommandHandler, KeyRoute, PaletteKey, ShellAction};
use ambre_core::StepDirection;
use ambre_core::index::Pos;
use ambre_core::{Commands, StaticKey};
use leptos::prelude::*;
use std::convert::Infallible;

/// Murmure's half of the command path (`ARCH-018`). Its commands address the
/// user's channels, not the routed document, so it sends them through `send`.
/// It asks the shell for the palette alone.
#[derive(Clone, Copy)]
pub struct MurmureHandler {
    pub relay: MurmureRelay,
    pub send: Callback<LogicCommand>,
    /// The clock that stamps a pin.
    pub now: Callback<(), Instant<Authored>>,
}

impl MurmureHandler {
    /// Open the channel of the palette entry `key`, the palette closing
    /// behind it (`MURMURE-173`).
    pub fn choose(&self, key: PaletteKey) {
        if let Some(command) = self.relay.choose(key) {
            self.send.run(command);
        }
    }

    /// Run the command `id`. `false` for an id Murmure did not declare.
    fn run(&self, id: StaticKey<Commands>) -> bool {
        let command = match id {
            NEXT_ACTIVITY => self.relay.jump(StepDirection::Forward),
            PREVIOUS_ACTIVITY => self.relay.jump(StepDirection::Backward),
            // The command of the unread feature, which the relay answers for
            // every channel of the user (`MURMURE-180`).
            MARK_ALL_READ => Some(LogicCommand::MarkAllRead),
            SEARCH => {
                self.relay.open_search();
                None
            }
            KEYS => {
                self.relay.keys.set(ambre_chrome::Openness::Open);
                None
            }
            // The chord of a space of the switcher shows it, and opens nothing (`MURMURE-712`).
            id if SHOW_SPACE.contains(&id) => {
                if let Some(rank) = SHOW_SPACE
                    .iter()
                    .position(|s| *s == id)
                    .and_then(Pos::<SpaceRanks>::from_index)
                {
                    self.relay.show_space(rank);
                }
                None
            }
            _ => return false,
        };
        if let Some(command) = command {
            self.send.run(command);
        }
        true
    }
}

impl CommandHandler for MurmureHandler {
    // Murmure's commands address the user's channels, not the routed
    // document: they leave through `send`, and the shell sends none.
    type Command = Infallible;

    fn on_command(&self, id: StaticKey<Commands>) -> Vec<ShellAction<Infallible>> {
        if id == PALETTE {
            return vec![ShellAction::OpenPalette];
        }
        // The page holds the call, so the shell performs the verb, as the icon of the verb
        // does (`MURMURE-731`). Its header offers no call where nobody else is, so neither
        // does the palette (`MURMURE-1007`).
        let shown = self
            .relay
            .pane
            .get_untracked()
            .shown_channel()
            .filter(|_| !untrack(|| self.relay.reads_shut()));
        if let Some(verb) = crate::ui::commands::call_verb(id, shown) {
            return vec![ShellAction::Call(verb)];
        }
        if let Some(command) = self.relay.act_on_pin(id, self.now.run(())) {
            self.send.run(command);
            return Vec::new();
        }
        // An action of a message acts on the target of the menu. With none,
        // as from the palette, it does nothing (`MURMURE-419`).
        match self.relay.act(id) {
            Some(MessageAction::Open(pane)) => self.relay.pane.set(pane),
            Some(MessageAction::Send(command)) => self.send.run(command),
            Some(MessageAction::Copy(text)) => return vec![ShellAction::CopyText(text)],
            Some(MessageAction::CopyLink {
                channel,
                at,
                message,
            }) => {
                return self
                    .relay
                    .link_to(channel, at, message)
                    .map(|(path, said)| ShellAction::CopyAddress { path, said })
                    .into_iter()
                    .collect();
            }
            Some(MessageAction::ConfirmDelete(pending)) => self.relay.deleting.set(Some(pending)),
            Some(MessageAction::Edit(pending)) => self.relay.editing.set(Some(pending)),
            Some(MessageAction::React(pending)) => {
                self.relay.picking.set(Some(Picking::Reaction(pending)));
            }
            Some(MessageAction::JoinCall { call, channel }) => {
                return vec![ShellAction::JoinCall { call, channel }];
            }
            None => {
                self.run(id);
            }
        }
        Vec::new()
    }

    fn on_key(
        &self,
        id: StaticKey<Commands>,
        target: ambre_chrome::KeyTarget,
    ) -> KeyRoute<Infallible> {
        if id == PALETTE {
            return KeyRoute::Run(vec![ShellAction::OpenPalette]);
        }
        // A text field keeps Alt+Shift with an arrow, which extends its
        // selection on a Mac. The find chord opens the search from any field,
        // or the browser's find would take it (`MURMURE-213`).
        if target == ambre_chrome::KeyTarget::TextField && id != SEARCH {
            return KeyRoute::Yield;
        }
        self.run(id);
        KeyRoute::Run(Vec::new())
    }

    fn sealed_save(
        &self,
        _passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    ) -> Option<Infallible> {
        // Murmure declares no sealed save.
        None
    }
}
