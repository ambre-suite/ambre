//! The list of who reads a channel: what the panel shows, and what it asks
//! for (the Murmure channels spec).
//!
//! The rows are the ones the Sync worker checked against the signed
//! membership log (`SYNC-103`). A row the log does not vouch for never counts
//! among those who read.

use ambre_bus::{MemberInfo, MemberStanding, Request};
use ambre_core::id::{Channel, Id};
use ambre_core::{Count, Members, Seq};

/// Which list of a public channel the panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    /// Who joined the channel.
    #[default]
    Channel,
    /// Every member of its space.
    Space,
}

/// Where the reading of the members stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Reading {
    /// No answer came yet.
    #[default]
    Waiting,
    /// The rows held come from an answer.
    Answered,
    /// The relay did not answer, or its log failed the check.
    Failed,
}

/// The panel that lists the members of the channel shown.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct State {
    channel: Option<Id<Channel>>,
    /// The request on its way, whose failure is the one the panel tells.
    asked: Option<Seq<Request>>,
    reading: Reading,
    tab: Tab,
    query: String,
}

/// What happened to the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    /// The panel shows `channel`. `request` numbers the listing it asks for.
    Opened {
        channel: Id<Channel>,
        request: Seq<Request>,
    },
    /// The user asks again after a failure.
    Retried { request: Seq<Request> },
    /// The members of a channel were listed.
    Listed(Id<Channel>),
    /// The listing `request` failed.
    Failed(Seq<Request>),
    /// The user picked a list.
    TabPicked(Tab),
    /// The user typed in the filter.
    QueryTyped(String),
}

/// What the panel asks of the Logic thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// List the members of `channel` afresh.
    List {
        channel: Id<Channel>,
        request: Seq<Request>,
    },
}

/// What the panel shows of the members of the channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// Nothing: no answer came, so the panel claims nothing.
    Nothing,
    /// The rows held.
    Rows,
    /// That the list did not load. Older rows are not shown.
    Failure,
}

impl State {
    /// Take what happened, and answer what the panel asks for.
    pub fn update(&mut self, msg: Msg) -> Option<Ask> {
        match msg {
            Msg::Opened { channel, request } => {
                *self = Self {
                    channel: Some(channel),
                    asked: Some(request),
                    ..Self::default()
                };
                Some(Ask::List { channel, request })
            }
            Msg::Retried { request } => {
                let channel = self.channel.filter(|_| self.reading == Reading::Failed)?;
                self.asked = Some(request);
                self.reading = Reading::Waiting;
                Some(Ask::List { channel, request })
            }
            Msg::Listed(channel) => {
                if self.channel == Some(channel) {
                    self.asked = None;
                    self.reading = Reading::Answered;
                }
                None
            }
            Msg::Failed(request) => {
                if self.asked == Some(request) {
                    self.asked = None;
                    self.reading = Reading::Failed;
                }
                None
            }
            Msg::TabPicked(tab) => {
                self.tab = tab;
                None
            }
            Msg::QueryTyped(query) => {
                self.query = query;
                None
            }
        }
    }

    /// Whether `request` is the listing the panel waits for.
    #[must_use]
    pub fn awaits(&self, request: Seq<Request>) -> Option<Id<Channel>> {
        self.channel.filter(|_| self.asked == Some(request))
    }

    /// What to show of the members, of which some rows are `held` or not.
    #[must_use]
    pub fn shown(&self, held: Option<&[MemberInfo]>) -> Shown {
        match (self.reading, held) {
            (Reading::Failed, _) => Shown::Failure,
            (_, Some(_)) => Shown::Rows,
            (_, None) => Shown::Nothing,
        }
    }

    /// The list picked.
    #[must_use]
    pub fn tab(&self) -> Tab {
        self.tab
    }

    /// The words of the filter.
    #[must_use]
    pub fn query(&self) -> &str {
        &self.query
    }
}

/// The rows of a channel, parted by what the signed log says of them.
#[derive(Debug, PartialEq, Eq)]
pub struct Readers<'a> {
    /// The members a chain of signed entries vouches for, by role then name.
    pub signed: Vec<&'a MemberInfo>,
    /// The rows that stand on the relay's word alone, or against the log.
    pub unproven: Vec<&'a MemberInfo>,
}

impl<'a> Readers<'a> {
    /// Part `members`.
    #[must_use]
    pub fn of(members: &'a [MemberInfo]) -> Self {
        let mut rows: Vec<&MemberInfo> = members.iter().collect();
        rows.sort_by_key(|m| (m.role as u8, m.display_name.as_str().to_lowercase()));
        let (signed, unproven) = rows
            .into_iter()
            .partition(|m| m.standing == MemberStanding::Verified);
        Self { signed, unproven }
    }

    /// The sentence over the list.
    #[must_use]
    pub fn claim(&self, place: Place) -> Claim {
        let count = Count::of(self.signed.len());
        match (self.unproven.as_slice(), place) {
            ([one], _) => Claim::Unproven((*one).clone()),
            ([_, _, ..], _) => Claim::SomeUnproven(Count::of(self.unproven.len())),
            ([], Place::Public) => Claim::EveryoneInSpace(count),
            ([], _) if self.signed.len() <= 1 => Claim::OnlyYou,
            ([], Place::Direct) if self.signed.len() == 2 => Claim::TwoOfYou,
            ([], Place::Private | Place::Direct) => Claim::OnlyThese(count),
        }
    }
}

/// What kind of channel the list is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Public,
    Private,
    Direct,
}

/// What the panel says of who reads the channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claim {
    /// The relay lists one row no signed entry lets in.
    Unproven(MemberInfo),
    /// The relay lists several.
    SomeUnproven(Count<Members>),
    /// A public channel: the space reads it, and so many joined.
    EveryoneInSpace(Count<Members>),
    /// The user is alone with the key.
    OnlyYou,
    /// The two members of a direct message.
    TwoOfYou,
    /// So many people hold the key, and no other.
    OnlyThese(Count<Members>),
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "channel_members_form_state_tests.rs"]
mod tests;
