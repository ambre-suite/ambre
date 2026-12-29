//! The entry of the reader: the parts it walks, the pictures it asks for, and
//! the bounds of the walk.

use ambre_core::{Count, Octets, Payload};
use ambre_docx::WordConstruct;
use ambre_docx::model::{ImageBytes, WordDocument};
use ambre_docx::report::{Outcome, WordReport};
use ambre_opc::MAX_TREE_NODES;
use ambre_opc::tree::TreeNodes;

use crate::OdtError;
use crate::read::state::{Family, Reader, Scope};
use crate::xml::{Element, Ns};

/// The most grid columns or rows one repeat attribute adds. A hostile file
/// may ask for millions, and a text table holds far fewer.
pub(super) const MAX_REPEAT: u32 = 1024;

/// The most a run of `text:s` writes, for the same reason.
pub(super) const MAX_SPACES: u32 = 1024;

/// The most styles one chain of parents reads, the style itself included.
/// LibreOffice derives a few levels; the ODP reader stops at the same count.
pub(super) const MAX_CHAIN: usize = 32;

/// The most nodes the walk may visit for one document: twice the node bound
/// of a tree. A walk visits each node of the body and of the bands once.
/// So only the copies of a repeated row or cell pass it (`W302`).
const MAX_WALK: Count<TreeNodes> = MAX_TREE_NODES.plus(MAX_TREE_NODES);

/// The most bytes of text the walk may write for one document: the bound of
/// the parts read together. The spaces of `text:s` count, so a file of
/// short space marks meets it as a file of long text does (`W302`).
pub(super) const MAX_TEXT: Count<Octets> = ambre_opc::MAX_INFLATED;

/// What the walk built so far for one document. The tree bounds what one
/// part holds; this bounds what the walk makes of it, copies included.
#[derive(Default)]
pub(super) struct Built {
    steps: Count<TreeNodes>,
    text: Count<Octets>,
}

impl Built {
    /// Charge one node visited.
    pub(super) fn step(&mut self) -> Result<(), OdtError> {
        let steps = self.steps.incremented();
        if steps > MAX_WALK {
            return Err(OdtError::TooLarge);
        }
        self.steps = steps;
        Ok(())
    }

    /// Charge `len` bytes of text, about to join a run.
    pub(super) fn text(&mut self, len: Count<Octets>) -> Result<(), OdtError> {
        let bytes = self.text.plus(len);
        if bytes > MAX_TEXT {
            return Err(OdtError::TooLarge);
        }
        self.text = bytes;
        Ok(())
    }
}

/// The parsed parts a reader reads. `content` is the root of `content.xml`,
/// and the other two are absent when the package carries none.
pub struct Parts<'a> {
    pub content: &'a Element,
    pub styles: Option<&'a Element>,
    pub meta: Option<&'a Element>,
}

/// Where the reader finds the bytes of a picture the text embeds.
pub trait Pictures {
    /// The bytes of the part at `path`, or `None` when the package holds
    /// none.
    ///
    /// # Errors
    ///
    /// The package's error, a part past its bound included.
    fn picture(&mut self, path: &str) -> Result<Option<Payload<ImageBytes>>, OdtError>;
}

/// The named styles of `reader` that the writer gives a text with none of
/// its own, as it writes them. These read as no style, so a written text
/// reads back as it left. A file that changed one keeps it.
fn own_styles(reader: &Reader) -> std::collections::BTreeSet<(Family, String)> {
    let written = crate::write::write_parts(&WordDocument::default()).styles;
    let Ok(root) = crate::xml::parse(&written) else {
        return std::collections::BTreeSet::new();
    };
    let mut writer = Reader::default();
    writer.read_styles(&root);
    writer
        .styles
        .iter()
        .filter(|(_, def)| !def.automatic)
        .map(|(key, _)| key.clone())
        .filter(|key| {
            reader.word_style(key).is_some() && reader.word_style(key) == writer.word_style(key)
        })
        .collect()
}

/// The document the parts hold, and what the reading carried and lost.
///
/// # Errors
///
/// [`OdtError::NotText`] for parts that hold no text document.
pub fn read_parts(
    parts: &Parts<'_>,
    pictures: &mut dyn Pictures,
    macros: bool,
) -> Result<(WordDocument, WordReport), OdtError> {
    let text = parts
        .content
        .child(Ns::Office, "body")
        .and_then(|body| body.child(Ns::Office, "text"))
        .ok_or(OdtError::NotText)?;
    let mut reader = Reader::default();
    if macros {
        reader.report.record(WordConstruct::Macro, Outcome::Dropped);
    }
    for root in [parts.styles, Some(parts.content)].into_iter().flatten() {
        reader.read_styles(root);
    }
    reader.drop_repeated_spaces();
    reader.own = own_styles(&reader);
    if let Some(changes) = text.child(Ns::Text, "tracked-changes") {
        reader.read_changes(changes);
    }
    reader.column = parts.styles.and_then(crate::read::frames::text_width);
    let mut document = WordDocument {
        body: reader.blocks(text, &mut Scope::default(), pictures)?,
        ..WordDocument::default()
    };
    if let Some(styles) = parts.styles {
        reader.master_page(styles, &mut document, pictures)?;
    }
    document.title = parts
        .meta
        .and_then(|meta| meta.child(Ns::Office, "meta"))
        .and_then(|meta| meta.child(Ns::DublinCore, "title"))
        .map(Element::text)
        .filter(|title| !title.is_empty());
    // The Word reader meets the notes and the comments in parts of their
    // own, after the body and its bands. So the report names them there.
    for (count, construct) in [
        (reader.footnotes.len(), WordConstruct::Footnote),
        (reader.endnotes.len(), WordConstruct::Endnote),
        (reader.comments.len(), WordConstruct::Comment),
    ] {
        for _ in 0..count {
            reader.report.record(construct, Outcome::Carried);
        }
    }
    document.styles = reader.word_styles();
    document.default_paragraph.line = reader.default_line;
    document.footnotes = std::mem::take(&mut reader.footnotes);
    document.endnotes = std::mem::take(&mut reader.endnotes);
    document.comments = std::mem::take(&mut reader.comments);
    Ok((document, reader.report))
}
