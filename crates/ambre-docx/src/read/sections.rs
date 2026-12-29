//! The sections of the body: the settings each one ends on, and the header
//! and the footer it draws (`ambre-spec-prose-import-export.md section 3`).
//!
//! Word writes the settings of a section in its last paragraph, and those of
//! the last section at the end of the body. A section that names no header
//! draws the one of the section before.

use std::collections::BTreeMap;

use ambre_core::{Bounded, Count, Octets, PrintLength, Pt};

use crate::construct::WordConstruct;
use crate::model::{Block, PageNumbering, PageSetup, PageStart, WordDocument, WordSection};
use crate::opc::{Package, PartName};
use crate::read::package::PartContext;
use crate::read::state::Reader;
use crate::read::values::{page_setup, twips};
use crate::report::Outcome;
use crate::xml::{Element, Ns};
use crate::{DocxError, rel};

/// The most bytes of the headers and the footers a file may repeat. Each
/// section may name one again, so a small file could ask for a large copy per
/// section. Past the bound a section draws the band of the one before.
const MAX_REPEATED_BANDS: Count<Octets> = Count::<Octets>::new(4 * 1024 * 1024);

/// A section break met in the body: how many blocks stand before it, and the
/// settings of the section it ends.
pub(super) struct SectionEnd {
    pub(super) at: usize,
    pub(super) settings: Element,
}

/// The header part and the footer part a section draws.
#[derive(Clone, Default, PartialEq)]
struct BandParts {
    header: Option<PartName>,
    footer: Option<PartName>,
}

/// The blocks of each band read so far, and the bytes read again.
#[derive(Default)]
struct BandCache {
    held: BTreeMap<PartName, (Vec<Block>, Count<Octets>)>,
    repeated: Count<Octets>,
}

/// The settings of each section of `body`, in order.
fn settings_of<'a>(element: &'a Element, out: &mut Vec<&'a Element>) {
    for child in element.elements() {
        match child.name() {
            "p" => out.extend(
                child
                    .child(Ns::W, "pPr")
                    .and_then(|p| p.child(Ns::W, "sectPr")),
            ),
            "sdt" | "sdtContent" | "customXml" => settings_of(child, out),
            _ => {}
        }
    }
}

/// The width of the text of each section of `body`, the first one last.
/// A picture beside the text stands on the width of its own section.
pub(super) fn columns(body: &Element) -> Vec<Option<PrintLength<Pt>>> {
    let mut settings = Vec::new();
    settings_of(body, &mut settings);
    settings.extend(body.child(Ns::W, "sectPr"));
    settings
        .into_iter()
        .rev()
        .map(|settings| page_setup(settings).map(|page| page.text_width()))
        .collect()
}

/// Whether a section starts on the page the one before ends on. Word starts a
/// new page all the same when the sheet changes.
fn continues(settings: &Element, before: &Element) -> bool {
    let sheet = |settings: &Element| {
        page_setup(settings).map(|page| (page.width, page.height, page.orientation))
    };
    settings
        .child(Ns::W, "type")
        .and_then(|kind| kind.w_attr("val"))
        == Some("continuous")
        && sheet(settings) == sheet(before)
}

/// Whether a section starts on the next page of any side, as Prose starts
/// one.
fn starts_on_any_page(settings: &Element) -> bool {
    !matches!(
        settings
            .child(Ns::W, "type")
            .and_then(|kind| kind.w_attr("val")),
        Some("oddPage" | "evenPage" | "nextColumn")
    )
}

impl Reader {
    /// Part `blocks` at each of `ends` and give each section its settings.
    /// `last` holds those of the last one.
    pub(super) fn sections(
        &mut self,
        package: &mut Package<'_>,
        context: &PartContext,
        document: &mut WordDocument,
        blocks: Vec<Block>,
        ends: Vec<SectionEnd>,
        last: Option<&Element>,
    ) -> Result<(), DocxError> {
        let mut texts = Vec::with_capacity(ends.len() + 1);
        let mut rest = blocks.into_iter();
        let mut taken = 0;
        for end in &ends {
            texts.push(rest.by_ref().take(end.at - taken).collect::<Vec<_>>());
            taken = end.at;
        }
        texts.push(rest.collect());
        let settings: Vec<Option<&Element>> = ends
            .iter()
            .map(|end| Some(&end.settings))
            .chain(std::iter::once(last))
            .collect();

        let mut cache = BandCache::default();
        // The parts the section before names, and those the last section kept
        // draws, with their blocks.
        let mut named = BandParts::default();
        let mut drawn = BandParts::default();
        let mut bands: (Option<Vec<Block>>, Option<Vec<Block>>) = (None, None);
        let mut before: Option<&Element> = None;
        for (at, (text, settings)) in texts.into_iter().zip(settings).enumerate() {
            let Some(settings) = settings else {
                // A body of no settings at all is one section of no page.
                push_text(document, text);
                continue;
            };
            named = self.named_bands(context, settings, named);
            if before.is_some_and(|before| continues(settings, before)) {
                self.approximate_section();
                push_text(document, text);
                continue;
            }
            before = Some(settings);
            let header = self.changed(package, &mut cache, &named.header, &drawn.header)?;
            let footer = self.changed(package, &mut cache, &named.footer, &drawn.footer)?;
            drawn.clone_from(&named);
            if header.is_some() {
                bands.0.clone_from(&header);
            }
            if footer.is_some() {
                bands.1.clone_from(&footer);
            }
            let page =
                page_setup(settings).map(|page| pushed_margins(document, page, settings, &bands));
            let numbers = self.numbers(settings);
            if at == 0 {
                document.page = page;
                document.header = header;
                document.footer = footer;
                document.body = text;
                // The first section has no number of its own in the model.
                if !matches!(numbers, PageNumbering::Continue)
                    && numbers != PageNumbering::From(Bounded::<PageStart>::of_u16::<1>())
                {
                    self.approximate_section();
                }
            } else {
                if !starts_on_any_page(settings) {
                    self.approximate_section();
                }
                document.sections.push(WordSection {
                    page,
                    header,
                    footer,
                    numbers,
                    body: text,
                });
            }
        }
        Ok(())
    }

    fn approximate_section(&mut self) {
        self.report
            .record(WordConstruct::Section, Outcome::Approximated);
    }

    /// The parts a section draws: those it names, over those of the section
    /// before.
    fn named_bands(
        &mut self,
        context: &PartContext,
        settings: &Element,
        mut named: BandParts,
    ) -> BandParts {
        for reference in settings.elements() {
            let (kind, slot) = match reference.name() {
                "headerReference" => (rel::HEADER, &mut named.header),
                "footerReference" => (rel::FOOTER, &mut named.footer),
                _ => continue,
            };
            if !matches!(reference.w_attr("type"), None | Some("default")) {
                self.report
                    .record(WordConstruct::PageBand, Outcome::Dropped);
                continue;
            }
            if let Some(part) = reference
                .attr(Ns::R, "id")
                .and_then(|id| context.part(id, kind))
            {
                *slot = Some(part);
            }
        }
        named
    }

    /// The blocks of the band `named`, when it is not the one `drawn` so far.
    fn changed(
        &mut self,
        package: &mut Package<'_>,
        cache: &mut BandCache,
        named: &Option<PartName>,
        drawn: &Option<PartName>,
    ) -> Result<Option<Vec<Block>>, DocxError> {
        let Some(part) = named.as_ref().filter(|_| named != drawn) else {
            return Ok(None);
        };
        if let Some((blocks, bytes)) = cache.held.get(part) {
            let repeated = cache.repeated.plus(*bytes);
            if repeated > MAX_REPEATED_BANDS {
                self.report
                    .record(WordConstruct::Section, Outcome::Approximated);
                return Ok(None);
            }
            cache.repeated = repeated;
            return Ok(Some(blocks.clone()));
        }
        let bytes = package.part(part)?.map_or(Count::ZERO, |bytes| bytes.len());
        let blocks = self.part_blocks(package, part)?;
        cache.held.insert(part.clone(), (blocks.clone(), bytes));
        Ok(Some(blocks))
    }

    /// How the section numbers its pages. The model holds plain digits, so a
    /// section of another numbering is approximated.
    fn numbers(&mut self, settings: &Element) -> PageNumbering {
        let Some(numbers) = settings.child(Ns::W, "pgNumType") else {
            return PageNumbering::Continue;
        };
        if !matches!(numbers.w_attr("fmt"), None | Some("decimal")) {
            self.approximate_section();
        }
        numbers
            .w_attr("start")
            .and_then(|start| start.trim().parse::<i64>().ok())
            .map_or(PageNumbering::Continue, |start| {
                PageNumbering::From(Bounded::<PageStart>::saturating_from(start))
            })
    }
}

/// Put `text` at the end of the section read last, or of the first one.
fn push_text(document: &mut WordDocument, text: Vec<Block>) {
    match document.sections.last_mut() {
        Some(section) => section.body.extend(text),
        None => document.body.extend(text),
    }
}

/// Count in the margins the bands that reach past them, as Word ends the
/// body short of its header and its footer (`ambre-spec-prose-import-export.md section 3`).
fn pushed_margins(
    document: &WordDocument,
    mut page: PageSetup,
    settings: &Element,
    bands: &(Option<Vec<Block>>, Option<Vec<Block>>),
) -> PageSetup {
    // How far the band reaches from the edge of the paper. A margin of the
    // file is a whole number of twips, and so is the one written back.
    let reach = |edge: &str, band: &Option<Vec<Block>>| {
        let edge = settings
            .child(Ns::W, "pgMar")
            .and_then(|margins| twips(margins.w_attr(edge)))?;
        let height = crate::bands::band_height(document, band.as_deref()?);
        let reach = (edge + height).get();
        Some(PrintLength::<Pt>::new((reach * 20.0).round() / 20.0))
    };
    if let Some(reach) = reach("header", &bands.0) {
        page.margins.top = page.margins.top.max(reach);
    }
    if let Some(reach) = reach("footer", &bands.1) {
        page.margins.bottom = page.margins.bottom.max(reach);
    }
    page
}
