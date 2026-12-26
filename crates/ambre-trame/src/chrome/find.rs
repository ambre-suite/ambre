//! The find panel of a sheet: what it offers, and the command each ask
//! becomes (`trame-find-replace`). The Logic thread walks from the active
//! cell it tracks, so an ask carries no cursor.

use ambre_bus::app::find::FindQuery;
use ambre_chrome::{
    FindAsk, FindMode, FindPort, FindRules, FindTerms, FindToggle, FindWalk, ReplaceReach, SearchOn,
};
use ambre_core::StepDirection;

use crate::message::TrameCommand;
use crate::{CaseMatch, FindOptions, MatchExtent, SearchScope, SheetScope};

const RULES: FindRules = FindRules {
    toggles: &[
        FindToggle::MatchCase,
        FindToggle::WholeCell,
        FindToggle::InFormulas,
        FindToggle::AllSheets,
    ],
    most: FindMode::Replace,
    search: SearchOn::Step,
};

/// The way to the find panel of a sheet.
#[must_use]
pub fn find_port() -> FindPort {
    FindPort::new(&RULES)
}

fn query(terms: FindTerms) -> FindQuery<FindOptions> {
    let options = FindOptions {
        case: terms.pick(FindToggle::MatchCase, CaseMatch::Sensitive),
        extent: terms.pick(FindToggle::WholeCell, MatchExtent::WholeCell),
        scope: terms.pick(FindToggle::InFormulas, SearchScope::Formulas),
        sheets: terms.pick(FindToggle::AllSheets, SheetScope::All),
    };
    FindQuery::new(terms.text, options)
}

/// The command `ask` becomes.
pub(super) fn command(ask: FindAsk) -> TrameCommand {
    match ask {
        FindAsk::Search(terms, walk) => TrameCommand::FindNext {
            query: terms.map(query),
            direction: match walk {
                FindWalk::Fresh => StepDirection::Forward,
                FindWalk::Step(direction) => direction,
            },
        },
        FindAsk::Close => TrameCommand::FindNext {
            query: None,
            direction: StepDirection::Forward,
        },
        FindAsk::Replace { terms, with, reach } => {
            let (query, replacement) = (Some(query(terms)), with);
            match reach {
                ReplaceReach::Current => TrameCommand::ReplaceOne { query, replacement },
                ReplaceReach::Every => TrameCommand::ReplaceAll { query, replacement },
            }
        }
    }
}
