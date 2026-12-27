//! What is read off the document and never written to it: the tables of
//! contents and the word count
//! (`features/ambre-spec-prose-table-of-contents.md`,
//! `features/ambre-spec-prose-word-count.md`).
//!
//! A table of contents stores two settings and no entry (`PROSE-FEAT-113`).
//! The word count stores nothing at all (`PROSE-FEAT-018`). Both are answered
//! as events, and the only write this module makes is the block and its two
//! settings.

use ambre_bus::app::grid::CellPos;
use ambre_core::Flag as _;
use ambre_core::index::Pos;
use loro::{LoroValue, TreeID};

use crate::logic::document;
use crate::logic::document::count;
use crate::logic::document::toc;
use crate::logic::outcome::{ProseOutcome, block_id, tree_id};
use crate::message::{
    BlockId, BlockType, CountedSelection, DocChar, HeadingLevel, ProseEvent, SelectionCount,
    TableOfContents, TocNumbering, WordCount,
};

use super::ProseState;
use super::table_selection::CellSelection;
use super::tables::descendants;

impl ProseState {
    /// A table of contents at a place in the tree, listing headings down to
    /// `max_level`, numbered or not (`PROSE-FEAT-115`).
    ///
    /// The block carries the two settings and nothing else: no entry is
    /// written, and no heading is touched (`PROSE-FEAT-116`). The depth is one
    /// of the six levels (`PROSE-FEAT-292`).
    pub(super) fn insert_toc(
        &mut self,
        parent_id: Option<TreeID>,
        after_id: Option<TreeID>,
        max_level: HeadingLevel,
        numbered: TocNumbering,
    ) -> ProseOutcome {
        let id = match self.mint_placed(parent_id, after_id, BlockType::Toc) {
            Ok(id) => id,
            Err(refused) => return refused,
        };
        self.write_toc_settings(&id, Some(max_level), Some(numbered))
    }

    /// Write the settings named of one table of contents (`PROSE-FEAT-117`),
    /// and leave the other alone (`PROSE-FEAT-501`).
    ///
    /// Another table of contents keeps its own, and no heading is touched
    /// (`PROSE-FEAT-118`).
    pub(super) fn update_toc_config(
        &mut self,
        id: &TreeID,
        max_level: Option<HeadingLevel>,
        numbered: Option<TocNumbering>,
    ) -> ProseOutcome {
        let tree = document::blocks_read(&self.doc, &self.roots);
        if tree.and_then(|tree| document::block_type_of(&tree, id)) != Some(BlockType::Toc) {
            return Self::err_no_block(id);
        }
        self.write_toc_settings(id, max_level, numbered)
    }

    /// The shared write of the two commands, then the entries as the settled
    /// layout lists them (`PROSE-FEAT-291`).
    fn write_toc_settings(
        &mut self,
        id: &TreeID,
        max_level: Option<HeadingLevel>,
        numbered: Option<TocNumbering>,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let attrs = document::node_of(&tree, id).and_then(|node| document::attrs_at(&node));
        let Some(attrs) = attrs else {
            return Self::err_write(document::WriteError::Refused(
                document::RefusalCause::BlockAttrsRefused,
            ));
        };
        let level = max_level.map(|level| LoroValue::I64(i64::from(level.get())));
        let numbered = numbered.map(|numbered| LoroValue::Bool(numbered.is_numbered()));
        let written = [
            (document::AttrKey::MaxLevel, level),
            (document::AttrKey::Numbered, numbered),
        ]
        .into_iter()
        .filter_map(|(key, value)| value.map(|value| (key, value)))
        .try_for_each(|(key, value)| attrs.insert(key, value));
        if let Err(e) = written {
            return Self::err_write(e);
        }
        let mut outcome = self.commit_with(Vec::new());
        // A settings change is a gesture of its own, never a keystroke, so it
        // may pay for the settling pass (`PROSE-084`).
        outcome.display.extend(self.settle_toc());
        outcome
    }

    /// Lay the document out, settle every table of contents against the pages
    /// it lists, and answer one event per block (`PROSE-019`).
    ///
    /// The pass is bounded and it is never run on the path that answers a
    /// keystroke (`PROSE-084`). It writes nothing.
    pub fn settle_toc(&mut self) -> Vec<ProseEvent> {
        let _ = self.paginate(&[]);
        if let Some(paginator) = self.paginator.as_mut()
            && !paginator.settle_toc(&self.doc, &self.roots).is_zero()
        {
            // The tables print other pages than the layout last handed over,
            // though the document did not change: hand the new one over.
            self.handed = None;
        }
        self.stamp_pages();
        let Some(paginator) = self.paginator.as_ref() else {
            return Vec::new();
        };
        toc::all(&self.doc, &self.roots, &paginator.layout().blocks)
            .into_iter()
            .map(|(id, built)| ProseEvent::TocUpdated {
                block_id: block_id(id),
                toc: built,
            })
            .collect()
    }

    /// [`settle_toc`](Self::settle_toc) for a document that holds a table of
    /// contents. Any other document pays no layout at a pause.
    fn settle_contents(&mut self) -> Vec<ProseEvent> {
        let held = document::blocks_read(&self.doc, &self.roots).is_some_and(|tree| {
            tree.nodes().iter().any(|id| {
                document::block_type_of(&tree, id) == Some(crate::message::BlockType::Toc)
            })
        });
        let refers = [&self.paginator, &self.flow]
            .into_iter()
            .flatten()
            .any(|paginator| paginator.draws_refs().as_bool());
        if held || refers {
            self.settle_toc()
        } else {
            Vec::new()
        }
    }

    /// The entries one table of contents lists in the layout on hand, for a
    /// test and for the view's own reads (`PROSE-FEAT-003`).
    #[must_use]
    pub fn table_of_contents(&self, id: &crate::message::BlockId) -> Option<TableOfContents> {
        let blocks = self
            .paginator
            .as_ref()
            .map(|paginator| paginator.layout().blocks.as_slice())
            .unwrap_or_default();
        toc::one(
            &self.doc,
            &self.roots,
            blocks,
            &crate::logic::outcome::tree_id(*id),
        )
    }

    /// Every heading the navigation list shows, read off the document
    /// (`PROSE-FEAT-482`).
    #[must_use]
    pub fn headings(&self) -> Vec<crate::message::HeadingEntry> {
        document::headings::list(&self.doc, &self.roots)
    }

    /// Recount the four text counts and answer the five figures
    /// (`PROSE-FEAT-119`).
    ///
    /// The page count is kept as the last layout stamped it: a recount is not
    /// a layout (`PROSE-FEAT-125`). Nothing is written, so no delta leaves.
    pub(super) fn count_words(&mut self) -> ProseOutcome {
        // A heading typed, moved or taken back by an undo or a peer changes
        // what the tables of contents list. The pause settles them, off the
        // path of a keystroke (`PROSE-FEAT-447`, `PROSE-084`). It is a
        // layout, so it stamps the pages before the recount reads them.
        let contents = self.settle_contents();
        let pages = self.word_count.pages;
        // The pause is when the paged layout a flow left behind catches up,
        // so the references below read current pages (`PROSE-UI-363`).
        self.settle_pages();
        self.word_count = count::compute_word_count(&self.doc, &self.roots);
        self.word_count.pages = pages;
        let mut display = vec![ProseEvent::WordCountUpdated {
            count: self.word_count,
        }];
        // The same pause refreshes the three lists read off the whole text.
        // A deletion orphans a note or a thread, and a reference's target
        // moves. One walk per pause, never one per keystroke.
        display.push(ProseEvent::FootnotesUpdated {
            notes: crate::logic::document::note::entries(&self.doc, &self.roots),
        });
        display.push(ProseEvent::CommentsUpdated {
            threads: crate::logic::document::comment::threads(
                &self.doc,
                &self.roots,
                &self.binder(),
            ),
        });
        display.push(self.cross_refs_event());
        display.push(self.suggestions_event());
        display.extend(self.search_again());
        display.push(ProseEvent::LinksUpdated {
            links: crate::logic::document::link::links(&self.doc, &self.roots),
        });
        display.push(ProseEvent::HeadingsUpdated {
            headings: self.headings(),
        });
        display.extend(contents);
        ProseOutcome::display_only(display)
    }

    /// Take the page count of the layout on hand into the figures, and leave
    /// the four counts alone (`PROSE-FEAT-126`, `PROSE-FEAT-127`).
    pub(super) fn stamp_pages(&mut self) {
        if let Some(paginator) = self.paginator.as_ref() {
            self.word_count.pages = paginator.layout().page_count;
        }
    }

    /// The five figures as they stand.
    #[must_use]
    pub fn word_count(&self) -> crate::message::WordCount {
        self.word_count
    }

    /// Answer the count of the selection at `held`. The answer names the selection
    /// as the view sent it, so the view can tell it from a later one
    /// (`PROSE-FEAT-517`).
    pub(super) fn selection_counted(
        &self,
        held: CountedSelection,
        sent: CountedSelection,
    ) -> ProseOutcome {
        let count = match held {
            CountedSelection::Text { anchor, focus } => self.count_text(anchor, focus),
            CountedSelection::Cells { table, rect } => {
                self.count_cells(table, rect.top_left, rect.bottom_right)
            }
        };
        ProseOutcome::display_only(vec![ProseEvent::SelectionCounted {
            selection: sent,
            count,
        }])
    }

    /// The words and the characters between the two ends of a selection of
    /// text, which arrive in either order (`PROSE-FEAT-508`).
    ///
    /// It reads the document and not the layout: the view holds the text of
    /// the pages around the screen alone.
    #[must_use]
    pub fn count_text(
        &self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    ) -> SelectionCount {
        let mut count = WordCount::default();
        for (block, span) in self.selected_spans(anchor, focus) {
            let Some(body) = self.body_of(&tree_id(block)) else {
                continue;
            };
            let text = body.to_string();
            let held: String = text
                .chars()
                .skip(span.start.to_usize())
                .take(span.len().to_usize())
                .collect();
            count::add_block(&held, &mut count);
        }
        count.into()
    }

    /// The words and the characters of the cells of a rectangle, grown to
    /// hold each merged region it touches (`PROSE-FEAT-509`).
    ///
    /// A region counts once, by the cell that holds its text. A table that
    /// is gone, or a rectangle outside its grid, counts nothing.
    #[must_use]
    pub fn count_cells(&self, table: BlockId, start: CellPos, end: CellPos) -> SelectionCount {
        let tree = document::blocks(&self.doc);
        let mut count = WordCount::default();
        let Some(Ok(cells)) = CellSelection::read(&tree, &tree_id(table), start, end) else {
            return count.into();
        };
        for (cell, _) in &cells.units {
            for block in descendants(&tree, cell) {
                if let Some(body) = self.body_of(&block) {
                    count::add_block(&body.to_string(), &mut count);
                }
            }
        }
        count.into()
    }
}

/// The unit tests of the `derived` module.
#[cfg(test)]
#[path = "derived_tests.rs"]
mod tests;
