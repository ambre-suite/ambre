//! Who else is in a direct message, and the names it shows for them (the Murmure
//! channels spec).

use super::Sidebar;
use ambre_bus::DirectPeers;
use ambre_core::id::{Channel, Id, User};

/// Whether a channel holds someone else than the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Company {
    /// Someone reads what the user writes, or nothing says otherwise yet.
    #[default]
    Kept,
    /// A direct message everybody else left. It names the one who left, when
    /// they were two.
    Left(Option<Id<User>>),
}

impl Sidebar {
    /// Take the other members of each direct message, whole.
    pub fn set_peers(&mut self, peers: &[DirectPeers]) {
        self.peers = peers
            .iter()
            .map(|direct| (direct.channel_id, direct.names.clone()))
            .collect();
        self.left = peers
            .iter()
            .filter(|direct| !direct.left.is_empty())
            .map(|direct| (direct.channel_id, only(&direct.left)))
            .collect();
    }

    /// Take the other members `others` of the open channel `channel`. `before`
    /// are those it had, since a direct message that empties names who left.
    pub fn set_others(&mut self, channel: Id<Channel>, before: &[Id<User>], others: &[Id<User>]) {
        if !others.is_empty() || !self.is_direct(channel) {
            self.left.remove(&channel);
        } else if !before.is_empty() || !self.left.contains_key(&channel) {
            self.left.insert(channel, only(before));
        }
    }

    /// Whether someone else than the user is in `channel`.
    pub fn company(&self, channel: Id<Channel>) -> Company {
        match self.left.get(&channel) {
            Some(who) => Company::Left(*who),
            None => Company::Kept,
        }
    }

    /// The name a member gave `channel`, as its `meta` or the relay's hint
    /// reads it.
    pub fn given_name(
        &self,
        channel: Id<Channel>,
    ) -> Option<ambre_core::Validated<ambre_core::Name>> {
        match self.names.get(&channel) {
            Some(read) => read.clone(),
            None => self.hints.get(&channel).cloned(),
        }
    }

    /// The other members of a direct message, as one name.
    pub fn people_of(
        &self,
        channel: Id<Channel>,
    ) -> Option<ambre_core::Validated<ambre_core::Name>> {
        let peers = self.peers.get(&channel)?;
        (!peers.is_empty()).then(|| {
            let joined = peers
                .iter()
                .map(ambre_core::Validated::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            ambre_core::cut_name_to_fit(&joined)
        })
    }
}

/// The one user of `users`, when there is one alone.
fn only(users: &[Id<User>]) -> Option<Id<User>> {
    match users {
        [user] => Some(*user),
        _ => None,
    }
}
