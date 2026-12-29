//! The spell check of a document: its words, its checks in flight and its marks.

use super::super::ProseState;
use crate::logic::document;
use crate::logic::outcome::{ProseOutcome, block_id, tree_id};
use crate::message::DocChar;
use crate::message::{BlockId, BlockType, ProseEvent};
use ambre_bus::rest::Request;
use ambre_client_core::PersonalDictionary;
use ambre_convert::spelling::{
    CheckedWord, Dictionary, MAX_WORD_CHARS, SpellCheck, SpellSuggest, SpellWord, WordChars,
};
use ambre_convert::{Conversion, Converted, JobFailure};
use ambre_core::index::{Pos, Span};
use ambre_core::{Count, LangTag, NarrowCount, Seq, Validated};
use loro::TreeID;
use std::collections::{HashMap, HashSet};
use unicode_segmentation::UnicodeSegmentation;

/// The most words one check hands the converter thread. The blocks past it
/// wait for the next check, so one answer never holds the thread long.
const WORDS_PER_CHECK: Count<WordsInCheck> = Count::new(4096);

/// The distinct words one check carries.
enum WordsInCheck {}

impl NarrowCount for WordsInCheck {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("WordsInCheckCount");
}

/// Which blocks the next check reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scan {
    /// The blocks edited since their last check.
    Stale,
    /// Every block: at the start, and once the dictionary changed.
    Whole,
}

/// One misspelled word of a block, as the check found it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Misspelling {
    range: Span<DocChar>,
    word: Validated<SpellWord>,
}

/// The words of one block a check carries.
struct CheckedBlock {
    block: TreeID,
    words: Vec<(Span<DocChar>, Validated<SpellWord>, Pos<CheckedWord>)>,
}

/// The check in flight: its ticket and the blocks it carries.
struct InFlight {
    ticket: Seq<Request>,
    blocks: Vec<CheckedBlock>,
}

/// What a change of the personal dictionary owes the next pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refilter {
    /// Nothing changed.
    No,
    /// Words were added: the errors they name go.
    Added,
    /// A word went: the whole document is checked again (`PROSE-FEAT-393`).
    Removed,
}

/// Whether the spelling module of the document's language answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Module {
    /// It answers, or nothing asked it yet.
    Answers,
    /// It failed to load. No check is sent again for this language in this
    /// session, so a missing module costs one fetch, not one per pass.
    Failed,
}

/// The reader's spelling session for one document.
pub(in crate::logic) struct Spelling {
    /// The reader's own language, which the check falls back on when the
    /// document names none.
    reader: Option<Validated<LangTag>>,
    /// The dictionary the document is checked against, or `None` when its
    /// language has none.
    dictionary: Option<Dictionary>,
    module: Module,
    /// The blocks to check again. A block a check carries leaves it, so a
    /// block back in it was edited since that check left.
    stale: HashSet<TreeID>,
    rescan: Scan,
    checking: Option<InFlight>,
    /// The suggestions asked for, by ticket.
    suggesting: HashMap<Seq<Request>, (BlockId, Span<DocChar>)>,
    /// The misspelled words of each block, as the last check found them.
    errors: HashMap<TreeID, Vec<Misspelling>>,
    /// The words this reader ignored for the session (`PROSE-FEAT-334`).
    ignored: HashSet<Validated<SpellWord>>,
    /// The reader's personal dictionary, from their settings
    /// (`PROSE-FEAT-107`).
    personal: PersonalDictionary,
    /// Whether the personal dictionary changed since the last pass: the
    /// errors are filtered again, and checked again after a removal.
    personal_changed: Refilter,
    /// The jobs the Logic dispatcher hands the converter thread.
    outbox: Vec<(Seq<Request>, Conversion)>,
}

impl Default for Spelling {
    fn default() -> Self {
        Self {
            reader: None,
            dictionary: None,
            module: Module::Answers,
            stale: HashSet::new(),
            rescan: Scan::Whole,
            checking: None,
            suggesting: HashMap::new(),
            errors: HashMap::new(),
            ignored: HashSet::new(),
            personal: PersonalDictionary::default(),
            personal_changed: Refilter::No,
            outbox: Vec::new(),
        }
    }
}

/// The words of `text`, each with its range in code points. A word holds a
/// letter and no digit, as the word count reads a word (UAX #29). A run past
/// [`MAX_WORD_CHARS`] is no word of any dictionary, and stays out.
fn words(text: &str) -> Vec<(Span<DocChar>, Validated<SpellWord>)> {
    let mut at = 0_usize;
    let mut found = Vec::new();
    for piece in text.split_word_bounds() {
        let len = piece.chars().count();
        let start = at;
        at += len;
        if Count::<WordChars>::of(len) > MAX_WORD_CHARS
            || !piece.chars().any(char::is_alphabetic)
            || piece.chars().any(|c| c.is_numeric() || c == '_')
        {
            continue;
        }
        if let Ok(word) = Validated::<SpellWord>::parse(piece) {
            found.push((Span::<DocChar>::from_usize_range(start..at), word));
        }
    }
    found
}

impl ProseState {
    /// Note the blocks a layout re-measured: their text may have changed.
    pub(in crate::logic) fn spelling_touched(&mut self, blocks: &[TreeID]) {
        self.spelling.stale.extend(blocks.iter().copied());
    }

    /// The language of the text: the document's, else the reader's.
    pub(in crate::logic) fn text_language(&self) -> Option<Validated<LangTag>> {
        document::read_locale(&self.doc, &self.roots).or_else(|| self.spelling.reader.clone())
    }

    /// Take the reader's own language, the fallback of a document that names
    /// none.
    pub fn set_spelling_reader(&mut self, reader: Option<Validated<LangTag>>) {
        self.spelling.reader = reader;
    }

    /// Take the reader's personal dictionary (`PROSE-FEAT-107`). The next
    /// pass drops the errors its words name, and checks the document again
    /// when a word left it (`PROSE-FEAT-393`).
    pub fn set_personal_dictionary(&mut self, dictionary: &PersonalDictionary) {
        if self.spelling.personal == *dictionary {
            return;
        }
        let removed = self
            .spelling
            .personal
            .iter()
            .any(|word| !dictionary.contains(word));
        self.spelling.personal = dictionary.clone();
        self.spelling.personal_changed = match (removed, self.spelling.personal_changed) {
            (true, _) | (false, Refilter::Removed) => Refilter::Removed,
            (false, _) => Refilter::Added,
        };
    }

    /// The misspelled word at `range` of `block`, when the last check found
    /// it there and the text still holds it. Add to dictionary writes that
    /// word into the reader's settings (`PROSE-FEAT-043`).
    #[must_use]
    pub fn misspelled_word(
        &self,
        block: BlockId,
        range: Span<DocChar>,
    ) -> Option<Validated<SpellWord>> {
        self.error_at(block, range).map(|error| error.word)
    }

    /// The dictionary the document's language names, else the reader's
    /// (`PROSE-FEAT-111`).
    fn spelling_dictionary(&self) -> Option<Dictionary> {
        self.text_language()
            .and_then(|tag| Dictionary::of_language(&tag))
    }

    /// The checks and the suggestions this document owes the converter
    /// thread, and what the view is told now. The Logic dispatcher calls it
    /// once a pass, sends each job and never waits for it (`PROSE-FEAT-041`).
    pub fn spell_pass(&mut self) -> (Vec<(Seq<Request>, Conversion)>, ProseOutcome) {
        let mut display = Vec::new();
        match std::mem::replace(&mut self.spelling.personal_changed, Refilter::No) {
            Refilter::No => {}
            Refilter::Added => display.extend(self.refilter_errors()),
            Refilter::Removed => {
                self.spelling.checking = None;
                self.spelling.rescan = Scan::Whole;
            }
        }
        let dictionary = self.spelling_dictionary();
        if dictionary != self.spelling.dictionary {
            self.spelling.dictionary = dictionary;
            self.spelling.module = Module::Answers;
            self.spelling.checking = None;
            self.spelling.rescan = Scan::Whole;
            display.extend(self.clear_errors());
        }
        if self.spelling.checking.is_none()
            && self.spelling.module == Module::Answers
            && let Some(dictionary) = self.spelling.dictionary
        {
            display.extend(self.start_check(dictionary));
        }
        (
            std::mem::take(&mut self.spelling.outbox),
            ProseOutcome::display_only(display),
        )
    }

    /// Drop every error: the view underlines nothing.
    fn clear_errors(&mut self) -> Vec<ProseEvent> {
        self.spelling
            .errors
            .drain()
            .filter(|(_, errors)| !errors.is_empty())
            .map(|(block, _)| ProseEvent::Misspelled {
                block_id: block_id(block),
                ranges: Vec::new(),
            })
            .collect()
    }

    /// Cut the stale blocks into words and owe the converter thread one
    /// check of them. A block with no word, or gone, is answered at once.
    fn start_check(&mut self, dictionary: Dictionary) -> Vec<ProseEvent> {
        if std::mem::replace(&mut self.spelling.rescan, Scan::Stale) == Scan::Whole {
            self.spelling.stale = self.document_order().into_iter().collect();
        }
        let mut stale: Vec<TreeID> = self.spelling.stale.iter().copied().collect();
        stale.sort_unstable();
        let mut display = Vec::new();
        let mut asked: Vec<Validated<SpellWord>> = Vec::new();
        let mut index: HashMap<Validated<SpellWord>, Pos<CheckedWord>> = HashMap::new();
        let mut blocks = Vec::new();
        for block in stale {
            if Count::<WordsInCheck>::of(asked.len()) >= WORDS_PER_CHECK {
                break;
            }
            self.spelling.stale.remove(&block);
            // The words of a code block are no words of a language
            // (`PROSE-FEAT-515`), and nobody sees a band no part draws
            // (`PROSE-191`).
            let tree = document::blocks(&self.doc);
            let unseen = document::is_band(&tree, &block)
                && !self.sections().iter().any(|part| part.bands.holds(&block));
            let text = self
                .body_of(&block)
                .filter(|_| {
                    !unseen && document::block_type_of(&tree, &block) != Some(BlockType::CodeBlock)
                })
                .map(|body| body.to_string());
            let Some(text) = text else {
                display.extend(self.set_errors(block, Vec::new()));
                continue;
            };
            let found: Vec<_> = words(&text)
                .into_iter()
                .map(|(range, word)| {
                    let at = *index.entry(word.clone()).or_insert_with(|| {
                        asked.push(word.clone());
                        Pos::<CheckedWord>::from_usize(asked.len() - 1)
                    });
                    (range, word, at)
                })
                .collect();
            if found.is_empty() {
                display.extend(self.set_errors(block, Vec::new()));
                continue;
            }
            blocks.push(CheckedBlock {
                block,
                words: found,
            });
        }
        if !blocks.is_empty() {
            let ticket = ambre_bus::next_request();
            self.spelling.outbox.push((
                ticket,
                Conversion::CheckSpelling(SpellCheck {
                    dictionary,
                    words: asked,
                }),
            ));
            self.spelling.checking = Some(InFlight { ticket, blocks });
        }
        display
    }

    /// Hold `errors` for `block`, the ignored words left out, and tell the
    /// view when that changed what it underlines.
    fn set_errors(&mut self, block: TreeID, errors: Vec<Misspelling>) -> Option<ProseEvent> {
        let errors: Vec<Misspelling> = errors
            .into_iter()
            .filter(|error| {
                !self.spelling.ignored.contains(&error.word)
                    && !self.spelling.personal.accepts(&error.word)
            })
            .collect();
        let before = self
            .spelling
            .errors
            .get(&block)
            .map_or(&[][..], Vec::as_slice);
        if before == errors.as_slice() {
            return None;
        }
        let ranges = errors.iter().map(|error| error.range).collect();
        if errors.is_empty() {
            self.spelling.errors.remove(&block);
        } else {
            self.spelling.errors.insert(block, errors);
        }
        Some(ProseEvent::Misspelled {
            block_id: block_id(block),
            ranges,
        })
    }

    /// The answer of a check or of a suggestion this document asked for, or
    /// `None` when the ticket is not one of its own.
    pub fn handle_spelled(
        &mut self,
        ticket: Seq<Request>,
        answer: &Result<Converted, JobFailure>,
    ) -> Option<ProseOutcome> {
        if let Some((block, range)) = self.spelling.suggesting.remove(&ticket) {
            let suggestions = match answer {
                Ok(Converted::Suggestions(found)) => found.clone(),
                _ => Vec::new(),
            };
            return Some(ProseOutcome::display_only(vec![
                ProseEvent::SpellingSuggestions {
                    block_id: block,
                    range,
                    suggestions,
                },
            ]));
        }
        if self.spelling.checking.as_ref()?.ticket != ticket {
            return None;
        }
        let checked = self.spelling.checking.take()?;
        let Ok(Converted::Misspelled(unknown)) = answer else {
            tracing::warn!("Logic: the spelling module did not answer a check");
            self.spelling.module = Module::Failed;
            return Some(ProseOutcome::nothing());
        };
        let unknown: HashSet<Pos<CheckedWord>> = unknown.iter().copied().collect();
        let mut display = Vec::new();
        for block in checked.blocks {
            // A block edited since the check left waits for the next check:
            // its ranges no longer name its words.
            if self.spelling.stale.contains(&block.block) {
                continue;
            }
            let errors = block
                .words
                .into_iter()
                .filter(|(_, _, at)| unknown.contains(at))
                .map(|(range, word, _)| Misspelling { range, word })
                .collect();
            display.extend(self.set_errors(block.block, errors));
        }
        Some(ProseOutcome::display_only(display))
    }

    /// The error of `block` whose range is `range`, as the last check found
    /// it, when the text still holds that word there.
    fn error_at(&self, block: BlockId, range: Span<DocChar>) -> Option<Misspelling> {
        let id = tree_id(block);
        let error = self
            .spelling
            .errors
            .get(&id)?
            .iter()
            .find(|error| error.range == range)?
            .clone();
        let text = self.body_of(&id)?.to_string();
        let held: String = text
            .chars()
            .skip(range.start.to_usize())
            .take(range.len().to_usize())
            .collect();
        (held == error.word.as_str()).then_some(error)
    }

    /// Ask the converter thread for the corrections of the misspelled word at
    /// `range` of `block` (`PROSE-FEAT-105`). A range that names no error now
    /// answers no suggestion. The answer names `asked`, the range as the view
    /// sent it. It writes nothing.
    pub(in crate::logic) fn suggest_spelling(
        &mut self,
        (block, range): (BlockId, Span<DocChar>),
        asked: (BlockId, Span<DocChar>),
    ) -> ProseOutcome {
        let (Some(error), Some(dictionary)) =
            (self.error_at(block, range), self.spelling.dictionary)
        else {
            return ProseOutcome::display_only(vec![ProseEvent::SpellingSuggestions {
                block_id: asked.0,
                range: asked.1,
                suggestions: Vec::new(),
            }]);
        };
        let ticket = ambre_bus::next_request();
        self.spelling.suggesting.insert(ticket, asked);
        self.spelling.outbox.push((
            ticket,
            Conversion::SuggestSpelling(SpellSuggest {
                dictionary,
                word: error.word,
            }),
        ));
        ProseOutcome::nothing()
    }

    /// Replace the misspelled word at `range` of `block` with `replacement`,
    /// as an ordinary edit that peers receive (`PROSE-FEAT-109`). A range
    /// that names no error now is refused, so no text outside a misspelled
    /// word is touched (`PROSE-FEAT-110`).
    pub(in crate::logic) fn correct_spelling(
        &mut self,
        block: BlockId,
        range: Span<DocChar>,
        replacement: &Validated<SpellWord>,
    ) -> ProseOutcome {
        if self.error_at(block, range).is_none() {
            return Self::err_bad_range();
        }
        if let Err(outcome) = self.replace_range(&tree_id(block), range, replacement.as_str()) {
            return outcome;
        }
        self.commit_with(Vec::new())
    }

    /// Stop underlining the word at `range` of `block` for this reader, in
    /// this document, for the session (`PROSE-FEAT-334`). It writes nothing,
    /// so no peer receives anything (`PROSE-FEAT-108`).
    pub(in crate::logic) fn ignore_spelling(
        &mut self,
        block: BlockId,
        range: Span<DocChar>,
    ) -> ProseOutcome {
        let Some(error) = self.error_at(block, range) else {
            return ProseOutcome::nothing();
        };
        self.spelling.ignored.insert(error.word);
        ProseOutcome::display_only(self.refilter_errors())
    }

    /// Filter the errors of every block again through the ignored words and
    /// the personal dictionary, and tell the view which blocks changed.
    fn refilter_errors(&mut self) -> Vec<ProseEvent> {
        let mut blocks: Vec<TreeID> = self.spelling.errors.keys().copied().collect();
        blocks.sort_unstable();
        blocks
            .into_iter()
            .filter_map(|id| {
                let errors = self.spelling.errors.get(&id).cloned().unwrap_or_default();
                self.set_errors(id, errors)
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
