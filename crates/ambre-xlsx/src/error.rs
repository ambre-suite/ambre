//! Why a read or a write produced nothing.

use ambre_core::{Cells, Count};

use crate::{WorkbookSheets, model, opc, xml};

#[cfg(feature = "codec")]
/// Why a read or a write produced nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XlsxError {
    /// The package layer refused the bytes.
    Package(opc::OpcError),
    /// An OLE compound file: a legacy `.xls`, or a workbook under a password.
    CompoundFile,
    /// The package holds no workbook part.
    NotAWorkbook,
    /// A part the workbook names is absent.
    MissingPart(opc::PartName),
    /// A part did not read as XML.
    Malformed(opc::PartName, xml::XmlError),
    /// The workbook holds no worksheet, or the model to write holds no sheet.
    NoSheet,
    /// The workbook holds more cells than a read keeps.
    TooManyCells(Count<Cells>),
    /// The workbook lists more sheets than a read keeps.
    TooManySheets(Count<WorkbookSheets>),
    /// The cells of the workbook hold more text than a read keeps.
    TooMuchText(Count<ambre_core::Octets>),
    /// Two sheets of the model to write share one name, case ignored.
    DuplicateSheetName(ambre_core::Validated<model::SheetName>),
}

#[cfg(feature = "codec")]
impl std::fmt::Display for XlsxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Package(e) => e.fmt(f),
            Self::CompoundFile => {
                f.write_str("the file is a legacy or password-protected Excel file")
            }
            Self::NotAWorkbook => f.write_str("the file holds no workbook"),
            Self::MissingPart(name) => write!(f, "the workbook lacks its part {}", name.as_str()),
            Self::Malformed(name, e) => {
                write!(f, "the part {} did not read: {}", name.as_str(), e.reason())
            }
            Self::NoSheet => f.write_str("the workbook holds no sheet"),
            Self::TooManyCells(cap) => {
                write!(f, "the workbook holds more than {} cells", cap.get())
            }
            Self::TooManySheets(cap) => {
                write!(f, "the workbook lists more than {} sheets", cap.get())
            }
            Self::TooMuchText(cap) => {
                write!(f, "the cells hold more than {} bytes of text", cap.get())
            }
            Self::DuplicateSheetName(_) => f.write_str("two sheets share one name"),
        }
    }
}

#[cfg(feature = "codec")]
impl std::error::Error for XlsxError {}
