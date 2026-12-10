//! The constructs a workbook conversion report counts, and the words each
//! one takes in a report (`INTEROP-003`).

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
            Self::Row => ambre_commands::words!("row", "ligne"),
            Self::Column => ambre_commands::words!("column", "colonne"),
            Self::UnreadableRecord => {
                ambre_commands::words!("unreadable record", "enregistrement illisible")
            }
            Self::RecordPastLastRow => ambre_commands::words!(
                "record past the last row",
                "enregistrement apr\u{e8}s la derni\u{e8}re ligne"
            ),
            Self::FieldPastLastColumn => ambre_commands::words!(
                "field past the last column",
                "champ apr\u{e8}s la derni\u{e8}re colonne"
            ),
            Self::RefusedCell => {
                ambre_commands::words!("cell past the grid", "cellule hors de la grille")
            }
            Self::Excel(construct) => excel_words(construct),
        }
    }

    fn plural_words(self) -> ambre_commands::TitleWords {
        match self {
            Self::Row => ambre_commands::words!("rows", "lignes"),
            Self::Column => ambre_commands::words!("columns", "colonnes"),
            Self::RefusedCell => {
                ambre_commands::words!("cells past the grid", "cellules hors de la grille")
            }
            other => other.words(),
        }
    }
}

/// The words of one construct of an Excel workbook.
const fn excel_words(c: ambre_xlsx::report::XlsxConstruct) -> ambre_commands::TitleWords {
    match c {
        ambre_xlsx::report::XlsxConstruct::Sheet => ambre_commands::words!("sheet", "feuille"),
        ambre_xlsx::report::XlsxConstruct::Cell => ambre_commands::words!("cell", "cellule"),
        ambre_xlsx::report::XlsxConstruct::Formula => ambre_commands::words!("formula", "formule"),
        ambre_xlsx::report::XlsxConstruct::SharedFormula => {
            ambre_commands::words!("shared formula", "formule partag\u{e9}e")
        }
        ambre_xlsx::report::XlsxConstruct::AbsoluteReference => {
            ambre_commands::words!("absolute reference", "r\u{e9}f\u{e9}rence absolue")
        }
        ambre_xlsx::report::XlsxConstruct::ForeignFormula => ambre_commands::words!(
            "formula Trame cannot run",
            "formule que Trame ne peut pas ex\u{e9}cuter"
        ),
        ambre_xlsx::report::XlsxConstruct::Style => ambre_commands::words!("style", "style"),
        ambre_xlsx::report::XlsxConstruct::NumberFormat => {
            ambre_commands::words!("number format", "format de nombre")
        }
        ambre_xlsx::report::XlsxConstruct::Alignment => {
            ambre_commands::words!("alignment", "alignement")
        }
        ambre_xlsx::report::XlsxConstruct::BorderStroke => {
            ambre_commands::words!("border stroke", "trait de bordure")
        }
        ambre_xlsx::report::XlsxConstruct::DiagonalBorder => {
            ambre_commands::words!("diagonal border", "bordure diagonale")
        }
        ambre_xlsx::report::XlsxConstruct::PatternFill => {
            ambre_commands::words!("pattern fill", "remplissage \u{e0} motif")
        }
        ambre_xlsx::report::XlsxConstruct::GradientFill => {
            ambre_commands::words!("gradient fill", "remplissage en d\u{e9}grad\u{e9}")
        }
        ambre_xlsx::report::XlsxConstruct::TextOrientation => {
            ambre_commands::words!("text rotation or indent", "rotation ou retrait du texte")
        }
        ambre_xlsx::report::XlsxConstruct::FontEffect => {
            ambre_commands::words!("font effect", "effet de police")
        }
        ambre_xlsx::report::XlsxConstruct::RichText => {
            ambre_commands::words!("rich text", "texte enrichi")
        }
        ambre_xlsx::report::XlsxConstruct::Merge => {
            ambre_commands::words!("merged range", "plage fusionn\u{e9}e")
        }
        ambre_xlsx::report::XlsxConstruct::ColumnWidth => {
            ambre_commands::words!("column width", "largeur de colonne")
        }
        ambre_xlsx::report::XlsxConstruct::RowHeight => {
            ambre_commands::words!("row height", "hauteur de ligne")
        }
        ambre_xlsx::report::XlsxConstruct::HiddenSheet => {
            ambre_commands::words!("hidden sheet", "feuille masqu\u{e9}e")
        }
        ambre_xlsx::report::XlsxConstruct::VeryHiddenSheet => {
            ambre_commands::words!("very hidden sheet", "feuille tr\u{e8}s masqu\u{e9}e")
        }
        ambre_xlsx::report::XlsxConstruct::HiddenLine => {
            ambre_commands::words!("hidden row or column", "ligne ou colonne masqu\u{e9}e")
        }
        ambre_xlsx::report::XlsxConstruct::DateSystem => {
            ambre_commands::words!("1904 date system", "syst\u{e8}me de dates 1904")
        }
        ambre_xlsx::report::XlsxConstruct::Chart => ambre_commands::words!("chart", "graphique"),
        ambre_xlsx::report::XlsxConstruct::Chartsheet => {
            ambre_commands::words!("chart sheet", "feuille de graphique")
        }
        ambre_xlsx::report::XlsxConstruct::Picture => ambre_commands::words!("picture", "image"),
        ambre_xlsx::report::XlsxConstruct::Shape => ambre_commands::words!("shape", "forme"),
        ambre_xlsx::report::XlsxConstruct::PivotTable => {
            ambre_commands::words!("pivot table", "tableau crois\u{e9} dynamique")
        }
        ambre_xlsx::report::XlsxConstruct::Macro => ambre_commands::words!("macro", "macro"),
        ambre_xlsx::report::XlsxConstruct::Comment => {
            ambre_commands::words!("comment", "commentaire")
        }
        ambre_xlsx::report::XlsxConstruct::DataValidation => {
            ambre_commands::words!("data validation", "validation des donn\u{e9}es")
        }
        ambre_xlsx::report::XlsxConstruct::ConditionalFormat => {
            ambre_commands::words!("conditional format", "mise en forme conditionnelle")
        }
        ambre_xlsx::report::XlsxConstruct::Hyperlink => {
            ambre_commands::words!("hyperlink", "lien hypertexte")
        }
        ambre_xlsx::report::XlsxConstruct::DefinedName => {
            ambre_commands::words!("defined name", "nom d\u{e9}fini")
        }
        ambre_xlsx::report::XlsxConstruct::Table => ambre_commands::words!("table", "tableau"),
        ambre_xlsx::report::XlsxConstruct::Protection => {
            ambre_commands::words!("protection", "protection")
        }
        ambre_xlsx::report::XlsxConstruct::FrozenPane => {
            ambre_commands::words!("frozen pane", "volet fig\u{e9}")
        }
        ambre_xlsx::report::XlsxConstruct::AutoFilter => {
            ambre_commands::words!("filter", "filtre")
        }
        ambre_xlsx::report::XlsxConstruct::ExternalLink => {
            ambre_commands::words!("link to another workbook", "lien vers un autre classeur")
        }
        ambre_xlsx::report::XlsxConstruct::ErrorValue => {
            ambre_commands::words!("error value", "valeur d'erreur")
        }
        ambre_xlsx::report::XlsxConstruct::Clip => {
            ambre_commands::words!("clipped text", "texte rogn\u{e9}")
        }
    }
}

/// What a finished workbook conversion carried and lost.
pub type TrameReport = ambre_bus::interop::ConversionReport<TrameConstruct>;
