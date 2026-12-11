//! The header and footer configuration
//! (`features/ambre-spec-prose-headers-footers.md`).

use super::Fields;
use super::containers::{blocks_read, map_read, meta_read};
use super::keys::{BandKey, MetaKey, NodeKey};
use super::tree::node_of;
use super::values::{read_bool, read_string};
use crate::logic::Roots;
use crate::message::{Align, BandState, FirstPage};
use ambre_core::crdt::CrdtName;
use ambre_core::index::Pos;
use loro::{LoroDoc, LoroTree, TreeID};

// -----------------------------------------------------------------------------
// The bands (`features/ambre-spec-prose-headers-footers.md`)
// -----------------------------------------------------------------------------

/// One band: the block that holds its text and its alignment. Nothing of the
/// text is here (`PROSE-FEAT-281`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band {
    pub block: Option<TreeID>,
    pub align: Align,
}

impl Default for Band {
    fn default() -> Self {
        Self {
            block: None,
            align: Align::Left,
        }
    }
}

/// The four bands and the three settings over them, as the document holds
/// them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bands {
    pub header: Band,
    pub footer: Band,
    pub header_first: Band,
    pub footer_first: Band,
    pub header_enabled: BandState,
    pub footer_enabled: BandState,
    pub different_first_page: FirstPage,
}

impl Bands {
    /// Whether `block` is the text of one of the four bands.
    #[must_use]
    pub fn holds(&self, block: &TreeID) -> bool {
        [
            self.header,
            self.footer,
            self.header_first,
            self.footer_first,
        ]
        .iter()
        .any(|band| band.block.as_ref() == Some(block))
    }

    /// The header and the footer drawn on one zero-based page. The first
    /// page's own pair while the setting is on, the regular pair otherwise
    /// (`PROSE-FEAT-169`, `PROSE-UI-133`). A hidden side draws nothing.
    #[must_use]
    pub fn on_page(&self, page: Pos<crate::message::Page>) -> (Option<Band>, Option<Band>) {
        let first =
            page == Pos::<crate::message::Page>::ZERO && self.different_first_page.has_own();
        let (header, footer) = if first {
            (self.header_first, self.footer_first)
        } else {
            (self.header, self.footer)
        };
        let drawn =
            |band: Band, shown: BandState| (shown.is_on() && band.block.is_some()).then_some(band);
        (
            drawn(header, self.header_enabled),
            drawn(footer, self.footer_enabled),
        )
    }

    /// The register key of the band whose block is `id`, if one names it.
    #[must_use]
    pub(crate) fn register_of(&self, id: &TreeID) -> Option<MetaKey> {
        [
            (self.header, MetaKey::Header),
            (self.footer, MetaKey::Footer),
            (self.header_first, MetaKey::HeaderFirst),
            (self.footer_first, MetaKey::FooterFirst),
        ]
        .into_iter()
        .find(|(band, _)| band.block == Some(*id))
        .map(|(_, key)| key)
    }
}

ambre_core::crdt_names! {
    /// The alignments a band takes, by the name its register stores. A band
    /// is never justified (`PROSE-FEAT-171`).
    pub(crate) enum BandAlign {
        Left = "left",
        Center = "center",
        Right = "right",
    }
}

impl BandAlign {
    /// The band alignment `align` asks for, or `None` for justify.
    #[must_use]
    pub(crate) const fn of(align: Align) -> Option<Self> {
        match align {
            Align::Left => Some(Self::Left),
            Align::Center => Some(Self::Center),
            Align::Right => Some(Self::Right),
            Align::Justify => None,
        }
    }

    /// The paragraph alignment the band draws with.
    #[must_use]
    pub(crate) const fn align(self) -> Align {
        match self {
            Self::Left => Align::Left,
            Self::Center => Align::Center,
            Self::Right => Align::Right,
        }
    }
}

fn read_band(meta: &Fields<MetaKey>, key: MetaKey) -> Band {
    let Some(map) = map_read(meta, key).map(Fields::<BandKey>::new) else {
        return Band::default();
    };
    let block = read_string(&map, BandKey::Block).and_then(|s| TreeID::try_from(s.as_str()).ok());
    // A name this build does not know draws on the left, as before.
    let align = read_string(&map, BandKey::Align)
        .and_then(|name| BandAlign::parse(&name))
        .map_or(Align::Left, BandAlign::align);
    Band { block, align }
}

/// The bands as the document holds them. A document written before them
/// reads as two hidden sides and no block (`PROSE-FEAT-064`).
#[must_use]
pub fn read_bands(doc: &LoroDoc, roots: &Roots) -> Bands {
    let Some(meta) = meta_read(doc, roots) else {
        return Bands::default();
    };
    let enabled = |key: MetaKey| {
        BandState::on_if(
            map_read(&meta, key)
                .is_some_and(|map| read_bool(&Fields::new(map), BandKey::Enabled) == Some(true)),
        )
    };
    let tree = blocks_read(doc, roots);
    let live = |band: Band| Band {
        block: band.block.filter(|id| {
            tree.as_ref()
                .is_some_and(|tree| tree.contains(*id) && node_of(tree, id).is_some())
        }),
        ..band
    };
    Bands {
        header: live(read_band(&meta, MetaKey::Header)),
        footer: live(read_band(&meta, MetaKey::Footer)),
        header_first: live(read_band(&meta, MetaKey::HeaderFirst)),
        footer_first: live(read_band(&meta, MetaKey::FooterFirst)),
        header_enabled: enabled(MetaKey::Header),
        footer_enabled: enabled(MetaKey::Footer),
        different_first_page: FirstPage::own_if(
            read_bool(&meta, MetaKey::DifferentFirstPage) == Some(true),
        ),
    }
}

/// Whether a block holds a band rather than body text.
#[must_use]
pub(crate) fn is_band(tree: &LoroTree, id: &TreeID) -> bool {
    node_of(tree, id).is_some_and(|node| read_bool(&node, NodeKey::Band) == Some(true))
}

/// Whether a block holds a footnote's text rather than body text.
#[must_use]
pub(crate) fn is_note(tree: &LoroTree, id: &TreeID) -> bool {
    node_of(tree, id).is_some_and(|node| read_bool(&node, NodeKey::Note) == Some(true))
}

/// Whether a block stands outside the body flow: a band or a note. Such a
/// block is one paragraph a register or an entry names, so no structural
/// command may split, move or delete it.
#[must_use]
pub(crate) fn is_aside(tree: &LoroTree, id: &TreeID) -> bool {
    node_of(tree, id).is_some_and(|node| {
        read_bool(&node, NodeKey::Band) == Some(true)
            || read_bool(&node, NodeKey::Note) == Some(true)
    })
}
