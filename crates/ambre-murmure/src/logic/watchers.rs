//! Who watches an open channel, and who types in it
//! (`features/ambre-spec-murmure-typing-presence.md section 3`).
//!
//! Both indicators ride the ephemerals of the channel's `meta` document
//! (`MURMURE-121`), so they reach its members alone (`MURMURE-123`). The
//! engine reads no clock. The view ticks an open channel every
//! [`TICK_PERIOD`], and each tick dates the samples heard since the tick before.

use std::collections::HashMap;

use ambre_bus::{Authored, Instant};
use ambre_core::id::{Id, Message, User};
use ambre_core::{Count, Ms, Octets, TimeSpan};

use crate::{PRESENCE_EXPIRY, REFRESH_PERIOD};

/// How often the view ticks an open channel, in milliseconds
/// (`ambre-spec-budgets.md section 8`).
pub const TICK_PERIOD: TimeSpan<Ms> = TimeSpan::<Ms>::new(1_000);

/// How often a member who keeps typing sends a typing sample, in
/// milliseconds (`ambre-spec-budgets.md section 8`).
pub const TYPING_REFRESH: TimeSpan<Ms> = TimeSpan::<Ms>::new(3_000);

/// How long a typing sample keeps its member typing, in milliseconds
/// (`ambre-spec-budgets.md section 8`). Two refresh periods: one for the
/// tick that dates a sample, one for a sample lost on the way.
pub const TYPING_EXPIRY: TimeSpan<Ms> = TYPING_REFRESH.times(2);

/// The first byte of a channel sample. A space sample takes another tag, so
/// neither reads as the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum SampleTag {
    /// A connection watches the channel.
    Watching = 0x57,
    /// Its member types in the channel's composer.
    Typing = 0x54,
    /// Its member types in a thread's composer.
    TypingIn = 0x74,
}

impl SampleTag {
    /// The byte that opens the sample.
    const fn byte(self) -> u8 {
        self as u8
    }

    /// The tag `byte` names, `None` for a byte no sample opens with.
    fn from_byte(byte: u8) -> Option<Self> {
        [Self::Watching, Self::Typing, Self::TypingIn]
            .into_iter()
            .find(|tag| tag.byte() == byte)
    }
}

/// The state byte of a sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum SampleState {
    /// The sample holds.
    On = 1,
}

impl SampleState {
    /// The byte after the tag.
    const fn byte(self) -> u8 {
        self as u8
    }
}

/// The length of every sample: a tag, the state, and a root or zeros. One
/// length for all, so the sealed size never tells a thread from its channel.
const SAMPLE_LEN: Count<Octets> = Count::<Octets>::new(18);

/// What a sample on the `meta` document of a channel says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sample {
    /// A connection of its member watches the channel (`MURMURE-126`).
    Watching,
    /// Its member types in the composer of the channel (`MURMURE-124`).
    Typing,
    /// Its member types in the composer of the thread under this root
    /// (`MURMURE-536`).
    TypingIn(Id<Message>),
}

impl Sample {
    /// The sample a keystroke sends, in the thread under `thread` or in the
    /// channel.
    pub fn typing(thread: Option<Id<Message>>) -> Self {
        thread.map_or(Self::Typing, Self::TypingIn)
    }

    /// The bytes of the sample: its tag, the state, then a thread's root or
    /// zeros. They name no channel, so a sample cannot show which other
    /// channel a member reads (`MURMURE-127`).
    pub fn bytes(self) -> ambre_core::Payload<ambre_core::EphemeralBytes> {
        let (tag, root) = match self {
            Self::Watching => (SampleTag::Watching, [0; 16]),
            Self::Typing => (SampleTag::Typing, [0; 16]),
            Self::TypingIn(root) => (SampleTag::TypingIn, *root.as_bytes()),
        };
        let mut bytes = Vec::with_capacity(SAMPLE_LEN.saturating_len().to_usize());
        bytes.extend([tag.byte(), SampleState::On.byte()]);
        bytes.extend(root);
        ambre_core::Payload::<ambre_core::EphemeralBytes>::new(bytes)
    }

    /// The sample `payload` holds. One that does not decode is `None`, and
    /// is dropped without an error (`PRESENCE-013`).
    pub fn read(payload: &ambre_core::Payload<ambre_core::EphemeralBytes>) -> Option<Self> {
        let [tag, state, rest @ ..] = payload.as_bytes() else {
            return None;
        };
        if *state != SampleState::On.byte() {
            return None;
        }
        let root: [u8; 16] = rest.try_into().ok()?;
        let zeros = root == [0; 16];
        match SampleTag::from_byte(*tag)? {
            SampleTag::Watching if zeros => Some(Self::Watching),
            SampleTag::Typing if zeros => Some(Self::Typing),
            SampleTag::TypingIn if !zeros => Some(Self::TypingIn(Id::<Message>::from_bytes(root))),
            _ => None,
        }
    }
}

/// Where a member types: the channel's composer, or a thread's by its root.
///
/// Written out at its uses, the type fails `clippy::type_complexity`.
type Place = Option<Id<Message>>;

/// The other members who watch an open channel and who type in it, and when
/// this client last sent its own samples.
#[derive(Debug, Default)]
pub struct Watchers {
    /// The members heard watching, with the tick that dates their last
    /// sample. `None` for a sample heard before the first tick.
    watching: HashMap<Id<User>, Option<Instant<Authored>>>,
    /// The members heard typing, dated the same way, with where they type.
    /// A member types in one place, the last their samples named.
    typing: HashMap<Id<User>, (Option<Instant<Authored>>, Place)>,
    /// The latest tick of the view, `None` before the first.
    now: Option<Instant<Authored>>,
    /// When this client last sent each sample, and where it typed.
    sent_watching: Option<Instant<Authored>>,
    sent_typing: Option<(Instant<Authored>, Place)>,
}

impl Watchers {
    /// A sample came from `user`. Returns whether the indicators changed. A
    /// member who types watches too.
    pub fn heard(&mut self, user: Id<User>, sample: Sample) -> bool {
        let came = self.watching.insert(user, self.now).is_none();
        let place = match sample {
            Sample::Watching => return came,
            Sample::Typing => None,
            Sample::TypingIn(root) => Some(root),
        };
        let before = self.typing.insert(user, (self.now, place));
        before.is_none_or(|(_, was)| was != place) || came
    }

    /// Whether `user` was not heard watching before: the caller answers a
    /// newcomer with its own sample, so they see who watches at once.
    pub fn is_new(&self, user: Id<User>) -> bool {
        !self.watching.contains_key(&user)
    }

    /// The relay says `user` stopped watching the channel (`SRV-097`).
    /// Returns whether the indicators changed.
    pub fn left(&mut self, user: Id<User>) -> bool {
        let typed = self.typing.remove(&user).is_some();
        self.watching.remove(&user).is_some() || typed
    }

    /// The view's tick: date the samples heard since the tick before, and
    /// drop every one older than its expiry. Returns whether the indicators
    /// changed.
    pub fn tick(&mut self, now: Instant<Authored>) -> bool {
        self.now = Some(now);
        let fresh = |stamp: &mut Option<Instant<Authored>>, expiry: TimeSpan<Ms>| {
            let at = *stamp.get_or_insert(now);
            now.since(at) <= expiry
        };
        let (watching, typing) = (self.watching.len(), self.typing.len());
        self.typing
            .retain(|_, (stamp, _)| fresh(stamp, TYPING_EXPIRY));
        self.watching
            .retain(|_, stamp| fresh(stamp, PRESENCE_EXPIRY));
        self.watching.len() != watching || self.typing.len() != typing
    }

    /// Whether this client owes its watching sample at `now`: none sent yet,
    /// or one refresh period since the last (`MURMURE-126`). Records it as
    /// sent when it is owed.
    pub fn owes_watching(&mut self, now: Instant<Authored>) -> bool {
        owed(&mut self.sent_watching, now, REFRESH_PERIOD)
    }

    /// Whether a keystroke at `now` owes a typing sample. The place is the
    /// thread under `thread`, or the channel with `None`. It is owed when
    /// none was sent, a typing refresh period after the last (`MURMURE-124`),
    /// or at once in a new place (`MURMURE-536`). Records it as sent when owed.
    pub fn owes_typing(&mut self, now: Instant<Authored>, thread: Option<Id<Message>>) -> bool {
        let moved = self.sent_typing.is_some_and(|(_, place)| place != thread);
        let mut sent = self.sent_typing.map(|(at, _)| at).filter(|_| !moved);
        let due = owed(&mut sent, now, TYPING_REFRESH);
        if due {
            self.sent_typing = Some((now, thread));
        }
        due
    }

    /// The members who watch, then those who type in the channel. Each list
    /// keeps the order of the identifiers, so the view never reorders between
    /// two draws.
    pub fn view(&self) -> (Vec<Id<User>>, Vec<Id<User>>) {
        let mut watching: Vec<Id<User>> = self.watching.keys().copied().collect();
        sort_users(&mut watching);
        (watching, self.typing_in(None))
    }

    /// The members who type in each thread, by its root, the roots and the
    /// members in the order of their identifiers (`MURMURE-536`).
    pub fn in_threads(&self) -> Vec<(Id<Message>, Vec<Id<User>>)> {
        let mut roots: Vec<Id<Message>> = self.typing.values().filter_map(|(_, at)| *at).collect();
        roots.sort_by_key(|root| *root.as_bytes());
        roots.dedup();
        roots
            .into_iter()
            .map(|root| (root, self.typing_in(Some(root))))
            .collect()
    }

    /// The members who type at `place`, in the order of their identifiers.
    fn typing_in(&self, place: Place) -> Vec<Id<User>> {
        let mut users: Vec<Id<User>> = self
            .typing
            .iter()
            .filter(|(_, (_, at))| *at == place)
            .map(|(user, _)| *user)
            .collect();
        sort_users(&mut users);
        users
    }
}

/// Whether a sample last sent at `sent` is owed again at `now`, recording it.
fn owed(
    sent: &mut Option<Instant<Authored>>,
    now: Instant<Authored>,
    period: TimeSpan<Ms>,
) -> bool {
    let due = sent.is_none_or(|at| now.since(at) >= period);
    if due {
        *sent = Some(now);
    }
    due
}

/// Sorts `users` in the order of their identifiers. One function for both
/// lists, so Main links one copy of the sort.
fn sort_users(users: &mut [Id<User>]) {
    ambre_core::order::sort_by_id(users, |user| *user);
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "watchers_tests.rs"]
mod tests;
