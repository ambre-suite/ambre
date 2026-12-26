//! The table of contents, read off the headings and a layout
//! (`features/ambre-spec-prose-table-of-contents.md section 3`).
//!
//! Nothing here writes. The document holds the two settings of the block and
//! no entry (`PROSE-FEAT-113`). Every entry is a heading, read again on every
//! layout, so it cannot drift from the heading it names (`PROSE-FEAT-003`).
//!
//! The page an entry shows is a fact about one layout (`PROSE-FEAT-060`). The
//! block is itself on a page, so its height moves the pages it lists. The
//! paginator settles the two in a bounded pass (`PROSE-019`).

use ambre_core::Ordinal;
use std::collections::HashMap;

use loro::{LoroDoc, LoroTree, TreeID, TreeParentId};

use crate::logic::Roots;
use crate::logic::document;
use crate::logic::document::numbering;
use crate::logic::layout::place::BlockLayout;
use crate::logic::outcome::block_id;
use crate::message::{BlockType, Page, TableOfContents, TocEntry};

/// The entries one table of contents lists (`PROSE-FEAT-003`).
///
/// Every heading no deeper than the block's depth, in document order, reading
/// its own text (`PROSE-FEAT-061`). The heading number is present only while
/// the block is numbered (`PROSE-FEAT-062`). `pages` maps a heading to the page
/// it starts on. A heading it does not name shows no page.
/// `None` when `toc` names no live table of contents.
#[must_use]
pub fn build(
    document: &LoroDoc,
    tree: &LoroTree,
    toc: &TreeID,
    pages: &HashMap<TreeID, Ordinal<Page>>,
) -> Option<TableOfContents> {
    let document::TocSettings {
        max_level,
        numbered,
    } = document::toc_settings(tree, toc)?;
    let entries = numbering::heading_numbers(tree)
        .into_iter()
        .filter_map(|(heading, number)| {
            let level = document::heading_level_of(tree, &heading)?.clamped();
            (level <= max_level).then(|| TocEntry {
                block_id: block_id(heading),
                level,
                text: document::get_block_text(document, &heading).to_string(),
                heading_number: numbered.is_numbered().then_some(number),
                page: pages.get(&heading).copied(),
            })
        })
        .collect();
    Some(TableOfContents {
        entries,
        max_level,
        numbered,
    })
}

/// Every table of contents of the document, in tree order, with the entries
/// it lists against `blocks`, the placed blocks of a layout.
///
/// A document without the tree holds none, and the read attaches nothing
/// (`PROSE-142`).
#[must_use]
pub(crate) fn all(
    document: &LoroDoc,
    roots: &Roots,
    blocks: &[BlockLayout],
) -> Vec<(TreeID, TableOfContents)> {
    let Some(tree) = document::blocks_read(document, roots) else {
        return Vec::new();
    };
    let pages = heading_pages(&tree, blocks);
    tree.nodes()
        .into_iter()
        .filter(|id| document::block_type_of(&tree, id) == Some(BlockType::Toc))
        .filter_map(|id| Some((id, build(document, &tree, &id, &pages)?)))
        .collect()
}

/// The entries the table of contents `toc` lists against `blocks`, or `None`
/// when `toc` names none. A document without the tree reads `None`, and the
/// read attaches nothing (`PROSE-142`).
#[must_use]
pub(crate) fn one(
    document: &LoroDoc,
    roots: &Roots,
    blocks: &[BlockLayout],
    toc: &TreeID,
) -> Option<TableOfContents> {
    let tree = document::blocks_read(document, roots)?;
    build(document, &tree, toc, &heading_pages(&tree, blocks))
}

/// The page every heading starts on in a layout (`PROSE-FEAT-060`).
///
/// A heading placed as a block of its own reads its own page. One inside a
/// table cell is not a placed block, so it reads the page its table starts on.
#[must_use]
pub fn heading_pages(tree: &LoroTree, blocks: &[BlockLayout]) -> HashMap<TreeID, Ordinal<Page>> {
    let placed: HashMap<TreeID, Ordinal<Page>> = blocks
        .iter()
        .map(|block| (block.block_id, block.page_start.number()))
        .collect();
    let mut pages = HashMap::new();
    for (heading, _) in numbering::heading_numbers(tree) {
        let mut current = heading;
        loop {
            if let Some(page) = placed.get(&current) {
                pages.insert(heading, *page);
                break;
            }
            match tree.parent(current) {
                Some(TreeParentId::Node(parent)) => current = parent,
                _ => break,
            }
        }
    }
    pages
}

/// What sets an entry in, once for each level under the first. The spaces do
/// not break, so an entry never starts on an empty line.
const LEVEL_INDENT: &str = "\u{a0}\u{a0}\u{a0}\u{a0}";

/// The text a table of contents is measured on: one line per entry, set in by
/// its level. A line holds the heading number, the heading's text and the page.
///
/// A tab leads to the page, and the layout ends it at the right edge
/// (`PROSE-UI-680`). Right-to-left text takes no tab stop, so a space stands
/// there instead. A line end or a tab of a heading reads as a space: an entry
/// is one line.
///
/// It is what the block paints, so its height is the block's height. And a
/// page number that grows a digit may wrap a line (`PROSE-019`).
#[must_use]
pub fn lines(toc: &TableOfContents) -> String {
    let mut out = String::new();
    let right_to_left = |entry: &TocEntry| {
        entry
            .text
            .chars()
            .any(crate::logic::layout::measure::right_to_left)
    };
    let to_page = if toc.entries.iter().any(right_to_left) {
        ' '
    } else {
        '\t'
    };
    for (index, entry) in toc.entries.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        for _ in 1..entry.level.get() {
            out.push_str(LEVEL_INDENT);
        }
        if let Some(number) = &entry.heading_number {
            out.push_str(&number.to_string());
            out.push(' ');
        }
        out.extend(entry.text.chars().map(|c| match c {
            '\n' | '\t' => ' ',
            other => other,
        }));
        if let Some(page) = entry.page {
            out.push(to_page);
            out.push_str(&page.to_string());
        }
    }
    out
}
