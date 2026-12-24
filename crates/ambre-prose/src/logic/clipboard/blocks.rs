//! A clipboard block, read from the runs of the document and written back
//! to them (`features/ambre-spec-prose-clipboard.md`).

use super::payload::{checked, clip_value};
use crate::logic::document::mark::{FORMATTING_KEYS, MarkRoot};
use crate::logic::text::MarkedRun;
use crate::message::{BlockInit, DocChar, ListStyle};
use ambre_core::index::Len;
use ambre_prose_form::clip::{ClipBlock, ClipKind, ClipRun};

/// The block a pasted kind writes.
pub(super) fn init(kind: &ClipKind) -> BlockInit {
    match kind {
        ClipKind::Paragraph => BlockInit::Paragraph,
        ClipKind::Heading(level) => BlockInit::Heading { level: *level },
        ClipKind::Bullet => BlockInit::ListItem {
            style: ListStyle::Bullet,
        },
        ClipKind::Ordered(style) => BlockInit::ListItem {
            style: ListStyle::Ordered(*style),
        },
        ClipKind::Todo(done) => BlockInit::ListItem {
            style: ListStyle::Todo(*done),
        },
        ClipKind::Code(lang) => BlockInit::CodeBlock { lang: lang.clone() },
    }
}

/// The run a copy writes for one marked run of the document.
pub(super) fn clip_run(run: MarkedRun) -> ClipRun {
    let marks = run
        .marks
        .iter()
        .filter(|(key, _)| {
            MarkRoot::exactly(key).is_some_and(|root| FORMATTING_KEYS.contains(&root))
        })
        .filter_map(|(key, value)| Some((key.clone(), clip_value(value)?)))
        .collect();
    ClipRun {
        text: run.text,
        marks,
    }
}

/// The runs of `block` a paste writes, each mark checked again.
pub(super) fn marked(block: &ClipBlock) -> Vec<MarkedRun> {
    block
        .runs
        .iter()
        .map(|run| MarkedRun {
            text: run.text.clone(),
            marks: run
                .marks
                .iter()
                .filter_map(|(key, value)| Some((key.clone(), checked(value, key)?)))
                .collect(),
        })
        .collect()
}

/// A paragraph of plain text.
pub(super) fn clip_text(text: &str) -> ClipBlock {
    ClipBlock {
        kind: ClipKind::Paragraph,
        runs: vec![ClipRun {
            text: text.to_owned(),
            marks: Vec::new(),
        }],
    }
}

pub(super) fn len_of(block: &ClipBlock) -> Len<DocChar> {
    block.runs.iter().fold(Len::<DocChar>::ZERO, |sum, run| {
        sum + ambre_core::char_len(&run.text).as_axis::<DocChar>()
    })
}
