fn pairs(spans: Vec<Span<crate::message::DocChar>>) -> Vec<(u32, u32)> {
    spans
        .into_iter()
        .map(|span| (span.start.get(), span.end.get()))
        .collect()
}

use super::*;
use crate::message::DocChar;
use crate::message::{BlockId, BlockInit, FindCommand, ProseCommand};

fn query(text: &str) -> Option<FindQuery<FindOptions>> {
    ambre_bus::app::find::FindText::new(text.to_owned())
        .map(|text| FindQuery::new(text, crate::message::FindOptions::default()))
}

/// The query for a non-empty `text`, for the scan alone.
fn needle(text: &str) -> FindQuery<FindOptions> {
    query(text).expect("a non-empty text")
}

/// A document of the given paragraphs, in order.
fn document(paragraphs: &[&str]) -> (ProseState, Vec<BlockId>) {
    let mut state = ProseState::new().expect("a fresh document");
    let mut ids = state.root_blocks();
    for _ in 1..paragraphs.len() {
        let last = ids.last().copied();
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: last,
            init: BlockInit::Paragraph,
            style_id: None,
        });
        ids = state.root_blocks();
    }
    for (id, text) in ids.iter().zip(paragraphs) {
        state.handle_command(ProseCommand::InsertText {
            block_id: *id,
            pos: Pos::<DocChar>::ZERO,
            text: (*text).to_owned(),
        });
    }
    (state, ids)
}

fn results(outcome: &ProseOutcome) -> (Vec<FindMatch>, Option<Pos<Match>>) {
    outcome
        .display
        .iter()
        .rev()
        .find_map(|e| match e {
            ProseEvent::FindResults {
                matches, current, ..
            } => Some((matches.clone(), *current)),
            _ => None,
        })
        .expect("a result list")
}

fn texts(state: &ProseState, ids: &[BlockId]) -> Vec<String> {
    ids.iter()
        .map(|id| state.text_of(id).unwrap_or_default())
        .collect()
}

/// `PROSE-FEAT-469`: what a keyboard types finds the typographic form, and
/// the form finds itself alone.
#[test]
fn a_typed_search_finds_the_typographic_form() {
    for (hay, typed, want) in [
        ("l\u{2019}or", "l'or", vec![(0, 4)]),
        ("say \u{201c}a\u{201d}", "\"a\"", vec![(4, 7)]),
        ("\u{ab}\u{a0}or\u{a0}\u{bb}", "\"or\"", vec![(0, 6)]),
        (
            "\u{ab}\u{a0}or\u{a0}\u{bb}",
            "\u{ab} or \u{bb}",
            vec![(0, 6)],
        ),
        ("oui\u{202f}! non", "oui !", vec![(0, 5)]),
        ("oui\u{202f}! non", "oui!", vec![(0, 5)]),
        ("oui\u{a0}:", "oui", vec![(0, 3)]),
        ("10\u{a0}km", "10 km", vec![(0, 5)]),
        ("10\u{a0}km", "10km", vec![]),
        ("l'or", "l\u{2019}or", vec![]),
        ("oui !", "oui\u{202f}!", vec![]),
        ("oui", "ouil", vec![]),
    ] {
        assert_eq!(pairs(match_offsets(hay, &needle(typed))), want, "{typed:?}");
    }
}

#[test]
fn matches_never_overlap_and_resume_past_the_end() {
    assert_eq!(
        pairs(match_offsets("aaaa", &needle("aa"))),
        vec![(0, 2), (2, 4)]
    );
    assert_eq!(pairs(match_offsets("aaa", &needle("aa"))), vec![(0, 2)]);
}

#[test]
fn case_and_whole_word_narrow_the_match() {
    let mut q = needle("Cat");
    assert_eq!(pairs(match_offsets("cat Cat scatter", &q)).len(), 3);
    q.options.case = ambre_core::CaseMatch::Sensitive;
    assert_eq!(pairs(match_offsets("cat Cat scatter", &q)), vec![(4, 7)]);
    q.options.case = ambre_core::CaseMatch::Insensitive;
    q.options.word = ambre_core::WordMatch::WholeWord;
    assert_eq!(
        pairs(match_offsets("cat Cat scatter", &q)),
        vec![(0, 3), (4, 7)]
    );
}

#[test]
fn offsets_count_code_points() {
    assert_eq!(
        pairs(match_offsets(
            "\u{e9}t\u{e9} \u{e9}t\u{e9}",
            &needle("\u{c9}T\u{c9}")
        )),
        vec![(0, 3), (4, 7)]
    );
}

#[test]
fn every_match_is_reported_in_document_order() {
    let (mut state, ids) = document(&["one two one", "two one"]);
    let (matches, current) = results(&state.handle_command(ProseCommand::Find(
        FindCommand::FindStart {
            query: query("one"),
        },
    )));
    let expected = vec![
        FindMatch {
            block_id: ids[0],
            range: Span::<DocChar>::from_usize_range(0..3),
        },
        FindMatch {
            block_id: ids[0],
            range: Span::<DocChar>::from_usize_range(8..11),
        },
        FindMatch {
            block_id: ids[1],
            range: Span::<DocChar>::from_usize_range(4..7),
        },
    ];
    assert_eq!(matches, expected);
    assert_eq!(current, Some(Pos::<Match>::new(0)));
}

#[test]
fn a_query_across_a_block_boundary_never_matches() {
    let (mut state, _) = document(&["the end", "of it"]);
    for text in ["end\nof", "endof", "end of"] {
        let outcome = state.handle_command(ProseCommand::Find(FindCommand::FindStart {
            query: query(text),
        }));
        assert!(results(&outcome).0.is_empty(), "{text:?} matched");
    }
}

#[test]
fn a_table_cell_is_body_text_and_is_searched() {
    let mut state = ProseState::new().expect("a fresh document");
    let root = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(root),
        rows: Len::<ambre_bus::app::grid::Row>::new(1),
        cols: Len::<ambre_bus::app::grid::Col>::new(1),
    });
    let cell_text = state
        .document_order()
        .into_iter()
        .map(block_id)
        .filter(|id| *id != root)
        .find(|id| state.text_of(id).is_some())
        .expect("the cell's paragraph");
    state.handle_command(ProseCommand::InsertText {
        block_id: cell_text,
        pos: Pos::<DocChar>::ZERO,
        text: "needle".to_owned(),
    });
    let outcome = state.handle_command(ProseCommand::Find(FindCommand::FindStart {
        query: query("needle"),
    }));
    assert_eq!(results(&outcome).0.len(), 1);
}

#[test]
fn opening_walking_and_closing_write_nothing() {
    let (mut state, _) = document(&["a b a b a"]);
    let before = state.document().oplog_vv();
    let opened = state.handle_command(ProseCommand::Find(FindCommand::FindStart {
        query: query("a"),
    }));
    assert!(opened.update.is_none() && opened.ephemeral.is_none());
    let listed = results(&opened).0;
    let walked = state.handle_command(ProseCommand::Find(FindCommand::FindNext));
    assert_eq!(
        walked.display,
        vec![ProseEvent::FindUpdated {
            current: Some(Pos::<Match>::new(1))
        }]
    );
    assert!(walked.update.is_none() && walked.ephemeral.is_none());
    let back = state.handle_command(ProseCommand::Find(FindCommand::FindPrev));
    assert_eq!(
        back.display,
        vec![ProseEvent::FindUpdated {
            current: Some(Pos::<Match>::new(0))
        }]
    );
    let wrapped = state.handle_command(ProseCommand::Find(FindCommand::FindPrev));
    assert_eq!(
        wrapped.display,
        vec![ProseEvent::FindUpdated {
            current: Some(Pos::<Match>::new(2))
        }]
    );
    assert_eq!(state.find.as_ref().map(|s| s.matches.clone()), Some(listed));
    let closed = state.handle_command(ProseCommand::Find(FindCommand::FindClose));
    assert!(closed.update.is_none() && closed.ephemeral.is_none());
    assert_eq!(state.document().oplog_vv(), before);
}

/// An empty query answers with no match and no current one, which is how
/// the panel clears its highlight (`FIND-005`).
#[test]
fn an_empty_query_clears_the_highlight() {
    let (mut state, _) = document(&["needle"]);
    let found = state.handle_command(ProseCommand::Find(FindCommand::FindStart {
        query: query("needle"),
    }));
    assert_eq!(results(&found).0.len(), 1);
    let cleared = state.handle_command(ProseCommand::Find(FindCommand::FindStart {
        query: query(""),
    }));
    assert_eq!(results(&cleared), (Vec::new(), None));
    assert!(cleared.update.is_none());
}

/// An emptied field closes the search, as in Trame and Toile: a step or a
/// replace after it answers that no search is open (`FIND-005`).
#[test]
fn an_emptied_field_closes_the_search() {
    let (mut state, _) = document(&["needle"]);
    state.handle_command(ProseCommand::Find(FindCommand::FindStart {
        query: query("needle"),
    }));
    let cleared = state.handle_command(ProseCommand::Find(FindCommand::FindStart { query: None }));
    assert_eq!(results(&cleared), (Vec::new(), None));
    assert!(cleared.update.is_none());
    let after = [
        ProseCommand::Find(FindCommand::FindNext),
        ProseCommand::Find(FindCommand::FindPrev),
        ProseCommand::Find(FindCommand::ReplaceOne {
            replacement: "pin".to_owned(),
        }),
        ProseCommand::Find(FindCommand::ReplaceAll {
            replacement: "pin".to_owned(),
        }),
    ];
    for command in after {
        let label = format!("{command:?}");
        let outcome = state.handle_command(command);
        assert!(
            matches!(
                outcome.display.as_slice(),
                [ProseEvent::Error(e)]
                    if e.reason == ProseRefusal::FindRefused(FindRefusal::NoSearch)
            ),
            "{label}: {:?}",
            outcome.display
        );
    }
}

/// A fresh search starts at the first hit. A resume point an edit took out
/// of the list restarts there too, and nothing is replaced (`FIND-015`).
#[test]
fn a_resume_point_edited_away_restarts_at_the_first_hit() {
    let (mut state, ids) = document(&["needle one", "needle two", "needle three"]);
    let opened = state.handle_command(ProseCommand::Find(FindCommand::FindStart {
        query: query("needle"),
    }));
    assert_eq!(results(&opened).1, Some(Pos::<Match>::ZERO));
    state.handle_command(ProseCommand::Find(FindCommand::FindNext));
    state.handle_command(ProseCommand::Find(FindCommand::FindNext));
    for id in &ids[1..] {
        state.handle_command(ProseCommand::DeleteText {
            block_id: *id,
            range: Span::<DocChar>::from_usize_range(0..6),
        });
    }
    let outcome = state.handle_command(ProseCommand::Find(FindCommand::ReplaceOne {
        replacement: "pin".to_owned(),
    }));
    let (matches, current) = results(&outcome);
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].block_id, ids[0]);
    assert_eq!(current, Some(Pos::<Match>::new(0)));
    assert!(outcome.update.is_none(), "a stale hit is not replaced");
    assert_eq!(texts(&state, &ids), vec!["needle one", " two", " three"]);
}

#[test]
fn closing_drops_the_session_and_clears_the_highlight() {
    let (mut state, _) = document(&["x"]);
    state.handle_command(ProseCommand::Find(FindCommand::FindStart {
        query: query("x"),
    }));
    let closed = state.handle_command(ProseCommand::Find(FindCommand::FindClose));
    assert_eq!(results(&closed), (Vec::new(), None));
    assert!(state.find.is_none());
    let walked = state.handle_command(ProseCommand::Find(FindCommand::FindNext));
    assert!(matches!(
        walked.display.as_slice(),
        [ProseEvent::Error(e)] if e.reason == ProseRefusal::FindRefused(FindRefusal::NoSearch)
    ));
}

#[test]
fn replace_one_replaces_exactly_the_current_range() {
    let (mut state, ids) = document(&["cat cat", "cat"]);
    state.handle_command(ProseCommand::Find(FindCommand::FindStart {
        query: query("cat"),
    }));
    state.handle_command(ProseCommand::Find(FindCommand::FindNext));
    let outcome = state.handle_command(ProseCommand::Find(FindCommand::ReplaceOne {
        replacement: "dog".to_owned(),
    }));
    assert!(outcome.update.is_some());
    assert_eq!(texts(&state, &ids), vec!["cat dog", "cat"]);
    let (matches, current) = results(&outcome);
    assert_eq!(matches.len(), 2);
    assert_eq!(current, Some(Pos::<Match>::new(1)));
    assert_eq!(state.find_query(), query("cat").as_ref());
}

/// `FIND-011`: a replacement that holds the query is not replaced again.
#[test]
fn replace_one_walks_past_the_text_it_wrote() {
    let (mut state, ids) = document(&["cat cat", "cat"]);
    state.handle_command(ProseCommand::Find(FindCommand::FindStart {
        query: query("cat"),
    }));
    let mut replace = || {
        let outcome = state.handle_command(ProseCommand::Find(FindCommand::ReplaceOne {
            replacement: "cat, cat".to_owned(),
        }));
        let (matches, current) = results(&outcome);
        let at = current.and_then(Pos::to_index).expect("a current match");
        matches[at]
    };
    let second = replace();
    assert_eq!((second.block_id, second.range.start.get()), (ids[0], 9));
    let third = replace();
    assert_eq!((third.block_id, third.range.start.get()), (ids[1], 0));
    // Past the last match, the walk wraps to the first.
    let first = replace();
    assert_eq!((first.block_id, first.range.start.get()), (ids[0], 0));
    assert_eq!(texts(&state, &ids), vec!["cat, cat cat, cat", "cat, cat"]);
}

/// `PROSE-FEAT-486`: a link and a thread on one character alone pass to the
/// text that replaces it, and not to the text beside it.
#[test]
fn a_replacement_of_one_character_keeps_its_link_and_its_thread() {
    for replacement in ["yes", "y"] {
        let (mut state, ids) = document(&["a x b"]);
        state.set_user_id(ambre_core::id::Id::from_bytes([1; 16]));
        let range = Span::<DocChar>::from_usize_range(2..3);
        state.handle_command(ProseCommand::ApplyMark {
            block_id: ids[0],
            range,
            key: "a".into(),
            value: crate::message::mark::validate_value(&"a".into(), Some("https://example.org"))
                .ok(),
        });
        state.handle_command(ProseCommand::AddComment {
            block_id: ids[0],
            range,
            text: "why?".to_owned(),
            now: ambre_core::Instant::<ambre_core::Authored>::new(10),
        });
        state.handle_command(ProseCommand::Find(FindCommand::FindStart {
            query: query("x"),
        }));
        state.handle_command(ProseCommand::Find(FindCommand::ReplaceOne {
            replacement: replacement.to_owned(),
        }));
        let body = state.body_of(&tree_id(ids[0])).expect("a body");
        let marked: Vec<(String, usize)> = body
            .to_delta()
            .into_iter()
            .filter_map(|run| match run {
                loro::TextDelta::Insert { insert, attributes } => {
                    Some((insert, attributes.unwrap_or_default().len()))
                }
                _ => None,
            })
            .collect();
        let runs = [("a ", 0), (replacement, 2), (" b", 0)];
        assert_eq!(marked, runs.map(|(text, keys)| (text.to_owned(), keys)));
        assert_eq!(state.comments().len(), 1);
    }
}

/// `PROSE-FEAT-486`: the new words take the bold, the link and the thread of
/// the words they replace.
#[test]
fn a_replacement_keeps_the_marks_of_the_words_it_replaces() {
    for all in [false, true] {
        let (mut state, ids) = document(&["a cat."]);
        // A thread needs an author.
        state.set_user_id(ambre_core::id::Id::from_bytes([1; 16]));
        let range = Span::<DocChar>::from_usize_range(2..5);
        for (key, value) in [("b", None), ("a", Some("https://example.org"))] {
            state.handle_command(ProseCommand::ApplyMark {
                block_id: ids[0],
                range,
                key: key.into(),
                value: value.map(|link| {
                    crate::message::mark::validate_value(&key.into(), Some(link)).expect("a link")
                }),
            });
        }
        state.handle_command(ProseCommand::AddComment {
            block_id: ids[0],
            range,
            text: "which one?".to_owned(),
            now: ambre_core::Instant::<ambre_core::Authored>::new(10),
        });
        state.handle_command(ProseCommand::Find(FindCommand::FindStart {
            query: query("cat"),
        }));
        let replacement = "tiger".to_owned();
        state.handle_command(if all {
            ProseCommand::Find(FindCommand::ReplaceAll { replacement })
        } else {
            ProseCommand::Find(FindCommand::ReplaceOne { replacement })
        });
        assert_eq!(texts(&state, &ids), vec!["a tiger."]);
        let body = state.body_of(&tree_id(ids[0])).expect("a body");
        let marked: Vec<(String, Vec<String>)> = body
            .to_delta()
            .into_iter()
            .filter_map(|run| match run {
                loro::TextDelta::Insert { insert, attributes } => {
                    let mut keys: Vec<String> = attributes
                        .unwrap_or_default()
                        .into_keys()
                        .map(|key| key.split(':').next().unwrap_or_default().to_owned())
                        .collect();
                    keys.sort_unstable();
                    Some((insert, keys))
                }
                _ => None,
            })
            .collect();
        let keys = ["a", "b", "cm"].map(str::to_owned).to_vec();
        assert_eq!(
            marked,
            vec![
                ("a ".to_owned(), Vec::new()),
                ("tiger".to_owned(), keys),
                (".".to_owned(), Vec::new())
            ],
            "replace all: {all}"
        );
    }
}

#[test]
fn replace_all_replaces_every_match_and_nothing_else() {
    let (mut state, ids) = document(&["a-cat-b-cat", "cat!", "none"]);
    state.handle_command(ProseCommand::Find(FindCommand::FindStart {
        query: query("cat"),
    }));
    let outcome = state.handle_command(ProseCommand::Find(FindCommand::ReplaceAll {
        replacement: "tiger".to_owned(),
    }));
    assert_eq!(
        texts(&state, &ids),
        vec!["a-tiger-b-tiger", "tiger!", "none"]
    );
    assert_eq!(results(&outcome), (Vec::new(), None));
    assert_eq!(state.find_query(), query("cat").as_ref());
}

#[test]
fn replacing_backwards_keeps_every_later_position_valid() {
    // A replacement longer than its match shifts what follows in its
    // block. Applied forwards, the second range would land in the middle
    // of the first replacement.
    let (mut state, ids) = document(&["ab ab ab"]);
    state.handle_command(ProseCommand::Find(FindCommand::FindStart {
        query: query("ab"),
    }));
    state.handle_command(ProseCommand::Find(FindCommand::ReplaceAll {
        replacement: "abab".to_owned(),
    }));
    assert_eq!(texts(&state, &ids), vec!["abab abab abab"]);
}

#[test]
fn a_replace_all_is_one_undo_item() {
    let (mut state, ids) = document(&["x x", "x"]);
    state.handle_command(ProseCommand::Find(FindCommand::FindStart {
        query: query("x"),
    }));
    state.handle_command(ProseCommand::Find(FindCommand::ReplaceAll {
        replacement: "yy".to_owned(),
    }));
    state.handle_command(ProseCommand::Undo);
    assert_eq!(texts(&state, &ids), vec!["x x", "x"]);
}

#[test]
fn a_regular_expression_is_refused_rather_than_read_literally() {
    let (mut state, _) = document(&["a.c"]);
    let mut q = query("a.c");
    if let Some(q) = q.as_mut() {
        q.options.pattern = crate::message::PatternKind::Regex;
    }
    let outcome = state.handle_command(ProseCommand::Find(FindCommand::FindStart { query: q }));
    assert!(matches!(outcome.display.as_slice(), [ProseEvent::Error(_)]));
    assert!(state.find.is_none());
}

#[test]
fn the_text_of_a_band_is_never_matched() {
    let (mut state, _) = document(&["body needle"]);
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: crate::message::BandState::On,
    });
    let header = state.bands().header.expect("the header");
    state.handle_command(ProseCommand::InsertText {
        block_id: header,
        pos: Pos::<DocChar>::ZERO,
        text: "needle".to_owned(),
    });
    let outcome = state.handle_command(ProseCommand::Find(FindCommand::FindStart {
        query: query("needle"),
    }));
    let (matches, _) = results(&outcome);
    assert_eq!(matches.len(), 1);
    assert_ne!(matches[0].block_id, header);
}

/// `PROSE-FEAT-448`: with a search open, a pause after an edit answers the
/// matches as they now stand. The walk stays on its match, and the view stays
/// in place. A pause that changed no match answers no list.
#[test]
fn a_pause_searches_again_and_keeps_the_walk_on_its_match() {
    let (mut state, ids) = document(&["a word", "word and word", "word"]);
    state.handle_command(ProseCommand::Find(FindCommand::FindStart {
        query: query("word"),
    }));
    for _ in 0..2 {
        state.handle_command(ProseCommand::Find(FindCommand::FindNext));
    }
    let lists = |out: &ProseOutcome| {
        out.display
            .iter()
            .filter(|event| matches!(event, ProseEvent::FindResults { .. }))
            .count()
    };
    let quiet = state.handle_command(ProseCommand::CountWords);
    assert_eq!(lists(&quiet), 0, "nothing moved");
    for (block, text) in [(ids[0], "word "), (ids[1], "my ")] {
        state.handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: text.to_owned(),
        });
    }
    let out = state.handle_command(ProseCommand::CountWords);
    let (matches, current) = results(&out);
    assert_eq!(matches.len(), 5);
    let current = current.and_then(Pos::to_index).expect("a current match");
    assert_eq!(matches[current].block_id, ids[1]);
    assert_eq!(matches[current].range.start, Pos::<DocChar>::new(12));
    assert!(out.display.iter().any(|event| matches!(
        event,
        ProseEvent::FindResults {
            reveal: FindReveal::Nothing,
            ..
        }
    )));
    for block in ids {
        state.handle_command(ProseCommand::DeleteBlock { block_id: block });
    }
    let out = state.handle_command(ProseCommand::CountWords);
    assert_eq!(results(&out), (Vec::new(), None));
}

/// A suggesting document of the given paragraphs, by one known user.
fn suggesting(paragraphs: &[&str]) -> (ProseState, Vec<BlockId>) {
    let (mut state, ids) = document(paragraphs);
    state.set_user_id(ambre_core::id::Id::from_bytes([1; 16]));
    state.handle_command(ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Suggesting,
    });
    (state, ids)
}

/// `PROSE-FEAT-492` and `PROSE-FEAT-491`: while suggesting, a replacement is
/// one suggestion that holds the old text and the new one. The match leaves
/// the search, and one verdict settles both halves.
#[test]
fn a_replacement_while_suggesting_is_one_suggestion() {
    for (accept, settled) in [(true, "a play, work"), (false, "a work, work")] {
        let (mut state, ids) = suggesting(&["a work, work"]);
        state.find_start(query("work"));
        let outcome = state.handle_command(ProseCommand::Find(FindCommand::ReplaceOne {
            replacement: "play".to_owned(),
        }));
        assert_eq!(texts(&state, &ids), ["a workplay, work"]);
        let (matches, current) = results(&outcome);
        assert_eq!((matches.len(), current), (1, Some(Pos::<Match>::ZERO)));
        let pending = state.suggestions();
        assert_eq!(pending.len(), 1);
        assert_eq!(
            pending[0].change(),
            crate::message::SuggestionChange::Replacement
        );
        let suggestion_id = pending[0].suggestion_id;
        let verdict = if accept {
            crate::message::SuggestionVerdict::Accept { suggestion_id }
        } else {
            crate::message::SuggestionVerdict::Reject { suggestion_id }
        };
        state.handle_command(ProseCommand::Suggestion(verdict));
        assert_eq!(texts(&state, &ids), [settled]);
        assert!(state.suggestions().is_empty());
    }
}

/// `PROSE-FEAT-492`, `PROSE-FEAT-491` and `FIND-013`: a replace-all while
/// suggesting makes one suggestion per match, in one undo item. A second one
/// proposes nothing more.
#[test]
fn a_replace_all_while_suggesting_proposes_each_match_once() {
    let (mut state, ids) = suggesting(&["work work", "a work"]);
    state.find_start(query("work"));
    let all = |state: &mut ProseState| {
        state.handle_command(ProseCommand::Find(FindCommand::ReplaceAll {
            replacement: "play".to_owned(),
        }))
    };
    let outcome = all(&mut state);
    assert!(outcome.display.contains(&ProseEvent::ReplaceDone {
        replaced: Len::<Match>::new(3),
        mode: crate::message::EditMode::Suggesting,
    }));
    assert!(results(&outcome).0.is_empty());
    assert_eq!(texts(&state, &ids), ["workplay workplay", "a workplay"]);
    assert_eq!(state.suggestions().len(), 3);
    assert!(all(&mut state).update.is_none());
    state.handle_command(ProseCommand::Undo);
    assert_eq!(texts(&state, &ids), ["work work", "a work"]);
    assert!(state.suggestions().is_empty());
}

/// `PROSE-FEAT-486`, while suggesting: the new text takes the marks of the
/// first character it replaces, and those of the last one stay behind.
#[test]
fn a_suggested_replacement_takes_the_marks_of_its_first_character() {
    let (mut state, ids) = suggesting(&["work"]);
    let id = tree_id(ids[0]);
    let body = document::get_block_text(&state.doc, &id);
    body.mark(0..1, "a", "https://a.example").expect("a link");
    body.mark(1..4, "b", true).expect("a bold end");
    state.find_start(query("work"));
    state.handle_command(ProseCommand::Find(FindCommand::ReplaceOne {
        replacement: "play".to_owned(),
    }));
    let body = document::get_block_text(&state.doc, &id);
    let keys: Vec<String> = body
        .slice_delta(4, 8, loro::cursor::PosType::Unicode)
        .expect("the new text")
        .into_iter()
        .filter_map(|run| match run {
            loro::TextDelta::Insert { attributes, .. } => attributes,
            _ => None,
        })
        .flatten()
        .filter(|(key, value)| !key.starts_with("si:") && *value != loro::LoroValue::Null)
        .map(|(key, _)| key)
        .collect();
    assert_eq!(keys, ["a"]);
}

/// `PROSE-FEAT-492`: a replacement of a text its own author had suggested
/// takes that text out at once, as a deletion does.
#[test]
fn a_replacement_of_ones_own_suggestion_leaves_the_new_text_alone() {
    let (mut state, ids) = suggesting(&["a "]);
    state.handle_command(ProseCommand::InsertText {
        block_id: ids[0],
        pos: Pos::<DocChar>::new(2),
        text: "work".to_owned(),
    });
    state.find_start(query("work"));
    state.handle_command(ProseCommand::Find(FindCommand::ReplaceOne {
        replacement: "play".to_owned(),
    }));
    assert_eq!(texts(&state, &ids), ["a play"]);
    let pending = state.suggestions();
    assert_eq!(pending.len(), 1);
    assert_eq!(
        pending[0].change(),
        crate::message::SuggestionChange::Insertion
    );
}
