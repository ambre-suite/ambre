//! The draft: what this view drew and the layout in force does not carry
//! yet. It holds the text typed and the text deleted, apart from the document
//! (`PROSE-UI-135`, `PROSE-UI-201`).

use crate::logic::layout::measure::MarkedSpan;
use crate::logic::layout::run::RunChar;
use crate::message::DocChar;
use crate::message::{BlockId, HeldMarks, TextEdit};
use crate::ui::held::held_span;
use ambre_core::index::{Delta, Len, Pos, Span};
use ambre_core::{Byte, char_to_byte};

/// The changes a draft went through. A paragraph shaped from the draft can
/// so tell it still reads what it was shaped from.
pub enum DraftRevision {}

impl ambre_core::SeqKind for DraftRevision {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("DraftRevision");
}

/// What this view drew and the layout in force does not carry yet: the text
/// typed and the text deleted. It is held apart from the document, never
/// written into a second copy of it.
///
/// Each entry is one command sent, inside one block. It cannot express a split
/// or a mark (`PROSE-UI-135`). It never reaches the wire (`PROSE-UI-150`): what
/// reaches the wire is the command the same keystroke emitted.
///
/// An entry counts code points of the block as it reads once every entry
/// before it applied. Laid over the text of the layout in force, the entries
/// give the text the view shows (`PROSE-UI-201`, `PROSE-UI-202`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DraftBuffer {
    edits: Vec<DraftEdit>,
    /// Moves on every change, so a paragraph shaped from the draft can tell
    /// it still reads what it was shaped from.
    generation: ambre_core::Seq<DraftRevision>,
}

/// One command sent inside a block, and whether the Logic thread took it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct DraftEdit {
    /// The number the Logic thread acknowledges this command by.
    seq: ambre_core::Seq<crate::message::TextAck>,
    block: BlockId,
    at: Pos<DocChar>,
    change: Change,
    /// Taken as drawn: the document holds it, and the next layout will.
    confirmed: Confirmation,
}

ambre_core::define_flag! {
    /// Whether the Logic thread took a draft entry as drawn.
    pub enum Confirmation {
        /// The entry waits for its answer.
        Pending,
        /// The document holds the entry, and the next layout will.
        Confirmed,
    }
}

/// What one draft entry does. The inserted text is the user's, so `Debug`
/// prints its length alone.
#[derive(Clone, PartialEq, Eq)]
enum Change {
    Insert(String, HeldMarks),
    Delete(Len<DocChar>),
}

impl std::fmt::Debug for Change {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Insert(text, held) => f
                .debug_tuple("Insert")
                .field(&ambre_core::Redacted::new(text))
                .field(held)
                .finish(),
            Self::Delete(count) => f.debug_tuple("Delete").field(count).finish(),
        }
    }
}

/// The marks of a text typed at the start of `typed` with marks held. `None`
/// with none held: the text then takes those before it.
fn marks_typed(marks: &[MarkedSpan], held: HeldMarks, typed: Span<Byte>) -> Option<MarkedSpan> {
    if held.is_empty() {
        return None;
    }
    let before = marks
        .iter()
        .find(|mark| mark.start < typed.start && typed.start <= mark.end)
        .cloned()
        .unwrap_or_default();
    Some(MarkedSpan {
        start: typed.start,
        end: typed.end,
        // Text typed after a call is no call, nor a reference.
        call: None,
        reference: None,
        ..held_span(held, before)
    })
}

/// Put `over` in place of the marks its range holds.
fn lay_over(marks: &mut Vec<MarkedSpan>, over: MarkedSpan) {
    let mut kept = Vec::with_capacity(marks.len() + 2);
    for mark in marks.drain(..) {
        let (start, end) = (mark.start, mark.end);
        if start < over.start {
            kept.push(MarkedSpan {
                end: end.min(over.start),
                ..mark.clone()
            });
        }
        if end > over.end {
            kept.push(MarkedSpan {
                start: start.max(over.end),
                ..mark
            });
        }
    }
    let at = kept.partition_point(|mark| mark.start < over.start);
    if over.is_marked() {
        kept.insert(at, over);
    }
    *marks = kept;
}

impl DraftBuffer {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.edits.is_empty()
    }

    /// Each entry's acknowledgement number, and whether the Logic thread
    /// confirmed it. The keystroke probes read it (`ambre-spec-budgets.md`).
    pub fn entries(
        &self,
    ) -> impl Iterator<Item = (ambre_core::Seq<crate::message::TextAck>, Confirmation)> + '_ {
        self.edits.iter().map(|edit| (edit.seq, edit.confirmed))
    }

    /// A number that moves whenever what the draft shows does.
    #[must_use]
    pub fn generation(&self) -> ambre_core::Seq<DraftRevision> {
        self.generation
    }

    /// Text sent to `pos` in `block_id`, acknowledged as `seq`
    /// (`PROSE-UI-136`). Each keystroke is its own entry, so each confirms on
    /// its own (`PROSE-UI-138`).
    pub fn push_str(
        &mut self,
        seq: ambre_core::Seq<crate::message::TextAck>,
        text: &str,
        block_id: &BlockId,
        pos: Pos<DocChar>,
    ) {
        self.push_held(seq, (text, HeldMarks::default()), block_id, pos);
    }

    /// [`Self::push_str`], of a text written with the marks pressed at the
    /// caret (`PROSE-FEAT-522`).
    pub(crate) fn push_held(
        &mut self,
        seq: ambre_core::Seq<crate::message::TextAck>,
        (text, held): (&str, HeldMarks),
        block_id: &BlockId,
        pos: Pos<DocChar>,
    ) {
        self.push(seq, *block_id, pos, Change::Insert(text.to_owned(), held));
    }

    /// A deletion sent over `start..end` in `block_id`, acknowledged as
    /// `seq`. The text typed before it stays drawn (`PROSE-UI-206`).
    pub fn push_delete(
        &mut self,
        seq: ambre_core::Seq<crate::message::TextAck>,
        block_id: &BlockId,
        start: Pos<DocChar>,
        end: Pos<DocChar>,
    ) {
        let (start, end) = (start.min(end), start.max(end));
        if end > start {
            self.push(seq, *block_id, start, Change::Delete(end.len_from(start)));
        }
    }

    fn push(
        &mut self,
        seq: ambre_core::Seq<crate::message::TextAck>,
        block: BlockId,
        at: Pos<DocChar>,
        change: Change,
    ) {
        self.edits.push(DraftEdit {
            seq,
            block,
            at,
            change,
            confirmed: Confirmation::Pending,
        });
        self.bump();
    }

    fn bump(&mut self) {
        self.generation = self.generation.next();
    }

    /// The command acknowledged as `seq` was taken as drawn
    /// (`PROSE-UI-005`). The entries confirm in the order they were sent.
    pub fn confirm(&mut self, seq: ambre_core::Seq<crate::message::TextAck>) {
        if let Some(edit) = self.edits.iter_mut().find(|edit| edit.seq == seq) {
            edit.confirmed = Confirmation::Confirmed;
        }
    }

    /// The entries still owed an answer, as `inflight` holds their commands
    /// once a collaborator's change moved them (`PROSE-UI-028`). A deletion
    /// grows by what a peer typed inside it, and shrinks by what a peer
    /// deleted there. One with nothing left to delete goes.
    pub fn follow(
        &mut self,
        inflight: impl Iterator<Item = (ambre_core::Seq<crate::message::TextAck>, TextEdit)>,
    ) {
        for (seq, sent) in inflight {
            let Some(edit) = self.edits.iter_mut().find(|edit| edit.seq == seq) else {
                continue;
            };
            (edit.block, edit.at) = (sent.block_id, sent.at);
            if let Change::Delete(len) = &mut edit.change {
                *len = sent.delta.magnitude();
            }
        }
        // No layout would come to take an entry that covers nothing.
        self.edits
            .retain(|edit| edit.change != Change::Delete(Len::ZERO));
        self.bump();
    }

    /// The document did not do what the command `seq` drew: its entry goes.
    pub fn refuse(&mut self, seq: ambre_core::Seq<crate::message::TextAck>) {
        self.edits.retain(|edit| edit.seq != seq);
        self.bump();
    }

    /// A layout was taken: what the Logic thread confirmed is in its runs
    /// now. Confirmed entries lead the log, since they confirm in order.
    pub fn laid(&mut self) {
        let before = self.edits.len();
        self.edits
            .retain(|edit| edit.confirmed == Confirmation::Pending);
        if self.edits.len() != before {
            self.bump();
        }
    }

    /// Drop what the draft holds of a block, the block being gone
    /// (`PROSE-UI-143`).
    pub fn forget(&mut self, block: BlockId) {
        self.edits.retain(|edit| edit.block != block);
        self.bump();
    }

    /// The blocks the draft changes, each once, in the order first touched.
    pub fn blocks(&self) -> Vec<BlockId> {
        let mut blocks: Vec<BlockId> = Vec::new();
        for edit in &self.edits {
            if !blocks.contains(&edit.block) {
                blocks.push(edit.block);
            }
        }
        blocks
    }

    /// Whether the draft changes `block`.
    #[must_use]
    pub fn touches(&self, block: BlockId) -> bool {
        self.edits.iter().any(|edit| edit.block == block)
    }

    fn of(&self, block: BlockId) -> impl DoubleEndedIterator<Item = &DraftEdit> {
        self.edits.iter().filter(move |edit| edit.block == block)
    }

    /// The text `block` shows: `laid`, as the layout in force holds it, with
    /// every entry laid over it in order.
    #[must_use]
    pub fn text_of(&self, block: BlockId, laid: &str) -> String {
        let mut text = laid.to_owned();
        for edit in self.of(block) {
            let start = char_to_byte(&text, edit.at.as_axis::<ambre_core::Char>());
            match &edit.change {
                Change::Insert(inserted, _) => text.insert_str(start.to_usize(), inserted),
                Change::Delete(len) => {
                    let end = char_to_byte(&text, (edit.at + *len).as_axis::<ambre_core::Char>());
                    text.replace_range(Span::<Byte>::new(start, end).to_usize_range(), "");
                }
            }
        }
        text
    }

    /// The marked spans of the text [`Self::text_of`] gives, from those of
    /// the laid text. Text typed after a mark takes it (`PROSE-UI-208`).
    #[must_use]
    pub fn marks_of(
        &self,
        block: BlockId,
        laid: &str,
        marks: &[crate::logic::layout::measure::MarkedSpan],
    ) -> Vec<crate::logic::layout::measure::MarkedSpan> {
        let mut text = laid.to_owned();
        let mut marks = marks.to_vec();
        for edit in self.of(block) {
            let start = char_to_byte(&text, edit.at.as_axis::<ambre_core::Char>());
            match &edit.change {
                Change::Insert(inserted, held) => {
                    let n = Len::<Byte>::of(inserted.len());
                    let typed = Span::<Byte>::from_len(start, n);
                    let taken = marks_typed(&marks, *held, typed);
                    // A mark expands after its range: text typed at its end
                    // joins it, text typed at its start does not.
                    for mark in &mut marks {
                        if mark.start >= start {
                            mark.start += n;
                            mark.end += n;
                        } else if mark.end >= start {
                            mark.end += n;
                        }
                    }
                    if let Some(taken) = taken {
                        lay_over(&mut marks, taken);
                    }
                    text.insert_str(start.to_usize(), inserted);
                }
                Change::Delete(len) => {
                    let end = char_to_byte(&text, (edit.at + *len).as_axis::<ambre_core::Char>());
                    let gone = end.len_from(start);
                    let squeeze = |at: Pos<Byte>| {
                        if at <= start {
                            at
                        } else if at >= end {
                            at - gone
                        } else {
                            start
                        }
                    };
                    for mark in &mut marks {
                        mark.start = squeeze(mark.start);
                        mark.end = squeeze(mark.end);
                    }
                    marks.retain(|mark| mark.end > mark.start);
                    text.replace_range(Span::<Byte>::new(start, end).to_usize_range(), "");
                }
            }
        }
        marks
    }

    /// How many code points `block` holds past the layout in force, negative
    /// when the draft deleted more than it typed.
    #[must_use]
    pub fn delta(&self, block: BlockId) -> Delta<DocChar> {
        self.of(block)
            .map(|edit| match &edit.change {
                Change::Insert(text, _) => {
                    Delta::<DocChar>::from_len(ambre_core::char_len(text).as_axis::<DocChar>())
                }
                Change::Delete(len) => Delta::<DocChar>::from_len(*len).reversed(),
            })
            .sum()
    }

    /// An offset of the layout in force, as the view's text counts it. An
    /// offset at an insertion stays before it.
    #[must_use]
    pub fn to_doc(&self, block: BlockId, laid: Pos<RunChar>) -> Pos<DocChar> {
        let start = laid.as_axis::<DocChar>();
        self.of(block).fold(start, |at, edit| match &edit.change {
            Change::Insert(text, _) if at > edit.at => {
                at + ambre_core::char_len(text).as_axis::<DocChar>()
            }
            Change::Delete(len) if at > edit.at => (at - *len).max(edit.at),
            _ => at,
        })
    }

    /// An offset of the view's text, as the layout in force counts it.
    /// Inside text the layout lacks, it lands where that text goes.
    #[must_use]
    pub fn to_laid(&self, block: BlockId, offset: Pos<DocChar>) -> Pos<RunChar> {
        let laid = self
            .of(block)
            .rev()
            .fold(offset, |at, edit| match &edit.change {
                Change::Insert(text, _) if at > edit.at => {
                    (at - ambre_core::char_len(text).as_axis::<DocChar>()).max(edit.at)
                }
                Change::Delete(len) if at > edit.at => at + *len,
                _ => at,
            });
        laid.as_axis::<RunChar>()
    }

    pub fn clear(&mut self) {
        if !self.edits.is_empty() {
            self.edits.clear();
            self.bump();
        }
    }
}

/// The tests of the draft.
#[cfg(test)]
#[path = "draft_tests.rs"]
mod tests;
