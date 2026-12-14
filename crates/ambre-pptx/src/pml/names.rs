//! The namespaces, the content types and the relationship types a part of the
//! package names.

use super::*;

/// The DrawingML namespace.
pub(super) const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
/// The namespace of a relationship id an element cites.
pub(super) const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
/// The PresentationML namespace.
pub(super) const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";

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
pub(super) use rel;

/// The prefix of every PresentationML content type.
pub(super) const CT_PML: &str = "application/vnd.openxmlformats-officedocument.presentationml.";

/// The part name `path`.
pub(super) fn part(path: &str) -> Result<PartName, PptxError> {
    PartName::new(path).ok_or(PptxError::PartName)
}

/// The PresentationML content type of the part kind `kind`.
pub(super) fn pml_type(kind: &str) -> String {
    format!("{CT_PML}{kind}+xml")
}

/// The content type of a theme part.
pub(super) const THEME_TYPE: &str = "application/vnd.openxmlformats-officedocument.theme+xml";

/// The relationship type of a presentation property part.
pub(super) fn rel_kind(kind: &str) -> Result<RelKind, PptxError> {
    match kind {
        "presProps" => Ok(rel!("presProps")),
        "viewProps" => Ok(rel!("viewProps")),
        "tableStyles" => Ok(rel!("tableStyles")),
        _ => Err(PptxError::PartName),
    }
}
