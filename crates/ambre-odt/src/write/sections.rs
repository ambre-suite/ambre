//! The master page of each section
//! (`4-Prose/features/ambre-spec-prose-import-export.md section 3`).
//!
//! OpenDocument has no section break. The first paragraph or the first table
//! of a section names a master page, which starts a new page.

use ambre_docx::model::{Block, BreakKind, Inline, PageNumbering, PageSetup, WordDocument};
use ambre_docx::section::{carrier, is_carrier};

use crate::write::state::Writer;
use crate::xml::XmlWriter;

/// The section a paragraph or a table starts: its master page, and how it
/// numbers its pages.
#[derive(Clone, PartialEq)]
pub(super) struct Opening {
    pub(super) master: String,
    numbers: PageNumbering,
}

impl Opening {
    /// The value of `style:page-number`.
    pub(super) fn number(&self) -> String {
        match self.numbers {
            PageNumbering::Continue => "auto".to_owned(),
            PageNumbering::From(start) => start.get().to_string(),
        }
    }
}

/// The name of the master page of the section `at`, the first at zero. Every
/// text has the first one, which LibreOffice takes as its default.
fn master_name(at: usize) -> String {
    match at {
        0 => "Standard".to_owned(),
        _ => format!("Section{}", at + 1),
    }
}

/// The name of the page layout of the section `at`.
pub(super) fn layout_name(at: usize) -> String {
    format!("pm{}", at + 1)
}

/// Write the text of each section, each later one opened by its first block.
pub(super) fn body(writer: &mut Writer<'_>, document: &WordDocument) {
    writer.blocks(&document.body);
    for (at, section) in document.sections.iter().enumerate() {
        writer.close_insertion();
        writer.opening = Some(Opening {
            master: master_name(at + 1),
            numbers: section.numbers,
        });
        // A section of no text, and one whose text starts on a page break of
        // its own, take a paragraph more. The first block has one page to
        // start, and cannot start two.
        let opens = match section.body.first() {
            Some(Block::Paragraph(first)) => {
                !is_carrier(first)
                    && !matches!(
                        first.inlines.first(),
                        Some(Inline::Break(BreakKind::Page | BreakKind::Column))
                    )
            }
            Some(Block::Table(_)) => true,
            None => false,
        };
        if !opens {
            writer.paragraph(&carrier());
        }
        writer.blocks(&section.body);
    }
}

/// The master page of one section: its page, and its two bands as XML.
pub(super) struct Master {
    pub(super) page: Option<PageSetup>,
    header: Option<String>,
    footer: Option<String>,
}

/// Whether a band shows nothing.
fn is_blank(blocks: &[Block]) -> bool {
    blocks
        .iter()
        .all(|block| matches!(block, Block::Paragraph(line) if line.inlines.is_empty()))
}

/// The master page of each section, a band it takes from the section before
/// written again.
pub(super) fn masters(writer: &mut Writer<'_>, document: &WordDocument) -> Vec<Master> {
    let mut band = |blocks: &[Block]| {
        writer.blocks(blocks);
        writer.close_insertion();
        std::mem::take(&mut writer.out)
    };
    let mut masters = vec![Master {
        page: document.page,
        header: document.header.as_deref().map(&mut band),
        footer: document.footer.as_deref().map(&mut band),
    }];
    for section in &document.sections {
        let (header, footer) = masters
            .last()
            .map(|before| (before.header.clone(), before.footer.clone()))
            .unwrap_or_default();
        // A section that shows no band has none on its master page. An empty
        // one would take the height of a line.
        let mut own = |blocks: &Option<Vec<Block>>, before: Option<String>| match blocks {
            Some(blocks) => (!is_blank(blocks)).then(|| band(blocks)),
            None => before,
        };
        masters.push(Master {
            page: section.page,
            header: own(&section.header, header),
            footer: own(&section.footer, footer),
        });
    }
    masters
}

impl Master {
    /// Write the master page of the section `at`.
    pub(super) fn write(&self, xml: &mut XmlWriter, at: usize) {
        xml.open(
            "style:master-page",
            &[
                ("style:name", &master_name(at)),
                ("style:page-layout-name", &layout_name(at)),
            ],
        );
        for (tag, band) in [
            ("style:header", &self.header),
            ("style:footer", &self.footer),
        ] {
            if let Some(band) = band {
                xml.open(tag, &[]);
                xml.raw(band);
                xml.close(tag);
            }
        }
        xml.close("style:master-page");
    }
}
