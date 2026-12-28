//! The form state of the dialog that creates a channel (the Murmure channels
//! spec, `CHROME-693`).
//!
//! The dialog asks for a name, and who may read the channel. It stays until
//! the relay holds the channel, so a refusal keeps the name typed. The view is
//! `chrome::new_channel`.

use ambre_core::id::{Channel, Id, Space};
use ambre_core::{Name, Validated};

/// Who may read the new channel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reach {
    /// Every member of the space finds it, joins it and reads it.
    #[default]
    Public,
    /// Its creator alone, then each member they invite.
    Private,
}

/// What the role of the user on the space lets them create.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Offer {
    /// An owner or an editor writes the catalogue, so they pick.
    Both,
    /// A viewer writes no catalogue (`MURMURE-032`).
    #[default]
    PrivateAlone,
}

/// Where the creation stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sent {
    /// Nothing left, or the user changed the form since.
    #[default]
    No,
    /// The channel waits for the relay.
    Waiting(Id<Channel>),
    /// The relay refused it, or never answered.
    Refused,
}

/// What the dialog decides from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The space the channel is for, `None` while the dialog is closed.
    space: Option<Id<Space>>,
    offer: Offer,
    reach: Reach,
    name: String,
    sent: Sent,
}

/// What happened to the dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Msg {
    /// A `+` or a control of `space` was pressed.
    Opened {
        space: Id<Space>,
        offer: Offer,
        reach: Reach,
    },
    NameTyped(String),
    ReachPicked(Reach),
    /// The form was submitted. The view mints `channel`.
    Submitted {
        channel: Id<Channel>,
    },
    /// The relay holds the channel.
    Created(Id<Channel>),
    /// The creation failed.
    Failed(Id<Channel>),
    /// Cancel, Escape or the backdrop.
    Dismissed,
}

/// What the view does outside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Send the creation.
    Create {
        space: Id<Space>,
        channel: Id<Channel>,
        reach: Reach,
        name: Validated<Name>,
    },
}

impl State {
    /// Take `msg` in, and answer what the view does outside.
    pub fn update(&mut self, msg: Msg) -> Option<Ask> {
        match msg {
            Msg::Opened {
                space,
                offer,
                reach,
            } => {
                *self = Self {
                    space: Some(space),
                    offer,
                    reach: match offer {
                        Offer::Both => reach,
                        Offer::PrivateAlone => Reach::Private,
                    },
                    ..Self::default()
                };
            }
            Msg::NameTyped(name) => {
                self.name = name;
                self.touched();
            }
            Msg::ReachPicked(reach) => {
                if self.offer == Offer::Both {
                    self.reach = reach;
                    self.touched();
                }
            }
            Msg::Submitted { channel } => {
                let space = self.space?;
                let name = self.typed_name().filter(|_| !self.is_waiting())?;
                self.sent = Sent::Waiting(channel);
                return Some(Ask::Create {
                    space,
                    channel,
                    reach: self.reach,
                    name,
                });
            }
            Msg::Created(channel) => {
                if self.sent == Sent::Waiting(channel) {
                    *self = Self::default();
                }
            }
            Msg::Failed(channel) => {
                if self.sent == Sent::Waiting(channel) {
                    self.sent = Sent::Refused;
                }
            }
            Msg::Dismissed => *self = Self::default(),
        }
        None
    }

    /// The words of a refusal go once the user changes the form.
    fn touched(&mut self) {
        if self.sent == Sent::Refused {
            self.sent = Sent::No;
        }
    }

    /// The space the channel is for, `None` while the dialog is closed.
    #[must_use]
    pub fn space(&self) -> Option<Id<Space>> {
        self.space
    }

    #[must_use]
    pub fn offer(&self) -> Offer {
        self.offer
    }

    #[must_use]
    pub fn reach(&self) -> Reach {
        self.reach
    }

    /// The text of the name field.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn is_refused(&self) -> bool {
        self.sent == Sent::Refused
    }

    /// Who may read `channel`, when the dialog waits for the relay to hold it.
    #[must_use]
    pub fn awaits(&self, channel: Id<Channel>) -> Option<Reach> {
        (self.sent == Sent::Waiting(channel)).then_some(self.reach)
    }

    fn is_waiting(&self) -> bool {
        matches!(self.sent, Sent::Waiting(_))
    }

    /// Whether a submit sends a creation.
    #[must_use]
    pub fn can_submit(&self) -> bool {
        self.typed_name().is_some() && !self.is_waiting()
    }

    /// The name typed, trimmed. A blank one names nothing, though an empty
    /// `Name` parses.
    fn typed_name(&self) -> Option<Validated<Name>> {
        let text = self.name.trim();
        if text.is_empty() {
            return None;
        }
        Validated::<Name>::parse(text).ok()
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "channel_form_state_tests.rs"]
mod tests;
