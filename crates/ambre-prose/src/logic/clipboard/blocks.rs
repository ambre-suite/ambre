//! A clipboard block, read from the runs of the document and written back
//! to them (`features/ambre-spec-prose-clipboard.md`).

use super::html_write;
use super::payload::{MAGIC, Payload, checked, clip_value};
use crate::logic::document::mark::{FORMATTING_KEYS, MarkRoot};
use crate::logic::text::MarkedRun;
use crate::message::{BlockInit, DocChar, ListStyle, ProseEvent};
use ambre_core::index::Len;
use ambre_prose_form::clip::{ClipBlock, ClipKind, ClipPicture, ClipRun};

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
        // Each paste takes the pictures out before it writes a text.
        ClipKind::Picture(_) => BlockInit::Paragraph,
    }
}

/// The picture `block` is, `None` for a text.
pub(super) fn clip_picture(block: &ClipBlock) -> Option<&ClipPicture> {
    match &block.kind {
        ClipKind::Picture(picture) => Some(picture),
        _ => None,
    }
}

/// What the clipboard takes of the copy of `blocks`. Where no picture can
/// land, the text and the HTML hold its caption, or its alternative text
/// without one.
pub(super) fn copied(ticket: ambre_bus::CopyTicket, blocks: Vec<ClipBlock>) -> ProseEvent {
    let mut text = String::new();
    let mut first = true;
    for block in &blocks {
        let words = clip_picture(block).map(ClipPicture::words);
        if words == Some("") {
            continue;
        }
        if !std::mem::take(&mut first) {
            text.push('\n');
        }
        text.push_str(words.unwrap_or_default());
        text.extend(block.runs.iter().map(|run| run.text.as_str()));
    }
    let html = html_write::write(&blocks);
    let payload = Payload {
        magic: MAGIC,
        blocks,
    };
    let bytes = postcard::to_allocvec(&payload).unwrap_or_else(|e| {
        tracing::warn!("Prose: a copy could not be encoded: {e}");
        Vec::new()
    });
    ProseEvent::Clipboard {
        ticket,
        text,
        html,
        payload: ambre_core::Payload::<ambre_core::ClipboardBytes>::new(bytes),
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

pub(super) fn len_of(block: &ClipBlock) -> Len<DocChar> {
    block.runs.iter().fold(Len::<DocChar>::ZERO, |sum, run| {
        sum + ambre_core::char_len(&run.text).as_axis::<DocChar>()
    })
}
