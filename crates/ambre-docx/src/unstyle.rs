//! The model without the styles of its file.

use crate::model::{Block, Inline, Paragraph, ParagraphFormat, RunFormat, WordDocument};

impl WordDocument {
    /// The same document with no style of its own: no style, no defaults,
    /// and no style a paragraph or a run names. A format that holds no
    /// named style reads as this document of the same source.
    #[must_use]
    pub fn without_styles(mut self) -> Self {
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
        self.styles.clear();
        self.default_run = RunFormat::default();
        self.default_paragraph = ParagraphFormat::default();
        clear(&mut self.body);
        self.header.iter_mut().for_each(|band| clear(band));
        self.footer.iter_mut().for_each(|band| clear(band));
        for note in self.footnotes.iter_mut().chain(self.endnotes.iter_mut()) {
            clear(&mut note.blocks);
        }
        for comment in &mut self.comments {
            comment.paragraphs.iter_mut().for_each(one);
        }
        self
    }
}
