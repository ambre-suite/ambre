//! What the find panel holds, and what each act of the user does to it
//! (`ambre-spec-find.md` section 4). It reads no signal, so the host tier
//! tests each act.

use ambre_core::StepDirection;
use ambre_core::index::{Len, Pos};
use ambre_core::search::{FindText, Match};

use crate::Writing;

/// The rows the panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindMode {
    /// The query alone.
    Find,
    /// The query and its replacement.
    Replace,
}

/// A refinement of the search the user turns on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindToggle {
    MatchCase,
    /// The match is a word of its own.
    WholeWord,
    /// The match is the whole of a cell.
    WholeCell,
    /// A replace reads the source of a formula too.
    InFormulas,
    /// A replace of every match reads each sheet.
    AllSheets,
}

impl FindToggle {
    /// Whether the refinement changes a replace alone, so a panel with no
    /// replacement does not show it.
    const fn refines(self) -> FindMode {
        match self {
            Self::MatchCase | Self::WholeWord | Self::WholeCell => FindMode::Find,
            Self::InFormulas | Self::AllSheets => FindMode::Replace,
        }
    }
}

/// When a changed query is searched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchOn {
    /// At each letter, from the first match.
    Typing,
    /// At the next step. The search of a sheet starts at its active cell, so
    /// one search per letter would walk away from it.
    Step,
}

/// What an application takes from the panel.
#[derive(Debug, PartialEq, Eq)]
pub struct FindRules {
    /// The refinements, in the order the panel shows them.
    pub toggles: &'static [FindToggle],
    /// The most the panel shows here: a board replaces nothing.
    pub most: FindMode,
    pub search: SearchOn,
}

/// Where the last search left the counter: the match it stands on, out of
/// the matches found. It stands on none when the index passes the total.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FindPosition {
    focus: Option<Pos<Match>>,
    total: Len<Match>,
}

impl FindPosition {
    /// The position an answer reports: `active` indexes its `total` matches
    /// from zero.
    #[must_use]
    pub fn new(active: Option<Pos<Match>>, total: Len<Match>) -> Self {
        let focus = active.filter(|at| *at < total.as_end());
        Self { focus, total }
    }

    /// The counter, as `2 of 4`, or `No match`.
    #[must_use]
    pub fn label(self) -> String {
        if self.total.is_zero() {
            return ambre_commands::tr!("No match").to_owned();
        }
        let focus = self.focus.map_or(Len::ZERO, Pos::<Match>::number);
        ambre_commands::trf!(
            "{focus} of {total}",
            focus = focus.get(),
            total = self.total.get()
        )
    }
}

/// How a search goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindWalk {
    /// A new query, from the first match.
    Fresh,
    /// The match beside the current one.
    Step(StepDirection),
}

/// How much a replace rewrites.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplaceReach {
    /// The current match.
    Current,
    /// Each match.
    Every,
}

/// The query of the panel: its text and the refinements that are on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindTerms {
    pub text: FindText,
    on: Vec<FindToggle>,
}

impl FindTerms {
    /// The value of a refinement: `on` when the user turned it on.
    #[must_use]
    pub fn pick<T: Default>(&self, toggle: FindToggle, on: T) -> T {
        if self.on.contains(&toggle) {
            on
        } else {
            T::default()
        }
    }
}

/// What the panel asks of its application.
#[derive(Clone, PartialEq, Eq)]
pub enum FindAsk {
    /// Search. `None` is an emptied field, which clears the marks
    /// (`FIND-005`).
    Search(Option<FindTerms>, FindWalk),
    /// Rewrite the current match, or each one.
    Replace {
        terms: FindTerms,
        with: String,
        reach: ReplaceReach,
    },
    /// The panel closed, and its search with it (`FIND-019`).
    Close,
}

/// The replacement is content of the document, so its length alone prints.
impl std::fmt::Debug for FindAsk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Search(terms, walk) => f.debug_tuple("Search").field(terms).field(walk).finish(),
            Self::Replace { terms, with, reach } => f
                .debug_struct("Replace")
                .field("terms", terms)
                .field("with_chars", &with.chars().count())
                .field("reach", reach)
                .finish(),
            Self::Close => f.write_str("Close"),
        }
    }
}

/// An act of the user, or an answer to one.
#[derive(Clone)]
pub enum FindMsg {
    /// The panel opens, or changes its rows. A text fills the field and is
    /// searched at once, in a sheet too.
    Open(FindMode, Option<String>),
    Close,
    /// The arrow shows the replacement, or hides it.
    TurnReplace,
    Query(String),
    Replacement(String),
    Turn(FindToggle),
    Step(StepDirection),
    Replace(ReplaceReach),
    /// The application answered the last search.
    Found(FindPosition),
    /// The role of the user changed.
    Access(Writing),
}

/// What the panel holds. The matches stay with the application.
#[derive(Clone, PartialEq, Eq)]
pub struct FindState {
    rules: &'static FindRules,
    /// `None` while the panel is closed.
    mode: Option<FindMode>,
    query: String,
    replacement: String,
    on: Vec<FindToggle>,
    found: Option<FindPosition>,
    writing: Writing,
}

impl FindState {
    /// A closed panel under `rules`.
    #[must_use]
    pub const fn new(rules: &'static FindRules) -> Self {
        Self {
            rules,
            mode: None,
            query: String::new(),
            replacement: String::new(),
            on: Vec::new(),
            found: None,
            writing: Writing::Allowed,
        }
    }

    /// Take `msg` in, and answer what the application does now.
    pub fn update(&mut self, msg: FindMsg) -> Option<FindAsk> {
        match msg {
            FindMsg::Open(mode, text) => {
                self.mode = Some(mode);
                self.query = text.filter(|text| !text.is_empty())?;
                self.found = None;
                Some(FindAsk::Search(self.terms(), FindWalk::Fresh))
            }
            FindMsg::Close => {
                self.mode.take()?;
                *self = Self {
                    writing: self.writing,
                    ..Self::new(self.rules)
                };
                Some(FindAsk::Close)
            }
            FindMsg::TurnReplace => {
                self.mode = Some(match self.rows()? {
                    FindMode::Find => FindMode::Replace,
                    FindMode::Replace => FindMode::Find,
                });
                None
            }
            FindMsg::Query(text) => {
                self.query = text;
                self.search_again()
            }
            FindMsg::Replacement(text) => {
                self.replacement = text;
                None
            }
            FindMsg::Turn(toggle) => {
                match self.on.iter().position(|on| *on == toggle) {
                    Some(at) => {
                        self.on.remove(at);
                    }
                    None => self.on.push(toggle),
                }
                match toggle.refines() {
                    FindMode::Find => self.search_again(),
                    FindMode::Replace => None,
                }
            }
            FindMsg::Step(direction) => {
                let terms = self.terms()?;
                Some(FindAsk::Search(Some(terms), FindWalk::Step(direction)))
            }
            FindMsg::Replace(reach) => {
                if !self.can_replace() {
                    return None;
                }
                Some(FindAsk::Replace {
                    terms: self.terms()?,
                    with: self.replacement.clone(),
                    reach,
                })
            }
            // An answer to a search the user has since dropped counts nothing.
            FindMsg::Found(found) => {
                let asked = self.mode.is_some() && !self.query.is_empty();
                self.found = asked.then_some(found);
                None
            }
            FindMsg::Access(writing) => {
                self.writing = writing;
                None
            }
        }
    }

    /// The search a changed query or refinement asks for. The counter of the
    /// query before says nothing of this one.
    fn search_again(&mut self) -> Option<FindAsk> {
        self.found = None;
        let terms = self.terms();
        (terms.is_none() || self.rules.search == SearchOn::Typing)
            .then_some(FindAsk::Search(terms, FindWalk::Fresh))
    }

    fn terms(&self) -> Option<FindTerms> {
        Some(FindTerms {
            text: FindText::new(self.query.clone())?,
            on: self.on.clone(),
        })
    }

    /// The rows the panel shows, `None` while it is closed. A reader gets
    /// the query alone (`FIND-022`), and so does an application that
    /// replaces nothing.
    #[must_use]
    pub fn rows(&self) -> Option<FindMode> {
        let mode = self.mode?;
        Some(if self.may_replace() {
            mode
        } else {
            FindMode::Find
        })
    }

    /// Whether the arrow that shows the replacement stands in the panel.
    #[must_use]
    pub fn may_replace(&self) -> bool {
        self.rules.most == FindMode::Replace && self.writing == Writing::Allowed
    }

    /// Whether a step does something: a query, and no answer that holds no
    /// match.
    #[must_use]
    pub fn can_step(&self) -> bool {
        !self.query.is_empty() && self.found.is_none_or(|found| !found.total.is_zero())
    }

    /// Whether a replace does something.
    #[must_use]
    pub fn can_replace(&self) -> bool {
        self.may_replace() && self.can_step()
    }

    /// The refinements the panel shows.
    pub fn toggles(&self) -> impl Iterator<Item = FindToggle> + use<> {
        let rows = self.rows();
        self.rules.toggles.iter().copied().filter(move |toggle| {
            toggle.refines() == FindMode::Find || rows == Some(FindMode::Replace)
        })
    }

    /// Whether the user turned `toggle` on.
    #[must_use]
    pub fn is_on(&self, toggle: FindToggle) -> bool {
        self.on.contains(&toggle)
    }

    /// The text of the query field.
    #[must_use]
    pub fn query(&self) -> &str {
        &self.query
    }

    /// The text of the replacement field.
    #[must_use]
    pub fn replacement(&self) -> &str {
        &self.replacement
    }

    /// The counter, empty until the application answers.
    #[must_use]
    pub fn count(&self) -> String {
        self.found.map(FindPosition::label).unwrap_or_default()
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
