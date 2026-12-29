//! The section the user works in: what the panel shows of it, the commands
//! its controls send, and its name over its first page
//! (`features/ambre-spec-prose-sections.md section 4`).
//!
//! Every page belongs to one section. The panel changes the one of the caret,
//! and says which. A control hands this view a page or a pick, and the view
//! alone knows which command it stands for.

use ambre_core::index::{Len, Numbered, Pos};
use ambre_core::{Doc, Ordinal, Point, Px, Rank, View};
use loro::TreeID;

use super::panel::Paper;
use super::panel_paper::orientation_words;
use super::state::ProseUiState;
use crate::logic::document::{self, PageFormat};
use crate::logic::outcome::{block_id, tree_id};
use crate::message::{
    BlockId, Page, PageEdit, PageMargin, PageNumbering, Part, ProseCommand, SectionBands,
    SectionEdit,
};

/// How far the name of a section stands over its first page.
const NAME_ROOM: Px<Doc> = Px::<Doc>::new(2.0);

/// The least room between the name of a section and the left of the window.
const NAME_EDGE: Px<View> = Px::<View>::new(8.0);

/// What a control of the page changes in a document of several sections.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageReach {
    /// The section of the caret alone.
    #[default]
    Section,
    /// Every section.
    Document,
}

/// The section of the caret, as the panel shows it. The view publishes one
/// while the document holds several.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionShown {
    /// Its place, counted from one.
    pub number: Ordinal<Part>,
    /// The sections of the document.
    pub count: Len<Part>,
    /// What the controls of the page change.
    pub reach: PageReach,
    /// Whose header and footer it draws.
    pub bands: SectionBands,
    /// How it numbers its pages.
    pub numbers: PageNumbering,
    /// The number a reader sees on its first page.
    pub first_number: Rank<Page>,
}

impl SectionShown {
    /// Whether the section stands first. It then has no section before it to
    /// take a header or a number from.
    #[must_use]
    pub fn is_first(&self) -> bool {
        self.number == Part::number_of(Pos::<Part>::ZERO)
    }

    /// What the head of the panel says of it (`PROSE-UI-763`).
    #[must_use]
    pub fn subtitle(&self) -> String {
        ambre_commands::trf!("section {} of {}", self.number.get(), self.count.to_usize())
    }
}

/// What a control of the section asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionPick {
    /// What the controls of the page change from now on.
    Reach(PageReach),
    /// Whose header and footer the section draws.
    Bands(SectionBands),
    /// How the section numbers its pages.
    Numbers(PageNumbering),
}

/// The name of a section over its first page (`PROSE-UI-768`).
#[derive(Clone, Debug, PartialEq)]
pub struct SectionName {
    /// Its number, its paper and its orientation.
    pub words: String,
    /// The bottom left corner of the words, up from the bottom of the canvas.
    pub at: Point<Px<View>>,
}

/// The names of the sections in view, and the canvas that clips them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SectionNames {
    pub names: Vec<SectionName>,
    pub canvas: (Px<View>, Px<View>),
}

impl ProseUiState {
    /// The place of the section the user works in: the one that holds
    /// the caret or the selected object. With neither, it is the one of the
    /// page in view.
    fn section_at(&self) -> Pos<Part> {
        let layout = &self.shaped.layout;
        if layout.sections.len() < 2 {
            return Pos::<Part>::ZERO;
        }
        let block = self.announced_block();
        let in_flow = block.and_then(|block| {
            let table = self.cell_top(block).map(|(table, _)| table);
            self.shaped.index_of(&table.unwrap_or(tree_id(block)))
        });
        if let Some(at) = in_flow {
            // A flow has no page, so the place in the text answers.
            let before = |section: &document::section::Section| {
                let opened = section.opened_by.and_then(|id| self.shaped.index_of(&id));
                opened.is_none_or(|opened| opened <= at)
            };
            let place = layout.sections.iter().rposition(before);
            return Pos::<Part>::from_usize(place.unwrap_or(0));
        }
        let page = block
            .and_then(|block| self.page_of(block))
            .or_else(|| self.page_in_view())
            .unwrap_or(Pos::<Page>::ZERO);
        self.place_of_part(self.part(page).opened_by)
    }

    /// The place of the section a break opens, zero for the first one.
    fn place_of_part(&self, opened_by: Option<TreeID>) -> Pos<Part> {
        let place = self
            .shaped
            .layout
            .sections
            .iter()
            .position(|section| section.opened_by == opened_by);
        Pos::<Part>::from_usize(place.unwrap_or(0))
    }

    /// The section the user works in. `None` before a layout.
    fn section_here(&self) -> Option<&document::section::Section> {
        self.shaped
            .layout
            .sections
            .get(self.section_at().to_usize())
    }

    /// The page of the section the user works in, which the panel shows
    /// (`PROSE-UI-253`, `PROSE-UI-763`).
    #[must_use]
    pub fn page_here(&self) -> PageFormat {
        self.section_here().map_or_else(
            || self.shaped.layout.first_part.sheet.format,
            |section| section.page,
        )
    }

    /// The bands of the section the user works in.
    #[must_use]
    pub fn bands_here(&self) -> document::Bands {
        self.section_here().map_or_else(
            || self.shaped.layout.first_part.bands,
            |section| section.bands,
        )
    }

    /// The break that holds the bands of the section the user works in,
    /// `None` for the document.
    pub(super) fn bands_from_here(&self) -> Option<BlockId> {
        self.section_here()
            .and_then(|section| section.bands_from)
            .map(block_id)
    }

    /// The break that holds the bands `page` draws, `None` for the document.
    pub(super) fn bands_from_on(&self, page: Pos<Page>) -> Option<BlockId> {
        let place = self.place_of_part(self.part(page).opened_by);
        let section = self.shaped.layout.sections.get(place.to_usize())?;
        section.bands_from.map(block_id)
    }

    /// The number of the section whose bands `page` draws, while the document
    /// holds several.
    pub(super) fn bands_number_on(&self, page: Pos<Page>) -> Option<Ordinal<Part>> {
        if self.shaped.layout.sections.len() < 2 {
            return None;
        }
        let from = self.bands_from_on(page).map(tree_id);
        Some(Part::number_of(self.place_of_part(from)))
    }

    /// What the panel shows of the section the user works in. `None` for a
    /// document of one section (`PROSE-UI-763`).
    #[must_use]
    pub fn section_shown(&self) -> Option<SectionShown> {
        let layout = &self.shaped.layout;
        let place = self.section_at();
        let section = layout.sections.get(place.to_usize())?;
        let count = layout.sections.len();
        let part = layout
            .parts()
            .find(|part| part.opened_by == section.opened_by);
        (count > 1).then(|| SectionShown {
            number: Part::number_of(place),
            count: Len::<Part>::of(count),
            reach: self.page_reach(),
            bands: section.source,
            numbers: section.numbers,
            first_number: part.map_or(Rank::<Page>::new(1), |part| part.number),
        })
    }

    /// What a control of the page changes. The choice of the whole document
    /// holds while the caret stays in the section it was made in.
    fn page_reach(&self) -> PageReach {
        let here = self.section_here().map(|section| section.opened_by);
        if self.whole_from.is_some() && self.whole_from == here {
            PageReach::Document
        } else {
            PageReach::Section
        }
    }

    /// Forget the choice of the whole document once the caret left the
    /// section it was made in.
    pub fn settle_reach(&mut self) {
        if self.page_reach() == PageReach::Section {
            self.whole_from = None;
        }
    }

    /// Take a pick of the panel. The command it stands for, or `None` for a
    /// choice this view keeps for itself (`PROSE-UI-764`, `PROSE-UI-765`,
    /// `PROSE-UI-766`).
    pub fn pick_section(&mut self, pick: SectionPick) -> Option<ProseCommand> {
        let opened_by = self.section_here()?.opened_by;
        let edit = match pick {
            SectionPick::Reach(reach) => {
                self.whole_from = (reach == PageReach::Document).then_some(opened_by);
                return None;
            }
            SectionPick::Bands(bands) => SectionEdit::Bands(bands),
            SectionPick::Numbers(numbers) => SectionEdit::Numbers(numbers),
        };
        Some(ProseCommand::SetSection {
            block_id: block_id(opened_by?),
            edit,
        })
    }

    /// The commands that give the page the user works on the format a control
    /// of the panel asked for (`PROSE-UI-252`, `PROSE-UI-764`). Only the
    /// settings that differ leave, so two members who set two keep both.
    #[must_use]
    pub fn page_commands(&self, format: PageFormat) -> Vec<ProseCommand> {
        let here = self.section_here();
        let opened_by = here.and_then(|section| section.opened_by);
        let everywhere =
            self.shaped.layout.sections.len() > 1 && self.page_reach() == PageReach::Document;
        if opened_by.is_none() && !everywhere {
            return vec![ProseCommand::SetPageFormat { format }];
        }
        page_edits(self.page_here(), format)
            .into_iter()
            .filter_map(|edit| {
                Some(if everywhere {
                    ProseCommand::SetEveryPage { edit }
                } else {
                    ProseCommand::SetSection {
                        block_id: block_id(opened_by?),
                        edit: SectionEdit::Page(edit),
                    }
                })
            })
            .collect()
    }

    /// The names of the later sections whose first page is in view. A reader
    /// gets none, and a file and a print hold none (`PROSE-UI-768`).
    #[must_use]
    pub fn section_names(&self) -> SectionNames {
        let layout = &self.shaped.layout;
        if self.band.access == super::band::ReadsOnly::Reads || layout.sections.len() < 2 {
            return SectionNames::default();
        }
        let room = self.viewport.visible_height();
        let names = layout
            .sections
            .iter()
            .enumerate()
            .filter_map(|(place, section)| {
                let (page, y) = self.start_of(section.opened_by?)?;
                let top = self.column.page_top_y(page) + y - self.viewport.scroll_y;
                if top < Px::<Doc>::ZERO || top > room {
                    return None;
                }
                let x = match layout.flow {
                    Some(_) => layout.first_part.sheet.margin_left,
                    None => Px::<Doc>::ZERO,
                };
                let drawn = self
                    .column
                    .doc_to_screen(&self.viewport, page, x, y - NAME_ROOM);
                // A page wider than the window starts out of it.
                let x = drawn.x.max(NAME_EDGE);
                let at = Point::new(x, self.viewport.height - drawn.y);
                Some(SectionName {
                    words: ambre_commands::trf!(
                        "Section {}: {}, {}",
                        Part::number_of(Pos::<Part>::from_usize(place)).get(),
                        Paper::of(&section.page).label(),
                        orientation_words(&section.page)
                    ),
                    at,
                })
            })
            .collect();
        SectionNames {
            names,
            canvas: (self.viewport.width, self.viewport.height),
        }
    }

    /// Where the section a break opens starts: the top of its first page, or
    /// the place of the break in a flow.
    fn start_of(&self, opened_by: TreeID) -> Option<(Pos<Page>, Px<Doc>)> {
        let layout = &self.shaped.layout;
        if layout.flow.is_none() {
            let part = layout
                .later_parts
                .iter()
                .find(|part| part.opened_by == Some(opened_by))?;
            return Some((part.first, Px::<Doc>::ZERO));
        }
        let page = self.block_layout(block_id(opened_by))?.page_start;
        let (pieces, _) = self.pieces(page);
        let top = pieces.into_iter().find_map(|piece| {
            let held = self.shaped.block(piece.index)?;
            (held.block_id == opened_by).then_some(piece.fragment.top)
        })?;
        Some((page, self.part(page).body_top() + top))
    }
}

/// The changes that turn the page `held` into `wanted`, one per setting.
fn page_edits(held: PageFormat, wanted: PageFormat) -> Vec<PageEdit> {
    let margins = [
        (PageMargin::Top, held.margin_top, wanted.margin_top),
        (PageMargin::Bottom, held.margin_bottom, wanted.margin_bottom),
        (PageMargin::Left, held.margin_left, wanted.margin_left),
        (PageMargin::Right, held.margin_right, wanted.margin_right),
    ];
    let sheet = (held.width, held.height) != (wanted.width, wanted.height);
    sheet
        .then_some(PageEdit::Sheet {
            width: wanted.width,
            height: wanted.height,
        })
        .into_iter()
        .chain(
            margins
                .into_iter()
                .filter(|(_, held, wanted)| held != wanted)
                .map(|(margin, _, to)| PageEdit::Margin { margin, to }),
        )
        .collect()
}

/// The unit tests of the `section` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "section_tests.rs"]
mod tests;
