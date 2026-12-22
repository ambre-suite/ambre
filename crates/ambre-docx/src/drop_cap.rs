//! The letter a drop cap draws, and the two paragraphs Word holds it in
//! (`features/ambre-spec-prose-drop-caps.md section 3`).
//!
//! The model holds a drop cap two ways. A paragraph in the flow that carries
//! one draws its own first letter, as an OpenDocument file and the form hold
//! it. A framed paragraph that carries one is the letter alone, as Word holds
//! it, ahead of the paragraph of the rest. The Word writer turns the first
//! into the second, and the form's reader turns the second into the first.

use ambre_core::{PrintLength, Pt};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::model::{DropCap, MAX_DROP_CAP_DISTANCE};

#[cfg(feature = "codec")]
use crate::model::{Inline, Paragraph, Placement, Run};

/// The quotation marks a letter takes along, as Word takes them.
const QUOTES: [char; 7] = [
    '"', '\'', '\u{201C}', '\u{2018}', '\u{00AB}', '\u{201E}', '\u{2039}',
];

/// The letter of `text`: its first grapheme cluster, a quotation mark before
/// it taken along. Empty when the text is empty or opens on a space or a
/// tab, which draw no letter.
#[must_use]
pub fn letter(text: &str) -> &str {
    let mut clusters = text.grapheme_indices(true);
    let Some((_, first)) = clusters.next() else {
        return "";
    };
    if first.chars().any(char::is_whitespace) {
        return "";
    }
    let end = match clusters.next() {
        Some((at, next))
            if first.chars().all(|c| QUOTES.contains(&c))
                && !next.chars().any(char::is_whitespace) =>
        {
            at + next.len()
        }
        _ => first.len(),
    };
    text.get(..end).unwrap_or_default()
}

/// The distance nearest `distance` that a drop cap keeps: 0 to
/// [`MAX_DROP_CAP_DISTANCE`]. A distance that is not a number is 0.
#[must_use]
pub fn held_distance(distance: PrintLength<Pt>) -> PrintLength<Pt> {
    if DropCap::admits(distance) {
        distance
    } else if distance > MAX_DROP_CAP_DISTANCE {
        MAX_DROP_CAP_DISTANCE
    } else {
        PrintLength::ZERO
    }
}

/// A paragraph with a drop cap, as Word holds it: the framed paragraph of
/// the letter, then the paragraph of the rest of the text.
#[cfg(feature = "codec")]
pub(crate) struct FramedLetter {
    pub(crate) letter: Paragraph,
    pub(crate) rest: Paragraph,
}

/// The two paragraphs Word writes for `paragraph`, or `None` when it draws
/// no drop cap in the flow. A paragraph whose text opens on no letter, or on
/// something other than a run, draws none and is written whole.
#[cfg(feature = "codec")]
pub(crate) fn framed(paragraph: &Paragraph) -> Option<FramedLetter> {
    let cap = paragraph.drop_cap.as_ref()?;
    if paragraph.placement == Placement::Framed {
        return None;
    }
    // A comment anchor before the letter stays with the rest of the text.
    let at = paragraph
        .inlines
        .iter()
        .position(|inline| !matches!(inline, Inline::CommentStart(_) | Inline::CommentEnd(_)))?;
    let Some(Inline::Run(run)) = paragraph.inlines.get(at) else {
        return None;
    };
    let drawn = letter(&run.text);
    if drawn.is_empty() {
        return None;
    }
    let mut letter_run = Run {
        text: drawn.to_owned(),
        ..run.clone()
    };
    if let Some(font) = &cap.font {
        letter_run.format.font = Some(font.label().to_owned());
    }
    let tail = run.text.get(drawn.len()..).unwrap_or_default();
    let inlines = paragraph
        .inlines
        .iter()
        .enumerate()
        .filter_map(|(index, inline)| match inline {
            Inline::Run(run) if index == at => (!tail.is_empty()).then(|| {
                Inline::Run(Run {
                    text: tail.to_owned(),
                    ..run.clone()
                })
            }),
            other => Some(other.clone()),
        })
        .collect();
    Some(FramedLetter {
        letter: Paragraph {
            role: paragraph.role,
            style: paragraph.style.clone(),
            placement: Placement::Framed,
            drop_cap: Some(cap.clone()),
            inlines: vec![Inline::Run(letter_run)],
            ..Paragraph::default()
        },
        rest: Paragraph {
            drop_cap: None,
            inlines,
            ..paragraph.clone()
        },
    })
}

/// The unit tests of the `drop_cap` module.
#[cfg(test)]
#[path = "drop_cap_tests.rs"]
mod tests;
