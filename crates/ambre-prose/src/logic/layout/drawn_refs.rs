//! The text the shaper reads for a paragraph that holds a cross reference
//! (`features/ambre-spec-prose-cross-references.md section 4`).
//!
//! A reference is one character of the document, drawn as the text it
//! resolves to. The shaper reads that text in the place of the character, so
//! a long one wraps as any text does. The run maps each character of the
//! document to where it starts in the drawn text. So no caret, no selection
//! and no offset sees the inside of a reference (`PROSE-UI-084`).

use super::marked::MarkedSpan;
use super::run::{ParleyRunData, RunChar};
use crate::logic::document::CARRIER;
use ambre_core::Byte;
use ambre_core::index::{IdxVec, Len, Pos, Span};

/// The text of a block and its marks, as the document holds them. A run
/// keeps them beside the drawn text when the two differ.
pub(super) struct Stored {
    pub(super) text: String,
    pub(super) marks: Vec<MarkedSpan>,
}

/// A text with each reference replaced by what it shows.
pub(super) struct Drawn {
    pub(super) text: String,
    /// The marks over the drawn text. A reference has a span of its own.
    pub(super) marks: Vec<MarkedSpan>,
    /// Where each character of the document starts in the drawn text, the
    /// end of the text last.
    starts: IdxVec<RunChar, Pos<Byte>>,
    stored: Stored,
}

impl Drawn {
    /// The drawn text of `text`, or `None` when no reference is in it.
    pub(super) fn of(text: &str, marks: &[MarkedSpan]) -> Option<Self> {
        if marks.iter().all(|span| span.reference.is_none()) {
            return None;
        }
        let mut out = String::with_capacity(text.len());
        let mut from = Vec::new();
        let mut starts = IdxVec::<RunChar, Pos<Byte>>::new();
        let mut references = Vec::new();
        for (at, letter) in text.char_indices() {
            let at = Pos::<Byte>::from_usize(at);
            let start = Len::<Byte>::of(out.len()).as_end();
            from.push(at);
            starts.push(start);
            let shown = (letter == CARRIER)
                .then(|| {
                    marks.iter().find_map(|span| {
                        let shown = span.reference.as_ref()?;
                        (span.start <= at && at < span.end).then_some((span, shown))
                    })
                })
                .flatten();
            match shown {
                Some((span, shown)) => {
                    out.push_str(shown.as_str());
                    references.push(MarkedSpan {
                        start,
                        end: Len::<Byte>::of(out.len()).as_end(),
                        ..span.clone()
                    });
                }
                None => out.push(letter),
            }
        }
        starts.push(Len::<Byte>::of(out.len()).as_end());
        let moved = |byte: Pos<Byte>| {
            let index = Pos::<RunChar>::from_usize(from.partition_point(|at| *at < byte));
            starts.get(index).copied().unwrap_or_default()
        };
        let mut drawn = Vec::with_capacity(marks.len() + references.len());
        for span in marks {
            let (mut start, end) = (moved(span.start), moved(span.end));
            let plain = |start, end| MarkedSpan {
                start,
                end,
                reference: None,
                ..span.clone()
            };
            // A mark that grew over text typed after a reference marks that
            // text, and the reference alone stays one.
            let over = Span::<Byte>::new(start, end);
            for reference in references
                .iter()
                .filter(|_| span.reference.is_some())
                .filter(|reference| over.start <= reference.start && reference.end <= over.end)
            {
                if start < reference.start {
                    drawn.push(plain(start, reference.start));
                }
                drawn.push(reference.clone());
                start = reference.end;
            }
            if start < end {
                drawn.push(plain(start, end));
            }
        }
        drawn.retain(MarkedSpan::is_marked);
        Some(Self {
            text: out,
            marks: drawn,
            starts,
            stored: Stored {
                text: text.to_owned(),
                marks: marks.to_vec(),
            },
        })
    }

    /// Make `run`, which was shaped from this text, count the characters of
    /// the document.
    pub(super) fn count(self, run: &mut ParleyRunData) {
        run.char_starts = self.starts;
        run.stored = Some(Box::new(self.stored));
    }
}

impl ParleyRunData {
    /// The last character that starts at `byte` or before it. A byte inside
    /// a reference answers the place before the reference.
    pub(super) fn offset_before_byte(&self, byte: Pos<Byte>) -> Pos<RunChar> {
        let after = self
            .char_starts
            .as_slice()
            .partition_point(|start| *start <= byte);
        Pos::<RunChar>::from_usize(after.saturating_sub(1)).min(self.len().as_end())
    }

    /// The place a press at `byte` sets the caret at: `byte` itself, or the
    /// nearer side of the reference it falls in.
    pub(super) fn offset_near_byte(&self, byte: Pos<Byte>) -> Pos<RunChar> {
        let (before, after) = (self.offset_before_byte(byte), self.offset_of_byte(byte));
        let (start, end) = (self.byte_of(before), self.byte_of(after));
        if byte.len_from(start) < end.len_from(byte) {
            before
        } else {
            after
        }
    }

    /// The characters of the document a stretch of the drawn text covers, a
    /// reference it enters taken whole.
    pub(super) fn chars_over(&self, bytes: Span<Byte>) -> Span<RunChar> {
        Span::<RunChar>::new(
            self.offset_before_byte(bytes.start),
            self.offset_of_byte(bytes.end),
        )
    }
}

/// The tests of the drawn references.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "drawn_refs_tests.rs"]
mod tests;
