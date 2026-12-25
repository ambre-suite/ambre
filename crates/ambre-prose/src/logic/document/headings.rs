//! The headings of the document, as the navigation list shows them
//! (`features/ambre-spec-prose-headings.md section 3`).
//!
//! Nothing here writes, and the document holds no list. The headings are read
//! again at each pause of the author, never on the path of a keystroke
//! (`PROSE-FEAT-463`).

use loro::{LoroDoc, LoroTree, TreeID};

use crate::logic::Roots;
use crate::logic::document::{
    self, Live,
    numbering::{self, Place},
};
use crate::logic::outcome::block_id;
use crate::message::HeadingEntry;

/// Every heading of the body that holds text, in document order
/// (`PROSE-FEAT-461`).
///
/// A document without the tree holds none, and the read attaches nothing
/// (`PROSE-142`).
#[must_use]
pub fn list(document: &LoroDoc, roots: &Roots) -> Vec<HeadingEntry> {
    let Some(tree) = document::blocks_read(document, roots) else {
        return Vec::new();
    };
    numbering::numbered(&tree)
        .into_iter()
        .filter_map(|heading| {
            let id = heading.place.block.id();
            Some(HeadingEntry {
                block_id: block_id(id),
                placed: block_id(placed(&tree, heading.place)?.id()),
                level: heading.level,
                number: heading.number,
                text: title(document, &id)?,
            })
        })
        .collect()
}

/// The block a layout places for a heading: its outermost table, else the
/// heading itself. `None` in a band or a note, which is no part of the flow.
fn placed(tree: &LoroTree, heading: Place) -> Option<Live> {
    (!document::is_aside(tree, &heading.root.id()))
        .then_some(heading.table.unwrap_or(heading.block))
}

/// The text of a heading on one line, without the characters its anchors
/// occupy. `None` when nothing is left to read.
fn title(document: &LoroDoc, heading: &TreeID) -> Option<String> {
    let text = document::get_block_text(document, heading)
        .to_string()
        .replace(document::CARRIER, "");
    let words: Vec<&str> = text.split_whitespace().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// The unit tests of the `headings` module.
#[cfg(test)]
#[path = "headings_tests.rs"]
mod tests;
