//! The board walk of the PowerPoint export (`toile-pptx-export`): one source
//! per slide, in play order, for the map of
//! [`export_pptx`](crate::logic::interop::export_pptx).
//!
//! Read-only by construction: every access here is a `get`, and nothing
//! commits (`TOILE-IO-024`).

use ambre_core::hash::HashSet;

use ambre_core::id::{Element, Id};
use kurbo::Rect;

use super::ToileState;
use super::codec::str_of;
use super::names::{ConnectorKey, ElementKey};
use crate::logic::document::values::{ElementKind, NodeId};
use crate::logic::interop::{PptxConnector, PptxElement, PptxExport, PptxSlideSource, export_pptx};

/// The stem of the name a PowerPoint export carries. The PDF of the deck
/// carries the same stem: the Logic thread holds a document, not its title.
pub(super) const PPTX_STEM: &str = "deck";

/// The media type of a PowerPoint package.
pub(super) const PPTX_MEDIA_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.presentation";

impl ToileState {
    /// The deck as the PowerPoint model, with what it approximates and drops.
    ///
    /// One slide per frame the deck still resolves, in play order. A board
    /// with no deck gives one slide framing its whole content, as the PDF
    /// export does. `None` when the board holds no element: a file of no
    /// slide is a file the user cannot tell from a broken one.
    #[must_use]
    pub fn export_pptx_deck(&self) -> Option<PptxExport> {
        let order = self.slide_order();
        let deck: HashSet<Id<Element>> = order.iter().map(|f| f.clone().into()).collect();
        let mut regions: Vec<(Option<Id<Element>>, Rect)> = order
            .into_iter()
            .filter_map(|frame| {
                let id: Id<Element> = frame.into();
                self.element_rect(&id).map(|rect| (Some(id), rect))
            })
            .collect();
        if regions.is_empty() {
            let whole = self.bounds.values().copied().reduce(|a, b| a.union(b))?;
            regions.push((None, whole));
        }
        let elements = self.pptx_elements();
        let slides: Vec<PptxSlideSource> = regions
            .into_iter()
            .map(|(frame, region)| {
                let on_slide = elements
                    .iter()
                    .filter(|el| meets(el.element.rect, region))
                    // A frame of the deck is a slide of its own.
                    .filter(|el| el.element.kind != ElementKind::Frame || !deck.contains(&el.id))
                    .cloned()
                    .collect();
                let ground = frame
                    .as_ref()
                    .and_then(|id| self.element_map(id))
                    .and_then(|em| self.style_read(&em).fill);
                let (name, notes) = frame.as_ref().map_or_else(Default::default, |id| {
                    let name = self
                        .element_map(id)
                        .and_then(|em| str_of(&em, ElementKey::Name))
                        .unwrap_or_default();
                    let notes = self
                        .frame(id)
                        .and_then(|f| self.notes(&f))
                        .unwrap_or_default();
                    (name, notes)
                });
                PptxSlideSource {
                    frame: region,
                    name,
                    notes,
                    ground,
                    elements: on_slide,
                    connectors: self.pptx_connectors(region),
                }
            })
            .collect();
        Some(export_pptx(&slides))
    }

    /// Every element of the board, in paint order, with the samples of a
    /// freehand stroke.
    fn pptx_elements(&self) -> Vec<PptxElement> {
        self.layer_order()
            .iter()
            .filter_map(|node| match node {
                NodeId::Element(id) => {
                    let element = self.export_element(id)?;
                    let stroke = match element.kind {
                        ElementKind::Drawing => self
                            .element_map(id)
                            .map(|em| self.stroke_of(&em, element.rect))
                            .unwrap_or_default(),
                        _ => Vec::new(),
                    };
                    Some(PptxElement {
                        id: id.clone(),
                        element,
                        stroke,
                    })
                }
                NodeId::Connector(_) => None,
            })
            .collect()
    }

    /// Every connector whose line meets `region`, in the paint order of the
    /// board. A connector whose end lost its element draws nowhere, and
    /// leaves nothing.
    fn pptx_connectors(&self, region: Rect) -> Vec<PptxConnector> {
        let wires = self.wires();
        self.layer_order()
            .iter()
            .filter_map(|node| match node {
                NodeId::Connector(id) => wires.get(id).map(|w| (id, &w.conn)),
                NodeId::Element(_) => None,
            })
            .filter_map(|(id, conn)| {
                let ends = conn.ends(self.standing())?;
                if !meets(conn.hull(ends), region) {
                    return None;
                }
                let cm = self.connector_map(id)?;
                let caption = cm
                    .get(ConnectorKey::Label)
                    .and_then(|v| v.into_container().ok())
                    .and_then(|c| c.into_text().ok())
                    .map(|t| t.to_string())
                    .unwrap_or_default();
                Some(PptxConnector {
                    from: conn.from.clone(),
                    from_anchor: conn.from_anch,
                    start: ends[0],
                    to: conn.to.clone(),
                    to_anchor: conn.to_anch,
                    end: ends[1],
                    path: conn.path_type,
                    caps: conn.arrows,
                    style: self.style_read(&cm),
                    caption,
                })
            })
            .collect()
    }
}

/// Whether two boxes meet, edges included: a line of no height still lies on
/// the slide it crosses.
fn meets(a: Rect, b: Rect) -> bool {
    a.x0 <= b.x1 && a.x1 >= b.x0 && a.y0 <= b.y1 && a.y1 >= b.y0
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "pptx_export_tests.rs"]
mod tests;
