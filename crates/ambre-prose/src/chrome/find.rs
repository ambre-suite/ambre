//! The find panel of a page: what it offers, and the command each ask
//! becomes (`features/ambre-spec-prose-find-replace.md` section 4).

use ambre_bus::app::find::FindQuery;
use ambre_chrome::{
    FindAsk, FindMode, FindPort, FindRules, FindTerms, FindToggle, FindWalk, ReplaceReach, SearchOn,
};
use ambre_core::{CaseMatch, StepDirection, WordMatch};

use crate::message::{FindCommand, FindOptions, PatternKind, ProseCommand};

const RULES: FindRules = FindRules {
    toggles: &[FindToggle::MatchCase, FindToggle::WholeWord],
    most: FindMode::Replace,
    search: SearchOn::Typing,
};

/// The way to the find panel of a page.
#[must_use]
pub fn find_port() -> FindPort {
    FindPort::new(&RULES)
}

fn query(terms: FindTerms) -> FindQuery<FindOptions> {
    let options = FindOptions {
        case: terms.pick(FindToggle::MatchCase, CaseMatch::Sensitive),
        word: terms.pick(FindToggle::WholeWord, WordMatch::WholeWord),
        pattern: PatternKind::Literal,
    };
    FindQuery::new(terms.text, options)
}

/// The command `ask` becomes. `None` for the close, which the view performs:
/// it leaves the current match selected (`PROSE-UI-592`).
pub(super) fn command(ask: FindAsk) -> Option<ProseCommand> {
    Some(match ask {
        FindAsk::Search(terms, FindWalk::Fresh) => ProseCommand::Find(FindCommand::FindStart {
            query: terms.map(query),
        }),
        FindAsk::Search(_, FindWalk::Step(StepDirection::Forward)) => {
            ProseCommand::Find(FindCommand::FindNext)
        }
        FindAsk::Search(_, FindWalk::Step(StepDirection::Backward)) => {
            ProseCommand::Find(FindCommand::FindPrev)
        }
        FindAsk::Replace {
            with: replacement,
            reach,
            ..
        } => match reach {
            ReplaceReach::Current => ProseCommand::Find(FindCommand::ReplaceOne { replacement }),
            ReplaceReach::Every => ProseCommand::Find(FindCommand::ReplaceAll { replacement }),
        },
        FindAsk::Close => return None,
    })
}
