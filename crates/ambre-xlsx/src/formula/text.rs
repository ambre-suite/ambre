//! The text of a formula in either dialect, its bound and its error.

use ambre_core::{Rule, Validated};
use serde::{Deserialize, Serialize};

use crate::cellref::CellRange;
use crate::formula::dialect::{ambre_to_excel, excel_to_ambre};
use crate::report::{Outcome, Report, XlsxConstruct};

/// The longest formula either dialect holds: 8 192 characters, Excel's cap
/// and Trame's.
const MAX_FORMULA_CHARS: usize = 8_192;

/// The rule of a formula in Excel's dialect: no leading `=`, and at most
/// 8 192 characters.
pub enum ExcelFormula {}

impl Rule for ExcelFormula {
    type Error = &'static str;

    fn admit(text: String) -> Result<String, Self::Error> {
        if text.is_empty() || text.chars().count() > MAX_FORMULA_CHARS {
            return Err("an Excel formula holds 1 to 8192 characters");
        }
        Ok(text)
    }
}

/// The rule of a formula in Trame's dialect: a leading `=`, then at most
/// 8 192 characters.
pub enum AmbreFormula {}

impl Rule for AmbreFormula {
    type Error = &'static str;

    fn admit(text: String) -> Result<String, Self::Error> {
        let body = text
            .strip_prefix('=')
            .ok_or("a Trame formula starts with =")?;
        if body.is_empty() || body.chars().count() > MAX_FORMULA_CHARS {
            return Err("a Trame formula holds 1 to 8192 characters after its =");
        }
        Ok(text)
    }
}

/// The formula of one cell, in both dialects where both can spell it.
///
/// The Excel text is always there: the export writes it. The Trame text is
/// there when the translation reached one; a formula without it stays
/// Excel's, and Trame keeps it verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Formula {
    excel: Validated<ExcelFormula>,
    ambre: Option<Validated<AmbreFormula>>,
    /// The range a legacy array formula fills, which only Excel computes.
    array: Option<CellRange>,
}

/// Why a formula text did not become a formula.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormulaError {
    /// A Trame text that does not start with `=`, or an empty one.
    NotAFormula,
    /// A text past [`MAX_FORMULA_CHARS`].
    TooLong,
}

impl Formula {
    /// The formula a worksheet part stores as `excel`, filling `array` when
    /// it is a legacy array formula. Each dialect difference the
    /// translation meets is counted in `report`.
    ///
    /// # Errors
    ///
    /// [`FormulaError::TooLong`] past the cap, and
    /// [`FormulaError::NotAFormula`] for an empty text.
    pub fn from_excel(
        excel: &str,
        array: Option<CellRange>,
        report: &mut Report,
    ) -> Result<Self, FormulaError> {
        let text = Validated::<ExcelFormula>::parse(excel.to_owned())
            .map_err(|_| too_long_or_empty(excel))?;
        let ambre = if array.is_some() {
            None
        } else {
            excel_to_ambre(excel, report)
        };
        if ambre.is_some() {
            report.record(XlsxConstruct::Formula, Outcome::Carried);
        } else {
            report.record(XlsxConstruct::ForeignFormula, Outcome::Approximated);
        }
        Ok(Self {
            excel: text,
            ambre,
            array,
        })
    }

    /// The formula a Trame user typed as `ambre`, its Excel text derived.
    ///
    /// # Errors
    ///
    /// [`FormulaError::NotAFormula`] for a text without its `=`, and
    /// [`FormulaError::TooLong`] past the cap.
    pub fn from_ambre(ambre: &str) -> Result<Self, FormulaError> {
        let text = Validated::<AmbreFormula>::parse(ambre.to_owned()).map_err(|_| {
            if ambre.starts_with('=') && ambre.len() > 1 {
                FormulaError::TooLong
            } else {
                FormulaError::NotAFormula
            }
        })?;
        let body = text.as_str().get(1..).unwrap_or_default();
        let excel = Validated::<ExcelFormula>::parse(ambre_to_excel(body))
            .map_err(|_| FormulaError::TooLong)?;
        Ok(Self {
            excel,
            ambre: Some(text),
            array: None,
        })
    }

    /// A formula kept in Excel's dialect alone: the text of a formula Trame
    /// could not run, written back as it came.
    ///
    /// # Errors
    ///
    /// [`FormulaError::TooLong`] past the cap, and
    /// [`FormulaError::NotAFormula`] for an empty text.
    pub fn verbatim(excel: &str, array: Option<CellRange>) -> Result<Self, FormulaError> {
        Ok(Self {
            excel: Validated::<ExcelFormula>::parse(excel.to_owned())
                .map_err(|_| too_long_or_empty(excel))?,
            ambre: None,
            array,
        })
    }

    /// The Excel text `excel`, kept as it came with no Trame text: a formula
    /// Trame held verbatim, written back byte for byte.
    #[must_use]
    pub const fn kept(excel: Validated<ExcelFormula>) -> Self {
        Self {
            excel,
            ambre: None,
            array: None,
        }
    }

    /// The text a worksheet part stores.
    #[must_use]
    pub fn excel(&self) -> &str {
        self.excel.as_str()
    }

    /// The text a Trame user reads, or `None` for a formula that stays
    /// Excel's.
    #[must_use]
    pub fn ambre(&self) -> Option<&str> {
        self.ambre.as_ref().map(Validated::as_str)
    }

    /// The Excel text, validated.
    #[must_use]
    pub const fn excel_text(&self) -> &Validated<ExcelFormula> {
        &self.excel
    }

    /// The Trame text, validated, or `None` for a formula that stays Excel's.
    #[must_use]
    pub const fn ambre_text(&self) -> Option<&Validated<AmbreFormula>> {
        self.ambre.as_ref()
    }

    /// The range a legacy array formula fills.
    #[must_use]
    pub const fn array(&self) -> Option<CellRange> {
        self.array
    }
}

fn too_long_or_empty(text: &str) -> FormulaError {
    if text.is_empty() {
        FormulaError::NotAFormula
    } else {
        FormulaError::TooLong
    }
}
