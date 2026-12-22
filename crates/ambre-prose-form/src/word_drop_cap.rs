//! The Word reader's drop caps (`features/ambre-spec-prose-drop-caps.md
//! section 3`).
//!
//! Word frames the letter of a drop cap in a paragraph of its own, ahead of
//! the paragraph of the rest. The form holds the drop cap on the paragraph
//! whose first letter it draws, as an OpenDocument file does. So the reader
//! puts the letter back at the start of the text after it, and that paragraph
//! takes the drop cap.

use std::borrow::Cow;

use ambre_core::FontFamily;
use ambre_docx::model::{Block, Inline, Paragraph, ParagraphRole, Placement};

/// `blocks` with each framed letter joined to the paragraph after it. A
/// letter that no body paragraph follows stays a paragraph of its own, with
/// its drop cap. A part that frames no letter is borrowed as it stands.
pub(crate) fn joined(blocks: &[Block]) -> Cow<'_, [Block]> {
    if !blocks.iter().any(|block| letter(block).is_some()) {
        return Cow::Borrowed(blocks);
    }
    let mut out = Vec::with_capacity(blocks.len());
    let mut rest = blocks.iter().peekable();
    while let Some(block) = rest.next() {
        let next = rest.peek().and_then(|next| match next {
            Block::Paragraph(next) if takes_a_letter(next) => Some(next),
            _ => None,
        });
        match (letter(block), next) {
            (Some(letter), Some(next)) => {
                out.push(Block::Paragraph(join(letter, next)));
                rest.next();
            }
            _ => out.push(block.clone()),
        }
    }
    Cow::Owned(out)
}

/// The paragraph `block` holds when it is a framed letter of a drop cap.
fn letter(block: &Block) -> Option<&Paragraph> {
    match block {
        Block::Paragraph(paragraph)
            if paragraph.placement == Placement::Framed && paragraph.drop_cap.is_some() =>
        {
            Some(paragraph)
        }
        _ => None,
    }
}

/// Whether `paragraph` is a body paragraph in the flow, which the form
/// holds a drop cap on.
fn takes_a_letter(paragraph: &Paragraph) -> bool {
    paragraph.placement == Placement::InFlow
        && paragraph.list.is_none()
        && paragraph.drop_cap.is_none()
        && matches!(
            paragraph.role,
            ParagraphRole::Body | ParagraphRole::Title | ParagraphRole::Quote
        )
}

/// `next` with the runs of `letter` at the start of its text, and its drop
/// cap. The family of the drop cap is the drop cap's, so a run of the letter
/// set in it drops it.
fn join(letter: &Paragraph, next: &Paragraph) -> Paragraph {
    let font = letter.drop_cap.as_ref().and_then(|cap| cap.font.as_ref());
    let inlines = letter
        .inlines
        .iter()
        .cloned()
        .map(|inline| match inline {
            Inline::Run(mut run)
                if font.is_some()
                    && run
                        .format
                        .font
                        .as_deref()
                        .map(FontFamily::from_label)
                        .as_ref()
                        == font =>
            {
                run.format.font = None;
                Inline::Run(run)
            }
            other => other,
        })
        .chain(next.inlines.iter().cloned())
        .collect();
    Paragraph {
        drop_cap: letter.drop_cap.clone(),
        inlines,
        ..next.clone()
    }
}
