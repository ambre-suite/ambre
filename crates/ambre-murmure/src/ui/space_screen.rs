//! The screen that creates or joins a space (the Murmure spaces spec, section 3, one screen to
//! create or join).
//!
//! A value the view keeps while the screen is open. It holds the name, the initials and the
//! colour of a space to create, and the link of a space to join. It sends nothing itself. The view reads
//! from it what each button may do, and the words under the link.

use std::collections::HashSet;

use ambre_bus::{SpaceColour, SpaceInitials, SpaceMark};
use ambre_client_core::invite_link::{PinField, invite_fragment, pin_field};
use ambre_core::id::{Id, Space};
use ambre_core::{FixedBytes, InviterPin, Name, Validated};

/// What the screen holds while it is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceDraft {
    /// The name typed for a new space.
    pub name: String,
    /// The initials the user typed. `None` while they follow the name (`MURMURE-765`).
    pub initials: Option<String>,
    pub colour: SpaceColour,
    /// The invite link pasted.
    pub link: String,
    /// The refusal a join press or a reload met, until the link changes.
    pub refusal: Option<JoinRefusal>,
}

impl Default for SpaceDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            initials: None,
            colour: SpaceColour::Teal,
            link: String::new(),
            refusal: None,
        }
    }
}

/// Why a join did not open a space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinRefusal {
    /// The link lacks the end of the pin of the inviter (`MURMURE-768`).
    Cut,
    /// The page followed the link and holds no new space (`MURMURE-772`).
    NoLongerOpens,
}

/// What the link field holds, as the words under it read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkReading {
    /// Nothing typed yet, or a text with no pin at all.
    NoPin,
    /// A pin field whose digits stop short, or are no pin.
    Cut,
    /// A whole pin: the link a join follows.
    Whole(FixedBytes<InviterPin>),
}

impl SpaceDraft {
    /// The initials the mark shows: the ones the user typed, else those of the name. A name with
    /// no letter gives none, and the mark shows blank (`MURMURE-765`).
    #[must_use]
    pub fn shown_initials(&self) -> Option<Validated<SpaceInitials>> {
        match &self.initials {
            Some(typed) => Validated::<SpaceInitials>::parse(typed.as_str()).ok(),
            None => self
                .typed_name()
                .and_then(|name| SpaceInitials::of_name(&name)),
        }
    }

    /// The name a create would take: none while it is blank or past its cap (`MURMURE-766`).
    #[must_use]
    pub fn typed_name(&self) -> Option<Validated<Name>> {
        let name = self.name.trim();
        if name.is_empty() {
            return None;
        }
        Validated::<Name>::parse(name).ok()
    }

    /// The name and the mark a create would store, none while the name is blank
    /// (`MURMURE-766`, `MURMURE-767`). A name with no letter takes a question mark.
    #[must_use]
    pub fn creation(&self) -> Option<(Validated<Name>, SpaceMark)> {
        let name = self.typed_name()?;
        let initials = self
            .shown_initials()
            .or_else(|| Validated::<SpaceInitials>::parse("X").ok())?;
        Some((
            name,
            SpaceMark {
                initials,
                colour: self.colour,
            },
        ))
    }

    /// Whether the join button is on: a link is typed (`MURMURE-766`).
    #[must_use]
    pub fn can_join(&self) -> bool {
        !self.link.trim().is_empty()
    }

    /// The link field, as the words under it read it (`MURMURE-768`, `MURMURE-769`).
    #[must_use]
    pub fn reading(&self) -> LinkReading {
        read_link(&self.link)
    }

    /// Takes a new link, which drops the refusal of the last one.
    pub fn set_link(&mut self, link: String) {
        self.link = link;
        self.refusal = None;
    }
}

/// The pin a pasted link carries in its fragment, read as the page reads its own address
/// (`SYNC-236`). A link that names no pin field reads [`LinkReading::NoPin`].
#[must_use]
pub fn read_link(link: &str) -> LinkReading {
    let Some((_, fragment)) = link.trim().split_once('#') else {
        return LinkReading::NoPin;
    };
    match pin_field(fragment) {
        PinField::Absent => LinkReading::NoPin,
        PinField::Cut => LinkReading::Cut,
        PinField::Whole(pin) => LinkReading::Whole(pin),
    }
}

/// The start of a pin, in capitals and groups of four, as the screen shows it before a join
/// (`MURMURE-769`): `7A7A-7A7A-7A7A-7A7A`. Four groups name the key to a person, as the
/// mockup draws them.
#[must_use]
pub fn shown_pin(pin: &FixedBytes<InviterPin>) -> String {
    let hex = pin.to_hex().to_uppercase();
    let head: Vec<char> = hex.chars().take(16).collect();
    head.chunks(4)
        .map(|group| group.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("-")
}

/// The field of the fragment of a join that names the spaces the page held before it.
const HELD_FIELD: &str = "held=";

/// The fragment a join gives the address of the page (`MURMURE-771`): the pin field, then the
/// spaces the page held. The page reloads on it, so its boot reads the pin as it reads a
/// followed link. The fragment never leaves the browser, and the page keeps nothing else
/// across the reload (`MURMURE-772`).
#[must_use]
pub fn join_fragment(pin: &FixedBytes<InviterPin>, join: &PendingJoin) -> String {
    let mut held: Vec<String> = join.held.iter().map(ToString::to_string).collect();
    held.sort();
    format!("{}&{HELD_FIELD}{}", invite_fragment(pin), held.join(","))
}

/// The join a fragment carries, none for a fragment no join wrote. An entry that names no
/// space is dropped.
#[must_use]
pub fn held_in(fragment: &str) -> Option<PendingJoin> {
    let held = fragment
        .trim_start_matches('#')
        .split('&')
        .find_map(|field| field.strip_prefix(HELD_FIELD))?;
    Some(PendingJoin::new(
        held.split(',')
            .filter_map(|id| Id::<Space>::parse_str(id).ok()),
    ))
}

/// A join the page followed, until it tells whether a new space opened (`MURMURE-772`). The
/// page notes the spaces it had open before the reload, since it cannot read which space a pin
/// opens before the join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingJoin {
    /// The spaces whose catalogue the page held before the join.
    pub held: HashSet<Id<Space>>,
    /// The spaces of the first listing after the join that were not held, once it came.
    pub waiting: Option<HashSet<Id<Space>>>,
}

/// What a pending join learnt from an event of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinOutcome {
    /// Nothing decided yet.
    Waiting,
    /// A space the page did not hold opened: the join shows it.
    Opened(Id<Space>),
    /// No new space opens: the invite no longer opens one.
    NoLongerOpens,
}

impl PendingJoin {
    /// A join from a page that held `held`.
    #[must_use]
    pub fn new(held: impl IntoIterator<Item = Id<Space>>) -> Self {
        Self {
            held: held.into_iter().collect(),
            waiting: None,
        }
    }

    /// The first listing of the spaces of the user after the reload.
    pub fn listed(&mut self, spaces: &[Id<Space>]) -> JoinOutcome {
        if self.waiting.is_some() {
            return JoinOutcome::Waiting;
        }
        let fresh: HashSet<Id<Space>> = spaces
            .iter()
            .copied()
            .filter(|space| !self.held.contains(space))
            .collect();
        let outcome = if fresh.is_empty() {
            JoinOutcome::NoLongerOpens
        } else {
            JoinOutcome::Waiting
        };
        self.waiting = Some(fresh);
        outcome
    }

    /// The catalogue of `space` landed: it opened.
    pub fn opened(&mut self, space: Id<Space>) -> JoinOutcome {
        match &self.waiting {
            Some(fresh) if fresh.contains(&space) => JoinOutcome::Opened(space),
            _ => JoinOutcome::Waiting,
        }
    }

    /// The open of `space` failed. Once every new space failed, none opens.
    pub fn failed(&mut self, space: Id<Space>) -> JoinOutcome {
        let Some(fresh) = &mut self.waiting else {
            return JoinOutcome::Waiting;
        };
        if fresh.remove(&space) && fresh.is_empty() {
            JoinOutcome::NoLongerOpens
        } else {
            JoinOutcome::Waiting
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "space_screen_tests.rs"]
mod tests;
