//! The footnotes each page carries: the plan placement reads before it lays
//! the body (`features/ambre-spec-prose-footnotes.md`).

use crate::logic::Roots;
use crate::logic::layout::measure::{BlockLine, EffectiveStyle, Measurer};
use crate::logic::layout::place::NoteCall;
use crate::logic::layout::run::ShapedRun;
use crate::message::{DocChar, FootnoteCall, ParagraphStyle};
use crate::{logic::document, logic::document::note};
use ambre_core::id::{Footnote, Id};
use ambre_core::index::Pos;
use ambre_core::{Doc, Ordinal, Px};
use loro::{LoroDoc, TreeID};
use std::collections::HashMap;

/// The room between a note's number and its text, in pixels.
pub const NOTE_GAP: Px<Doc> = Px::<Doc>::new(4.0);

/// One reachable note: its id, its ordinal, its text and the marked spans
/// of it (`PROSE-UI-207`).
///
/// The text is document content, so `Debug` prints its length alone.
#[derive(Clone, PartialEq)]
pub(crate) struct NoteKey {
    pub(super) id: Id<Footnote>,
    pub(super) ordinal: Ordinal<FootnoteCall>,
    pub(super) text: String,
    pub(super) marks: Vec<crate::logic::layout::measure::MarkedSpan>,
}

impl std::fmt::Debug for NoteKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NoteKey")
            .field("id", &self.id)
            .field("ordinal", &self.ordinal)
            .field("text", &ambre_core::Redacted::new(&self.text))
            .field("marks", &self.marks)
            .finish()
    }
}

/// Every footnote numbered and measured, before any block is placed
/// (`PROSE-117`).
///
/// The ordinals are counted from the calls in document order (`PROSE-068`),
/// so where placement later puts a note never changes its number
/// (`PROSE-099`). A note's text is shaped alone, as the run of its block, with
/// its number beside it. An offset in the run is an offset in the block, so
/// the caret reads a note like any other text (`PROSE-UI-187`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct NotePlan {
    /// What the plan was read from: each reachable note, its ordinal, its
    /// text and its marks. A reflow compares it to decide whether the plan
    /// still holds.
    pub(crate) key: Vec<NoteKey>,
    /// The calls of each block: the code-point offset and the note.
    #[expect(
        clippy::type_complexity,
        reason = "the axis argument of the index family lengthens a tuple shape that predates it"
    )]
    calls: HashMap<TreeID, Vec<(Pos<DocChar>, Id<Footnote>)>>,
    /// Each note's ordinal, shaped height and block.
    notes: HashMap<Id<Footnote>, (Ordinal<FootnoteCall>, Px<Doc>, TreeID)>,
    /// Each note's number as it was shaped.
    pub(crate) numbers: HashMap<Id<Footnote>, ShapedRun>,
    /// Each note's text as it was shaped, under the note's block, indented
    /// past its number.
    pub(crate) texts: Vec<(TreeID, ShapedRun)>,
}

impl NotePlan {
    /// What the plan of `document` would be read from, without shaping a
    /// note. The cheap half a reflow runs on every edit (`PROSE-035`).
    pub(crate) fn key_of(document: &LoroDoc, roots: &Roots) -> Vec<NoteKey> {
        // A document with no tree holds no call, and reading one would mint
        // the tree (`PROSE-079`).
        if document::blocks_read(document, roots).is_none() {
            return Vec::new();
        }
        let sheet = crate::logic::document::sheet::read_sheet(document, roots);
        note::ordinals(document, roots)
            .into_iter()
            .map(|(id, ordinal)| {
                let (text, marks) = note::body(document, roots, &id)
                    .map(|body| crate::logic::layout::measure::marked_text(&body, &sheet))
                    .unwrap_or_default();
                NoteKey {
                    id,
                    ordinal,
                    text,
                    marks,
                }
            })
            .collect()
    }

    /// Number every note, then shape each one against the content width:
    /// the number first, then the text in the room left beside it.
    pub(crate) fn read(
        measurer: &mut Measurer,
        document: &LoroDoc,
        roots: &Roots,
        content_width: Px<Doc>,
    ) -> Self {
        let key = Self::key_of(document, roots);
        if key.is_empty() {
            return Self::default();
        }
        let defaults = document::read_defaults(document, roots);
        let style = EffectiveStyle::from_parts(
            &defaults,
            &ParagraphStyle::default(),
            ambre_core::Weight::Regular,
        );
        let width = style.text_width(content_width);
        let mut numbers = HashMap::with_capacity(key.len());
        let mut texts = Vec::with_capacity(key.len());
        let mut notes = HashMap::with_capacity(key.len());
        for NoteKey {
            id,
            ordinal,
            text,
            marks,
        } in &key
        {
            let Some(block) = note::block(document, roots, id) else {
                continue;
            };
            let (number_metrics, number) =
                measurer.measure_run(&ordinal.to_string(), &style, width);
            let mut hung = style.clone();
            hung.indent_left += number.data().full_width() + NOTE_GAP;
            let (metrics, _, run) = measurer.measure_with_lines(
                (text, marks),
                &hung,
                hung.text_width(content_width),
                &[],
                None,
            );
            let height = metrics.text_height.max(number_metrics.text_height);
            numbers.insert(*id, number);
            texts.push((block, run));
            notes.insert(*id, (*ordinal, height, block));
        }
        #[expect(
            clippy::type_complexity,
            reason = "the axis argument of the index family lengthens a tuple shape that predates it"
        )]
        let mut calls: HashMap<TreeID, Vec<(Pos<DocChar>, Id<Footnote>)>> = HashMap::new();
        for anchor in note::footnote_calls(document, roots) {
            let id = anchor.value;
            if notes.contains_key(&id) {
                calls
                    .entry(anchor.block)
                    .or_default()
                    .push((anchor.offset, id));
            }
        }
        Self {
            key,
            calls,
            notes,
            numbers,
            texts,
        }
    }

    /// Whether an edit to `block` may change the plan: the block is a note,
    /// or holds a call.
    pub(crate) fn touches(&self, block: &TreeID) -> bool {
        self.calls.contains_key(block) || self.notes.values().any(|(_, _, id)| id == block)
    }

    /// The calls of `block`, the line of each still to find.
    pub(super) fn calls_of(&self, block: &TreeID) -> &[(Pos<DocChar>, Id<Footnote>)] {
        self.calls.get(block).map_or(&[], Vec::as_slice)
    }

    /// One call, placed on `line`.
    pub(super) fn call(&self, id: &Id<Footnote>, line: Pos<BlockLine>) -> Option<NoteCall> {
        let (ordinal, height, block_id) = *self.notes.get(id)?;
        Some(NoteCall {
            footnote_id: *id,
            block_id,
            ordinal,
            line,
            height,
        })
    }
}
