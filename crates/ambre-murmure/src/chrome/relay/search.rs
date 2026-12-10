//! The search box of the command bar: its state, its result groups, and the
//! coverage line.

use crate::chrome::MurmureRelay;
use crate::message::{ChannelMatches, LogicCommand};
use crate::{MessageRef, MurmurePane};
use ambre_core::id::{Channel, Id};
use ambre_core::index::Len;
use ambre_core::{Name, Validated};
use leptos::prelude::*;

/// The search box: whether it is open, the query typed, and the last answer
/// to that query (the Murmure search spec).
///
/// `Debug` prints the length of the query and counts the channels alone:
/// a member typed the one, and the other carries message texts.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct SearchBox {
    /// Whether the box shows in the command bar.
    pub open: ambre_chrome::Openness,
    /// The words typed.
    pub query: String,
    /// What the Logic thread answered for `query`, one entry per open channel.
    pub channels: Vec<ChannelMatches>,
}

impl std::fmt::Debug for SearchBox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SearchBox")
            .field("open", &self.open)
            .field("query", &Len::<ambre_core::Byte>::of(self.query.len()))
            .field("channels", &self.channels.len())
            .finish()
    }
}

/// The matches of one channel, as the result list shows them.
///
/// `Debug` counts the matches alone: each one carries a message text.
#[derive(Clone, PartialEq, Eq)]
pub struct SearchGroup {
    /// The channel a click on a match opens.
    pub channel_id: Id<Channel>,
    /// The name the sidebar shows, `None` for a channel with no name read
    /// yet.
    pub name: Option<Validated<Name>>,
    /// Each matching message, where a click opens it, and its text, in
    /// channel order.
    pub matches: Vec<(MessageRef, String)>,
    /// Which part of its history was read, as "2 of 14 segments".
    pub coverage: String,
}

impl std::fmt::Debug for SearchGroup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SearchGroup")
            .field("channel_id", &self.channel_id)
            .field("name", &self.name)
            .field("matches", &self.matches.len())
            .field("coverage", &self.coverage)
            .finish()
    }
}

/// "1 segment", or "2 segments": the coverage line counts in segments.
fn segments(count: ambre_core::Count<crate::message::Segments>) -> String {
    match count.get() {
        1 => ambre_commands::tr!("1 segment", "1 segment").to_owned(),
        n => ambre_commands::trf!("{n} segments", "{n} segments"),
    }
}

/// What the search read, in all: "Searched 2 of 14 segments in 3 channels".
/// A result list states its coverage, matches or not (`MURMURE-149`).
pub fn coverage(channels: &[ChannelMatches]) -> String {
    let covered: usize = channels.iter().map(|c| c.covered.len()).sum();
    let listed = channels.iter().fold(
        ambre_core::Count::<crate::message::Segments>::ZERO,
        |all, c| all.plus(c.listed),
    );
    let open = match channels.len() {
        1 => ambre_commands::tr!("1 open channel", "1 canal ouvert").to_owned(),
        n => ambre_commands::trf!("{n} open channels", "{n} canaux ouverts"),
    };
    ambre_commands::trf!(
        "Searched {covered} of {} in {open}",
        "{covered} sur {} parcourus dans {open}",
        segments(listed)
    )
}

impl MurmureRelay {
    /// Open the search box, on the find chord (`MURMURE-213`). An open box
    /// keeps its query.
    pub fn open_search(&self) {
        self.search
            .update(|s| s.open = ambre_chrome::Openness::Open);
    }

    /// Close the search box, and forget its query and its answer.
    pub fn close_search(&self) {
        self.search.set(SearchBox::default());
    }

    /// The search control of the channel header: an open box closes, a closed
    /// one opens (`MURMURE-783`).
    pub fn toggle_search(&self) {
        if self
            .search
            .with_untracked(|s| s.open == ambre_chrome::Openness::Open)
        {
            self.close_search();
        } else {
            self.open_search();
        }
    }

    /// Type `query` in the search box, and return the search it calls for.
    /// A query with no word asks nothing. The last answer shows until the
    /// new one arrives.
    pub fn search_for(&self, query: String) -> Option<LogicCommand> {
        let wanted = ambre_core::Validated::<ambre_core::SearchQuery>::parse(query.clone()).ok();
        let changed = self
            .search
            .try_update(|s| {
                let changed = s.query != query;
                s.query.clone_from(&query);
                if wanted.is_none() {
                    s.channels.clear();
                }
                changed
            })
            .unwrap_or(false);
        wanted
            .filter(|_| changed)
            .map(|query| LogicCommand::SearchMessages { query })
    }

    /// The matches of the last answer, one group per channel with a match, in
    /// the order the answer gives.
    pub fn search_groups(&self) -> Signal<Vec<SearchGroup>> {
        let (search, sidebar) = (self.search, self.sidebar);
        Signal::derive(move || {
            search.with(|s| {
                s.channels
                    .iter()
                    .filter(|c| !c.matches.is_empty())
                    .map(|c| SearchGroup {
                        channel_id: c.channel_id,
                        name: sidebar.with(|side| side.name_of(c.channel_id)),
                        matches: c
                            .matches
                            .iter()
                            .map(|m| {
                                let at = MessageRef {
                                    segment: m.segment,
                                    message: m.message.id,
                                };
                                (at, m.message.text.clone())
                            })
                            .collect(),
                        coverage: format!("{} of {}", c.covered.len(), segments(c.listed)),
                    })
                    .collect()
            })
        })
    }

    /// Choose the match `at` of `channel`: the box closes, and the channel
    /// opens as a click on the sidebar opens it. Its list rests on the
    /// message (`MURMURE-150`).
    pub fn choose_result(&self, channel: Id<Channel>, at: MessageRef) -> Option<LogicCommand> {
        self.close_search();
        self.open_at(channel, Some(at))
    }

    /// Open `channel` as a click on the sidebar opens it, its list resting
    /// on `at` when the channel shows (`MURMURE-507`). No other channel's
    /// cursor moves (`MURMURE-508`).
    pub fn open_at(&self, channel: Id<Channel>, at: Option<MessageRef>) -> Option<LogicCommand> {
        let command = self.select(channel);
        if at.is_some() && self.pane.get_untracked().shown_channel() == Some(channel) {
            self.pane.set(MurmurePane::Channel { channel, at });
        }
        command
    }
}
