//! The constructs a workbook conversion report counts, and the words each
//! one takes in a report (`INTEROP-003`).

use super::chart_words::{foreign_words, part_words};

/// A construct a workbook conversion carries or loses, as its report names it
/// (`INTEROP-003`).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrameConstruct {
    /// A row written, the unit an import counts what it carried in.
    Row,
    /// A column written.
    Column,
    /// A record the reader could not read (`TRAME-IO-039`).
    UnreadableRecord,
    /// A record past the last row of the grid (`TRAME-IO-050`).
    RecordPastLastRow,
    /// A field past the last column of the grid (`TRAME-IO-050`).
    FieldPastLastColumn,
    /// A cell of a workbook the grid refused: past its last line, or past
    /// the lines one write may add (`TRAME-IO-012`).
    RefusedCell,
    /// A construct of an Excel workbook, in the codec's words
    /// (`TRAME-IO-012`).
    Excel(ambre_xlsx::report::XlsxConstruct),
}

/// The words the user reads, by hand: a derive would link the variant name
/// of every Excel construct into the Main instance beside its label.
impl std::fmt::Debug for TrameConstruct {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(ambre_commands::shown(
            &ambre_commands::interop::ConstructWords::words(*self),
        ))
    }
}

impl ambre_bus::interop::Construct for TrameConstruct {}

/// The words a person reads for a construct of a Trame report, in the
/// interface language (`SETTINGS-051`).
impl ambre_commands::interop::ConstructWords for TrameConstruct {
    fn words(self) -> ambre_commands::TitleWords {
        match self {
            Self::Row => ambre_commands::words!("row"),
            Self::Column => ambre_commands::words!("column"),
            Self::UnreadableRecord => {
                ambre_commands::words!("unreadable record")
            }
            Self::RecordPastLastRow => ambre_commands::words!("record past the last row"),
            Self::FieldPastLastColumn => ambre_commands::words!("field past the last column"),
            Self::RefusedCell => {
                ambre_commands::words!("cell past the grid")
            }
            Self::Excel(construct) => excel_words(construct),
        }
    }

    fn plural_words(self) -> ambre_commands::TitleWords {
        match self {
            Self::Row => ambre_commands::words!("rows"),
            Self::Column => ambre_commands::words!("columns"),
            Self::RefusedCell => {
                ambre_commands::words!("cells past the grid")
            }
            other => other.words(),
        }
    }
}

/// The words of one construct of an Excel workbook.
const fn excel_words(c: ambre_xlsx::report::XlsxConstruct) -> ambre_commands::TitleWords {
    match c {
        ambre_xlsx::report::XlsxConstruct::Sheet => ambre_commands::words!("sheet"),
        ambre_xlsx::report::XlsxConstruct::Cell => ambre_commands::words!("cell"),
        ambre_xlsx::report::XlsxConstruct::Formula => ambre_commands::words!("formula"),
        ambre_xlsx::report::XlsxConstruct::SharedFormula => {
            ambre_commands::words!("shared formula")
        }
        ambre_xlsx::report::XlsxConstruct::ForeignFormula => {
            ambre_commands::words!("formula Trame cannot run")
        }
        ambre_xlsx::report::XlsxConstruct::Style => ambre_commands::words!("style"),
        ambre_xlsx::report::XlsxConstruct::NumberFormat => {
            ambre_commands::words!("number format")
        }
        ambre_xlsx::report::XlsxConstruct::Alignment => {
            ambre_commands::words!("alignment")
        }
        ambre_xlsx::report::XlsxConstruct::BorderStroke => {
            ambre_commands::words!("border stroke")
        }
        ambre_xlsx::report::XlsxConstruct::DiagonalBorder => {
            ambre_commands::words!("diagonal border")
        }
        ambre_xlsx::report::XlsxConstruct::PatternFill => {
            ambre_commands::words!("pattern fill")
        }
        ambre_xlsx::report::XlsxConstruct::GradientFill => {
            ambre_commands::words!("gradient fill")
        }
        ambre_xlsx::report::XlsxConstruct::TextOrientation => {
            ambre_commands::words!("text rotation or indent")
        }
        ambre_xlsx::report::XlsxConstruct::FontEffect => {
            ambre_commands::words!("font effect")
        }
        ambre_xlsx::report::XlsxConstruct::RichText => {
            ambre_commands::words!("rich text")
        }
        ambre_xlsx::report::XlsxConstruct::Merge => {
            ambre_commands::words!("merged range")
        }
        ambre_xlsx::report::XlsxConstruct::ColumnWidth => {
            ambre_commands::words!("column width")
        }
        ambre_xlsx::report::XlsxConstruct::RowHeight => {
            ambre_commands::words!("row height")
        }
        ambre_xlsx::report::XlsxConstruct::HiddenSheet => {
            ambre_commands::words!("hidden sheet")
        }
        ambre_xlsx::report::XlsxConstruct::VeryHiddenSheet => {
            ambre_commands::words!("very hidden sheet")
        }
        ambre_xlsx::report::XlsxConstruct::HiddenLine => {
            ambre_commands::words!("hidden row or column")
        }
        ambre_xlsx::report::XlsxConstruct::DateSystem => {
            ambre_commands::words!("1904 date system")
        }
        ambre_xlsx::report::XlsxConstruct::Chart => ambre_commands::words!("chart"),
        ambre_xlsx::report::XlsxConstruct::SolidChart => {
            ambre_commands::words!("chart in three dimensions")
        }
        ambre_xlsx::report::XlsxConstruct::ForeignChart(kind) => foreign_words(kind),
        ambre_xlsx::report::XlsxConstruct::ChartPart(part) => part_words(part),
        ambre_xlsx::report::XlsxConstruct::Chartsheet => {
            ambre_commands::words!("chart sheet")
        }
        ambre_xlsx::report::XlsxConstruct::Picture => ambre_commands::words!("picture"),
        ambre_xlsx::report::XlsxConstruct::Shape => ambre_commands::words!("shape"),
        ambre_xlsx::report::XlsxConstruct::PivotTable => {
            ambre_commands::words!("pivot table")
        }
        ambre_xlsx::report::XlsxConstruct::Macro => ambre_commands::words!("macro"),
        ambre_xlsx::report::XlsxConstruct::Comment => {
            ambre_commands::words!("comment")
        }
        ambre_xlsx::report::XlsxConstruct::DataValidation => {
            ambre_commands::words!("data validation")
        }
        ambre_xlsx::report::XlsxConstruct::ConditionalFormat => {
            ambre_commands::words!("conditional format")
        }
        ambre_xlsx::report::XlsxConstruct::Hyperlink => {
            ambre_commands::words!("hyperlink")
        }
        ambre_xlsx::report::XlsxConstruct::DefinedName => {
            ambre_commands::words!("defined name")
        }
        ambre_xlsx::report::XlsxConstruct::Table => ambre_commands::words!("table"),
        ambre_xlsx::report::XlsxConstruct::Protection => {
            ambre_commands::words!("protection")
        }
        ambre_xlsx::report::XlsxConstruct::FrozenPane => {
            ambre_commands::words!("frozen pane")
        }
        ambre_xlsx::report::XlsxConstruct::AutoFilter => {
            ambre_commands::words!("filter")
        }
        ambre_xlsx::report::XlsxConstruct::ExternalLink => {
            ambre_commands::words!("link to another workbook")
        }
        ambre_xlsx::report::XlsxConstruct::ErrorValue => {
            ambre_commands::words!("error value")
        }
        ambre_xlsx::report::XlsxConstruct::Clip => {
            ambre_commands::words!("clipped text")
        }
    }
}

/// What a finished workbook conversion carried and lost.
pub type TrameReport = ambre_bus::interop::ConversionReport<TrameConstruct>;
