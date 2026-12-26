//! Find and replace (`features/ambre-spec-prose-find-replace.md`).
//!
//! The session is Logic-thread state and never enters the document
//! (`FIND-001`). A search reads the body blocks in document order. A match lies
//! inside one block (`PROSE-FEAT-034`), and matches never overlap
//! (`PROSE-FEAT-035`). Every offset is a count of code points, the unit a
//! block's text is indexed in (`PROSE-045`).

use crate::message::{DocChar, FindRefusal, FindReveal, SuggestionKind};
use ambre_bus::app::find::{FindQuery, Match};
use ambre_core::StepDirection;
use ambre_core::index::Delta;
use ambre_core::index::{Len, Pos, Span};
use loro::TreeID;

use crate::logic::document::{self, suggest};
use crate::logic::outcome::{ProseOutcome, block_id, tree_id};
use crate::message::{FindMatch, FindOptions, ProseEvent, ProseRefusal};

use super::ProseState;

/// The open search: the query, what it found, and the match the walk is on.
/// An emptied field opens none: it closes the open one (`FIND-005`).
#[derive(Debug)]
pub(super) struct FindSession {
    query: FindQuery<FindOptions>,
    matches: Vec<FindMatch>,
    current: Option<Pos<Match>>,
}

/// The match spans inside one block's text, honouring case and whole-word,
/// never overlapping (`PROSE-FEAT-035`).
///
/// A match may hold more code points than the query, the no-break space of a
/// French mark being optional (`PROSE-FEAT-469`).
///
/// The case fold maps one code point to one, so a span in the folded text is
/// the same span in the original. A code point whose lower case is longer
/// than one is compared as it is.
pub(crate) fn match_offsets(hay: &str, query: &FindQuery<FindOptions>) -> Vec<Span<DocChar>> {
    let fold = |c: char| -> char {
        if query.options.case == ambre_core::CaseMatch::Sensitive {
            return c;
        }
        let mut lower = c.to_lowercase();
        match (lower.next(), lower.next()) {
            (Some(one), None) => one,
            _ => c,
        }
    };
    let hay: Vec<char> = hay.chars().map(fold).collect();
    let needle: Vec<char> = query.text.as_str().chars().map(fold).collect();
    let mut found = Vec::new();
    if needle.is_empty() {
        return found;
    }
    // What a keyboard types stands for its typographic forms, and never the
    // reverse.
    let stands_for = |typed: char, held: char| {
        typed == held
            || match typed {
                '\'' => matches!(held, '\u{2018}' | '\u{2019}'),
                '"' => matches!(held, '\u{201c}' | '\u{201d}' | '\u{ab}' | '\u{bb}'),
                ' ' => matches!(held, '\u{a0}' | '\u{202f}'),
                _ => false,
            }
    };
    // The no-break space of a French mark, which a query may leave out.
    let of_mark = |at: usize| {
        let beside = |at: Option<usize>| at.and_then(|at| hay.get(at)).copied();
        matches!(hay.get(at), Some('\u{a0}' | '\u{202f}'))
            && (beside(at.checked_sub(1)) == Some('\u{ab}')
                || matches!(
                    beside(at.checked_add(1)),
                    Some(':' | ';' | '!' | '?' | '\u{bb}')
                ))
    };
    let end_from = |at: usize| {
        needle.iter().try_fold(at, |end, &typed| {
            let holds = |end: usize| hay.get(end).is_some_and(|&held| stands_for(typed, held));
            let skipped = end > at && !holds(end) && of_mark(end);
            let end = if skipped { end + 1 } else { end };
            holds(end).then_some(end + 1)
        })
    };
    let is_word = |c: &char| c.is_alphanumeric() || *c == '_';
    let mut at = 0;
    while at < hay.len() {
        let end = end_from(at);
        let bounded = query.options.word == ambre_core::WordMatch::Anywhere
            || (!at
                .checked_sub(1)
                .and_then(|before| hay.get(before))
                .is_some_and(is_word)
                && !end.and_then(|end| hay.get(end)).is_some_and(is_word));
        if let Some(end) = end.filter(|_| bounded) {
            found.push(Span::<DocChar>::from_usize_range(at..end));
            // Past the whole match: the next one starts after it.
            at = end;
        } else {
            at += 1;
        }
    }
    found
}

impl ProseState {
    /// Every match in the document, in block order: body blocks only
    /// (`PROSE-FEAT-033`, `PROSE-FEAT-150`).
    pub(super) fn find_all(&self, query: &FindQuery<FindOptions>) -> Vec<FindMatch> {
        let tree = document::blocks(&self.doc);
        self.document_order()
            .into_iter()
            .filter(|id| document::block_type_of(&tree, id).is_some_and(|t| t.has_body()))
            .flat_map(|id| {
                let text = document::get_block_text(&self.doc, &id).to_string();
                match_offsets(&text, query)
                    .into_iter()
                    .filter(move |range| !self.is_settled(&id, *range))
                    .map(move |range| FindMatch {
                        block_id: block_id(id),
                        range,
                    })
            })
            .collect()
    }

    /// Whether this session suggests, and the text of `range` is suggested
    /// for deletion already: a replacement has nothing left to propose there
    /// (`PROSE-FEAT-491`).
    fn is_settled(&self, block: &TreeID, range: Span<DocChar>) -> bool {
        self.is_suggesting()
            && suggest::runs(&self.doc, block, range.start, range.end)
                .iter()
                .all(|run| {
                    run.marks
                        .iter()
                        .any(|(kind, _)| *kind == SuggestionKind::Deletion)
                })
    }

    /// Open a search. It reads the document and writes nothing
    /// (`PROSE-FEAT-151`). No query is the emptied field: it closes the open
    /// search and clears the highlight, so a step after it answers
    /// [`FindRefusal::NoSearch`] (`FIND-005`).
    pub(super) fn find_start(&mut self, query: Option<FindQuery<FindOptions>>) -> ProseOutcome {
        let Some(query) = query else {
            return self.find_close();
        };
        if query.options.pattern == crate::message::PatternKind::Regex {
            return ProseOutcome::refused(ProseRefusal::FindRefused(FindRefusal::RegexUnbuilt));
        }
        let matches = self.find_all(&query);
        let current = (!matches.is_empty()).then_some(Pos::<Match>::ZERO);
        self.find = Some(FindSession {
            query,
            matches,
            current,
        });
        self.find_results(FindReveal::Match)
    }

    /// Move the current index one match on, wrapping at either end. The list
    /// and the document are left alone (`PROSE-FEAT-152`).
    pub(super) fn find_step(&mut self, direction: StepDirection) -> ProseOutcome {
        let Some(session) = self.find.as_mut() else {
            return Self::err_no_search();
        };
        let count = Len::<Match>::of(session.matches.len());
        session.current = session
            .current
            .and_then(|at| at.wrapped(Delta::step(direction), count));
        ProseOutcome::display_only(vec![ProseEvent::FindUpdated {
            current: session.current,
        }])
    }

    /// End the session, and clear the highlight (`PROSE-FEAT-158`,
    /// `PROSE-FEAT-289`).
    pub(super) fn find_close(&mut self) -> ProseOutcome {
        self.find = None;
        ProseOutcome::display_only(vec![ProseEvent::FindResults {
            reveal: FindReveal::Match,
            matches: Vec::new(),
            current: None,
        }])
    }

    /// Replace the current match, then search again. The walk goes to the
    /// first match past the text just written, and wraps (`FIND-011`). That
    /// text may hold the query, and it is not replaced twice.
    pub(super) fn replace_one(&mut self, replacement: &str) -> ProseOutcome {
        let Some(session) = self.find.as_ref() else {
            return Self::err_no_search();
        };
        let Some(hit) = session
            .current
            .and_then(|at| session.matches.get(at.to_index()?))
            .copied()
        else {
            return Self::err_no_search();
        };
        let at = session.current;
        // A collaborator's change may have moved or removed the match since
        // the view saw it. A range no fresh search reports is not replaced:
        // the view gets the fresh list instead.
        let fresh = self.find_all(&session.query);
        if !fresh.contains(&hit) {
            return ProseOutcome::display_only(self.refresh_matches(|_| at));
        }
        // The write moves no match of an earlier block.
        let before = fresh.iter().position(|m| m.block_id == hit.block_id);
        let end = match self.rewrite(&hit, replacement) {
            Ok(end) => end,
            Err(outcome) => return outcome,
        };
        let next = |matches: &[FindMatch]| {
            let passed = matches
                .iter()
                .filter(|m| m.block_id == hit.block_id && m.range.start < end)
                .count();
            Some(Pos::<Match>::from_usize(
                before.unwrap_or_default() + passed,
            ))
        };
        let mut outcome = self.commit_with(Vec::new());
        outcome.display.extend(self.refresh_matches(next));
        outcome
    }

    /// Replace every match, from the end of the document backwards, in one
    /// commit and so one undo item (`PROSE-FEAT-036`, `FIND-013`).
    pub(super) fn replace_all(&mut self, replacement: &str) -> ProseOutcome {
        let Some(session) = self.find.as_ref() else {
            return Self::err_no_search();
        };
        // Search again first: the list the view saw may predate a remote
        // change, and a stale range would replace the wrong characters.
        let matches = self.find_all(&session.query);
        if matches.is_empty() {
            return ProseOutcome::display_only(self.refresh_matches(|_| None));
        }
        for hit in matches.iter().rev() {
            if let Err(outcome) = self.rewrite(hit, replacement) {
                return outcome;
            }
        }
        let mut outcome = self.commit_with(Vec::new());
        outcome.display.extend(self.refresh_matches(|_| None));
        outcome.display.push(ProseEvent::ReplaceDone {
            replaced: Len::<Match>::of(matches.len()),
            mode: self.edit_mode,
        });
        outcome
    }

    /// Rewrite one match, uncommitted, and answer where the new text ends.
    /// While suggesting, the new text is a suggestion (`PROSE-FEAT-490`).
    fn rewrite(
        &mut self,
        hit: &FindMatch,
        replacement: &str,
    ) -> Result<Pos<DocChar>, ProseOutcome> {
        let block = tree_id(hit.block_id);
        if self.is_suggesting() {
            return self.propose_replace(&block, hit.range, replacement);
        }
        self.replace_range(&block, hit.range, replacement)?;
        let written = ambre_core::char_len(replacement).as_axis::<DocChar>();
        Ok(hit.range.start + written)
    }

    /// Put the replacement in the place of one range of one block,
    /// uncommitted.
    ///
    /// It goes in after the first character of the range, before anything is
    /// deleted, so it takes the marks of that character (`PROSE-FEAT-486`). A
    /// link or a thread that ends there grows over nothing, so it is written
    /// again over the replacement.
    /// It takes no suggestion, as typed text takes none (`PROSE-FEAT-266`).
    pub(super) fn replace_range(
        &mut self,
        id: &TreeID,
        range: Span<DocChar>,
        replacement: &str,
    ) -> Result<(), ProseOutcome> {
        let Some(body) = self.body_of(id) else {
            return Err(Self::err_no_block(id));
        };
        let (start, end) = (range.start.to_usize(), range.end.to_usize());
        if end > body.len_unicode() || start > end {
            return Err(Self::err_bad_range());
        }
        let len = ambre_core::char_len(replacement).as_axis::<DocChar>();
        let written = Span::<DocChar>::from_len(Pos::from_usize((start + 1).min(end)), len);
        let (at, after) = (written.start.to_usize(), written.end.to_usize());
        if !written.is_empty() {
            let first = suggest::anchors(&body, Span::<DocChar>::new(range.start, written.start))
                .map_err(Self::err_write)?;
            body.insert(at, replacement).map_err(Self::err_write)?;
            suggest::strip_inherited(&body, written).map_err(Self::err_write)?;
            let taken = suggest::anchors(&body, written).map_err(Self::err_write)?;
            for (key, value) in first {
                if !taken.iter().any(|(held, _)| *held == key) {
                    body.mark(at..after, &key, value).map_err(Self::err_write)?;
                }
            }
        }
        // The end first, so the start of the range does not move.
        for (from, count) in [(after, end - at), (start, at - start)] {
            if count > 0 {
                body.delete(from, count).map_err(Self::err_write)?;
            }
        }
        Ok(())
    }

    /// Search again under the same query after a write, and answer with the
    /// new list. `keep` reads the index off that list, and one past its end
    /// wraps to the first match.
    fn refresh_matches(
        &mut self,
        keep: impl FnOnce(&[FindMatch]) -> Option<Pos<Match>>,
    ) -> Vec<ProseEvent> {
        let Some(query) = self.find.as_ref().map(|s| s.query.clone()) else {
            return Vec::new();
        };
        let matches = self.find_all(&query);
        let count = Len::<Match>::of(matches.len());
        let current = match keep(&matches) {
            Some(at) if at < count.as_end() => Some(at),
            _ if !count.is_zero() => Some(Pos::<Match>::ZERO),
            _ => None,
        };
        if let Some(session) = self.find.as_mut() {
            session.matches = matches;
            session.current = current;
        }
        self.find_results(FindReveal::Match).display
    }

    /// Search again at a pause of the typing, and answer the list when an
    /// edit, an undo or a peer changed it (`PROSE-FEAT-448`).
    ///
    /// The walk stays on the match it was on: the one of the same rank in
    /// the same block. When the block holds none now, the index is kept as
    /// far as the list goes. The view stays where the author reads.
    pub(super) fn search_again(&mut self) -> Vec<ProseEvent> {
        let Some(session) = self.find.as_ref() else {
            return Vec::new();
        };
        let matches = self.find_all(&session.query);
        if matches == session.matches {
            return Vec::new();
        }
        let at = session.current.and_then(Pos::to_index).unwrap_or_default();
        let in_block = |list: &[FindMatch], block| {
            let first = list.iter().position(|hit| hit.block_id == block)?;
            let count = list.iter().filter(|hit| hit.block_id == block).count();
            Some((first, count))
        };
        let block = session.matches.get(at).map(|hit| hit.block_id);
        let same = block.and_then(|block| {
            let (was, _) = in_block(&session.matches, block)?;
            let (first, count) = in_block(&matches, block)?;
            Some(first + at.saturating_sub(was).min(count.saturating_sub(1)))
        });
        let current = matches
            .len()
            .checked_sub(1)
            .map(|last| Pos::<Match>::from_usize(same.unwrap_or(at).min(last)));
        if let Some(session) = self.find.as_mut() {
            session.matches = matches;
            session.current = current;
        }
        self.find_results(FindReveal::Nothing).display
    }

    /// The open session as the view is told it.
    fn find_results(&self, reveal: FindReveal) -> ProseOutcome {
        let (matches, current) = self
            .find
            .as_ref()
            .map(|s| (s.matches.clone(), s.current))
            .unwrap_or_default();
        ProseOutcome::display_only(vec![ProseEvent::FindResults {
            reveal,
            matches,
            current,
        }])
    }

    fn err_no_search() -> ProseOutcome {
        ProseOutcome::refused(ProseRefusal::FindRefused(FindRefusal::NoSearch))
    }

    /// The open query, for a test.
    #[cfg(test)]
    fn find_query(&self) -> Option<&FindQuery<FindOptions>> {
        self.find.as_ref().map(|s| &s.query)
    }
}

/// The unit tests of the `find` module.
#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
