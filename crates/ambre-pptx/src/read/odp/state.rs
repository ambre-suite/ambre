//! The state of the reader: the reader, the page it is on and the owner of an
//! item. Also the walk of a page's children and layers.

use ambre_core::{Count, Octets, Rgba};

use super::Doc;
use super::styles::{Family, Layer, Prop, Props, StyleIndex};
use super::text::paragraphs;
use super::values::descendants;
use crate::PptxError;
use crate::model::Slide;
use crate::opc::odf::OdfPackage;
use crate::read::bounds::{DeckItems, charge};
use crate::read::state::SlideOut;
use crate::read::xml::{Element, Ns};
use crate::report::{DeckConstruct, DeckOutcome, DeckReport};

/// The walk of one package: the style index, the report and the bounds.
pub(super) struct OdpReader<'p, 'a> {
    pub(super) package: OdfPackage<'p>,
    pub(super) index: StyleIndex<'a>,
    pub(super) report: DeckReport,
    /// The items the deck holds so far, against [`MAX_ITEMS`](crate::read::bounds::MAX_ITEMS).
    pub(super) items: Count<DeckItems>,
    /// The picture bytes the deck holds so far, against [`MAX_PICTURE_BYTES`](crate::read::bounds::MAX_PICTURE_BYTES).
    pub(super) picture_bytes: Count<Octets>,
    /// The text bytes the deck holds so far, against the text bound of a
    /// flattened deck (`W303`).
    pub(super) text_bytes: Count<Octets>,
}

/// Whether a frame landed a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Landed {
    Picture,
    Nothing,
}

/// Which page an item belongs to: a master page draws its own shapes and
/// never its placeholders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Owner {
    Master,
    Own,
}

/// What every item of one page reads.
#[derive(Clone, Copy)]
pub(super) struct PageContext<'e> {
    pub(super) doc: Doc,
    pub(super) owner: Owner,
    pub(super) master: Option<&'e Element>,
}

impl OdpReader<'_, '_> {
    /// The page `page`, with what its master page draws.
    pub(super) fn slide(&mut self, page: &Element) -> Result<Slide, PptxError> {
        let master = self.index.master(page);
        let mut out = SlideOut::default();
        if let Some(master) = master {
            let context = PageContext {
                doc: Doc::Styles,
                owner: Owner::Master,
                master: None,
            };
            self.children(master, context, &mut out)?;
        }
        let context = PageContext {
            doc: Doc::Content,
            owner: Owner::Own,
            master,
        };
        self.children(page, context, &mut out)?;
        let background = self.background(page, master);
        self.effects(page);
        let notes = match page
            .child(Ns::Presentation, "notes")
            .and_then(|notes| {
                notes
                    .elements()
                    .find(|e| e.attr_in(Ns::Presentation, "class") == Some("notes"))
            })
            .and_then(|frame| frame.child(Ns::Draw, "text-box"))
        {
            Some(body) => self.paragraphs_text(&paragraphs(body))?,
            None => String::new(),
        };
        // The notes count against the text bound, as the text of an item
        // does (audit `W708`).
        self.text_bytes = self.text_bytes.plus(Count::of(notes.len()));
        if self.text_bytes > crate::read::bounds::MAX_TEXT_BYTES {
            return Err(PptxError::TooLarge);
        }
        // A page LibreOffice names itself, `page1`, carries no title of the
        // user's.
        let generated = |n: &str| {
            n.strip_prefix("page")
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        };
        let name = page
            .attr_in(Ns::Draw, "name")
            .filter(|n| !n.trim().is_empty() && !generated(n))
            .map(str::to_owned)
            .or(out.title)
            .unwrap_or_default();
        Ok(Slide {
            name,
            items: out.items,
            notes: notes.trim_end().to_owned(),
            background,
        })
    }

    /// The background of the page: its own drawing page style first, then
    /// its master's.
    fn background(&mut self, page: &Element, master: Option<&Element>) -> Option<Rgba> {
        let layers: Vec<Layer<'_>> = [(Doc::Content, Some(page)), (Doc::Styles, master)]
            .into_iter()
            .filter_map(|(doc, e)| {
                Some(Layer {
                    doc,
                    family: Family::DrawingPage,
                    name: e?.attr_in(Ns::Draw, "style-name")?,
                })
            })
            .collect();
        layers
            .iter()
            .find_map(|layer| self.fill(&[*layer], Props::DrawingPage))
            .flatten()
    }

    /// A transition and the animations of one page: neither reaches the
    /// deck, and the report names each.
    fn effects(&mut self, page: &Element) {
        let style = page.attr_in(Ns::Draw, "style-name").map(|name| Layer {
            doc: Doc::Content,
            family: Family::DrawingPage,
            name,
        });
        let set = |prop: Prop| {
            style
                .and_then(|l| self.index.in_chain(l, prop))
                .is_some_and(|v| v != "none")
        };
        let styled = set(Prop::new(
            Props::DrawingPage,
            Ns::Presentation,
            "transition-type",
        )) || set(Prop::new(
            Props::DrawingPage,
            Ns::Presentation,
            "transition-style",
        )) || set(Prop::new(Props::DrawingPage, Ns::Smil, "type"));
        let timing = page.child(Ns::Anim, "par");
        let filtered = timing.is_some_and(|t| t.holds(Ns::Anim, "transitionFilter"));
        if styled || filtered {
            self.report
                .record(DeckConstruct::Transition, DeckOutcome::Approximated);
        }
        let animated = timing.is_some_and(|t| {
            descendants(t).any(|e| {
                matches!(
                    e.attr_in(Ns::Presentation, "node-type"),
                    Some("main-sequence" | "interactive-sequence")
                ) && e.elements().next().is_some()
            })
        });
        if animated {
            self.report
                .record(DeckConstruct::Animation, DeckOutcome::Dropped);
        }
    }

    /// The items of the children of a page, a master page or a group.
    fn children(
        &mut self,
        parent: &Element,
        context: PageContext<'_>,
        out: &mut SlideOut,
    ) -> Result<(), PptxError> {
        for child in parent.elements() {
            if child.ns != Ns::Draw {
                continue;
            }
            match child.name() {
                "rect" | "ellipse" | "circle" | "custom-shape" | "line" | "path" | "polygon"
                | "polyline" | "regular-polygon" | "caption" => {
                    self.shape(child, child, context, out)?;
                }
                "frame" => self.frame(child, context, out)?,
                "connector" => self.connector(child, context, out)?,
                "g" => {
                    self.report
                        .record(DeckConstruct::Group, DeckOutcome::Approximated);
                    self.children(child, context, out)?;
                }
                "a" => self.children(child, context, out)?,
                _ => {}
            }
        }
        Ok(())
    }

    /// The styles a shape names: its graphic or presentation style, then
    /// the paragraph style of its text.
    pub(super) fn layers<'e>(shape: &'e Element, doc: Doc) -> Vec<Layer<'e>> {
        let graphic = shape
            .attr_in(Ns::Presentation, "style-name")
            .map(|name| Layer {
                doc,
                family: Family::Presentation,
                name,
            })
            .or_else(|| {
                shape.attr_in(Ns::Draw, "style-name").map(|name| Layer {
                    doc,
                    family: Family::Graphic,
                    name,
                })
            });
        graphic.into_iter().collect()
    }

    /// Count the last item of `out` in the deck, against the item and the
    /// text bounds of a flattened deck.
    pub(super) fn count(&mut self, out: &SlideOut) -> Result<(), PptxError> {
        charge(&mut self.items, &mut self.text_bytes, out)
    }
}
