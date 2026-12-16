//! What the round-trip tests of the codec share.

#![allow(dead_code, reason = "each test file uses its own share of the helpers")]

use ambre_docx::model::{Block, Inline, Paragraph, RunFormat, WordDocument};

/// The document with no style: no style part, no defaults, and no style a
/// paragraph or a run names. The writer writes the styles of its roles, which
/// the reader reads back; this property is about the rest of the model.
pub fn styleless(mut document: WordDocument) -> WordDocument {
    fn clear(blocks: &mut [Block]) {
        for block in blocks {
            match block {
                Block::Paragraph(paragraph) => one(paragraph),
                Block::Table(table) => {
                    for cell in table.rows.iter_mut().flat_map(|row| row.cells.iter_mut()) {
                        clear(&mut cell.blocks);
                    }
                }
            }
        }
    }
    fn one(paragraph: &mut Paragraph) {
        paragraph.style = None;
        for inline in &mut paragraph.inlines {
            match inline {
                Inline::Run(run) => run.style = None,
                Inline::Link(link) => link.runs.iter_mut().for_each(|run| run.style = None),
                _ => {}
            }
        }
    }
    document.styles.clear();
    document.default_run = RunFormat::default();
    document.default_paragraph = ambre_docx::model::ParagraphFormat::default();
    clear(&mut document.body);
    document.header.iter_mut().for_each(|band| clear(band));
    document.footer.iter_mut().for_each(|band| clear(band));
    for note in document
        .footnotes
        .iter_mut()
        .chain(document.endnotes.iter_mut())
    {
        clear(&mut note.blocks);
    }
    for comment in &mut document.comments {
        comment.paragraphs.iter_mut().for_each(one);
    }
    document
}

/// Whether every style of `before`, and its defaults, read back unchanged in
/// `after`, the writer's own styles beside them (`PROSE-IO-133`).
pub fn keeps_styles(before: &WordDocument, after: &WordDocument) -> bool {
    if before.styles.is_empty() {
        return true;
    }
    before.default_run == after.default_run
        && before.default_paragraph == after.default_paragraph
        && before
            .styles
            .iter()
            .all(|style| after.styles.contains(style))
}
