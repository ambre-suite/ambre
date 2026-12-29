//! The command that changes the case of the letters
//! (`features/ambre-spec-prose-letter-case.md section 3`).

use std::ops::Range;

use ambre_core::Id;
use ambre_core::id::Suggestion;
use ambre_core::index::{Delta, Len, Pos, Span};
use loro::{LoroText, TreeID};
use unicode_segmentation::UnicodeSegmentation;

use crate::logic::document;
use crate::logic::document::letter_case::{self, CaseRules};
use crate::logic::document::mark::MarkRoot;
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::message::{BlockId, CaseStep, DocChar, LetterCase, MarkKey, SuggestionKind};

use super::ProseState;

/// One character of a paragraph that a reader takes for its text: a character
/// proposed for deletion is none.
#[derive(Clone, Copy)]
struct Letter {
    /// Where the character is in the paragraph.
    at: Pos<DocChar>,
    /// The run of marks it is in. A write never crosses from one to another.
    run: usize,
    /// A footnote call, a cross reference and a field are written by the
    /// document, and no case changes them.
    written: Written,
    c: char,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Written {
    ByTheUser,
    ByTheDocument,
}

/// What a write over a run of marks owes to the run.
#[derive(Clone, Debug)]
enum RunKind {
    /// No suggestion, link or thread: the letters written take every mark.
    Plain,
    /// The suggestions of the run. A link or a thread may be on it too.
    Marked(Vec<(SuggestionKind, Id<Suggestion>)>),
}

/// A paragraph the command reads whole, since a word may start before the
/// selection.
struct Paragraph {
    block: TreeID,
    letters: Vec<Letter>,
    text: String,
    /// Each run, read once: a read per write makes the cost of a long
    /// paragraph the square of its length.
    runs: Vec<RunKind>,
    /// The letters the command may write, by index.
    chosen: Range<usize>,
}

/// One write: the letters it covers, by index, and what replaces them.
struct Rewrite {
    letters: Range<usize>,
    text: String,
}

impl Paragraph {
    /// The text of the chosen letters in `case`.
    fn chosen_in(&self, case: LetterCase, rules: CaseRules) -> String {
        let cased = letter_case::letters(&self.text, case, rules);
        let chosen = self.letters.iter().zip(cased).enumerate();
        chosen
            .filter(|(at, _)| self.chosen.contains(at))
            .map(|(_, (letter, cased))| match letter.written {
                Written::ByTheUser => cased,
                Written::ByTheDocument => letter.c.to_string(),
            })
            .collect()
    }

    /// The chosen letters as they are.
    fn chosen_text(&self) -> String {
        let letters = self.letters.get(self.chosen.clone()).unwrap_or_default();
        letters.iter().map(|letter| letter.c).collect()
    }

    /// The writes that give the chosen letters `case`, first to last. Each
    /// starts and ends on a letter that changes, in one run of marks. Letters
    /// that keep their case part two writes, and other characters do not.
    fn rewrites(
        &self,
        case: LetterCase,
        rules: CaseRules,
        cut: Option<Pos<DocChar>>,
    ) -> Vec<Rewrite> {
        let cased = letter_case::letters(&self.text, case, rules);
        let mut out: Vec<Rewrite> = Vec::new();
        // The characters since the last write that change nothing.
        let mut between = String::new();
        let mut open: Option<(usize, Pos<DocChar>)> = None;
        for (index, (letter, new)) in self.letters.iter().zip(cased).enumerate() {
            if !self.chosen.contains(&index) || letter.written == Written::ByTheDocument {
                open = None;
                continue;
            }
            let follows = |(run, at): (usize, Pos<DocChar>)| {
                run == letter.run && at.next() == letter.at && cut != Some(letter.at)
            };
            if !open.is_some_and(follows) {
                open = None;
                between.clear();
            }
            if new.chars().eq(std::iter::once(letter.c)) {
                if letter.c.is_alphabetic() {
                    open = None;
                } else if let Some(open) = &mut open {
                    between.push(letter.c);
                    open.1 = letter.at;
                }
                continue;
            }
            match (&open, out.last_mut()) {
                (Some(_), Some(last)) => {
                    last.text.push_str(&std::mem::take(&mut between));
                    last.text.push_str(&new);
                    last.letters.end = index + 1;
                }
                _ => out.push(Rewrite {
                    letters: index..index + 1,
                    text: new,
                }),
            }
            open = Some((letter.run, letter.at));
        }
        out
    }

    /// The words the command proposes to replace, one write per run of marks.
    /// A write goes from the first word that changes to the last one, so the
    /// reader of the suggestion sees whole words.
    fn proposals(&self, case: LetterCase, rules: CaseRules) -> Vec<Rewrite> {
        let cased = letter_case::letters(&self.text, case, rules);
        let mut out: Vec<(usize, Rewrite)> = Vec::new();
        for word in self.words() {
            let (from, to) = (word.start, word.end);
            let within = from.max(self.chosen.start)..to.min(self.chosen.end);
            let mut index = within.start;
            while let Some(first) = self.letters.get(index).filter(|_| index < within.end) {
                let same = |letter: &&Letter| letter.run == first.run;
                let rest = self.letters.get(index..within.end).unwrap_or_default();
                let end = index + rest.iter().take_while(same).count();
                let changes = (index..end).any(|at| self.changes(at, &cased));
                if changes && first.written == Written::ByTheUser {
                    match out.last_mut() {
                        Some((run, last)) if *run == first.run => last.letters.end = end,
                        _ => out.push((
                            first.run,
                            Rewrite {
                                letters: index..end,
                                text: String::new(),
                            },
                        )),
                    }
                }
                index = end;
            }
        }
        out.into_iter()
            .map(|(_, rewrite)| Rewrite {
                text: cased
                    .get(rewrite.letters.clone())
                    .unwrap_or_default()
                    .concat(),
                ..rewrite
            })
            .collect()
    }

    fn changes(&self, at: usize, cased: &[String]) -> bool {
        match (self.letters.get(at), cased.get(at)) {
            (Some(letter), Some(new)) => !new.chars().eq(std::iter::once(letter.c)),
            _ => false,
        }
    }

    /// Each word of the text and each gap between two, by index.
    fn words(&self) -> impl Iterator<Item = Range<usize>> {
        self.text.split_word_bounds().scan(0, |at, word| {
            let from = *at;
            *at += word.chars().count();
            Some(from..*at)
        })
    }

    /// The word a caret at `caret` is in or beside. Between two words, it is
    /// the one after the caret.
    fn word_at(&self, caret: Pos<DocChar>) -> Range<usize> {
        // A text proposed for deletion has no letter here, so a caret in it
        // stands at the first letter after it.
        let caret = self.letters.partition_point(|letter| letter.at < caret);
        let holds = |word: &Range<usize>| {
            let letters = self.letters.get(word.clone()).unwrap_or_default();
            letters.iter().any(|letter| letter.c.is_alphabetic())
        };
        let mut before = 0..0;
        for word in self.words().filter(holds) {
            if word.contains(&caret) {
                return word;
            }
            if word.end == caret {
                before = word;
            }
        }
        before
    }
}

impl ProseState {
    /// Write the letters of a selection in another case, in one commit
    /// (`PROSE-FEAT-527`), or the word around the caret when nothing is
    /// selected (`PROSE-FEAT-531`).
    ///
    /// While suggesting, each run of words that changes is one suggestion
    /// (`PROSE-FEAT-532`).
    pub(super) fn set_selection_case(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        step: CaseStep,
    ) -> ProseOutcome {
        let caret = (anchor == focus).then_some(focus.1);
        let spans = self.selected_spans(anchor, focus);
        if spans.is_empty() {
            return Self::err_bad_range();
        }
        let mut paragraphs = Vec::with_capacity(spans.len());
        for (block, span) in spans {
            let Some(paragraph) = self.read_paragraph(tree_id(block), span, caret) else {
                return Self::err_no_block(&tree_id(block));
            };
            paragraphs.push(paragraph);
        }
        let rules = self.case_rules();
        let case = match step {
            CaseStep::To(case) => Some(case),
            CaseStep::Next => {
                let text: String = paragraphs.iter().map(Paragraph::chosen_text).collect();
                letter_case::next_case(&text, |case| {
                    let cased = paragraphs.iter().map(|p| p.chosen_in(case, rules));
                    cased.collect()
                })
            }
        };
        let Some(case) = case else {
            return ProseOutcome::nothing();
        };
        let mut told = Vec::new();
        for paragraph in &paragraphs {
            if let Err(refused) = self.write_case(paragraph, case, rules, caret, &mut told) {
                return refused;
            }
        }
        if self.doc.get_pending_txn_len() == 0 {
            return ProseOutcome::nothing();
        }
        self.doc.commit();
        self.touched.tell(told);
        self.commit_with(Vec::new())
    }

    /// The rules of the document's language, else of the reader's
    /// (`PROSE-FEAT-528`).
    fn case_rules(&self) -> CaseRules {
        self.text_language()
            .map_or_else(CaseRules::default, |tag| CaseRules::of_language(&tag))
    }

    fn read_paragraph(
        &self,
        block: TreeID,
        span: Span<DocChar>,
        caret: Option<Pos<DocChar>>,
    ) -> Option<Paragraph> {
        let mut letters = Vec::new();
        let mut runs = Vec::new();
        let mut at = 0;
        for (run, delta) in self.body_of(&block)?.to_delta().into_iter().enumerate() {
            let loro::TextDelta::Insert { insert, attributes } = delta else {
                continue;
            };
            let holds = |wanted: &[MarkRoot]| {
                let mut keys = attributes.iter().flat_map(|marks| marks.keys());
                keys.any(|key| {
                    MarkRoot::of(&MarkKey::new(key.clone()))
                        .is_some_and(|root| wanted.contains(&root))
                })
            };
            let keys = attributes.iter().flat_map(|marks| marks.keys());
            let proposed: Vec<_> = keys
                .filter_map(|key| document::suggest::of_key(key))
                .collect();
            let tied = holds(&[MarkRoot::Link, MarkRoot::Comment]);
            // One entry per run, a run left out below included.
            runs.push(if proposed.is_empty() && !tied {
                RunKind::Plain
            } else {
                RunKind::Marked(proposed)
            });
            let start = at;
            at += insert.chars().count();
            if holds(&[MarkRoot::Deletion]) {
                continue;
            }
            let written = if holds(&[MarkRoot::Footnote, MarkRoot::CrossRef, MarkRoot::Field]) {
                Written::ByTheDocument
            } else {
                Written::ByTheUser
            };
            letters.extend((start..).zip(insert.chars()).map(|(at, c)| Letter {
                at: Pos::from_usize(at),
                run,
                written,
                c,
            }));
        }
        let index = |at: Pos<DocChar>| letters.partition_point(|l| l.at < at);
        let chosen = index(span.start)..index(span.end);
        let mut paragraph = Paragraph {
            block,
            text: letters.iter().map(|letter| letter.c).collect(),
            letters,
            runs,
            chosen,
        };
        if let Some(caret) = caret {
            paragraph.chosen = paragraph.word_at(caret);
        }
        Some(paragraph)
    }

    /// Write one paragraph, uncommitted, the last letters first so the places
    /// before them hold. `told` takes what the view hears of it.
    ///
    /// Letters written over as many letters move no place. A change of length
    /// is told inside the letters written, so both ends of the selection
    /// stay on their side of them (`PROSE-FEAT-530`).
    fn write_case(
        &mut self,
        paragraph: &Paragraph,
        case: LetterCase,
        rules: CaseRules,
        caret: Option<Pos<DocChar>>,
        told: &mut Vec<(TreeID, Pos<DocChar>, Delta<DocChar>)>,
    ) -> Result<(), ProseOutcome> {
        let block = paragraph.block;
        let suggesting = self.is_suggesting();
        let rewrites = if suggesting {
            paragraph.proposals(case, rules)
        } else {
            paragraph.rewrites(case, rules, caret)
        };
        let Some(body) = self.body_of(&block) else {
            return Err(Self::err_no_block(&block));
        };
        let first = paragraph.letters.get(paragraph.chosen.start);
        for rewrite in rewrites.iter().rev() {
            let covered = paragraph.letters.get(rewrite.letters.clone());
            let Some([from, .., to] | [from @ to]) = covered else {
                continue;
            };
            let range = Span::<DocChar>::new(from.at, to.at.next());
            let before = body.len_unicode();
            if suggesting {
                self.propose_replace(&block, range, &rewrite.text)?;
            } else {
                match paragraph.runs.get(from.run) {
                    Some(RunKind::Marked(proposed)) => {
                        self.rewrite_marked(&block, range, &rewrite.text, proposed)?;
                    }
                    Some(RunKind::Plain) | None => rewrite_plain(&body, range, &rewrite.text)?,
                }
            }
            let after = body.len_unicode();
            let by = Delta::<DocChar>::from_len(Len::of(after.abs_diff(before)));
            let alone = to.at == from.at && first.is_some_and(|first| first.at < from.at);
            let inside = if alone { from.at } else { from.at.next() };
            match after.cmp(&before) {
                std::cmp::Ordering::Equal => {}
                std::cmp::Ordering::Greater => told.push((block, inside, by)),
                std::cmp::Ordering::Less => {
                    let end = to.at.next().to_usize();
                    let at = Pos::from_usize(end.saturating_sub(before - after));
                    told.push((block, at, by.reversed()));
                }
            }
        }
        Ok(())
    }

    /// Write `text` over `range`, with every mark of the letters it replaces:
    /// text that is a suggestion stays one (`PROSE-FEAT-530`).
    fn rewrite_marked(
        &mut self,
        block: &TreeID,
        range: Span<DocChar>,
        text: &str,
        proposed: &[(SuggestionKind, Id<Suggestion>)],
    ) -> Result<(), ProseOutcome> {
        self.replace_range(block, range, text)?;
        let Some(body) = self.body_of(block) else {
            return Err(Self::err_no_block(block));
        };
        let length = ambre_core::char_len(text).as_axis::<DocChar>();
        let written = Span::<DocChar>::from_len(range.start, length);
        for (kind, id) in proposed {
            let key = document::suggest::mark_key(*kind, id);
            body.mark(written.to_usize_range(), key.as_str(), id.to_hyphenated())
                .map_err(Self::err_write)?;
        }
        Ok(())
    }
}

/// Write `text` over `range`, a part of one run that holds no suggestion, no
/// link and no thread. It goes in after the first letter, so it takes the
/// marks of that letter.
fn rewrite_plain(body: &LoroText, range: Span<DocChar>, text: &str) -> Result<(), ProseOutcome> {
    let (start, end) = (range.start.to_usize(), range.end.to_usize());
    let at = start + 1;
    let write = || {
        body.insert(at, text)?;
        // The end first, so the start of the range does not move.
        if end > at {
            body.delete(at + text.chars().count(), end - at)?;
        }
        body.delete(start, 1)
    };
    write().map_err(ProseState::err_write)
}

/// The unit tests of the `letter_cases` module.
#[cfg(test)]
#[path = "letter_cases_tests.rs"]
mod tests;
