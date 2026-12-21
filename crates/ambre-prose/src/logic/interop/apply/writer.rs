//! Where the write of an import stands between two slices (`PROSE-IO-048`).
//! It keeps the block each operation minted, where each thread's mark lands,
//! and what a take-back removes. The annotations wait until the last slice.

use super::build::{ImportIds, ImportOp, Op, Parent};
use super::styles::ImportStyles;
use crate::logic::ProseState;
use crate::logic::document;
use crate::logic::document::comment;
use crate::logic::interop::{IrComment, IrSuggestion};
use crate::logic::tables::Grid;
use crate::message::{BlockType, DocChar};
use ambre_bus::interop::Steps;
use ambre_core::Count;
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Comment, Id};
use ambre_core::index::{Len, Pos};
use loro::{LoroValue, TreeID};
use std::collections::HashMap;

/// Where the write of an import list stands between two slices
/// (`PROSE-IO-048`). Each operation names its parent by its place in the
/// list, so the writer keeps the block each one minted.
pub(in crate::logic) struct ImportWriter {
    /// The block each operation written so far minted, in list order.
    pub(super) minted: Vec<Option<TreeID>>,
    /// The grid of each table written so far, by the place of its operation.
    pub(super) grids: HashMap<Pos<Op>, Grid>,
    /// The last block each parent holds, so the next lands after it. A cell
    /// starts at the empty paragraph the table minted in it.
    pub(super) last: HashMap<Parent, TreeID>,
    /// The document's lone empty paragraph, which the file replaces.
    pub(super) blank: Option<TreeID>,
    /// The top-level blocks written so far, each with the blocks it nests.
    /// A take-back hides them (`PROSE-IO-113`).
    pub(super) roots: Vec<TreeID>,
    /// The empty paragraph the write hid, once it hid it.
    pub(super) hidden: Option<TreeID>,
    /// Where each thread's mark lands: the first block written that carries
    /// it, over the runs of that block that carry it. The writer reads it off
    /// each operation as it lands, before the operation gives up its text.
    pub(super) anchors: HashMap<Id<Comment>, comment::Span>,
    /// The named styles the file brings that the document lacks, and its
    /// defaults. The last slice writes them, beside the annotations
    /// (`PROSE-IO-136`).
    pub(super) styles: ImportStyles,
    /// Whether the last slice wrote them, so a take-back removes them.
    pub(super) styles_written: bool,
    /// Whether the last slice wrote the notes of the file, so a take-back
    /// removes them (`PROSE-IO-169`).
    pub(super) notes_written: bool,
    /// The document defaults the last slice replaced, so a take-back puts
    /// them back (`PROSE-IO-113`).
    pub(super) defaults_before: Option<document::HeldDefaults>,
}

impl ImportWriter {
    /// A write after the last block of `state`, read once: nothing writes
    /// the document between two slices (`PROSE-IO-100`).
    pub(in crate::logic) fn start(state: &ProseState, styles: ImportStyles) -> Self {
        let tree = document::blocks(&state.doc);
        let roots = document::roots(&tree);
        let blank = match roots.as_slice() {
            [only]
                if document::block_type_of(&tree, only) == Some(BlockType::Paragraph)
                    && document::get_block_text(&state.doc, only).is_empty()
                    && document::children_of(&tree, Some(*only)).is_empty() =>
            {
                Some(*only)
            }
            _ => None,
        };
        let mut last = HashMap::new();
        if let Some(root) = roots.last() {
            last.insert(Parent::Root, *root);
        }
        Self {
            minted: Vec::new(),
            grids: HashMap::new(),
            last,
            blank,
            roots: Vec::new(),
            hidden: None,
            anchors: HashMap::new(),
            styles,
            styles_written: false,
            notes_written: false,
            defaults_before: None,
        }
    }

    /// How many operations the writer wrote.
    pub(in crate::logic) fn written(&self) -> Count<Steps> {
        Count::<Steps>::of(self.minted.len())
    }
}

/// The threads and the suggestions an import writes beside its blocks, each
/// with the id the builder marked its runs with. The running import keeps
/// them until its last slice, which writes them.
pub(in crate::logic) struct ImportAnnotations {
    pub(super) ids: ImportIds,
    pub(super) comments: Vec<IrComment>,
    pub(super) suggestions: Vec<IrSuggestion>,
    pub(super) now: ambre_core::Instant<ambre_core::Authored>,
}

impl ImportAnnotations {
    /// Whether the file brought no thread and no suggestion.
    pub(in crate::logic) fn is_empty(&self) -> bool {
        self.comments.is_empty() && self.suggestions.is_empty()
    }
}

pub(super) fn author_text(name: Option<&ambre_core::Validated<ambre_core::DisplayName>>) -> String {
    name.map(|name| name.as_str().to_owned())
        .unwrap_or_default()
}

impl ImportWriter {
    /// Fold the thread marks of `op`, the operation written last, into the
    /// anchors.
    pub(super) fn anchor(&mut self, op: &ImportOp) {
        let (ImportOp::Block { runs, .. }, Some(Some(block))) = (op, self.minted.last()) else {
            return;
        };
        let block = *block;
        let mut at = Pos::<DocChar>::ZERO;
        for run in runs {
            let end = at + Len::<DocChar>::of(run.text.chars().count());
            for (key, value) in &run.marks {
                if key.root() != crate::logic::document::mark::MarkRoot::Comment.as_str() {
                    continue;
                }
                let LoroValue::String(id) = value else {
                    continue;
                };
                let Ok(id) = Id::<Comment>::parse_str(id) else {
                    continue;
                };
                self.anchors
                    .entry(id)
                    .and_modify(|span| {
                        if span.block == block {
                            span.end = end;
                        }
                    })
                    .or_insert(comment::Span {
                        block,
                        start: at,
                        end,
                    });
            }
            at = end;
        }
    }
}
