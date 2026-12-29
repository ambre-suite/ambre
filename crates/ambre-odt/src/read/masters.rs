//! The master pages of the document, and the sections they open
//! (`4-Prose/features/ambre-spec-prose-import-export.md section 3`).
//!
//! OpenDocument has no section break. A paragraph or a table whose style names
//! a master page starts a new page of it, and the pages after it follow.

use std::collections::BTreeMap;

use ambre_core::{Bounded, PrintLength, Pt};
use ambre_docx::WordConstruct;
use ambre_docx::model::{
    Block, BreakKind, Inline, PageNumbering, PageSetup, PageStart, Paragraph, WordDocument,
    WordSection,
};
use ambre_docx::report::Outcome;

use crate::OdtError;
use crate::read::state::{Family, Reader, Scope};
use crate::read::values::page_setup;
use crate::read::{Pictures, points};
use crate::xml::{Element, Ns};

/// What a style says of the page it starts.
#[derive(Clone, Default)]
pub(super) struct Opening {
    /// `style:master-page-name`. An empty name starts no page.
    pub(super) master: Option<String>,
    /// `style:page-number`.
    pub(super) numbers: Option<PageNumbering>,
}

impl Opening {
    pub(super) fn read(style: &Element) -> Self {
        let numbers = ["paragraph-properties", "table-properties"]
            .into_iter()
            .filter_map(|name| style.child(Ns::Style, name))
            .find_map(|properties| properties.attr(Ns::Style, "page-number"));
        Self {
            master: style.attr(Ns::Style, "master-page-name").map(str::to_owned),
            numbers: numbers.map(|number| {
                number
                    .trim()
                    .parse::<i64>()
                    .map_or(PageNumbering::Continue, |start| {
                        PageNumbering::From(Bounded::<PageStart>::saturating_from(start))
                    })
            }),
        }
    }
}

/// A page of a master page started in the body: how many blocks stand before
/// it, its master page and its numbers.
pub(super) struct SectionStart {
    at: usize,
    master: String,
    numbers: PageNumbering,
}

/// The body of a text as it is read: the width of the text of each master
/// page, and the sections met so far.
#[derive(Default)]
pub(super) struct BodyWalk {
    columns: BTreeMap<String, Option<PrintLength<Pt>>>,
    starts: Vec<SectionStart>,
}

/// The page and the two bands of a master page.
#[derive(Default)]
struct Master {
    page: Option<PageSetup>,
    header: Option<Vec<Block>>,
    footer: Option<Vec<Block>>,
}

/// The master pages and the page layouts of a file, by name. A file may name
/// one per section, so neither is looked for along the file.
#[derive(Default)]
struct Pages<'a> {
    first: Option<&'a Element>,
    masters: BTreeMap<&'a str, &'a Element>,
    layouts: BTreeMap<&'a str, &'a Element>,
}

impl<'a> Pages<'a> {
    fn of(styles: Option<&'a Element>) -> Self {
        let mut pages = Self::default();
        for part in styles.into_iter().flat_map(Element::elements) {
            for element in part.elements() {
                let held = if element.is(Ns::Style, "master-page") {
                    pages.first.get_or_insert(element);
                    &mut pages.masters
                } else if element.is(Ns::Style, "page-layout") {
                    &mut pages.layouts
                } else {
                    continue;
                };
                if let Some(name) = element.attr(Ns::Style, "name") {
                    held.entry(name).or_insert(element);
                }
            }
        }
        pages
    }

    /// The page layout `master` names.
    fn layout(&self, master: &Element) -> Option<&'a Element> {
        let name = master.attr(Ns::Style, "page-layout-name")?;
        self.layouts.get(name).copied()
    }

    /// The width of the text of a master page.
    fn text_width(&self, master: &Element) -> Option<PrintLength<Pt>> {
        let page = self
            .layout(master)?
            .child(Ns::Style, "page-layout-properties")
            .and_then(page_setup)?;
        Some(page.text_width())
    }
}

impl Reader {
    /// Read the body `text`, its sections past the first apart, each on the
    /// page of its master page.
    pub(super) fn sections(
        &mut self,
        styles: Option<&Element>,
        text: &Element,
        document: &mut WordDocument,
        pictures: &mut dyn Pictures,
    ) -> Result<(), OdtError> {
        let pages = Pages::of(styles);
        self.column = pages.first.and_then(|first| pages.text_width(first));
        let columns = pages
            .masters
            .iter()
            .map(|(name, master)| ((*name).to_owned(), pages.text_width(master)))
            .collect();
        self.body = Some(BodyWalk {
            columns,
            starts: Vec::new(),
        });
        let mut blocks = Vec::new();
        self.blocks_into(text, &mut Scope::default(), pictures, &mut blocks)?;
        let starts = self.body.take().unwrap_or_default().starts;
        let mut rest = blocks.into_iter();
        let mut taken = 0;
        let mut starts = starts.into_iter().peekable();
        // A master page the first paragraph names is that of the first
        // section, and opens none.
        let first = starts.next_if(|start| start.at == 0);
        let mut texts: Vec<(Option<SectionStart>, Vec<Block>)> = vec![(first, Vec::new())];
        for start in starts {
            if let Some((_, text)) = texts.last_mut() {
                text.extend(rest.by_ref().take(start.at - taken));
            }
            taken = start.at;
            texts.push((Some(start), Vec::new()));
        }
        if let Some((_, text)) = texts.last_mut() {
            text.extend(rest);
        }

        let mut drawn = Master::default();
        let mut drawn_name = None;
        for (at, (start, body)) in texts.into_iter().enumerate() {
            let named = start.as_ref().map(|start| start.master.clone());
            let numbers = start.map_or(PageNumbering::Continue, |start| start.numbers);
            if at == 0 {
                drawn = self.master(&pages, named.as_deref(), pictures)?;
                document.page = drawn.page;
                document.header.clone_from(&drawn.header);
                document.footer.clone_from(&drawn.footer);
                document.body = body;
                // The first section has no number of its own in the model.
                if !matches!(numbers, PageNumbering::Continue)
                    && numbers != PageNumbering::From(Bounded::<PageStart>::of_u16::<1>())
                {
                    self.report
                        .record(WordConstruct::Section, Outcome::Approximated);
                }
                drawn_name = named;
                continue;
            }
            let (mut header, mut footer) = (None, None);
            if named != drawn_name {
                let master = self.master(&pages, named.as_deref(), pictures)?;
                header = changed(&drawn.header, &master.header);
                footer = changed(&drawn.footer, &master.footer);
                drawn = master;
                drawn_name = named;
            }
            document.sections.push(WordSection {
                page: drawn.page,
                header,
                footer,
                numbers,
                body,
            });
        }
        Ok(())
    }

    /// Note the section the paragraph or the table of the style `name`
    /// starts, ahead of the block `at`. Answers whether it starts one.
    pub(super) fn open_section(&mut self, family: Family, name: Option<&str>, at: usize) -> bool {
        if self.body.is_none() {
            return false;
        }
        let chain = self.chain(family, name);
        let master = chain
            .iter()
            .find_map(|def| def.opening.master.clone())
            .filter(|master| !master.is_empty());
        let numbers = chain
            .iter()
            .find_map(|def| def.opening.numbers)
            .unwrap_or_default();
        let (Some(master), Some(body)) = (master, &mut self.body) else {
            return false;
        };
        // A name no master page has starts nothing, as in LibreOffice.
        let Some(column) = body.columns.get(&master) else {
            return false;
        };
        self.column = *column;
        body.starts.push(SectionStart {
            at,
            master,
            numbers,
        });
        true
    }

    /// The page, the header and the footer of the master page `name`, or of
    /// the first one of the file.
    fn master(
        &mut self,
        pages: &Pages<'_>,
        name: Option<&str>,
        pictures: &mut dyn Pictures,
    ) -> Result<Master, OdtError> {
        let named = name.and_then(|name| pages.masters.get(name).copied());
        // A first page of its own gives way to the pages after it, which hold
        // the rest of the section.
        let next = named
            .and_then(|master| master.attr(Ns::Style, "next-style-name"))
            .filter(|next| Some(*next) != name)
            .and_then(|next| pages.masters.get(next).copied());
        if next.is_some() {
            self.report
                .record(WordConstruct::PageBand, Outcome::Dropped);
        }
        let Some(master) = next.or(named).or(pages.first) else {
            return Ok(Master::default());
        };
        let layout = pages.layout(master);
        let mut read = Master {
            page: layout
                .and_then(|l| l.child(Ns::Style, "page-layout-properties"))
                .and_then(page_setup),
            ..Master::default()
        };
        // The body stands inside the header and the footer: Word counts them
        // in the page margin, OpenDocument beside it. A band the master page
        // shows adds its height to its margin, so a page reads as its Word
        // twin does.
        let shown = |name: &str| {
            master.elements().any(|band| {
                band.is(Ns::Style, name) && band.attr(Ns::Style, "display") != Some("false")
            })
        };
        let band_height = |name: &str| {
            layout
                .and_then(|l| l.child(Ns::Style, name))
                .and_then(|band| band.child(Ns::Style, "header-footer-properties"))
                .and_then(|p| {
                    p.attr(Ns::Fo, "min-height")
                        .or_else(|| p.attr(Ns::Svg, "height"))
                })
                .and_then(points)
                .map(|height| PrintLength::new((height.get() * 20.0).round() / 20.0))
        };
        if let Some(page) = read.page.as_mut() {
            if shown("header")
                && let Some(height) = band_height("header-style")
            {
                page.margins.top += height;
            }
            if shown("footer")
                && let Some(height) = band_height("footer-style")
            {
                page.margins.bottom += height;
            }
        }
        for band in master.elements() {
            let shown = band.attr(Ns::Style, "display") != Some("false");
            match band.name() {
                "header" | "footer" if shown => {
                    // The form holds no band, so a style named there alone
                    // stays out of the list.
                    let listed = self.unlisted.clone();
                    self.unlisted.extend([Family::Paragraph, Family::Text]);
                    let blocks = self.blocks(band, &mut Scope::default(), pictures);
                    self.unlisted = listed;
                    let blocks = blocks?;
                    if band.name() == "header" {
                        read.header = Some(blocks);
                    } else {
                        read.footer = Some(blocks);
                    }
                }
                "header-left" | "footer-left" | "header-first" | "footer-first" if shown => {
                    self.report
                        .record(WordConstruct::PageBand, Outcome::Dropped);
                }
                _ => {}
            }
        }
        Ok(read)
    }
}

/// The band of a section as the model holds it: `None` for the one of the
/// section before. A section that shows none after one that did holds an empty
/// one.
fn changed(before: &Option<Vec<Block>>, now: &Option<Vec<Block>>) -> Option<Vec<Block>> {
    (before != now).then(|| {
        now.clone()
            .unwrap_or_else(|| vec![Block::Paragraph(Paragraph::default())])
    })
}

/// Take off the page break ahead of a paragraph that starts a section: the
/// section starts the page.
pub(super) fn without_break(paragraph: &mut Paragraph) {
    if let Some(Inline::Break(BreakKind::Page | BreakKind::Column)) = paragraph.inlines.first() {
        paragraph.inlines.remove(0);
    }
}
