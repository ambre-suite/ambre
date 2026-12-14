//! The entry point of the OpenDocument reader: the deck a presentation holds.
//! It also holds the tree of a part, and the document a style name names.

use super::*;

/// The deck an OpenDocument presentation holds, and the report of what it
/// lost. The deck is the one the PowerPoint reader answers for the same
/// presentation saved as `.pptx`.
///
/// # Errors
///
/// * [`PptxError::Package`] for bytes that open as no package, or past a
///   bound of the package layer;
/// * [`PptxError::NoPresentation`] for a package of another document, or one
///   with no content part;
/// * [`PptxError::Unreadable`] for a part that is no well-formed XML;
/// * [`PptxError::NoSlide`] for a presentation of no page;
/// * [`PptxError::TooLarge`] past the bounds of a flattened deck.
pub fn read_odp(bytes: &[u8]) -> Result<ImportedDeck, PptxError> {
    let mut package = odf::open(bytes, OdfType::PRESENTATION).map_err(|e| match e {
        OpcError::OtherDocument | OpcError::MissingPart(_) => PptxError::NoPresentation,
        other => PptxError::Package(other),
    })?;
    let part = |name: &str| PartName::new(name).ok_or(PptxError::NoPresentation);
    let content = tree(&mut package, &part("content.xml")?)?.ok_or(PptxError::NoPresentation)?;
    let styles = tree(&mut package, &part("styles.xml")?)?;
    let index = StyleIndex::of(&content, styles.as_ref());
    let pages: Vec<&Element> = content
        .path(Ns::Office, &["body", "presentation"])
        .map(|p| p.elements().filter(|e| e.is(Ns::Draw, "page")).collect())
        .unwrap_or_default();
    let Some(first) = pages.first() else {
        return Err(PptxError::NoSlide);
    };
    let size = index.slide_size(first);
    let mut reader = OdpReader {
        package,
        index,
        report: DeckReport::default(),
        items: Count::ZERO,
        picture_bytes: Count::ZERO,
        text_bytes: Count::ZERO,
    };
    let mut slides = Vec::with_capacity(pages.len());
    for page in pages {
        slides.push(reader.slide(page)?);
    }
    Ok(ImportedDeck {
        deck: Deck { size, slides },
        report: reader.report,
    })
}

/// The tree of the part `name`, or `None` when the package holds none.
pub(super) fn tree(
    package: &mut OdfPackage<'_>,
    name: &PartName,
) -> Result<Option<Element>, PptxError> {
    let Some(bytes) = package.part(name)? else {
        return Ok(None);
    };
    super::xml::parse(&bytes).map(Some).map_err(unreadable)
}

/// The document a style name is looked up in: an automatic style of the
/// content part is unknown to the styles part, and the reverse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Doc {
    Content,
    Styles,
}
