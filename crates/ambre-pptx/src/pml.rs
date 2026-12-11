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

/// The DrawingML namespace.
const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
/// The namespace of a relationship id an element cites.
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
/// The PresentationML namespace.
const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";

/// The relationship type `name` of the office document namespace, the one
/// every relationship of a presentation uses but the core properties.
macro_rules! rel {
    ($name:literal) => {
        RelKind::new(concat!(
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/",
            $name
        ))
    };
}

/// The part of one slide and the shapes it holds.
mod slide;
/// The prefix of every PresentationML content type.
const CT_PML: &str = "application/vnd.openxmlformats-officedocument.presentationml.";

/// The static parts, written once per package whatever the deck.
const THEME_XML: &str = include_str!("parts/theme.xml");
const MASTER_XML: &str = include_str!("parts/slide_master.xml");
const LAYOUT_XML: &str = include_str!("parts/slide_layout.xml");
const NOTES_MASTER_XML: &str = include_str!("parts/notes_master.xml");
const PRES_PROPS_XML: &str = include_str!("parts/pres_props.xml");
const VIEW_PROPS_XML: &str = include_str!("parts/view_props.xml");
const TABLE_STYLES_XML: &str = include_str!("parts/table_styles.xml");
const CORE_XML: &str = include_str!("parts/core.xml");
const APP_XML: &str = include_str!("parts/app.xml");

/// The English Metric Units in one point: 914 400 per inch, 72 points per
/// inch.
const EMU_PER_PT: f64 = 12_700.0;

/// One English Metric Unit, the smallest length a part writes.
const ONE_EMU: PrintLength<Pt> = PrintLength::<Pt>::new(1.0 / 12_700.0);

/// The eight bytes every PNG file opens on.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// The three bytes every JPEG file opens on: a start of image, then the
/// first marker.
const JPEG_SIGNATURE: [u8; 3] = [0xFF, 0xD8, 0xFF];

/// The text sizes a run may carry: 1 pt to 4 000 pt.
const MIN_TEXT_SIZE: PrintLength<Pt> = PrintLength::<Pt>::new(1.0);
const MAX_TEXT_SIZE: PrintLength<Pt> = PrintLength::<Pt>::new(4_000.0);

/// The writer of a deck.
///
/// # Errors
///
/// [`PptxError::NoSlide`] for a deck with no slide, since a presentation of
/// no slide is a file the user cannot tell from a broken one.
/// [`PptxError::NotPng`] or [`PptxError::NotJpeg`] for a picture whose
/// bytes are not the format it names.
/// [`PptxError::Package`] when the package layer refuses.
pub fn write(deck: &Deck) -> Result<Payload<FileBytes>, PptxError> {
    if deck.slides.is_empty() {
        return Err(PptxError::NoSlide);
    }
    let mut w = PackageWriter::new();
    let presentation = part("/ppt/presentation.xml")?;
    let master = part("/ppt/slideMasters/slideMaster1.xml")?;
    let layout = part("/ppt/slideLayouts/slideLayout1.xml")?;
    let theme = part("/ppt/theme/theme1.xml")?;
    let core = part("/docProps/core.xml")?;
    let app = part("/docProps/app.xml")?;

    w.relate(
        &opc::root(),
        rel!("officeDocument"),
        RelTarget::Part(presentation.clone()),
    );
    w.relate(
        &opc::root(),
        RelKind::CORE_PROPERTIES,
        RelTarget::Part(core.clone()),
    );
    w.relate(
        &opc::root(),
        rel!("extended-properties"),
        RelTarget::Part(app.clone()),
    );
    w.part(
        core,
        Some("application/vnd.openxmlformats-package.core-properties+xml"),
        Payload::new(CORE_XML.as_bytes().to_vec()),
    );
    w.part(
        app,
        Some("application/vnd.openxmlformats-officedocument.extended-properties+xml"),
        Payload::new(APP_XML.as_bytes().to_vec()),
    );

    // The static master names its layout `rId1`, so that relationship comes
    // first.
    w.relate(
        &master.clone(),
        rel!("slideLayout"),
        RelTarget::Part(layout.clone()),
    );
    w.relate(
        &master.clone(),
        rel!("theme"),
        RelTarget::Part(theme.clone()),
    );
    w.relate(
        &layout.clone(),
        rel!("slideMaster"),
        RelTarget::Part(master.clone()),
    );
    w.part(
        master.clone(),
        Some(&pml_type("slideMaster")),
        Payload::new(MASTER_XML.as_bytes().to_vec()),
    );
    w.part(
        layout.clone(),
        Some(&pml_type("slideLayout")),
        Payload::new(LAYOUT_XML.as_bytes().to_vec()),
    );
    w.part(
        theme.clone(),
        Some(THEME_TYPE),
        Payload::new(THEME_XML.as_bytes().to_vec()),
    );

    let pres = presentation.clone();
    let master_rel = w.relate(&pres, rel!("slideMaster"), RelTarget::Part(master.clone()));

    let has_notes = deck.slides.iter().any(|s| !s.notes.trim().is_empty());
    let notes_master = part("/ppt/notesMasters/notesMaster1.xml")?;
    if has_notes {
        let notes_theme = part("/ppt/theme/theme2.xml")?;
        w.relate(
            &notes_master.clone(),
            rel!("theme"),
            RelTarget::Part(notes_theme.clone()),
        );
        w.part(
            notes_theme,
            Some(THEME_TYPE),
            Payload::new(THEME_XML.as_bytes().to_vec()),
        );
        w.part(
            notes_master.clone(),
            Some(&pml_type("notesMaster")),
            Payload::new(NOTES_MASTER_XML.as_bytes().to_vec()),
        );
    }

    let mut media = Media::default();
    let mut slide_rels = Vec::with_capacity(deck.slides.len());
    for (index, slide) in deck.slides.iter().enumerate() {
        let number = index + 1;
        let name = part(&format!("/ppt/slides/slide{number}.xml"))?;
        let source = name.clone();
        w.relate(
            &source,
            rel!("slideLayout"),
            RelTarget::Part(layout.clone()),
        );
        if !slide.notes.trim().is_empty() {
            let notes = part(&format!("/ppt/notesSlides/notesSlide{number}.xml"))?;
            w.relate(&source, rel!("notesSlide"), RelTarget::Part(notes.clone()));
            let notes_source = notes.clone();
            w.relate(
                &notes_source,
                rel!("notesMaster"),
                RelTarget::Part(notes_master.clone()),
            );
            w.relate(&notes_source, rel!("slide"), RelTarget::Part(name.clone()));
            w.part(
                notes,
                Some(&pml_type("notesSlide")),
                notes_xml(&slide.notes)?,
            );
        }
        let xml = slide_xml(slide, &mut w, &source, &mut media)?;
        w.part(name.clone(), Some(&pml_type("slide")), xml);
        slide_rels.push(w.relate(&pres, rel!("slide"), RelTarget::Part(name.clone())));
    }
    let notes_rel = if has_notes {
        Some(w.relate(
            &pres,
            rel!("notesMaster"),
            RelTarget::Part(notes_master.clone()),
        ))
    } else {
        None
    };
    w.relate(&pres, rel!("theme"), RelTarget::Part(theme.clone()));
    for (kind, path, xml) in [
        ("presProps", "/ppt/presProps.xml", PRES_PROPS_XML),
        ("viewProps", "/ppt/viewProps.xml", VIEW_PROPS_XML),
        ("tableStyles", "/ppt/tableStyles.xml", TABLE_STYLES_XML),
    ] {
        let name = part(path)?;
        w.relate(&pres, rel_kind(kind)?, RelTarget::Part(name.clone()));
        w.part(
            name,
            Some(&pml_type(kind)),
            Payload::new(xml.as_bytes().to_vec()),
        );
    }
    let xml = presentation_xml(deck, &master_rel, notes_rel.as_ref(), &slide_rels)?;
    w.part(presentation, Some(&pml_type("presentation.main")), xml);
    Ok(w.finish()?.into_role())
}

/// The pictures of the deck, each one part however many items show it.
#[derive(Default)]
struct Media {
    parts: Vec<(Payload<PictureBytes>, PartName)>,
}

/// The bytes of a picture go into the package as the bytes of its part.
impl Becomes<PartBytes> for PictureBytes {}

impl Media {
    /// The part of `picture`, added to the package on its first use.
    fn part_of(&mut self, w: &mut PackageWriter, picture: &Picture) -> Result<PartName, PptxError> {
        let bytes = &picture.bytes;
        if let Some((_, name)) = self.parts.iter().find(|(held, _)| held == bytes) {
            return Ok(name.clone());
        }
        let (signature, extension, content_type, refusal) = match picture.format {
            PictureFormat::Png => (&PNG_SIGNATURE[..], "png", "image/png", PptxError::NotPng),
            PictureFormat::Jpeg => (
                &JPEG_SIGNATURE[..],
                "jpeg",
                "image/jpeg",
                PptxError::NotJpeg,
            ),
        };
        if !bytes.as_bytes().starts_with(signature) {
            return Err(refusal);
        }
        let name = part(&format!(
            "/ppt/media/image{}.{extension}",
            self.parts.len() + 1
        ))?;
        w.part(name.clone(), Some(content_type), bytes.clone().into_role());
        self.parts.push((bytes.clone(), name.clone()));
        Ok(name)
    }
}

/// The presentation part: the master, the notes master, the slides in play
/// order, and the two sizes.
fn presentation_xml(
    deck: &Deck,
    master: &RelId,
    notes_master: Option<&RelId>,
    slides: &[RelId],
) -> Result<Payload<PartBytes>, PptxError> {
    let mut x = Xml::part();
    x.open(
        "p:presentation",
        &[
            ("xmlns:a", NS_A),
            ("xmlns:r", NS_R),
            ("xmlns:p", NS_P),
            ("saveSubsetFonts", "1"),
        ],
    );
    x.open("p:sldMasterIdLst", &[]);
    x.leaf(
        "p:sldMasterId",
        // A master id starts at 2^31; the static layout takes the next one.
        &[("id", "2147483648"), ("r:id", master.as_str())],
    );
    x.close("p:sldMasterIdLst");
    if let Some(notes) = notes_master {
        x.open("p:notesMasterIdLst", &[]);
        x.leaf("p:notesMasterId", &[("r:id", notes.as_str())]);
        x.close("p:notesMasterIdLst");
    }
    x.open("p:sldIdLst", &[]);
    for (index, rid) in slides.iter().enumerate() {
        // A slide id lies at 256 or above.
        let id = (256 + index).to_string();
        x.leaf("p:sldId", &[("id", &id), ("r:id", rid.as_str())]);
    }
    x.close("p:sldIdLst");
    x.leaf(
        "p:sldSz",
        &[
            ("cx", &emu(deck.size.width)),
            ("cy", &emu(deck.size.height)),
        ],
    );
    // The portrait letter page every notes page prints on.
    x.leaf("p:notesSz", &[("cx", "6858000"), ("cy", "9144000")]);
    x.close("p:presentation");
    x.finish()
        .map(Payload::new)
        .map_err(|e| PptxError::Xml(e.to_string()))
}

/// The notes page of a slide: the slide image and the notes, one paragraph
/// per line.
fn notes_xml(notes: &str) -> Result<Payload<PartBytes>, PptxError> {
    let mut x = Xml::part();
    x.open(
        "p:notes",
        &[("xmlns:a", NS_A), ("xmlns:r", NS_R), ("xmlns:p", NS_P)],
    );
    x.open("p:cSld", &[]);
    open_tree(&mut x);
    x.open("p:sp", &[]);
    x.open("p:nvSpPr", &[]);
    x.leaf(
        "p:cNvPr",
        &[("id", "2"), ("name", "Slide Image Placeholder 1")],
    );
    x.open("p:cNvSpPr", &[]);
    x.leaf(
        "a:spLocks",
        &[("noGrp", "1"), ("noRot", "1"), ("noChangeAspect", "1")],
    );
    x.close("p:cNvSpPr");
    x.open("p:nvPr", &[]);
    x.leaf("p:ph", &[("type", "sldImg")]);
    x.close("p:nvPr");
    x.close("p:nvSpPr");
    x.leaf("p:spPr", &[]);
    x.close("p:sp");
    x.open("p:sp", &[]);
    x.open("p:nvSpPr", &[]);
    x.leaf("p:cNvPr", &[("id", "3"), ("name", "Notes Placeholder 2")]);
    x.open("p:cNvSpPr", &[]);
    x.leaf("a:spLocks", &[("noGrp", "1")]);
    x.close("p:cNvSpPr");
    x.open("p:nvPr", &[]);
    x.leaf("p:ph", &[("type", "body"), ("idx", "1")]);
    x.close("p:nvPr");
    x.close("p:nvSpPr");
    x.leaf("p:spPr", &[]);
    x.open("p:txBody", &[]);
    x.leaf("a:bodyPr", &[]);
    x.leaf("a:lstStyle", &[]);
    for line in notes.split('\n') {
        x.open("a:p", &[]);
        if line.is_empty() {
            x.leaf("a:endParaRPr", &[("lang", "en-US")]);
        } else {
            x.open("a:r", &[]);
            x.leaf("a:rPr", &[("lang", "en-US"), ("dirty", "0")]);
            x.open("a:t", &[]);
            x.text(line);
            x.close("a:t");
            x.close("a:r");
        }
        x.close("a:p");
    }
    x.close("p:txBody");
    x.close("p:sp");
    x.close("p:spTree");
    x.close("p:cSld");
    x.open("p:clrMapOvr", &[]);
    x.leaf("a:masterClrMapping", &[]);
    x.close("p:clrMapOvr");
    x.close("p:notes");
    x.finish()
        .map(Payload::new)
        .map_err(|e| PptxError::Xml(e.to_string()))
}

/// A length as a part spells it: whole English Metric Units. A length that
/// is no number reads as zero, and the float cast saturates past the range.
fn emu(length: PrintLength<Pt>) -> String {
    let value = (f64::from(length.get()) * EMU_PER_PT).round();
    if value.is_finite() {
        #[expect(clippy::cast_possible_truncation, reason = "the cast saturates")]
        let units = value as i64;
        units.to_string()
    } else {
        "0".to_owned()
    }
}

/// The part name `path`.
fn part(path: &str) -> Result<PartName, PptxError> {
    PartName::new(path).ok_or(PptxError::PartName)
}

/// The PresentationML content type of the part kind `kind`.
fn pml_type(kind: &str) -> String {
    format!("{CT_PML}{kind}+xml")
}

/// The content type of a theme part.
const THEME_TYPE: &str = "application/vnd.openxmlformats-officedocument.theme+xml";

/// The relationship type of a presentation property part.
fn rel_kind(kind: &str) -> Result<RelKind, PptxError> {
    match kind {
        "presProps" => Ok(rel!("presProps")),
        "viewProps" => Ok(rel!("viewProps")),
        "tableStyles" => Ok(rel!("tableStyles")),
        _ => Err(PptxError::PartName),
    }
}
