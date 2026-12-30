//! The ring of a call started in a direct message (the Murmure calls spec, section 3, the
//! ring).
//!
//! The page of the other member rings: an alert offers an accept and a decline, and a tone
//! sounds. The page of the caller waits, and its header says so. The ring of each side ends at
//! an answer, a decline or the timeout of the budget row. This module decides each step. It
//! reads no clock and no DOM, so its tests run on the host. The page owns the clock, the tone,
//! the alert and the call.

use ambre_bus::{Authored, CallCue, CueKind, Instant};
use ambre_core::id::{Call, Channel, Id, User};
use ambre_core::{Ms, Name, TimeSpan, Validated};

/// How long a call rings with no answer, the call ring row of `ambre-spec-budgets.md
/// section 1` (`MURMURE-643`).
pub const RING_TIMEOUT: TimeSpan<Ms> = TimeSpan::new(30_000);

/// Whether the channel of a cue is a direct message. A call of any other channel rings no
/// page: its members join from the call message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conversation {
    /// A direct message between two members.
    Direct,
    /// A channel of a space, or a group.
    Channel,
}

/// Whether the page is in a call, or asks for the microphone of one. A page on the line rings
/// for no other call: the call message still shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// The page is in no call.
    Free,
    /// The page is in a call, or opens one.
    Busy,
}

/// A call that rings on this page, until its accept, its decline or its timeout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incoming {
    /// The call the call message names.
    pub call: Id<Call>,
    /// The direct message of the call.
    pub channel: Id<Channel>,
    /// The name the sidebar shows for the direct message: the other member.
    pub caller: Option<Validated<Name>>,
    /// The instant the call started ringing here.
    pub since: Instant<Authored>,
    /// The instant the ring stops with no answer.
    pub until: Instant<Authored>,
}

/// What the user was doing when a call went by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissedWhile {
    /// The call rang, and nobody answered it.
    Ringing,
    /// The page was in another call, so it rang nothing.
    InCall,
}

/// A call of a direct message that nobody answered here (`MURMURE-1012`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missed {
    /// The call the user missed.
    pub call: Id<Call>,
    /// Its direct message.
    pub channel: Id<Channel>,
    /// Who called, when the sidebar knows the name.
    pub caller: Option<Validated<Name>>,
    /// When the call came.
    pub at: Instant<Authored>,
    /// Why nobody answered.
    pub why: MissedWhile,
}

impl Missed {
    /// The line the page shows. `hour` is the hour of the call, as the reader
    /// writes it.
    #[must_use]
    pub fn words(&self, hour: &str) -> String {
        match (&self.caller, self.why) {
            (Some(name), MissedWhile::Ringing) => {
                ambre_commands::trf!("{} called you at {}.", name.as_str(), hour)
            }
            (Some(name), MissedWhile::InCall) => {
                ambre_commands::trf!("{} called you during this call.", name.as_str())
            }
            (None, MissedWhile::Ringing) => ambre_commands::trf!("You missed a call at {}.", hour),
            (None, MissedWhile::InCall) => {
                ambre_commands::tr!("You missed a call during this one.").to_owned()
            }
        }
    }
}

/// A call this page started in a direct message, until the other member answers or declines,
/// or the timeout passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outgoing {
    /// The call this page started.
    pub call: Id<Call>,
    /// The direct message of the call.
    pub channel: Id<Channel>,
    /// The instant the page stops waiting and hangs up.
    pub until: Instant<Authored>,
}

/// The ring of the page: none, a call that rings here, or a call that rings elsewhere.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Ring {
    /// Nothing rings.
    #[default]
    Quiet,
    /// A call of another member rings on this page (`MURMURE-641`).
    Incoming(Incoming),
    /// A call of this page rings on the page of the other member.
    Outgoing(Outgoing),
}

/// Why the ring of a call this page started ended with no answer. The header says it until
/// the next call gesture (`MURMURE-645`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unanswered {
    /// The other member declined.
    Declined,
    /// The timeout passed with no answer.
    NoAnswer,
}

impl Unanswered {
    /// What the header tells the caller: that the call ended, and why.
    pub fn notice(self) -> &'static str {
        match self {
            Self::Declined => ambre_commands::tr!("Call declined"),
            Self::NoAnswer => ambre_commands::tr!("No answer: the call ended"),
        }
    }
}

/// What a step of the ring asks the page to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RingAct {
    /// Join the call, as Join call in the menu of its message does: the microphone first
    /// (`CALL-076`).
    Join {
        /// The call to join.
        call: Id<Call>,
        /// Its direct message.
        channel: Id<Channel>,
    },
    /// Write the decline into the call message (`MURMURE-642`).
    Decline {
        /// The call to decline.
        call: Id<Call>,
        /// Its direct message.
        channel: Id<Channel>,
    },
    /// Hang up the call of the page, which nobody answered (`MURMURE-644`).
    HangUp(Unanswered),
    /// Say that a call went by with no answer (`MURMURE-1012`).
    Tell(Missed),
}

impl Incoming {
    /// The call once nobody answers it.
    fn missed(self, why: MissedWhile) -> Missed {
        Missed {
            call: self.call,
            channel: self.channel,
            caller: self.caller,
            at: self.since,
            why,
        }
    }
}

impl Ring {
    /// Whether a tone sounds and the alert shows: a call rings on this page.
    pub fn rings_here(&self) -> bool {
        matches!(self, Self::Incoming(_))
    }

    /// The instant the ring ends with no answer, `None` while nothing rings.
    pub fn deadline(&self) -> Option<Instant<Authored>> {
        match self {
            Self::Quiet => None,
            Self::Incoming(incoming) => Some(incoming.until),
            Self::Outgoing(outgoing) => Some(outgoing.until),
        }
    }

    /// The ring after the cue `cue` of `channel`, heard at `now` (`MURMURE-641`).
    ///
    /// A ring cue of a direct message rings a free page. A cue older than the timeout rings
    /// nothing: a reconnect replays old cues. A decline or an end of the call that rings here
    /// stops it, and an end says that the call went by. A decline of the call this page started
    /// hangs it up.
    ///
    /// Its author dates the cue, so the clock of the reader bounds it. A cue dated past one
    /// timeout ahead rings nothing. No ring lasts past one timeout from now (`MURMURE-912`,
    /// audit `W733`).
    #[must_use]
    pub fn heard(
        &self,
        channel: Id<Channel>,
        cue: CallCue,
        conversation: Conversation,
        line: Line,
        caller: Option<Validated<Name>>,
        now: Instant<Authored>,
    ) -> (Self, Option<RingAct>) {
        match (self, cue.kind) {
            (Self::Quiet, CueKind::Ring) => {
                let dated = if cue.at < now { cue.at } else { now };
                let until = dated.plus(RING_TIMEOUT);
                let ahead = cue.at > now.plus(RING_TIMEOUT);
                if conversation == Conversation::Channel || ahead || now >= until {
                    return (self.clone(), None);
                }
                let incoming = Incoming {
                    call: cue.call,
                    channel,
                    caller,
                    since: dated,
                    until,
                };
                match line {
                    Line::Free => (Self::Incoming(incoming), None),
                    // A page on the line rings nothing, and says so
                    // (`MURMURE-1012`).
                    Line::Busy => (
                        Self::Quiet,
                        Some(RingAct::Tell(incoming.missed(MissedWhile::InCall))),
                    ),
                }
            }
            // This member declined, on this page or on another one.
            (Self::Incoming(incoming), CueKind::Decline) if incoming.call == cue.call => {
                (Self::Quiet, None)
            }
            // The caller gave up before an answer.
            (Self::Incoming(incoming), CueKind::End) if incoming.call == cue.call => (
                Self::Quiet,
                Some(RingAct::Tell(incoming.clone().missed(MissedWhile::Ringing))),
            ),
            (Self::Outgoing(outgoing), CueKind::Decline) if outgoing.call == cue.call => {
                (Self::Quiet, Some(RingAct::HangUp(Unanswered::Declined)))
            }
            _ => (self.clone(), None),
        }
    }

    /// The ring once another page of this user answered or declined `call`: it goes with no
    /// word (`MURMURE-1010`).
    #[must_use]
    pub fn answered_elsewhere(&self, call: Id<Call>) -> Self {
        match self {
            Self::Incoming(incoming) if incoming.call == call => Self::Quiet,
            _ => self.clone(),
        }
    }

    /// The ring once the clock reads `now`. A ring past its timeout stops: here with nothing
    /// written, and on the caller with a hang-up (`MURMURE-643`, `MURMURE-644`).
    #[must_use]
    pub fn tick(&self, now: Instant<Authored>) -> (Self, Option<RingAct>) {
        match self {
            Self::Incoming(incoming) if now >= incoming.until => (
                Self::Quiet,
                Some(RingAct::Tell(incoming.clone().missed(MissedWhile::Ringing))),
            ),
            Self::Outgoing(outgoing) if now >= outgoing.until => {
                (Self::Quiet, Some(RingAct::HangUp(Unanswered::NoAnswer)))
            }
            _ => (self.clone(), None),
        }
    }

    /// The ring once the member presses accept: the page joins the call (`MURMURE-642`).
    #[must_use]
    pub fn accept(&self) -> (Self, Option<RingAct>) {
        match self {
            Self::Incoming(incoming) => (
                Self::Quiet,
                Some(RingAct::Join {
                    call: incoming.call,
                    channel: incoming.channel,
                }),
            ),
            _ => (self.clone(), None),
        }
    }

    /// The ring once the member presses decline: the page writes the decline (`MURMURE-642`).
    #[must_use]
    pub fn decline(&self) -> (Self, Option<RingAct>) {
        match self {
            Self::Incoming(incoming) => (
                Self::Quiet,
                Some(RingAct::Decline {
                    call: incoming.call,
                    channel: incoming.channel,
                }),
            ),
            _ => (self.clone(), None),
        }
    }

    /// The ring once this page started `call` in `channel` at `now`. A start in a direct
    /// message waits for the other member, and any other start waits for nobody.
    #[must_use]
    pub fn started(
        &self,
        call: Id<Call>,
        channel: Id<Channel>,
        conversation: Conversation,
        now: Instant<Authored>,
    ) -> Self {
        match conversation {
            Conversation::Direct => Self::Outgoing(Outgoing {
                call,
                channel,
                until: now.plus(RING_TIMEOUT),
            }),
            Conversation::Channel => self.clone(),
        }
    }

    /// The ring once the call of this page admitted `member`. Another member in the call
    /// answered it, so the caller waits no more. The page itself is no answer.
    #[must_use]
    pub fn admitted(&self, member: Id<User>, me: Option<Id<User>>) -> Self {
        match self {
            Self::Outgoing(_) if Some(member) != me => Self::Quiet,
            _ => self.clone(),
        }
    }

    /// The ring once the call of this page ended, by a hang-up or a leave. A call that ended
    /// waits for nobody.
    #[must_use]
    pub fn hung_up(&self) -> Self {
        match self {
            Self::Outgoing(_) => Self::Quiet,
            _ => self.clone(),
        }
    }
}

/// The command that writes the decline of `call` into the call message of `channel`, stamped
/// `now` (`MURMURE-642`). The Logic thread opens the channel when it is not open.
pub fn decline_command(
    call: Id<Call>,
    channel: Id<Channel>,
    now: Instant<Authored>,
) -> crate::message::LogicCommand {
    crate::message::LogicCommand::Channel {
        channel_id: channel,
        command: crate::message::MurmureCommand::DeclineCall { call, now },
    }
}

/// The words of the ring alert: who calls, then what they do. A screen reader reads both when
/// the alert shows. A caller with no name leaves one line.
pub fn ring_words(caller: Option<&Validated<Name>>) -> (String, Option<&'static str>) {
    match caller {
        Some(name) => (
            name.as_str().to_owned(),
            Some(ambre_commands::tr!("is calling you")),
        ),
        None => (ambre_commands::tr!("Incoming call").to_owned(), None),
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "call_ring_tests.rs"]
mod tests;
