//! The PresentationML reader (ECMA-376 Part 1, sections 13 and 19). It
//! reads the parts of a `.pptx` package into a [`Deck`](crate::model::Deck), and reports what
//! the deck could not hold.
//!
//! The reader flattens the inheritance of a presentation. Each slide
//! carries what its master and its layout draw, and its background. Each
//! placeholder takes the place and the text style its chain gives it. The deck thus holds every item where PowerPoint shows it, and
//! the application that maps it needs no master.
//!
//! | In the file | In the deck | Outcome in the report |
//! | :--- | :--- | :--- |
//! | a shape, a text box, a placeholder | a shape with its text | carried |
//! | a picture, PNG or JPEG | a picture | carried |
//! | a connector | a connector bound to its shapes | carried |
//! | the notes page | the notes of its slide | carried |
//! | a group | its members, ungrouped | approximated |
//! | the runs of a text, its alignment, its lists | the same, run by run and paragraph by paragraph | carried |
//! | a link, a highlight, a superscript, a list that starts past one | the text without it | approximated |
//! | a gradient, pattern or picture fill | its first colour | approximated |
//! | an outline the model lacks | its bounding box | approximated |
//! | a video | its poster frame | approximated |
//! | a transition | nothing: the deck plays its own | approximated |
//! | an embedded object | its preview picture | approximated |
//! | a table | a shape per cell, with its text | approximated |
//! | a chart | a chart of its cached values | |
//! | a chart of a kind Ambre does not draw | a text box of its title and its cached values | approximated |
//! | SmartArt | the picture of its fallback, or nothing | approximated or dropped |
//! | an animation, an audio clip, an ink drawing | nothing | dropped |
//! | a picture in another encoding | nothing | dropped |

/// The text both readers build, run by run.
mod body;
/// The bounds of a read and the weight of each item.
mod bounds;
/// The charts both formats hold.
mod chart;
/// The frame of an item and the transform of a group.
mod frame;
/// The tables and the charts a graphic frame holds.
mod graphic;
/// The reader of an OpenDocument presentation.
mod odp;
/// The package, its presentation part and the slide size.
mod package;
/// The placeholders a slide shape inherits from.
mod placeholders;
/// The items of a tree: shapes, pictures, frames and connectors.
mod shapes;
/// The slides, their notes, their backgrounds and their trees.
mod slides;
/// The reader and what it holds while it reads.
mod state;
/// The theme, the colour map and the run styles a text inherits.
mod style;
/// The text of a shape, resolved through its chain.
mod text;
/// The attribute values of a shape.
mod values;

use ambre_opc::dom as xml;

pub use odp::read_odp;
pub use package::read;

/// The tests of the PowerPoint reader.
#[cfg(test)]
mod tests;
