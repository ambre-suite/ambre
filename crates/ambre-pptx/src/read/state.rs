//! The state of the reader: the package, the parts it shares, the chain of a
//! slide's layout and master, and the slide it is building.

use std::collections::BTreeMap;

use ambre_core::index::Pos;
use ambre_core::{Count, Octets};

use super::bounds::{DeckItems, charge};
use super::package::{Part, unreadable};
use super::placeholders::{Placeholder, placeholder_at};
use super::style::{ColourMap, Palette};
use super::xml::{self, Element, Ns};
use crate::PptxError;
use crate::model::{Item, Site, SlideItems};
use crate::opc::{Package, PartName, RelKind, RelTarget};
use crate::report::DeckReport;

/// The walk of one package: the parts read so far, each read once, and the
/// report.
pub(super) struct Reader<'a> {
    pub(super) package: Package<'a>,
    /// The masters, the layouts and the themes, each read once for every
    /// slide that names it.
    pub(super) parts: BTreeMap<PartName, std::rc::Rc<Part>>,
    pub(super) report: DeckReport,
    /// The items the deck holds so far, against [`MAX_ITEMS`](crate::read::bounds::MAX_ITEMS).
    pub(super) items: Count<DeckItems>,
    /// The picture bytes the deck holds so far, against [`MAX_PICTURE_BYTES`](crate::read::bounds::MAX_PICTURE_BYTES).
    pub(super) picture_bytes: Count<Octets>,
    /// The text bytes the deck holds so far, against [`MAX_TEXT_BYTES`](crate::read::bounds::MAX_TEXT_BYTES).
    pub(super) text_bytes: Count<Octets>,
}

/// The parts one slide inherits from, its own first.
pub(super) struct Chain {
    pub(super) slide: std::rc::Rc<Part>,
    pub(super) layout: Option<std::rc::Rc<Part>>,
    pub(super) master: Option<std::rc::Rc<Part>>,
}

impl Reader<'_> {
    /// The tree of the part `name`.
    pub(super) fn tree(&mut self, name: &PartName) -> Result<Element, PptxError> {
        let bytes = self.package.part(name)?.ok_or(PptxError::NoPresentation)?;
        xml::parse(&bytes).map_err(unreadable)
    }

    /// The part `name` with its relationships, read once.
    fn shared(&mut self, name: &PartName) -> Result<std::rc::Rc<Part>, PptxError> {
        if let Some(part) = self.parts.get(name) {
            return Ok(std::rc::Rc::clone(part));
        }
        let part = std::rc::Rc::new(Part::new(
            self.tree(name)?,
            self.package.relationships(name)?,
        ));
        self.parts.insert(name.clone(), std::rc::Rc::clone(&part));
        Ok(part)
    }

    /// The part `part` relates to by `kind`, read once.
    pub(super) fn related(
        &mut self,
        part: &Part,
        kind: RelKind,
    ) -> Result<Option<std::rc::Rc<Part>>, PptxError> {
        let name = part.rels.iter().find_map(|rel| match &rel.target {
            RelTarget::Part(name) if rel.is(kind) => Some(name.clone()),
            _ => None,
        });
        match name {
            Some(name) if self.package.contains(&name) => self.shared(&name).map(Some),
            _ => Ok(None),
        }
    }

    /// The tree of the part `part` relates to by `kind`, read without
    /// keeping it: a notes page belongs to one slide.
    pub(super) fn related_once(
        &mut self,
        part: &Part,
        kind: RelKind,
    ) -> Result<Option<Element>, PptxError> {
        let name = part.rels.iter().find_map(|rel| match &rel.target {
            RelTarget::Part(name) if rel.is(kind) => Some(name.clone()),
            _ => None,
        });
        match name {
            Some(name) if self.package.contains(&name) => self.tree(&name).map(Some),
            _ => Ok(None),
        }
    }

    /// Count the last item of `out` in the deck, against [`MAX_ITEMS`](crate::read::bounds::MAX_ITEMS) and
    /// [`MAX_TEXT_BYTES`](crate::read::bounds::MAX_TEXT_BYTES).
    pub(super) fn count(&mut self, out: &SlideOut) -> Result<(), PptxError> {
        charge(&mut self.items, &mut self.text_bytes, out)
    }
}

/// Which part of the chain a shape tree belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Inherited {
    Master,
    Layout,
    Own,
}

/// What every item of one shape tree reads.
pub(super) struct Context<'a> {
    /// The part whose relationships the items cite.
    pub(super) part: &'a Part,
    pub(super) chain: &'a Chain,
    pub(super) palette: Palette<'a>,
    pub(super) defaults: Option<&'a Element>,
    pub(super) inherited: Inherited,
}

impl Chain {
    /// The parts of the chain, the slide first.
    pub(super) fn parts(&self) -> impl Iterator<Item = &Part> {
        std::iter::once(self.slide.as_ref())
            .chain(self.layout.as_deref())
            .chain(self.master.as_deref())
    }

    /// The colour map of the slide: the master's, under the override the
    /// layout or the slide carries.
    pub(super) fn colour_map(&self) -> ColourMap {
        let overridden = [Some(&self.slide), self.layout.as_ref()]
            .into_iter()
            .flatten()
            .find_map(|p| {
                p.root
                    .child(Ns::P, "clrMapOvr")?
                    .child(Ns::A, "overrideClrMapping")
            });
        overridden
            .or_else(|| self.master.as_ref()?.root.child(Ns::P, "clrMap"))
            .map_or_else(ColourMap::default, ColourMap::read)
    }

    /// The shapes of the layout and of the master that `ph` inherits from,
    /// the layout's first. The layout matches by index, then by type; the
    /// master by type.
    pub(super) fn placeholders(&self, ph: &Placeholder) -> Vec<&Element> {
        let mut out = Vec::new();
        let mut layout_type = None;
        if let Some(layout) = &self.layout {
            let index = &layout.placeholders;
            let found = ph
                .index
                .as_ref()
                .and_then(|wanted| placeholder_at(layout, index.by_index.get(wanted)))
                .or_else(|| placeholder_at(layout, index.by_type.get(&ph.spelled)));
            if let Some((c, sp)) = found {
                layout_type = Some(c.spelled);
                out.push(sp);
            }
        }
        if let Some(master) = &self.master {
            let wanted = master_type(layout_type.as_deref().unwrap_or(&ph.spelled));
            if let Some((_, sp)) =
                placeholder_at(master, master.placeholders.by_master_type.get(wanted))
            {
                out.push(sp);
            }
        }
        out
    }
}

/// The type a master matches a placeholder by: a centred title is a title,
/// a subtitle and an object are a body.
pub(super) fn master_type(spelled: &str) -> &str {
    match spelled {
        "ctrTitle" => "title",
        "subTitle" | "obj" => "body",
        other => other,
    }
}

/// The items of one slide as the reader collects them, and the ids a
/// connector names its shapes by. Each id carries the edge of every
/// connection site the file numbers on its shape.
#[derive(Default)]
pub(super) struct SlideOut {
    pub(super) items: Vec<Item>,
    pub(super) ids: Vec<(String, Pos<SlideItems>, &'static [Site])>,
    /// The text of the title placeholder, the slide's name when its own
    /// carries none.
    pub(super) title: Option<String>,
}

impl SlideOut {
    /// Add `item`, and answer its position.
    pub(super) fn push(&mut self, item: Item) -> Pos<SlideItems> {
        let at = Pos::<SlideItems>::from_usize(self.items.len());
        self.items.push(item);
        at
    }
}
