//! The entry of the reader: the package, its main part and the parts each
//! part relates.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{NoteKind, ParagraphFormat, RunFormat, WordDocument, WordStyle};
use crate::opc::{self, Package, PartName, RelId, RelKind, RelTarget, Relationship};
use crate::read::state::{Fields, Reader};
use crate::read::styles::{read_defaults, read_numbering, read_styles, word_styles};
use crate::report::WordReport;
use crate::xml::{self, Element, Ns};
use crate::{DocxError, rel};

/// A document read, and what the reading carried and lost.
#[derive(Debug)]
pub struct Decoded {
    pub document: WordDocument,
    pub report: WordReport,
}

/// The document a `.docx`, `.docm` or `.dotx` package holds.
///
/// # Errors
///
/// A [`DocxError`] when the bytes are no Word package or a part the
/// document needs does not read. A package past a bound of [`opc`] fails
/// too.
pub fn read(bytes: &[u8]) -> Result<Decoded, DocxError> {
    let mut package = Package::open(bytes)?;
    let main = package
        .related(&opc::root(), RelKind::OFFICE_DOCUMENT)?
        .ok_or(DocxError::NoMainPart)?;
    let content_type = package.content_type(&main).unwrap_or_default();
    if !is_word_main(content_type) {
        return Err(DocxError::NotWord);
    }
    let mut reader = Reader {
        report: WordReport::default(),
        styles: BTreeMap::new(),
        own: BTreeSet::new(),
        numbering: BTreeMap::new(),
        comments_started: BTreeSet::new(),
        fields: Fields::default(),
        pending_starts: Vec::new(),
        column: None,
        columns: Vec::new(),
        ends: None,
    };
    reader.note_macros(&mut package)?;
    let main_rels = package.relationships(&main)?;
    let mut defaults = None;
    if let Some(part) = find(&main_rels, rel::STYLES) {
        let root = parse_part(&mut package, &part)?;
        reader.styles = read_styles(&root);
        defaults = Some(read_defaults(&root));
    }
    if let Some(part) = find(&main_rels, rel::NUMBERING) {
        let root = parse_part(&mut package, &part)?;
        reader.numbering = read_numbering(&root);
    }

    let mut document = WordDocument {
        styles: word_styles(&reader.styles, &reader.numbering),
        ..WordDocument::default()
    };
    // The writer gives a document with no style of its own the styles of
    // its roles and their defaults. These read as none, so the document
    // reads back as it left. A file that changed one of them keeps it.
    let (own_styles, own_defaults) = writer_role_styles()?;
    document.styles.retain(|style| {
        let own = own_styles.contains(style) || renamed_role(style, &own_styles);
        if own {
            reader.own.insert(style.id.clone());
        }
        !own
    });
    // A file of the writer's role styles may set its own size, space or line
    // spacing. It keeps those alone, since the rest is the role defaults
    // (`ambre-spec-prose-import-export.md section 3`).
    let writer_own = document.styles.is_empty() && !reader.own.is_empty();
    let (role_run, role_paragraph) = &own_defaults;
    let defaults = defaults.map(|(run, paragraph)| {
        let as_role = RunFormat {
            size: role_run.size,
            ..run.clone()
        } == *role_run
            && ParagraphFormat {
                space_after: role_paragraph.space_after,
                line: role_paragraph.line,
                ..paragraph
            } == *role_paragraph;
        if (&run, &paragraph) != (role_run, role_paragraph) && !(writer_own && as_role) {
            return (run, paragraph);
        }
        let run = RunFormat {
            size: run.size.filter(|_| run.size != role_run.size),
            ..RunFormat::default()
        };
        let paragraph = ParagraphFormat {
            space_after: paragraph
                .space_after
                .filter(|_| paragraph.space_after != role_paragraph.space_after),
            line: paragraph
                .line
                .filter(|_| paragraph.line != role_paragraph.line),
            ..ParagraphFormat::default()
        };
        (run, paragraph)
    });
    if let Some(defaults) = defaults {
        (document.default_run, document.default_paragraph) = defaults;
    }
    let root = parse_part(&mut package, &main)?;
    let body = root
        .child(Ns::W, "body")
        .ok_or(DocxError::MissingPart("word/document.xml body"))?;
    let context = PartContext::new(&main_rels);
    let (blocks, ends) = reader.body(&mut package, &context, body)?;
    let last = body.child(Ns::W, "sectPr");
    reader.sections(&mut package, &context, &mut document, blocks, ends, last)?;
    if let Some(part) = find(&main_rels, rel::FOOTNOTES) {
        document.footnotes = reader.notes(&mut package, &part, NoteKind::Footnote)?;
    }
    if let Some(part) = find(&main_rels, rel::ENDNOTES) {
        document.endnotes = reader.notes(&mut package, &part, NoteKind::Endnote)?;
    }
    if let Some(part) = find(&main_rels, rel::COMMENTS) {
        let extended = match find(&main_rels, rel::COMMENTS_EXTENDED) {
            Some(part) => Some(parse_part(&mut package, &part)?),
            None => None,
        };
        document.comments = reader.comments(&mut package, &part, extended.as_ref())?;
    }
    if let Some(part) = package.related(&opc::root(), RelKind::CORE_PROPERTIES)? {
        let root = parse_part(&mut package, &part)?;
        document.title = root
            .child(Ns::DublinCore, "title")
            .map(Element::text)
            .filter(|title| !title.is_empty());
    }
    Ok(Decoded {
        document,
        report: reader.report,
    })
}

/// Whether a content type names the main part of a Word document, a
/// template or a document that carries macros.
fn is_word_main(content_type: &str) -> bool {
    [
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.template.main+xml",
        "application/vnd.ms-word.document.macroEnabled.main+xml",
        "application/vnd.ms-word.template.macroEnabledTemplate.main+xml",
    ]
    .contains(&content_type)
}

fn find(rels: &[Relationship], kind: RelKind) -> Option<PartName> {
    rels.iter().find_map(|rel| match &rel.target {
        RelTarget::Part(name) if rel.is(kind) => Some(name.clone()),
        _ => None,
    })
}

/// The styles and the defaults the writer gives a document with none of its
/// own, as this reader reads them back.
/// Whether `style` is a role style the writer renamed, because a style of
/// the document held the id of the role.
fn renamed_role(style: &WordStyle, own_styles: &[WordStyle]) -> bool {
    let Some(id) = style.id.strip_prefix(crate::write::styles::RENAMED_ROLE) else {
        return false;
    };
    own_styles.iter().any(|own| {
        own.id == id
            && WordStyle {
                id: own.id.clone(),
                ..style.clone()
            } == *own
    })
}

fn writer_role_styles() -> Result<(Vec<WordStyle>, (RunFormat, ParagraphFormat)), DocxError> {
    let root = xml::parse(&crate::write::styles::role_styles(
        &RunFormat::default(),
        ParagraphFormat::default(),
    ))?;
    Ok((
        word_styles(&read_styles(&root), &BTreeMap::new()),
        read_defaults(&root),
    ))
}

pub(super) fn parse_part(package: &mut Package<'_>, part: &PartName) -> Result<Element, DocxError> {
    let bytes = package
        .part(part)?
        .ok_or(DocxError::MissingPart("a related part"))?;
    Ok(xml::parse(&bytes)?)
}

/// The relationships of the part being read, by id.
pub(super) struct PartContext {
    rels: BTreeMap<RelId, Relationship>,
}

impl PartContext {
    pub(super) fn new(rels: &[Relationship]) -> Self {
        Self {
            rels: rels
                .iter()
                .map(|rel| (rel.id.clone(), rel.clone()))
                .collect(),
        }
    }

    pub(super) fn rel(&self, id: &str) -> Option<&Relationship> {
        self.rels.get(&RelId::new(id))
    }

    pub(super) fn part(&self, id: &str, kind: RelKind) -> Option<PartName> {
        match self.rel(id) {
            Some(Relationship {
                kind: found,
                target: RelTarget::Part(name),
                ..
            }) if found.is(kind) => Some(name.clone()),
            _ => None,
        }
    }
}
