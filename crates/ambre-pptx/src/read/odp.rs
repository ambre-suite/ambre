//! The OpenDocument presentation reader (ODF 1.3, part 3, sections 9 and
//! 10). It reads an `.odp` package into the [`Deck`] the PowerPoint
//! reader answers. The bounds and the report are the same, so one map lays
//! both onto the board.
//!
//! The reader flattens the inheritance of a presentation as the PowerPoint
//! reader does. Each page carries what its master page draws, and the
//! background its chain gives it. Each shape takes each property from the
//! first style of its chain that sets it. Each length lands on the grid of
//! English Metric Units. Each turn lands on the grid of a 60 000th of a
//! degree. A file thus reads as its PowerPoint twin reads.
//!
//! | In the file | In the deck | Outcome in the report |
//! | :--- | :--- | :--- |
//! | a rectangle, an ellipse, a custom shape, a text frame | a shape with its text | carried |
//! | a path, a polygon, a polyline | a freeform shape | carried |
//! | a picture, PNG or JPEG | a picture | carried |
//! | a connector | a connector bound to its shapes | carried |
//! | the notes page | the notes of its slide | carried |
//! | a group | its members, ungrouped | approximated |
//! | a text of several styles | the style of its first run | approximated |
//! | a gradient, hatch or bitmap fill | its first colour | approximated |
//! | an outline the model lacks, an arc of a path | its bounding box, a line | approximated |
//! | a video | its poster frame | approximated |
//! | a transition | nothing: the deck plays its own | approximated |
//! | an embedded object | its replacement picture | approximated |
//! | a chart, a table | the picture of its replacement, or nothing | approximated or dropped |
//! | an animation, an audio clip | nothing | dropped |
//! | a picture in another encoding | nothing | dropped |

use crate::read::odp::state::OdpReader;
use crate::read::odp::styles::StyleIndex;
use ambre_core::Count;

use super::package::unreadable;
use super::xml::{self, Element, Ns};
use crate::PptxError;
use crate::model::{Deck, ImportedDeck};
use crate::opc::odf::{self, OdfPackage, OdfType};
use crate::opc::{OpcError, PartName};
use crate::report::DeckReport;

/// The paths of a shape.
mod path;
/// The shapes, frames, pictures and connectors of a page.
mod shapes;
/// The reader and the walk of a page.
mod state;
/// The styles and the index that resolves them.
mod styles;
/// The paragraphs and runs of a shape.
mod text;
/// The attribute values of the format.
mod values;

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
fn tree(package: &mut OdfPackage<'_>, name: &PartName) -> Result<Option<Element>, PptxError> {
    let Some(bytes) = package.part(name)? else {
        return Ok(None);
    };
    super::xml::parse(&bytes).map(Some).map_err(unreadable)
}

/// The document a style name is looked up in: an automatic style of the
/// content part is unknown to the styles part, and the reverse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Doc {
    Content,
    Styles,
}

/// The tests of the OpenDocument reader.
#[cfg(test)]
mod tests;
