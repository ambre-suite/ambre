//! The writer of a deck: the package, its static parts and the pictures each
//! part holds once.

use super::chart::WrittenCharts;
use super::*;
use ambre_core::Count;

/// The static parts, written once per package whatever the deck.
const THEME_XML: &str = include_str!("../parts/theme.xml");
const MASTER_XML: &str = include_str!("../parts/slide_master.xml");
const LAYOUT_XML: &str = include_str!("../parts/slide_layout.xml");
const NOTES_MASTER_XML: &str = include_str!("../parts/notes_master.xml");
const PRES_PROPS_XML: &str = include_str!("../parts/pres_props.xml");
const VIEW_PROPS_XML: &str = include_str!("../parts/view_props.xml");
const TABLE_STYLES_XML: &str = include_str!("../parts/table_styles.xml");
const CORE_XML: &str = include_str!("../parts/core.xml");
const APP_XML: &str = include_str!("../parts/app.xml");

/// The eight bytes every PNG file opens on.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// The three bytes every JPEG file opens on: a start of image, then the
/// first marker.
const JPEG_SIGNATURE: [u8; 3] = [0xFF, 0xD8, 0xFF];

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

/// The pictures of the deck, each one part however many items show it, and
/// the charts numbered so far.
#[derive(Default)]
pub(super) struct Media {
    parts: Vec<(Payload<PictureBytes>, PartName)>,
    pub(super) charts: Count<WrittenCharts>,
}

/// The bytes of a picture go into the package as the bytes of its part.
impl Becomes<PartBytes> for PictureBytes {}

impl Media {
    /// The part of `picture`, added to the package on its first use.
    pub(super) fn part_of(
        &mut self,
        w: &mut PackageWriter,
        picture: &Picture,
    ) -> Result<PartName, PptxError> {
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
