//! The parts of a document: the first, whose settings the `meta` register
//! holds, and one per section break of the body
//! (`ambre-spec-prose-schema.md section 5`).
//!
//! A break stores what its part changes. A setting it does not store reads as
//! the one of the part before.

use super::Fields;
use super::band::{Bands, bands_in, is_aside, read_bands};
use super::containers::{blocks_read, map_read};
use super::error::{RefusalCause, WriteError};
use super::keys::{AttrKey, BandKey, NodeKey};
use super::page::{PageFormat, read_page_format};
use super::tree::{
    attrs_at, attrs_read, block_type_of, create_block, node_of, roots as body_roots,
};
use super::values::{read_bool, read_f32, read_i64, read_string};
use crate::logic::Roots;
use crate::message::{
    BlockType, FirstPage, PageEdit, PageMargin, PageNumbering, PageStart, SectionBands, SectionEdit,
};
use ambre_core::{Bounded, Flag as _, Mm, PrintLength};
use loro::{LoroDoc, LoroTree, TreeID, TreeParentId};

/// The four band registers of a break, in the order [`bands_in`] reads them.
const BANDS: [AttrKey; 4] = [
    AttrKey::Header,
    AttrKey::Footer,
    AttrKey::HeaderFirst,
    AttrKey::FooterFirst,
];

/// One part of the document, its settings resolved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    /// The break that opens the part, `None` for the first one.
    pub opened_by: Option<TreeID>,
    pub page: PageFormat,
    /// Whose bands the part draws. The first part draws its own.
    pub source: SectionBands,
    /// The bands the part draws.
    pub bands: Bands,
    /// The break that holds those bands, `None` for the document. A part that
    /// draws the bands of the part before names the break of that one.
    pub bands_from: Option<TreeID>,
    pub numbers: PageNumbering,
}

/// Whether `id` is a section break that opens a part. A break anywhere but at
/// the root of the body opens none and shows nothing (`PROSE-181`). A paste, a
/// move or a peer can put one in a cell, a list, a band or a note.
#[must_use]
pub(crate) fn opens_part(tree: &LoroTree, id: &TreeID) -> bool {
    block_type_of(tree, id) == Some(BlockType::SectionBreak)
        && tree.parent(*id) == Some(TreeParentId::Root)
        && !is_aside(tree, id)
}

/// The first part of the document.
#[must_use]
pub fn first_section(doc: &LoroDoc, roots: &Roots) -> Section {
    Section {
        opened_by: None,
        page: read_page_format(doc, roots),
        source: SectionBands::Own,
        bands: read_bands(doc, roots),
        bands_from: None,
        numbers: PageNumbering::Continue,
    }
}

/// The part the break `id` opens, after the part `before`.
#[must_use]
pub(crate) fn section_after(tree: &LoroTree, id: &TreeID, before: &Section) -> Section {
    let attrs = attrs_read(tree, id);
    let source = SectionBands::from_bool(
        attrs
            .as_ref()
            .and_then(|attrs| read_bool(attrs, AttrKey::OwnBands))
            == Some(true),
    );
    let bands = match &attrs {
        Some(attrs) if source.as_bool() => own_bands(tree, attrs),
        // The first page of the part before was its own: this part draws the
        // pair of the pages after it.
        _ => Bands {
            different_first_page: FirstPage::SameAsRest,
            ..before.bands
        },
    };
    Section {
        opened_by: Some(*id),
        page: attrs
            .as_ref()
            .map_or(before.page, |attrs| page_over(attrs, before.page)),
        source,
        bands,
        bands_from: if source.as_bool() {
            Some(*id)
        } else {
            before.bands_from
        },
        numbers: attrs
            .as_ref()
            .and_then(|attrs| read_i64(attrs, AttrKey::NumStart))
            .map_or(PageNumbering::Continue, |start| {
                PageNumbering::From(Bounded::<PageStart>::saturating_from(start))
            }),
    }
}

/// The parts of the document, in the order of the text (`PROSE-180`).
#[must_use]
pub fn read_sections(doc: &LoroDoc, roots: &Roots) -> Vec<Section> {
    let body = blocks_read(doc, roots).map(|tree| body_roots(&tree));
    sections_opened(doc, roots, body.unwrap_or_default())
}

/// The parts of the document, whose breaks are among `blocks`. A layout knows
/// the type of each block it measured, and names the others alone.
#[must_use]
pub(crate) fn sections_opened(
    doc: &LoroDoc,
    roots: &Roots,
    blocks: impl IntoIterator<Item = TreeID>,
) -> Vec<Section> {
    let mut last = first_section(doc, roots);
    let mut sections = vec![last];
    let Some(tree) = blocks_read(doc, roots) else {
        return sections;
    };
    for id in blocks {
        if opens_part(&tree, &id) {
            last = section_after(&tree, &id, &last);
            sections.push(last);
        }
    }
    sections
}

/// The bands the break `id` stores for its part, whether the part draws them
/// or not. `None` for a block that opens no part.
#[must_use]
pub(crate) fn bands_of_break(tree: &LoroTree, id: &TreeID) -> Option<Bands> {
    opens_part(tree, id).then(|| {
        attrs_read(tree, id)
            .map(|attrs| own_bands(tree, &attrs))
            .unwrap_or_default()
    })
}

/// The bands a break stores for its part, whether the part draws them or not.
fn own_bands(tree: &LoroTree, attrs: &Fields<AttrKey>) -> Bands {
    bands_in(attrs, BANDS, AttrKey::OwnFirstPage, Some(tree))
}

/// The page of the part a break opens: each setting it stores, over `before`.
/// A page that leaves no room for text reads as `before` whole (`PROSE-160`).
fn page_over(attrs: &Fields<AttrKey>, before: PageFormat) -> PageFormat {
    let (width, height) = read_string(attrs, AttrKey::Sheet)
        .and_then(|sheet| parse_sheet(&sheet))
        .unwrap_or((before.width, before.height));
    let margin = |margin: PageMargin, before: PrintLength<Mm>| {
        read_f32(attrs, margin_key(margin))
            .filter(|number| number.is_finite() && *number >= 0.0)
            .map_or(before, PrintLength::<Mm>::new)
    };
    let page = PageFormat {
        width,
        height,
        margin_top: margin(PageMargin::Top, before.margin_top),
        margin_bottom: margin(PageMargin::Bottom, before.margin_bottom),
        margin_left: margin(PageMargin::Left, before.margin_left),
        margin_right: margin(PageMargin::Right, before.margin_right),
    };
    if page.has_content_floor() {
        page
    } else {
        before
    }
}

fn margin_key(margin: PageMargin) -> AttrKey {
    match margin {
        PageMargin::Top => AttrKey::MarginTop,
        PageMargin::Bottom => AttrKey::MarginBottom,
        PageMargin::Left => AttrKey::MarginLeft,
        PageMargin::Right => AttrKey::MarginRight,
    }
}

/// The two sides of a sheet, as `297x210`. They are one value, so two members
/// who set two sheets at once leave one of the two, and no mix of both.
fn sheet_value(width: PrintLength<Mm>, height: PrintLength<Mm>) -> loro::LoroValue {
    format!("{}x{}", width.get(), height.get()).into()
}

/// The inverse of [`sheet_value`], `None` for a text that names no sheet.
fn parse_sheet(text: &str) -> Option<(PrintLength<Mm>, PrintLength<Mm>)> {
    let side = |text: &str| {
        text.parse::<f32>()
            .ok()
            .filter(|side| side.is_finite() && *side > 0.0)
            .map(PrintLength::<Mm>::new)
    };
    let (width, height) = text.split_once('x')?;
    Some((side(width)?, side(height)?))
}

/// Give a new break the page of the part it lands in, and mint its four bands
/// with `space` below each. Every later change of a page then reaches its own
/// part alone (`PROSE-200`).
///
/// A band is an empty paragraph its register names. The four come with the
/// break: two members who write the header of one part at once then write in
/// one paragraph (`PROSE-182`).
///
/// # Errors
/// The refusal of the engine, or of the tree.
pub(crate) fn open_section(
    doc: &LoroDoc,
    node: &Fields<NodeKey>,
    page: PageFormat,
    space: Option<PrintLength<ambre_core::Pt>>,
) -> Result<(), WriteError> {
    let attrs = attrs_at(node).ok_or(WriteError::Refused(RefusalCause::AttrMapRefused))?;
    for key in BANDS {
        let band = Fields::<BandKey>::new(attrs.ensure_mergeable_map(key)?);
        let block = create_block(doc, None, BlockType::Paragraph)
            .ok_or(WriteError::Refused(RefusalCause::TreeRefusedBandBlock))?;
        let text = node_of(&super::containers::blocks(doc), &block)
            .ok_or(WriteError::Refused(RefusalCause::BandBlockUnnamed))?;
        text.insert(NodeKey::Band, true)?;
        if let Some(space) = space {
            text.insert(NodeKey::SpaceAfter, f64::from(space.get()))?;
        }
        band.insert(BandKey::Block, block.to_string())?;
    }
    write_page(&attrs, page)
}

/// The block and the register of the band `key` of a break, `None` when the
/// break names no block for it.
#[must_use]
pub(crate) fn band_slot(
    attrs: &Fields<AttrKey>,
    key: AttrKey,
) -> Option<(TreeID, Fields<BandKey>)> {
    let register = Fields::<BandKey>::new(map_read(attrs, key)?);
    let block = read_string(&register, BandKey::Block)?;
    Some((TreeID::try_from(&*block).ok()?, register))
}

/// Write the whole page of a part, each setting under its key.
///
/// # Errors
/// The refusal of the engine.
pub(crate) fn write_page(attrs: &Fields<AttrKey>, page: PageFormat) -> Result<(), WriteError> {
    attrs.insert(AttrKey::Sheet, sheet_value(page.width, page.height))?;
    for (margin, to) in [
        (PageMargin::Top, page.margin_top),
        (PageMargin::Bottom, page.margin_bottom),
        (PageMargin::Left, page.margin_left),
        (PageMargin::Right, page.margin_right),
    ] {
        attrs.insert(margin_key(margin), f64::from(to.get()))?;
    }
    Ok(())
}

/// The page `held` with one change.
///
/// # Errors
/// [`RefusalCause::PageWithoutContent`] for a length that is no page, and for
/// a page that leaves no room for text.
pub(crate) fn page_with(held: PageFormat, edit: PageEdit) -> Result<PageFormat, WriteError> {
    let positive = |side: PrintLength<Mm>| side.is_finite() && side > PrintLength::<Mm>::ZERO;
    let mut page = held;
    let allowed = match edit {
        PageEdit::Sheet { width, height } => {
            (page.width, page.height) = (width, height);
            positive(width) && positive(height)
        }
        PageEdit::Margin { margin, to } => {
            *match margin {
                PageMargin::Top => &mut page.margin_top,
                PageMargin::Bottom => &mut page.margin_bottom,
                PageMargin::Left => &mut page.margin_left,
                PageMargin::Right => &mut page.margin_right,
            } = to;
            to.is_finite() && to >= PrintLength::<Mm>::ZERO
        }
    };
    if allowed && page.has_content_floor() {
        Ok(page)
    } else {
        Err(WriteError::Refused(RefusalCause::PageWithoutContent))
    }
}

/// Write one change of the part a break opens, and no other key
/// (`PROSE-183`). `before` is the part ahead of it.
///
/// # Errors
/// [`RefusalCause::PageWithoutContent`] for a page that leaves no room for
/// text, before any write. The refusal of the engine.
pub(crate) fn write_section(
    attrs: &Fields<AttrKey>,
    edit: SectionEdit,
    before: PageFormat,
) -> Result<(), WriteError> {
    match edit {
        SectionEdit::Page(edit) => {
            page_with(page_over(attrs, before), edit)?;
            match edit {
                PageEdit::Sheet { width, height } => {
                    attrs.insert(AttrKey::Sheet, sheet_value(width, height))?;
                }
                PageEdit::Margin { margin, to } => {
                    attrs.insert(margin_key(margin), f64::from(to.get()))?;
                }
            }
        }
        SectionEdit::Bands(bands) => attrs.insert(AttrKey::OwnBands, bands.as_bool())?,
        SectionEdit::Header(shown) => {
            Fields::<BandKey>::new(attrs.ensure_mergeable_map(AttrKey::Header)?)
                .insert(BandKey::Enabled, shown.is_on())?;
        }
        SectionEdit::Footer(shown) => {
            Fields::<BandKey>::new(attrs.ensure_mergeable_map(AttrKey::Footer)?)
                .insert(BandKey::Enabled, shown.is_on())?;
        }
        SectionEdit::FirstPage(first) => attrs.insert(AttrKey::OwnFirstPage, first.has_own())?,
        SectionEdit::Numbers(PageNumbering::Continue) => {
            if attrs.contains(AttrKey::NumStart) {
                attrs.delete(AttrKey::NumStart)?;
            }
        }
        SectionEdit::Numbers(PageNumbering::From(start)) => {
            attrs.insert(AttrKey::NumStart, i64::from(start.get()))?;
        }
    }
    Ok(())
}

/// The register of the band whose text is `block`, in the break that holds
/// it: what the alignment of that band is written in.
#[must_use]
pub(crate) fn band_register(tree: &LoroTree, block: &TreeID) -> Option<Fields<BandKey>> {
    body_roots(tree)
        .into_iter()
        .filter(|id| opens_part(tree, id))
        .filter_map(|id| attrs_read(tree, &id))
        .flat_map(|attrs| BANDS.map(|key| map_read(&attrs, key)))
        .flatten()
        .map(Fields::<BandKey>::new)
        .find(|band| read_string(band, BandKey::Block).as_deref() == Some(&*block.to_string()))
}
