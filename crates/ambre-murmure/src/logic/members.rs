//! The members of an open space and their presence
//! (`features/ambre-spec-murmure-members.md section 3`).
//!
//! The member rows come from the relay's table of the space document
//! (`MURMURE-031`). The presence of each member rides the ephemerals of that
//! document (`MURMURE-444`). The engine reads no clock. The view's tick stamps
//! every sample heard since the tick before, so a sample is dated to within one
//! refresh period.

use std::collections::HashMap;

use crate::message::{MemberView, Presence};
use ambre_bus::{Authored, Instant};
use ambre_core::id::{Id, User};
use ambre_core::{Ms, TimeSpan};

/// How often a client that holds a space open sends its presence sample, in
/// milliseconds (`ambre-spec-budgets.md section 8`).
pub const REFRESH_PERIOD: TimeSpan<Ms> = TimeSpan::<Ms>::new(60_000);

/// How long a presence sample keeps its member online, in milliseconds
/// (`ambre-spec-budgets.md section 8`). Three refresh periods: one for the
/// tick that dates a sample, one for a sample lost on the way, and one for
/// two drifting timers.
pub const PRESENCE_EXPIRY: TimeSpan<Ms> = REFRESH_PERIOD.times(3);

/// The first byte of a presence sample. Another ephemeral of the space
/// document takes another tag, so neither reads as the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum SampleTag {
    /// A presence sample of the space.
    Presence = 0x50,
}

impl SampleTag {
    /// The byte that opens the sample.
    const fn byte(self) -> u8 {
        self as u8
    }
}

/// The state byte of a presence sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum SampleState {
    /// The member is online.
    Online = 1,
}

impl SampleState {
    /// The byte after the tag.
    const fn byte(self) -> u8 {
        self as u8
    }
}

/// The two bytes of the one presence sample a space carries.
const SAMPLE: [u8; 2] = [SampleTag::Presence.byte(), SampleState::Online.byte()];

/// The presence sample of a space: its tag, then the state, and nothing else.
/// It names no channel, so it cannot show which channel a member reads
/// (`MURMURE-446`).
pub fn presence_sample() -> ambre_core::Payload<ambre_core::EphemeralBytes> {
    ambre_core::Payload::<ambre_core::EphemeralBytes>::new(SAMPLE.to_vec())
}

/// Whether `payload` is a presence sample of a space. A sample that does not
/// decode is dropped without an error (`PRESENCE-013`).
pub fn is_presence_sample(payload: &ambre_core::Payload<ambre_core::EphemeralBytes>) -> bool {
    payload.as_bytes() == SAMPLE
}

/// The members of `members` whose display name answers `query`, in the order
/// of `members`: a case-insensitive substring match. An empty query answers
/// every member.
///
/// A pure function of what the client holds: nothing the user types reaches
/// the relay (`MURMURE-454`).
pub fn find_members<'a>(members: &'a [MemberView], query: &str) -> Vec<&'a MemberView> {
    let query = query.trim().to_lowercase();
    members
        .iter()
        .filter(|member| {
            query.is_empty() || member.display_name.as_str().to_lowercase().contains(&query)
        })
        .collect()
}

/// The members of a space, and when each one was last heard from.
///
/// `Debug` counts the members alone: each one carries the name a member
/// chose.
#[derive(Default)]
pub struct Roster {
    /// The relay's member rows: each member and their display name.
    members: Vec<(Id<User>, ambre_core::Validated<ambre_core::DisplayName>)>,
    /// The members heard from, with the tick that dates their last sample.
    /// `None` for a sample heard before the first tick: the next tick dates
    /// it.
    heard: HashMap<Id<User>, Option<Instant<Authored>>>,
    /// The latest tick of the view, `None` before the first.
    now: Option<Instant<Authored>>,
    /// This user, online as long as the space is open.
    me: Option<Id<User>>,
}

impl std::fmt::Debug for Roster {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Roster")
            .field("members", &self.members.len())
            .field("heard", &self.heard)
            .field("now", &self.now)
            .field("me", &self.me)
            .finish()
    }
}

impl Roster {
    /// A roster with no member yet, held open by `me`.
    pub fn new(me: Option<Id<User>>) -> Self {
        Self {
            me,
            ..Self::default()
        }
    }

    /// Replace the member rows with the relay's answer. A member outside it
    /// shows nowhere, whatever sample came from them (`MURMURE-440`).
    pub fn set_members(
        &mut self,
        members: impl IntoIterator<Item = (Id<User>, ambre_core::Validated<ambre_core::DisplayName>)>,
    ) {
        self.members = members.into_iter().collect();
    }

    /// Set this user, once the session names them.
    pub fn set_me(&mut self, me: Id<User>) {
        self.me = Some(me);
    }

    /// A presence sample came from `user`. Returns whether they were offline
    /// before, so the caller can answer a member who just came online with
    /// its own sample. A newcomer then sees who is online without waiting a
    /// refresh period.
    pub fn heard(&mut self, user: Id<User>) -> bool {
        self.heard.insert(user, self.now).is_none()
    }

    /// The relay says `user` stopped watching the space (`PRESENCE-014`).
    /// Returns whether they were online.
    pub fn left(&mut self, user: Id<User>) -> bool {
        self.heard.remove(&user).is_some()
    }

    /// The view's tick: date the samples heard since the tick before, and turn
    /// offline every member whose last sample is older than the expiry
    /// (`MURMURE-445`). Returns whether a member turned offline.
    pub fn tick(&mut self, now: Instant<Authored>) -> bool {
        self.now = Some(now);
        let before = self.heard.len();
        self.heard.retain(|_, stamp| {
            let at = *stamp.get_or_insert(now);
            now.since(at) <= PRESENCE_EXPIRY
        });
        self.heard.len() != before
    }

    /// The presence of `user`: this user is online, and every other member
    /// while a sample of theirs has not expired.
    pub fn presence(&self, user: Id<User>) -> Presence {
        if Some(user) == self.me || self.heard.contains_key(&user) {
            Presence::Online
        } else {
            Presence::Offline
        }
    }

    /// The member list: the online members first, then the others, each
    /// group by display name (`MURMURE-450`). Two equal names keep the order
    /// of their identifiers, so the list never reorders between two draws.
    pub fn view(&self) -> Vec<MemberView> {
        let mut members: Vec<MemberView> = self
            .members
            .iter()
            .map(|(user_id, display_name)| MemberView {
                user_id: *user_id,
                display_name: display_name.clone(),
                presence: self.presence(*user_id),
            })
            .collect();
        members.sort_by_cached_key(|member| {
            (
                member.presence != Presence::Online,
                member.display_name.as_str().to_lowercase(),
                *member.user_id.as_bytes(),
            )
        });
        members
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "members_tests.rs"]
mod tests;
