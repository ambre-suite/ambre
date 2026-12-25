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
//! | the runs of a text, its alignment, its lists | the same, run by run and paragraph by paragraph | carried |
//! | a link, a superscript, a list that starts past one | the text without it | approximated |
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

/// The entry point: the deck a presentation holds, and the part trees it reads.
mod deck;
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

pub use deck::read_odp;
use deck::{Doc, tree};

/// The tests of the OpenDocument reader.
#[cfg(test)]
mod tests;
