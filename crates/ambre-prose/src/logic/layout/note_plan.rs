//! The footnotes each page carries: the plan placement reads before it lays
//! the body (`features/ambre-spec-prose-footnotes.md`).

use crate::logic::Roots;
use crate::logic::layout::measure::{BlockLine, EffectiveStyle, Measurer};
use crate::logic::layout::part::Parts;
use crate::logic::layout::place::{CallSpot, NoteCall};
use crate::logic::layout::ref_texts::RefTexts;
use crate::logic::layout::run::ShapedRun;
use crate::message::{DocChar, FootnoteCall, ParagraphStyle};
use crate::{logic::document, logic::document::note};
use ambre_core::id::{Footnote, Id};
use ambre_core::index::Pos;
use ambre_core::{Doc, Ordinal, Px};
use loro::{LoroDoc, TreeID};
use std::collections::HashMap;

/// The room between a note's number and its text, over the note's font
/// size (`PROSE-166`). It is one space of the faces Ambre ships, as Word sets
/// one after the number.
pub const NOTE_GAP: f32 = 0.25;

/// The size of a note's number over the size of its text: a superscript, as
/// Word sets the number of a note (`PROSE-166`).
pub const NOTE_NUMBER_SCALE: f32 = 0.65;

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
    /// The style of the note's block: its own paragraph over the
    /// document's defaults (`PROSE-166`).
    pub(super) style: Option<EffectiveStyle>,
    /// The width of the text of the part its first call sits in.
    pub(super) column: Px<Doc>,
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

/// The calls of each block: the code-point offset and the note.
type Calls = HashMap<TreeID, Vec<(Pos<DocChar>, Id<Footnote>)>>;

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
    calls: Calls,
    /// Each note's ordinal, shaped height and block.
    notes: HashMap<Id<Footnote>, (Ordinal<FootnoteCall>, Px<Doc>, TreeID)>,
    /// The band above the notes of a page: one line of the document's text
    /// set single (`PROSE-167`).
    separator: Px<Doc>,
    /// Each note's number as it was shaped.
    pub(crate) numbers: HashMap<Id<Footnote>, ShapedRun>,
    /// Each note's text as it was shaped, under the note's block, indented
    /// past its number.
    pub(crate) texts: Vec<(TreeID, ShapedRun)>,
}

impl NotePlan {
    /// What the plan of `document` would be read from, without shaping a
    /// note, and the calls the same walk met. It is the half a reflow runs on
    /// every edit it takes (`PROSE-035`).
    pub(crate) fn key_of(
        document: &LoroDoc,
        roots: &Roots,
        refs: &RefTexts,
        parts: &Parts,
    ) -> (Vec<NoteKey>, note::Calls) {
        // A document with no tree holds no call, and reading one would mint
        // the tree (`PROSE-079`).
        if document::blocks_read(document, roots).is_none() {
            return (Vec::new(), Vec::new());
        }
        let (calls, ordinals) = note::calls_and_ordinals(document, roots);
        let sheet = crate::logic::document::sheet::read_sheet(document, roots);
        let defaults = document::read_defaults(document, roots);
        let tree = document::blocks(document);
        let widths = parts.widths(&tree);
        let called: HashMap<Id<Footnote>, TreeID> = calls
            .iter()
            .rev()
            .map(|call| (call.value, call.block))
            .collect();
        let key = ordinals
            .into_iter()
            .map(|(id, ordinal)| {
                let block = note::block(document, roots, &id);
                let shown = |value: &str| Some(refs.shown(document, roots, block?, value));
                let named = block.and_then(|block| document::sheet::style_of_block(&tree, &block));
                let (text, marks) = note::body(document, roots, &id)
                    .map(|body| {
                        crate::logic::layout::measure::marked_text(
                            &body,
                            &sheet,
                            named.as_ref(),
                            &shown,
                        )
                    })
                    .unwrap_or_default();
                let style = block.map(|block| {
                    EffectiveStyle::resolve(&defaults, &tree, &block, ambre_core::Weight::Regular)
                });
                NoteKey {
                    id,
                    ordinal,
                    text,
                    marks,
                    style,
                    column: called
                        .get(&id)
                        .map_or(parts.first.sheet.content_width, |block| widths.of(block)),
                }
            })
            .collect();
        (key, calls)
    }

    /// Number every note, then shape each one against the width of its part:
    /// the number first, then the text in the room left beside it.
    pub(crate) fn read(
        measurer: &mut Measurer,
        (document, roots, refs): (&LoroDoc, &Roots, &RefTexts),
        parts: &Parts,
    ) -> Self {
        let (key, calls) = Self::key_of(document, roots, refs, parts);
        if key.is_empty() {
            return Self::default();
        }
        let defaults = document::read_defaults(document, roots);
        let plain = EffectiveStyle::from_parts(
            &defaults,
            &ParagraphStyle::default(),
            ambre_core::Weight::Regular,
        );
        // Word's separator is a paragraph of the document's text, set
        // single: the notes stand below one such line (`PROSE-167`).
        let single = EffectiveStyle::from_parts(
            &defaults,
            &ParagraphStyle {
                line_height: crate::message::LineSpacingMultiple::new(1.0)
                    .map(crate::message::LineHeight::Multiple),
                ..ParagraphStyle::default()
            },
            ambre_core::Weight::Regular,
        );
        let (line, _) = measurer.measure_run(
            "x",
            &single,
            single.text_width(parts.first.sheet.content_width),
        );
        let separator = line.text_height;
        let mut numbers = HashMap::with_capacity(key.len());
        let mut texts = Vec::with_capacity(key.len());
        let mut notes = HashMap::with_capacity(key.len());
        for NoteKey {
            id,
            ordinal,
            text,
            marks,
            style,
            column,
        } in &key
        {
            let Some(block) = note::block(document, roots, id) else {
                continue;
            };
            // The number opens the first line, where the paragraph's first
            // line starts, and the text follows it. No line hangs under it,
            // as Word lays a note out (`PROSE-166`).
            let style = style.as_ref().unwrap_or(&plain);
            let mut small = style.clone();
            small.font_size = style.font_size * NOTE_NUMBER_SCALE;
            small.indent_left = style.indent_left + style.indent_first;
            small.indent_first = Px::<Doc>::ZERO;
            let (number_metrics, number) =
                measurer.measure_run(&ordinal.to_string(), &small, small.text_width(*column));
            let mut opened = style.clone();
            opened.indent_first += number.data().full_width() + style.font_size * NOTE_GAP;
            let (metrics, _, run) = measurer.measure_with_lines(
                (text, marks),
                &opened,
                opened.text_width(*column),
                &[],
                None,
            );
            // The room the paragraph leaves below it is the note's, as the
            // empty paragraph that ends a Word note is (`PROSE-IO-169`).
            let height = metrics.text_height.max(number_metrics.text_height) + style.space_after;
            numbers.insert(*id, number);
            texts.push((block, run));
            notes.insert(*id, (*ordinal, height, block));
        }
        let mut plan = Self {
            key,
            calls: Calls::default(),
            notes,
            separator,
            numbers,
            texts,
        };
        plan.follow_calls(calls);
        plan
    }

    /// Take where each call sits now (`PROSE-015`). Two paragraphs joined,
    /// or text typed before a call, move it and keep the numbers. The notes
    /// then stay as they were shaped.
    pub(crate) fn follow_calls(&mut self, calls: note::Calls) {
        self.calls.clear();
        for call in calls {
            if self.notes.contains_key(&call.value) {
                self.calls
                    .entry(call.block)
                    .or_default()
                    .push((call.offset, call.value));
            }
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

    /// Each call of `block` with the number of its note.
    pub(super) fn numbers_of(
        &self,
        block: &TreeID,
    ) -> impl Iterator<Item = (Pos<DocChar>, Ordinal<FootnoteCall>)> {
        self.calls_of(block)
            .iter()
            .filter_map(|(at, id)| Some((*at, self.notes.get(id)?.0)))
    }

    /// One call at `at`, placed on `line`.
    pub(super) fn call(
        &self,
        id: &Id<Footnote>,
        at: CallSpot,
        line: Pos<BlockLine>,
    ) -> Option<NoteCall> {
        let (ordinal, height, block_id) = *self.notes.get(id)?;
        Some(NoteCall {
            footnote_id: *id,
            block_id,
            ordinal,
            at,
            line,
            height,
            lead: self.separator,
        })
    }
}
