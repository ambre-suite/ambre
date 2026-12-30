//! The PresentationML writer: a [`Deck`] to the parts of a `.pptx` package
//! (ECMA-376 Part 1, sections 13 and 19).
//!
//! The package holds one master, one blank layout and one theme. Every slide
//! thus carries its items itself, and a reader sees them where the deck put
//! them. A slide with notes gets a notes page under one notes master.
//!
//! Every item the model holds reaches the file:
//!
//! | Item | What the file holds |
//! | :--- | :--- |
//! | a shape | a preset or a custom geometry, with its text |
//! | a picture | an embedded PNG |
//! | a chart | a chart part, and a workbook of its values |
//! | a connector | a connection shape bound to the shapes at its ends |
//!
//! The model is the whole of what the writer carries, so it reports nothing
//! of its own.

use crate::pml::slide::open_tree;
use crate::pml::slide::slide_xml;
use ambre_client_core::FileBytes;
use ambre_core::{Becomes, Payload, PrintLength, Pt};

use crate::PptxError;
use crate::model::{Deck, Picture, PictureBytes, PictureFormat};
use crate::opc::{self, PackageWriter, PartBytes, PartName, RelId, RelKind, RelTarget};
use crate::xml::Xml;

/// The charts of a deck and the workbook each embeds.
mod chart;
/// The namespaces, the content types and the relationship types a part names.
mod names;
/// The writer of a deck: the package, its static parts and its pictures.
mod package;
/// The presentation part and the notes page of a slide.
mod presentation;
/// The part of one slide and the shapes it holds.
mod slide;
/// The text of a shape: its paragraphs, its lists and its runs.
mod text;
/// The lengths a part writes: English Metric Units and text sizes.
mod units;

use names::{NS_A, NS_P, NS_R, THEME_TYPE, part, pml_type, rel, rel_kind};
use package::Media;
pub use package::write;
use presentation::{notes_xml, presentation_xml};
use units::{MAX_TEXT_SIZE, MIN_TEXT_SIZE, ONE_EMU, emu};
