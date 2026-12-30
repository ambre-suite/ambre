//! The parts of a layout: the pages each section break opens
//! (`features/ambre-spec-prose-sections.md section 3`).
//!
//! A part has a sheet, four bands and page numbers of its own. The text of a
//! part breaks at the width of its sheet, so the parts are read before the
//! first block is measured. Their first pages are known once every block is
//! placed.

use super::band_heights::BandHeights;
use super::geometry::PageBox;
use super::measure::Measurer;
use super::place::{BlockLayout, Placement};
use super::ref_texts::RefTexts;
use super::reflow::Sheet;
use crate::logic::Roots;
use crate::logic::document;
use crate::message::{BlockType, Page, PageNumbering};
use ambre_core::index::Pos;
use ambre_core::{Doc, Px, Rank};
use loro::{LoroDoc, LoroTree, TreeID, TreeParentId};
use std::collections::HashMap;
use std::sync::Arc;

/// The pages of one part, as the layout placed them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartLayout {
    /// The section break that opens the part, `None` for the first one.
    pub opened_by: Option<TreeID>,
    /// The first page of the part.
    pub first: Pos<Page>,
    /// The number a reader sees on that page.
    pub number: Rank<Page>,
    /// The sheet of every page of the part, its margins and its content.
    pub sheet: PageBox,
    pub header_height: Px<Doc>,
    pub header_first_height: Px<Doc>,
    pub footer_height: Px<Doc>,
    pub footer_first_height: Px<Doc>,
    /// The bands the part draws, as the document held them.
    pub bands: document::Bands,
}

/// The part of a document with no page yet: its first page will be page one.
impl Default for PartLayout {
    fn default() -> Self {
        Self {
            opened_by: None,
            first: Pos::<Page>::ZERO,
            number: Rank::<Page>::FIRST.next(),
            sheet: PageBox::default(),
            header_height: Px::<Doc>::ZERO,
            header_first_height: Px::<Doc>::ZERO,
            footer_height: Px::<Doc>::ZERO,
            footer_first_height: Px::<Doc>::ZERO,
            bands: document::Bands::default(),
        }
    }
}

impl PartLayout {
    /// A first part on `sheet`, with no band.
    #[must_use]
    pub fn on(sheet: PageBox) -> Self {
        Self {
            sheet,
            ..Self::default()
        }
    }

    /// Whether `page` is the first page of the part and has bands of its own.
    #[must_use]
    pub fn draws_first(&self, page: Pos<Page>) -> bool {
        page == self.first && self.bands.different_first_page.has_own()
    }

    /// The header and the footer drawn on `page` of this part, each with
    /// its block and its alignment (`PROSE-FEAT-169`, `PROSE-UI-133`,
    /// `PROSE-FEAT-285`). `None` for a hidden side.
    #[must_use]
    pub fn bands_on_page(
        &self,
        page: Pos<Page>,
    ) -> (Option<document::Band>, Option<document::Band>) {
        self.bands
            .on_page(Pos::<Page>::ZERO + page.len_from(self.first))
    }

    /// Where the body starts on a sheet, below the taller header. Every page
    /// of a part gets the same body, so each starts it at the same height.
    #[must_use]
    pub fn body_top(&self) -> Px<Doc> {
        self.sheet.margin_top + self.header_height.max(self.header_first_height)
    }

    /// The height left for body content on a page, both bands deducted.
    #[must_use]
    pub fn body_height(&self) -> Px<Doc> {
        let header = self.header_height.max(self.header_first_height);
        let footer = self.footer_height.max(self.footer_first_height);
        (self.sheet.content_height - header - footer).max(Px::<Doc>::ZERO)
    }

    /// The number a reader sees on `page` of this part.
    #[must_use]
    pub fn number_of(&self, page: Pos<Page>) -> Rank<Page> {
        let into = page.len_from(self.first).get();
        Rank::<Page>::new(self.number.get().saturating_add(into))
    }
}

/// What one part is laid out with, before a block is placed.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PartPlan {
    pub(crate) opened_by: Option<TreeID>,
    pub(crate) sheet: PageBox,
    pub(crate) bands: BandHeights,
    pub(crate) numbers: PageNumbering,
}

impl PartPlan {
    /// The height a page of the part leaves to its text.
    pub(crate) fn body_height(&self) -> Px<Doc> {
        self.bands.body_height(&self.sheet)
    }

    /// The part placed, from the page `first` numbered `number`.
    fn placed(&self, first: Pos<Page>, number: Rank<Page>) -> PartLayout {
        let mut part = PartLayout {
            opened_by: self.opened_by,
            first,
            number,
            ..PartLayout::on(self.sheet)
        };
        self.bands.stamp(&mut part);
        part
    }
}

/// The least of `widths`, zero for none.
pub(super) fn narrowest(widths: impl Iterator<Item = Px<Doc>>) -> Px<Doc> {
    widths.reduce(Px::min).unwrap_or(Px::<Doc>::ZERO)
}

/// The parts one layout is placed on. A document always holds one.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Parts {
    pub(crate) first: PartPlan,
    later: Vec<PartPlan>,
    /// The sections the parts were read from.
    pub(crate) sections: Arc<[document::section::Section]>,
    /// The width of the narrowest page a print draws.
    pub(crate) printed_width: Px<Doc>,
}

impl Parts {
    /// Every part of the document on pages, or its one flow. A flow has no
    /// page, so it has one part and draws no band (`PROSE-UI-354`). `breaks`
    /// are the root blocks that may be a section break, in the order of the
    /// text.
    pub(crate) fn read(
        measurer: &mut Measurer,
        (document, roots, refs): (&LoroDoc, &Roots, &RefTexts),
        sheet: Sheet,
        breaks: impl IntoIterator<Item = TreeID>,
    ) -> Self {
        let sections = document::section::sections_opened(document, roots, breaks);
        let sections: Arc<[_]> = sections.into();
        let printed_width = narrowest(
            sections
                .iter()
                .map(|section| PageBox::from_mm(section.page).page_width),
        );
        if let Sheet::Flow(width) = sheet {
            let format = document::read_page_format(document, roots);
            return Self {
                first: PartPlan {
                    sheet: PageBox::flow(width, format),
                    ..PartPlan::default()
                },
                later: Vec::new(),
                sections,
                printed_width,
            };
        }
        let mut plans = sections.iter().map(|section| {
            let sheet = PageBox::from_mm(section.page);
            PartPlan {
                opened_by: section.opened_by,
                sheet,
                bands: BandHeights::measure(
                    measurer,
                    (document, roots, refs),
                    section.bands,
                    sheet.content_width,
                ),
                numbers: section.numbers,
            }
        });
        Self {
            first: plans.next().unwrap_or_default(),
            later: plans.collect(),
            sections: Arc::clone(&sections),
            printed_width,
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &PartPlan> {
        std::iter::once(&self.first).chain(&self.later)
    }

    /// The part the section break `id` opens.
    pub(crate) fn opened_by(&self, id: &TreeID) -> Option<&PartPlan> {
        self.later.iter().find(|part| part.opened_by == Some(*id))
    }

    /// What `part` of the last layout was placed with.
    pub(crate) fn of(&self, part: &PartLayout) -> &PartPlan {
        part.opened_by
            .and_then(|id| self.opened_by(&id))
            .unwrap_or(&self.first)
    }

    /// Whether `block` is the text of a band one of the parts draws.
    pub(crate) fn draws_band(&self, block: &TreeID) -> bool {
        self.iter().any(|part| part.bands.bands.holds(block))
    }

    /// The tallest body of the parts, which no page goes over.
    pub(crate) fn tallest_body(&self) -> Px<Doc> {
        self.iter()
            .map(PartPlan::body_height)
            .fold(Px::<Doc>::ZERO, Px::max)
    }

    /// The text of every band shown, as it was shaped. A band two parts of
    /// two widths draw keeps the run of the first: the pages of the other
    /// carry their own.
    pub(crate) fn band_runs(&self) -> HashMap<TreeID, super::run::ShapedRun> {
        let mut runs = HashMap::new();
        for (id, run) in self.iter().flat_map(|part| &part.bands.runs) {
            runs.entry(*id).or_insert_with(|| run.clone());
        }
        runs
    }

    /// The part that shaped the run [`Self::band_runs`] names for `band`.
    pub(crate) fn shapes(&self, band: &TreeID) -> Option<&PartPlan> {
        self.iter()
            .find(|part| part.bands.runs.iter().any(|(id, _)| id == band))
    }

    /// The parts, each at the page after the break that opens it.
    pub(crate) fn placed(&self, placement: &Placement) -> (PartLayout, Vec<PartLayout>) {
        let start = Rank::<Page>::FIRST.next();
        let number = |numbers: PageNumbering, after: Rank<Page>| match numbers {
            PageNumbering::Continue => after,
            PageNumbering::From(start) => Rank::<Page>::new(u32::from(start.get())),
        };
        let first = self
            .first
            .placed(Pos::<Page>::ZERO, number(self.first.numbers, start));
        if self.later.is_empty() {
            return (first, Vec::new());
        }
        let starts: HashMap<TreeID, Pos<Page>> = placement
            .blocks
            .iter()
            .filter(|block| block.block_type == BlockType::SectionBreak)
            .map(|block: &BlockLayout| (block.block_id, block.page_start.next()))
            .collect();
        let mut before = first;
        let mut later = Vec::with_capacity(self.later.len());
        for plan in &self.later {
            let Some(at) = plan.opened_by.and_then(|id| starts.get(&id)) else {
                continue;
            };
            let part = plan.placed(*at, number(plan.numbers, before.number_of(*at)));
            later.push(part);
            before = part;
        }
        (first, later)
    }

    /// The width of the text of every block, by the part that holds it.
    pub(crate) fn widths<'a>(&self, tree: &'a LoroTree) -> PartWidths<'a> {
        let first = self.first.sheet.content_width;
        let mut roots = HashMap::new();
        if !self.later.is_empty() {
            let mut width = first;
            for root in document::roots(tree) {
                if let Some(part) = self.opened_by(&root) {
                    width = part.sheet.content_width;
                }
                roots.insert(root, width);
            }
        }
        PartWidths { tree, first, roots }
    }
}

/// The width the text of each block breaks at.
pub(crate) struct PartWidths<'a> {
    tree: &'a LoroTree,
    first: Px<Doc>,
    /// The width of each block of the body. Empty for a document of one part.
    roots: HashMap<TreeID, Px<Doc>>,
}

impl PartWidths<'_> {
    pub(crate) fn of(&self, block: &TreeID) -> Px<Doc> {
        let mut at = (!self.roots.is_empty()).then_some(*block);
        while let Some(id) = at {
            if let Some(width) = self.roots.get(&id) {
                return *width;
            }
            at = match self.tree.parent(id) {
                Some(TreeParentId::Node(parent)) => Some(parent),
                _ => None,
            };
        }
        self.first
    }
}

/// The tests of the `part` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "part_tests.rs"]
mod tests;
