use super::*;
use crate::logic::document::rebase;
use crate::message::{EditMode, ProseCommand, ProseEvent, SuggestionVerdict, TextStep};
use ambre_core::Id;

type Spot = (BlockId, Pos<DocChar>);

/// A document of one paragraph per text, by a user, so a suggestion has an
/// author.
fn document_of(texts: &[&str]) -> (ProseState, Vec<BlockId>) {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    state.set_user_id(Id::from_bytes([1; 16]));
    for (index, text) in texts.iter().enumerate() {
        if let Some(before) = index.checked_sub(1) {
            let block_id = state.root_blocks()[before];
            let pos = Pos::from_usize(texts[before].chars().count());
            state.handle_command(ProseCommand::SplitBlock { block_id, pos });
        }
        let block_id = state.root_blocks()[index];
        state.handle_command(ProseCommand::InsertText {
            block_id,
            pos: Pos::<DocChar>::ZERO,
            text: (*text).to_owned(),
        });
    }
    let blocks = state.root_blocks();
    (state, blocks)
}

fn suggest(state: &mut ProseState) {
    state.handle_command(ProseCommand::EnableTrackChanges {
        mode: EditMode::Suggesting,
    });
}

/// Send the command, and answer it with both ends of the selection as the
/// view has them after it.
fn set(state: &mut ProseState, ends: (Spot, Spot), step: CaseStep) -> (ProseOutcome, (Spot, Spot)) {
    let outcome = state.handle_command(ProseCommand::SetSelectionCase {
        anchor: ends.0,
        focus: ends.1,
        step,
    });
    let steps: Vec<TextStep> = outcome
        .display
        .iter()
        .filter_map(|event| match event {
            ProseEvent::TextChanged { edits, .. } => Some(edits.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    let ends = if ends.0 == ends.1 {
        let caret = rebase::through_all(ends.0, &steps);
        (caret, caret)
    } else {
        rebase::ends_through_all(ends.0, ends.1, &steps)
    };
    (outcome, ends)
}

fn texts(state: &ProseState) -> Vec<String> {
    let blocks = state.root_blocks();
    let text = |block| state.text_of(block).unwrap_or_default();
    blocks.iter().map(text).collect()
}

/// Each run of a paragraph with its mark keys.
fn runs(state: &ProseState, block: BlockId) -> Vec<(String, Vec<String>)> {
    let body = state.body_of(&tree_id(block)).expect("a paragraph");
    let run = |delta| match delta {
        loro::TextDelta::Insert { insert, attributes } => {
            let mut keys: Vec<String> = attributes
                .into_iter()
                .flat_map(|marks| marks.into_keys())
                .collect();
            keys.sort_unstable();
            Some((insert, keys))
        }
        _ => None,
    };
    body.to_delta().into_iter().filter_map(run).collect()
}

fn at(block: BlockId, pos: u32) -> Spot {
    (block, Pos::<DocChar>::new(pos))
}

const UPPER: CaseStep = CaseStep::To(LetterCase::Upper);

/// `PROSE-FEAT-528`, `PROSE-FEAT-531`: the letters selected change over
/// several paragraphs, in one undo, and the selection still covers them. A
/// second write of the same case writes nothing.
#[test]
fn the_letters_selected_change_and_stay_selected() {
    let (mut state, blocks) = document_of(&["the red card", "means straße", "stop"]);
    let ends = (at(blocks[0], 4), at(blocks[1], 11));
    let (outcome, after) = set(&mut state, ends, UPPER);
    assert!(outcome.update.is_some());
    assert_eq!(texts(&state), ["the RED CARD", "MEANS STRASSe", "stop"]);
    assert_eq!(after, (at(blocks[0], 4), at(blocks[1], 12)));
    assert!(set(&mut state, after, UPPER).0.update.is_none());
    let words = CaseStep::To(LetterCase::Words);
    let (_, after) = set(&mut state, after, words);
    assert_eq!(texts(&state), ["the Red Card", "Means Strasse", "stop"]);
    assert_eq!(after, (at(blocks[0], 4), at(blocks[1], 12)));
    state.handle_command(ProseCommand::Undo);
    state.handle_command(ProseCommand::Undo);
    assert_eq!(texts(&state), ["the red card", "means straße", "stop"]);
}

/// `PROSE-FEAT-531`: marks, a link and a comment keep the letters they were
/// on, down to one letter. A cross reference is not rewritten.
#[test]
fn every_mark_stays_on_its_letters() {
    let (mut state, blocks) = document_of(&["one two three four"]);
    let body = state.body_of(&tree_id(blocks[0])).expect("a paragraph");
    for (range, key) in [(1..5, "b"), (6..7, "a"), (4..10, "cm:x"), (14..16, "ref")] {
        body.mark(range, key, "https://a.example").expect("a mark");
    }
    state.doc.commit();
    let marks = |state: &ProseState| -> Vec<(usize, Vec<String>)> {
        let runs = runs(state, blocks[0]);
        runs.into_iter()
            .map(|(text, keys)| (text.len(), keys))
            .collect()
    };
    let before = marks(&state);
    set(&mut state, (at(blocks[0], 0), at(blocks[0], 18)), UPPER);
    assert_eq!(texts(&state), ["ONE TWO THREE foUR"]);
    assert_eq!(marks(&state), before);
}

/// `PROSE-FEAT-531`: a mark on one letter alone stays on it, whatever the
/// mark: the letter written again takes each of them.
#[test]
fn a_mark_on_one_letter_stays_on_it() {
    use MarkRoot as M;
    for root in [
        M::Bold,
        M::Regular,
        M::Italic,
        M::Underline,
        M::Strike,
        M::Caps,
        M::Superscript,
        M::Subscript,
        M::Code,
        M::Link,
        M::Ink,
        M::Highlight,
        M::FontSize,
        M::FontFamily,
        M::CharStyle,
    ] {
        let (mut state, blocks) = document_of(&["abc"]);
        let body = state.body_of(&tree_id(blocks[0])).expect("a paragraph");
        body.mark(1..2, root.key().as_str(), "v").expect("a mark");
        state.doc.commit();
        set(&mut state, (at(blocks[0], 0), at(blocks[0], 3)), UPPER);
        let runs = runs(&state, blocks[0]);
        let shown: Vec<_> = runs.iter().map(|(t, k)| (t.as_str(), k.len())).collect();
        assert_eq!(shown, [("A", 0), ("B", 1), ("C", 0)], "{root:?}");
    }
}

/// `PROSE-FEAT-532`: with nothing selected the word around the caret
/// changes, and the caret stays between the same two letters.
#[test]
fn a_caret_changes_its_word() {
    for (caret, wanted) in [
        (0, "THE red card"),
        (5, "the RED card"),
        (7, "the RED card"),
        (8, "the red CARD"),
        (12, "the red CARD"),
    ] {
        let (mut state, blocks) = document_of(&["the red card"]);
        let spot = at(blocks[0], caret);
        let (_, after) = set(&mut state, (spot, spot), UPPER);
        assert_eq!(texts(&state), [wanted]);
        assert_eq!(after, (spot, spot));
    }
    let (mut state, blocks) = document_of(&["  3.5"]);
    let spot = at(blocks[0], 1);
    assert!(
        set(&mut state, (spot, spot), CaseStep::Next)
            .0
            .update
            .is_none()
    );
}

/// `PROSE-FEAT-529`: the language of the document decides, and the reader's
/// when the document names none.
#[test]
fn the_language_of_the_text_decides() {
    let tag = |tag: &str| ambre_core::Validated::parse(tag.to_owned()).expect("a language");
    let (mut state, blocks) = document_of(&["izmir"]);
    let all = (at(blocks[0], 0), at(blocks[0], 5));
    state.set_spelling_reader(Some(tag("tr")));
    set(&mut state, all, UPPER);
    assert_eq!(texts(&state), ["İZMİR"]);
    state.handle_command(ProseCommand::Undo);
    state.handle_command(ProseCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::parse("fr").expect("a locale"),
    });
    set(&mut state, all, UPPER);
    assert_eq!(texts(&state), ["IZMIR"]);
}

/// `PROSE-FEAT-533`: while suggesting, the words that change are proposed as
/// one replacement. A second press proposes the next case in its place, and
/// a rejection gives the text back.
#[test]
fn a_case_is_proposed_while_suggesting() {
    let (mut state, blocks) = document_of(&["see the red card"]);
    suggest(&mut state);
    let ends = (at(blocks[0], 4), at(blocks[0], 16));
    let (_, ends) = set(&mut state, ends, UPPER);
    assert_eq!(texts(&state), ["see the red cardTHE RED CARD"]);
    assert_eq!(state.suggestions().len(), 1);
    assert_eq!(ends, (at(blocks[0], 4), at(blocks[0], 28)));
    set(&mut state, ends, CaseStep::Next);
    let (_, ends) = set(&mut state, ends, CaseStep::Next);
    assert_eq!(texts(&state), ["see the red cardThe Red Card"]);
    assert_eq!(ends, (at(blocks[0], 4), at(blocks[0], 28)));
    state.handle_command(ProseCommand::Suggestion(SuggestionVerdict::AcceptAll));
    assert_eq!(texts(&state), ["see The Red Card"]);
    state.handle_command(ProseCommand::Undo);
    state.handle_command(ProseCommand::Suggestion(SuggestionVerdict::RejectAll));
    assert_eq!(texts(&state), ["see the red card"]);
}

/// `PROSE-FEAT-531`: with the mode off, text someone proposed stays proposed,
/// and text proposed for deletion keeps its letters.
#[test]
fn a_suggestion_stays_one_when_its_letters_change() {
    let (mut state, blocks) = document_of(&["old text"]);
    suggest(&mut state);
    state.handle_command(ProseCommand::DeleteText {
        block_id: blocks[0],
        range: Span::<DocChar>::new(Pos::<DocChar>::ZERO, Pos::<DocChar>::new(3)),
    });
    state.handle_command(ProseCommand::InsertText {
        block_id: blocks[0],
        pos: Pos::<DocChar>::new(8),
        text: " new".to_owned(),
    });
    state.handle_command(ProseCommand::EnableTrackChanges {
        mode: EditMode::Editing,
    });
    let before = runs(&state, blocks[0]);
    set(&mut state, (at(blocks[0], 0), at(blocks[0], 12)), UPPER);
    let after = runs(&state, blocks[0]);
    assert_eq!(texts(&state), ["old TEXT NEW"]);
    let keys = |runs: Vec<(String, Vec<String>)>| -> Vec<Vec<String>> {
        runs.into_iter().map(|(_, keys)| keys).collect()
    };
    assert_eq!(keys(after), keys(before));
}
