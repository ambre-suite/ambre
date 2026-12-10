//! The slides of a deck. Each one takes its layout and its master flattened
//! onto it, with its effects, its notes, its background and its tree of items.

use ambre_core::Rgba;

use super::frame::Transform;
use super::package::Part;
use super::placeholders::{PlaceholderKind, placeholder};
use super::state::{Chain, Context, Inherited, Reader, SlideOut};
use super::style::{Palette, Theme};
use super::values::{alternate_holds, paragraphs};
use super::xml::{Element, Ns};
use crate::PptxError;
use crate::model::Slide;
use crate::opc::{PartName, RelKind};
use crate::report::{DeckConstruct, DeckOutcome};

/// The relationship type `name` of the office document namespace.
macro_rules! rel {
    ($name:literal) => {
        RelKind::new(concat!(
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/",
            $name
        ))
    };
}

impl Reader<'_> {
    /// The slide `part`, with what its layout and its master draw.
    pub(super) fn slide(
        &mut self,
        part: &PartName,
        defaults: Option<&Element>,
    ) -> Result<Slide, PptxError> {
        let slide = std::rc::Rc::new(Part::new(
            self.tree(part)?,
            self.package.relationships(part)?,
        ));
        let layout = self.related(&slide, rel!("slideLayout"))?;
        let master = match &layout {
            Some(layout) => self.related(layout, rel!("slideMaster"))?,
            None => None,
        };
        let theme = match &master {
            Some(master) => self
                .related(master, rel!("theme"))?
                .map(|theme| Theme::read(&theme.root)),
            None => None,
        }
        .unwrap_or_default();
        let chain = Chain {
            slide,
            layout,
            master,
        };
        let map = chain.colour_map();
        let palette = Palette {
            theme: &theme,
            map: &map,
        };
        let mut out = SlideOut::default();
        let background = self.background(&chain, palette);
        // A master and a layout draw their own shapes under the slide's,
        // unless the slide or the layout hides them.
        let shows = |part: &Part| part.root.attr("showMasterSp") != Some("0");
        if shows(&chain.slide) {
            if let (Some(master), true) = (&chain.master, chain.layout.as_deref().is_none_or(shows))
            {
                let master = std::rc::Rc::clone(master);
                self.tree_items(
                    &master,
                    &chain,
                    palette,
                    defaults,
                    Inherited::Master,
                    &mut out,
                )?;
            }
            if let Some(layout) = &chain.layout {
                let layout = std::rc::Rc::clone(layout);
                self.tree_items(
                    &layout,
                    &chain,
                    palette,
                    defaults,
                    Inherited::Layout,
                    &mut out,
                )?;
            }
        }
        let own = std::rc::Rc::clone(&chain.slide);
        self.tree_items(&own, &chain, palette, defaults, Inherited::Own, &mut out)?;
        self.effects(&chain.slide.root);
        let notes = self.notes(&chain.slide)?;
        let name = chain
            .slide
            .root
            .child(Ns::P, "cSld")
            .and_then(|c| c.attr("name"))
            .filter(|n| !n.trim().is_empty())
            .map(str::to_owned)
            .or(out.title)
            .unwrap_or_default();
        Ok(Slide {
            name,
            items: out.items,
            notes,
            background,
        })
    }

    /// A transition and the animations of one slide: neither reaches the
    /// deck, and the report names each.
    fn effects(&mut self, root: &Element) {
        if root.child(Ns::P, "transition").is_some() || alternate_holds(root, "transition") {
            self.report
                .record(DeckConstruct::Transition, DeckOutcome::Approximated);
        }
        if root
            .child(Ns::P, "timing")
            .is_some_and(|timing| timing.holds(Ns::P, "par"))
        {
            self.report
                .record(DeckConstruct::Animation, DeckOutcome::Dropped);
        }
    }

    /// The speaker notes of `slide`: the text of the body placeholder of
    /// its notes page, one line per paragraph.
    fn notes(&mut self, slide: &Part) -> Result<String, PptxError> {
        let Some(page) = self.related_once(slide, rel!("notesSlide"))? else {
            return Ok(String::new());
        };
        let body = page
            .child(Ns::P, "cSld")
            .and_then(|c| c.child(Ns::P, "spTree"))
            .and_then(|tree| {
                tree.elements()
                    .filter(|e| e.is(Ns::P, "sp"))
                    .find(|sp| placeholder(sp).is_some_and(|ph| ph.kind == PlaceholderKind::Body))
            })
            .and_then(|sp| sp.child(Ns::P, "txBody"))
            .map(|body| paragraphs(body).join("\n"))
            .unwrap_or_default();
        Ok(body.trim_end().to_owned())
    }

    /// The background of the slide: the first of the chain to set one.
    fn background(&mut self, chain: &Chain, palette: Palette<'_>) -> Option<Rgba> {
        let bg = chain
            .parts()
            .find_map(|part| part.root.child(Ns::P, "cSld")?.child(Ns::P, "bg"))?;
        if let Some(props) = bg.child(Ns::P, "bgPr") {
            self.fill(props, palette).flatten()
        } else {
            bg.child(Ns::P, "bgRef").and_then(|r| palette.first(r))
        }
    }

    /// The fill `props`, a `p:spPr` or a `p:bgPr`, names: `Some(None)` for
    /// no fill, `None` when it names none and leaves the fill to a style.
    /// A gradient, a pattern or a picture fill takes its first colour, and
    /// the report names it.
    pub(super) fn fill(&mut self, props: &Element, palette: Palette<'_>) -> Option<Option<Rgba>> {
        for child in props.elements() {
            match child.name() {
                "noFill" => return Some(None),
                "solidFill" => return Some(palette.first(child)),
                "gradFill" => {
                    self.report
                        .record(DeckConstruct::NonSolidFill, DeckOutcome::Approximated);
                    return Some(
                        child
                            .child(Ns::A, "gsLst")
                            .and_then(|stops| stops.elements().next())
                            .and_then(|stop| palette.first(stop)),
                    );
                }
                "pattFill" => {
                    self.report
                        .record(DeckConstruct::NonSolidFill, DeckOutcome::Approximated);
                    return Some(child.child(Ns::A, "fgClr").and_then(|c| palette.first(c)));
                }
                "blipFill" | "grpFill" => {
                    self.report
                        .record(DeckConstruct::NonSolidFill, DeckOutcome::Approximated);
                    return Some(None);
                }
                _ => {}
            }
        }
        None
    }

    /// Every item the shape tree of `part` draws, in paint order. A master
    /// and a layout draw their shapes alone: a placeholder of theirs is a
    /// prompt PowerPoint shows in its editor, never on the slide.
    fn tree_items(
        &mut self,
        part: &Part,
        chain: &Chain,
        palette: Palette<'_>,
        defaults: Option<&Element>,
        inherited: Inherited,
        out: &mut SlideOut,
    ) -> Result<(), PptxError> {
        let Some(tree) = part
            .root
            .child(Ns::P, "cSld")
            .and_then(|c| c.child(Ns::P, "spTree"))
        else {
            return Ok(());
        };
        let context = Context {
            part,
            chain,
            palette,
            defaults,
            inherited,
        };
        self.children(tree, &context, Transform::IDENTITY, out)
    }

    /// The items of the children of a shape tree or of a group, under
    /// `transform`.
    fn children(
        &mut self,
        parent: &Element,
        context: &Context<'_>,
        transform: Transform,
        out: &mut SlideOut,
    ) -> Result<(), PptxError> {
        for child in parent.elements() {
            match (child.ns, child.name()) {
                (Ns::P, "sp") => self.shape(child, context, transform, out)?,
                (Ns::P, "pic") => self.picture(child, context, transform, out)?,
                (Ns::P, "cxnSp") => self.connector(child, context, transform, out)?,
                (Ns::P, "grpSp") => {
                    self.report
                        .record(DeckConstruct::Group, DeckOutcome::Approximated);
                    let inner = child
                        .child(Ns::P, "grpSpPr")
                        .and_then(|props| props.child(Ns::A, "xfrm"))
                        .map_or(transform, |xfrm| transform.then(Transform::group(xfrm)));
                    self.children(child, context, inner, out)?;
                }
                (Ns::P, "graphicFrame") => self.frame(child, context, transform, out)?,
                (Ns::P, "contentPart") => {
                    self.report.record(DeckConstruct::Ink, DeckOutcome::Dropped)
                }
                (Ns::Mc, "AlternateContent") => {
                    // The fallback is what a reader that knows no extension
                    // draws: a picture of a SmartArt or of an equation.
                    if let Some(fallback) = child.child(Ns::Mc, "Fallback") {
                        self.children(fallback, context, transform, out)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}
