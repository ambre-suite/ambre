use super::*;

const PAGE: FindRules = FindRules {
    toggles: &[FindToggle::MatchCase, FindToggle::WholeWord],
    most: FindMode::Replace,
    search: SearchOn::Typing,
};
const SHEET: FindRules = FindRules {
    toggles: &[FindToggle::WholeCell, FindToggle::AllSheets],
    most: FindMode::Replace,
    search: SearchOn::Step,
};
const BOARD: FindRules = FindRules {
    toggles: &[FindToggle::MatchCase],
    most: FindMode::Find,
    search: SearchOn::Typing,
};

fn opened(rules: &'static FindRules, query: &str) -> FindState {
    let mut state = FindState::new(rules);
    let _ = state.update(FindMsg::Open(FindMode::Replace, Some(query.to_owned())));
    state
}

fn found(active: usize, total: u32) -> FindMsg {
    let active = Some(Pos::<Match>::from_usize(active));
    FindMsg::Found(FindPosition::new(active, Len::<Match>::new(total)))
}

fn terms(state: &FindState) -> FindTerms {
    state.terms().expect("a query")
}

/// `FIND-024`: the counter counts from one, and names a search with no
/// match. An index past the matches stands on none (`UI-THREAD-060`).
#[test]
fn the_counter_ranks_the_match_or_says_there_is_none() {
    ambre_commands::show_locale(ambre_commands::Locale::En);
    let label = |active: Option<u32>, total| {
        FindPosition::new(active.map(Pos::<Match>::new), Len::<Match>::new(total)).label()
    };
    assert_eq!(label(Some(1), 4), "2 of 4");
    assert_eq!(label(Some(4), 4), "0 of 4");
    assert_eq!(label(None, 0), "No match");
}

/// `FIND-023`: the text the panel opens on is searched, and so is each
/// change of it or of a refinement. An emptied field clears the marks.
#[test]
fn a_changed_query_is_searched_from_the_first_match() {
    let mut state = FindState::new(&PAGE);
    assert_eq!(state.update(FindMsg::Open(FindMode::Find, None)), None);
    let ask = state.update(FindMsg::Open(FindMode::Find, Some("work".to_owned())));
    assert_eq!(
        ask,
        Some(FindAsk::Search(Some(terms(&state)), FindWalk::Fresh))
    );
    let _ = state.update(found(0, 2));
    assert!(!state.count().is_empty());
    let ask = state.update(FindMsg::Turn(FindToggle::WholeWord));
    let whole = terms(&state);
    assert!(whole.pick(FindToggle::WholeWord, true));
    assert!(!whole.pick(FindToggle::MatchCase, true));
    assert_eq!(ask, Some(FindAsk::Search(Some(whole), FindWalk::Fresh)));
    assert!(state.count().is_empty(), "the old counter is gone");
    assert_eq!(
        state.update(FindMsg::Query(String::new())),
        Some(FindAsk::Search(None, FindWalk::Fresh))
    );
}

/// `FIND-018`: a sheet searches at the step alone, from its active cell. A
/// panel that opens on a text searches it at once (`CHROME-719`).
#[test]
fn a_sheet_searches_at_the_step() {
    let mut state = opened(&SHEET, "apple");
    assert_eq!(state.update(FindMsg::Query("pear".to_owned())), None);
    assert_eq!(state.update(FindMsg::Turn(FindToggle::WholeCell)), None);
    let seeded = state.update(FindMsg::Open(FindMode::Find, Some("fig".to_owned())));
    let search = FindAsk::Search(Some(terms(&state)), FindWalk::Fresh);
    assert_eq!(seeded, Some(search), "a text handed whole");
    for direction in [StepDirection::Forward, StepDirection::Backward] {
        assert_eq!(
            state.update(FindMsg::Step(direction)),
            Some(FindAsk::Search(
                Some(terms(&state)),
                FindWalk::Step(direction)
            ))
        );
    }
}

/// `FIND-021`: a replace carries the query, its refinements and the text,
/// and asks nothing once a search found no match.
#[test]
fn a_replace_asks_only_over_a_match() {
    let mut state = opened(&PAGE, "work");
    let _ = state.update(FindMsg::Replacement("play".to_owned()));
    let _ = state.update(found(0, 2));
    for reach in [ReplaceReach::Current, ReplaceReach::Every] {
        assert_eq!(
            state.update(FindMsg::Replace(reach)),
            Some(FindAsk::Replace {
                terms: terms(&state),
                with: "play".to_owned(),
                reach,
            })
        );
    }
    let _ = state.update(found(0, 0));
    assert!(!state.can_step());
    assert_eq!(state.update(FindMsg::Replace(ReplaceReach::Every)), None);
    let _ = state.update(FindMsg::Query(String::new()));
    assert_eq!(state.update(FindMsg::Step(StepDirection::Forward)), None);
    assert_eq!(state.update(FindMsg::Replace(ReplaceReach::Current)), None);
}

/// `FIND-022`: a reader finds, and gets no replacement. The refinements of a
/// replace leave with it.
#[test]
fn a_reader_and_a_board_replace_nothing() {
    let mut state = opened(&SHEET, "apple");
    assert_eq!(state.rows(), Some(FindMode::Replace));
    assert_eq!(state.toggles().count(), 2);
    let _ = state.update(FindMsg::Access(Writing::ReadOnly));
    assert_eq!(state.rows(), Some(FindMode::Find));
    assert_eq!(state.toggles().collect::<Vec<_>>(), [FindToggle::WholeCell]);
    assert_eq!(state.update(FindMsg::Replace(ReplaceReach::Every)), None);
    let _ = state.update(FindMsg::Access(Writing::Allowed));
    assert_eq!(state.rows(), Some(FindMode::Replace));

    let mut board = opened(&BOARD, "note");
    assert_eq!(board.rows(), Some(FindMode::Find));
    assert_eq!(board.update(FindMsg::Replace(ReplaceReach::Every)), None);
}

/// `FIND-019`: closing the panel closes its search, once. The panel opens
/// again on an empty field, for the same role.
#[test]
fn a_closed_panel_forgets_its_query() {
    let mut state = opened(&PAGE, "work");
    let _ = state.update(FindMsg::Access(Writing::ReadOnly));
    assert_eq!(state.update(FindMsg::Close), Some(FindAsk::Close));
    assert_eq!(state.update(FindMsg::Close), None);
    assert_eq!(state.rows(), None);
    // The search answers its close with no match, and the panel says nothing.
    let _ = state.update(found(0, 0));
    let _ = state.update(FindMsg::Open(FindMode::Replace, None));
    assert_eq!((state.query(), state.count().as_str()), ("", ""));
    let _ = state.update(found(0, 0));
    assert_eq!(state.count(), "", "nor of an empty field");
    assert!(!state.may_replace());
}

/// The arrow shows the replacement and hides it.
#[test]
fn the_arrow_turns_the_replacement() {
    let mut state = FindState::new(&PAGE);
    let _ = state.update(FindMsg::Open(FindMode::Find, None));
    for rows in [FindMode::Replace, FindMode::Find] {
        assert_eq!(state.update(FindMsg::TurnReplace), None);
        assert_eq!(state.rows(), Some(rows));
    }
}

/// An ask prints no text of the document.
#[test]
fn an_ask_prints_no_text() {
    let mut state = opened(&PAGE, "secret");
    let _ = state.update(FindMsg::Replacement("hidden".to_owned()));
    let ask = state.update(FindMsg::Replace(ReplaceReach::Every));
    let shown = format!("{ask:?}");
    assert!(!shown.contains("secret") && !shown.contains("hidden"));
}
