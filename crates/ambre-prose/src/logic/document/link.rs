//! The links of the document as the view lists them
//! (`features/ambre-spec-prose-selection.md section 2`).
//!
//! A link is the `a` mark over a run of text, its value the target. The view
//! reads the list to show the link cursor and to follow a target; nothing in
//! it writes to the document.

use crate::message::DocChar;
use ambre_core::index::Pos;
use loro::{LoroDoc, LoroValue, TextDelta};

use crate::logic::Roots;
use crate::logic::document;
use crate::logic::document::comment::text_blocks;
use crate::logic::document::mark::MarkRoot;
use crate::logic::outcome::block_id;
use crate::message::LinkSpan;
use ambre_core::crdt::CrdtName as _;

/// Every run of a link mark, in document order. Two runs side by side with
/// one target read as one link. A document without the tree holds no link,
/// and the read attaches nothing (`PROSE-142`).
#[must_use]
pub fn links(document: &LoroDoc, roots: &Roots) -> Vec<LinkSpan> {
    let mut out: Vec<LinkSpan> = Vec::new();
    for id in text_blocks(document, roots) {
        let block = block_id(id);
        let mut offset = Pos::<DocChar>::ZERO;
        for delta in document::get_block_text(document, &id).to_delta() {
            let TextDelta::Insert { insert, attributes } = delta else {
                continue;
            };
            let length = ambre_core::char_len(&insert).as_axis::<DocChar>();
            let end = offset + length;
            let url = attributes
                .as_ref()
                .and_then(|attributes| attributes.get(MarkRoot::Link.as_str()))
                .and_then(|value| match value {
                    LoroValue::String(url) if !url.is_empty() => {
                        Some(ambre_core::LinkUrl::new(url.to_string()))
                    }
                    _ => None,
                });
            if let Some(url) = url {
                match out.last_mut() {
                    Some(last)
                        if last.block_id == block && last.end == offset && last.url == url =>
                    {
                        last.end = end;
                    }
                    _ => out.push(LinkSpan {
                        block_id: block,
                        start: offset,
                        end,
                        url,
                    }),
                }
            }
            offset = end;
        }
    }
    out
}

// The rule a link must pass to reach the host lives with the form. The
// Markdown writer of the markup module thus reads the same one.
pub use ambre_prose_form::link::{HREF_MAX, openable, within_href_max};

/// The unit tests of the `link` module.
#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
