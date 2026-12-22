//! The two entry points over the bytes of a package: the reader and the writer.

use ambre_client_core::FileBytes;
use ambre_core::Payload;
use ambre_docx::model::WordDocument;
use ambre_docx::report::WordReport;
use ambre_opc::PartName;
use ambre_opc::odf::{self, OdfType, OdfWriter};

use crate::read::{self};
use crate::write::{self};
use crate::{OdtError, xml};

/// A document read, and what the reading carried and lost.
#[cfg(feature = "codec")]
#[derive(Debug)]
pub struct Decoded {
    pub document: WordDocument,
    pub report: WordReport,
}

/// The document an `.odt` or `.ott` package holds.
///
/// # Errors
///
/// An [`OdtError`] when the bytes are no OpenDocument text, or a part the
/// document needs does not read. A package past a bound fails too, before it
/// holds the memory it asks for.
#[cfg(feature = "codec")]
pub fn read(bytes: &[u8]) -> Result<Decoded, OdtError> {
    let mut package = odf::open(bytes, OdfType::TEXT)?;
    // The reader never opens a macro library or a script: it names it alone.
    let macros = package.part_names().iter().any(|name| {
        let name = name.as_str().to_ascii_lowercase();
        name.starts_with("basic/") || name.starts_with("scripts/")
    });
    let content = package
        .part(&part_name("content.xml")?)?
        .ok_or(OdtError::MissingPart("content.xml"))?;
    let content = xml::parse(&content)?;
    let styles = match package.part(&part_name("styles.xml")?)? {
        Some(bytes) => Some(xml::parse(&bytes)?),
        None => None,
    };
    let meta = match package.part(&part_name("meta.xml")?)? {
        Some(bytes) => Some(xml::parse(&bytes)?),
        None => None,
    };
    let parts = read::Parts {
        content: &content,
        styles: styles.as_ref(),
        meta: meta.as_ref(),
    };
    let mut pictures = PackagePictures(&mut package);
    let (document, report) = read::read_parts(&parts, &mut pictures, macros)?;
    Ok(Decoded { document, report })
}

/// A document written, and what the format held no place for.
#[cfg(feature = "codec")]
#[derive(Debug)]
pub struct Encoded {
    pub file: Payload<FileBytes>,
    pub report: WordReport,
}

/// The bytes of `document` as an `.odt` package. The same document writes
/// the same bytes.
///
/// # Errors
///
/// [`OdtError::Package`] when the ZIP writer fails.
#[cfg(feature = "codec")]
pub fn write(document: &WordDocument) -> Result<Payload<FileBytes>, OdtError> {
    write_reported(document).map(|encoded| encoded.file)
}

/// The bytes of `document` as an `.odt` package, and the report of what the
/// writer approximated, such as a letter in the margin written as a dropped
/// one.
///
/// # Errors
///
/// [`OdtError::Package`] when the ZIP writer fails.
#[cfg(feature = "codec")]
pub fn write_reported(document: &WordDocument) -> Result<Encoded, OdtError> {
    let parts = write::write_parts(document);
    let mut package = OdfWriter::new(OdfType::TEXT);
    package.part(part_name("content.xml")?, OdfType::XML, parts.content);
    package.part(part_name("styles.xml")?, OdfType::XML, parts.styles);
    package.part(part_name("meta.xml")?, OdfType::XML, parts.meta);
    for (path, media_type, bytes) in parts.pictures {
        package.part(part_name(&path)?, OdfType::picture(media_type), bytes);
    }
    Ok(Encoded {
        file: package.finish()?.into_role(),
        report: parts.report,
    })
}

#[cfg(feature = "codec")]
fn part_name(name: &str) -> Result<PartName, OdtError> {
    PartName::new(name).ok_or(OdtError::MissingPart("a part name"))
}

/// The pictures of an open package, which the reader asks for by path.
#[cfg(feature = "codec")]
struct PackagePictures<'p, 'a>(&'p mut odf::OdfPackage<'a>);

#[cfg(feature = "codec")]
impl read::Pictures for PackagePictures<'_, '_> {
    fn picture(
        &mut self,
        path: &str,
    ) -> Result<Option<Payload<ambre_docx::model::ImageBytes>>, OdtError> {
        let Some(name) = PartName::new(path) else {
            return Ok(None);
        };
        Ok(self
            .0
            .part(&name)?
            .map(|bytes| Payload::new(bytes.as_bytes().to_vec())))
    }
}
