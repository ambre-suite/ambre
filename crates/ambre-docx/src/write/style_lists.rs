//! The numbering a paragraph style gives its paragraphs: one list for each
//! numbered style, numbered past every list a paragraph names.

use std::collections::BTreeMap;

use crate::model::{Block, ListInstance, Paragraph, WordDocument, WordId};
use crate::write::context::ListLevels;

/// The list each numbered style names, by `w:styleId`.
pub(super) type StyleLists = BTreeMap<String, WordId<ListInstance>>;

/// The list of each numbered style of `document`, and the levels each list
/// defines: its first level shows the kind of the style.
pub(super) fn style_lists(
    document: &WordDocument,
) -> (StyleLists, BTreeMap<WordId<ListInstance>, ListLevels>) {
    let mut next = last_list(document).map_or(1, |last| last.get().saturating_add(1));
    let mut named = StyleLists::new();
    let mut defined = BTreeMap::new();
    for style in &document.styles {
        let Some(kind) = style.numbering else {
            continue;
        };
        let id = WordId::new(next);
        next = next.saturating_add(1);
        let mut levels: ListLevels = [None; 9];
        if let Some(first) = levels.first_mut() {
            *first = Some((kind, None));
        }
        named.insert(style.id.clone(), id);
        defined.insert(id, levels);
    }
    (named, defined)
}

/// The highest list id a paragraph of `document` names.
fn last_list(document: &WordDocument) -> Option<WordId<ListInstance>> {
    fn walk(blocks: &[Block], last: &mut Option<WordId<ListInstance>>) {
        for block in blocks {
            match block {
                Block::Paragraph(paragraph) => one(paragraph, last),
                Block::Table(table) => {
                    for cell in table.rows.iter().flat_map(|row| &row.cells) {
                        walk(&cell.blocks, last);
                    }
                }
            }
        }
    }
    fn one(paragraph: &Paragraph, last: &mut Option<WordId<ListInstance>>) {
        if let Some(list) = paragraph.list {
            *last = Some(last.map_or(list.list, |held| held.max(list.list)));
        }
    }
    let mut last = None;
    walk(&document.body, &mut last);
    for band in [&document.header, &document.footer].into_iter().flatten() {
        walk(band, &mut last);
    }
    for note in document.footnotes.iter().chain(&document.endnotes) {
        walk(&note.blocks, &mut last);
    }
    for paragraph in document.comments.iter().flat_map(|c| &c.paragraphs) {
        one(paragraph, &mut last);
    }
    last
}
