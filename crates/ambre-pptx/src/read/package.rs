//! The entry of the reader: the package, its presentation part, the parts it
//! relates and the slide size.

use std::collections::BTreeMap;

use ambre_core::{Count, PrintLength, Pt};

use super::placeholders::Placeholders;
use super::state::Reader;
use super::xml::{self, Element, Ns};
use crate::PptxError;
use crate::model::{Deck, ImportedDeck, PictureBytes, SlideSize};
use crate::opc::{Package, PartBytes, PartName, RelId, RelKind, RelTarget, Relationship};
use crate::report::DeckReport;

/// The English Metric Units in one point.
pub(super) const EMU_PER_PT: f32 = 12_700.0;

/// The bytes of a picture part are the bytes of a picture of the deck.
impl ambre_core::Becomes<PictureBytes> for PartBytes {}

/// The size of text a level of the chain leaves unset: the default of a
/// DrawingML run.
pub(super) const DEFAULT_TEXT_SIZE: PrintLength<Pt> = PrintLength::<Pt>::new(18.0);

/// The space between the edge of a text box and its text, when its body
/// names none: 0.1 inch.
pub(super) const DEFAULT_INSET: PrintLength<Pt> = PrintLength::<Pt>::new(7.2);

/// The deck a PowerPoint file holds, and the report of what it lost.
///
/// # Errors
///
/// * [`PptxError::Package`] for bytes that open as no package, or past a
///   bound of the package layer;
/// * [`PptxError::NoPresentation`] for a package of no presentation;
/// * [`PptxError::Unreadable`] for a part that is no well-formed XML;
/// * [`PptxError::NoSlide`] for a presentation of no slide;
/// * [`PptxError::TooLarge`] past the bounds of a flattened deck.
pub fn read(bytes: &[u8]) -> Result<ImportedDeck, PptxError> {
    let mut reader = Reader {
        package: Package::open(bytes)?,
        parts: BTreeMap::new(),
        report: DeckReport::default(),
        items: Count::ZERO,
        picture_bytes: Count::ZERO,
        text_bytes: Count::ZERO,
    };
    let presentation = reader
        .package
        .related(&crate::opc::root(), RelKind::OFFICE_DOCUMENT)?
        .ok_or(PptxError::NoPresentation)?;
    if !reader
        .package
        .content_type(&presentation)
        .is_some_and(|t| t.contains("presentationml"))
    {
        return Err(PptxError::NoPresentation);
    }
    let root = reader.tree(&presentation)?;
    let size = slide_size(&root);
    let defaults = root.child(Ns::P, "defaultTextStyle").cloned();
    let rels = targets(&reader.package.relationships(&presentation)?);
    let slide_parts: Vec<PartName> = root
        .child(Ns::P, "sldIdLst")
        .map(|list| {
            list.elements()
                .filter(|e| e.is(Ns::P, "sldId"))
                .filter_map(|e| target(&rels, e.attr_in(Ns::R, "id")?))
                .collect()
        })
        .unwrap_or_default();
    if slide_parts.is_empty() {
        return Err(PptxError::NoSlide);
    }
    let mut slides = Vec::with_capacity(slide_parts.len());
    for part in &slide_parts {
        slides.push(reader.slide(part, defaults.as_ref())?);
    }
    Ok(ImportedDeck {
        deck: Deck { size, slides },
        report: reader.report,
    })
}

/// The error of a part that does not read as a tree. A tree past its
/// bound makes the deck too large. Any other error makes it unreadable.
pub(super) const fn unreadable(error: xml::XmlError) -> PptxError {
    match error {
        xml::XmlError::TooLarge => PptxError::TooLarge,
        xml::XmlError::Malformed | xml::XmlError::DocumentType | xml::XmlError::TooDeep => {
            PptxError::Unreadable
        }
    }
}

/// The part each relationship id of `rels` names. The first relationship
/// of an id wins, as a scan of the list finds it. A lookup reads the map,
/// so a part of many references to many relationships costs no scan per
/// reference (`W305`).
fn targets(rels: &[Relationship]) -> BTreeMap<RelId, Option<PartName>> {
    let mut out = BTreeMap::new();
    for rel in rels {
        out.entry(rel.id.clone())
            .or_insert_with(|| match &rel.target {
                RelTarget::Part(name) => Some(name.clone()),
                RelTarget::External(_) => None,
            });
    }
    out
}

/// The part a relationship id names among `targets`.
pub(super) fn target(targets: &BTreeMap<RelId, Option<PartName>>, id: &str) -> Option<PartName> {
    targets.get(&RelId::new(id)).cloned().flatten()
}

/// The slide size `p:sldSz` declares, held to the bounds a presentation
/// accepts. A file that names none takes the widescreen slide.
fn slide_size(root: &Element) -> SlideSize {
    let Some(size) = root.child(Ns::P, "sldSz") else {
        return SlideSize::WIDESCREEN;
    };
    match (length(size, "cx"), length(size, "cy")) {
        (Some(width), Some(height)) => SlideSize {
            width: width.clamp(SlideSize::MIN_EDGE, SlideSize::MAX_EDGE),
            height: height.clamp(SlideSize::MIN_EDGE, SlideSize::MAX_EDGE),
        },
        _ => SlideSize::WIDESCREEN,
    }
}

/// The length an attribute holds in English Metric Units, as points.
pub(super) fn length(element: &Element, name: &str) -> Option<PrintLength<Pt>> {
    element
        .attr(name)
        .and_then(|v| v.parse::<f64>().ok())
        .map(|emu| (emu / f64::from(EMU_PER_PT)) as f32)
        .filter(|pt| pt.is_finite())
        .map(PrintLength::<Pt>::new)
}

/// One part, read, with the relationships it holds, indexed once.
pub(super) struct Part {
    pub(super) root: Element,
    pub(super) rels: Vec<Relationship>,
    /// The part each relationship id names, read by [`target`].
    pub(super) targets: BTreeMap<RelId, Option<PartName>>,
    pub(super) placeholders: Placeholders,
}

impl Part {
    pub(super) fn new(root: Element, rels: Vec<Relationship>) -> Self {
        let targets = targets(&rels);
        let placeholders = Placeholders::of(&root);
        Self {
            root,
            rels,
            targets,
            placeholders,
        }
    }
}
