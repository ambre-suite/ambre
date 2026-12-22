//! The refusals the Logic thread answers a command with, and the sentence
//! each one shows.

use crate::message::SheetName;
use ambre_core::Count;

/// Why the workbook refused a command, as the bus carries it to the chrome.
/// Each variant names a kind; a sheet name or a count rides typed, and the
/// chrome makes the words (`BUS-046`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrameRefusal {
    /// A name no formula would read, such as `A1` or `TRUE` (`TRAME-155`).
    NameUnreadable,
    /// A definition that is not a cell or range reference (`TRAME-069`).
    NotAReference,
    /// Another sheet already holds the name (`TRAME-078`).
    SheetNameTaken(SheetName),
    /// A workbook keeps at least one sheet.
    LastSheet,
    /// A workbook keeps at least one sheet shown (`TRAME-345`).
    LastShownSheet,
    /// The session minted its last sheet id. A reopened document mints
    /// under a new PeerID.
    SheetIdsExhausted,
    /// The session minted its last row or column id.
    LineIdsExhausted,
    /// Cells past the sheet's line limit were not written.
    BeyondCap(Count<ambre_core::Cells>),
    /// Cells past the sheet's line limit were not formatted.
    NotFormattedBeyondCap(Count<ambre_core::Cells>),
    /// The sheet refused a new row or column, so the write was dropped.
    LineRefused,
    /// A fill series runs past the largest number and stops there.
    PastLargestNumber,
    /// A formula names a sheet the workbook does not hold, so it was not
    /// written.
    UnknownSheet(SheetName),
    /// A cell font size lies outside its range.
    FontSizeOutOfRange,
    /// A filter applies to the sheet on screen only.
    FilterOffScreen,
    /// The column holds no data to filter.
    NothingToFilter,
    /// The sheet holds as many filter views as it keeps.
    TooManyFilterViews,
    /// A data rule applies to the sheet on screen only.
    RuleOffScreen,
    /// The data rule is of a kind this build does not store yet.
    RuleNotSupported,
    /// A field of the validation form reads as no value of its kind: no
    /// list, no reference, no number or no date (`TRAME-FEAT-124`).
    RuleUnreadable,
    /// The margins leave less than the smallest printable area on the
    /// paper (`TRAME-IO-085`).
    NoPrintableArea,
}

impl std::fmt::Display for TrameRefusal {
    /// The words the chrome shows for the refusal.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NameUnreadable => {
                f.write_str(ambre_commands::tr!("that name cannot be used: a formula would not read it", "ce nom ne peut pas servir\u{a0}: une formule ne le lirait pas"))
            }
            Self::NotAReference => f.write_str(ambre_commands::tr!("the definition is not a cell or range reference", "la d\u{e9}finition n'est pas une r\u{e9}f\u{e9}rence de cellule ou de plage")),
            Self::SheetNameTaken(name) => f.write_str(&ambre_commands::trf!("a sheet named \"{name}\" already exists", "une feuille nomm\u{e9}e \u{ab}\u{a0}{name}\u{a0}\u{bb} existe d\u{e9}j\u{e0}")),
            Self::LastSheet => f.write_str(ambre_commands::tr!("a workbook must keep at least one sheet", "un classeur doit garder au moins une feuille")),
            Self::LastShownSheet => f.write_str(ambre_commands::tr!("a workbook must keep at least one sheet shown", "un classeur doit garder au moins une feuille affich\u{e9}e")),
            Self::SheetIdsExhausted => f.write_str(ambre_commands::tr!(
                "this session has no fresh sheet id; reopen the document to add a sheet",
                "cette session n'a plus d'identifiant de feuille libre\u{a0}; rouvrez le document pour ajouter une feuille"
            )),
            Self::LineIdsExhausted => f.write_str(ambre_commands::tr!(
                "this session has no fresh row or column id; reopen the sheet to add more",
                "cette session n'a plus d'identifiant de ligne ou de colonne libre\u{a0}; rouvrez la feuille pour en ajouter"
            )),
            Self::BeyondCap(cells) => f.write_str(&ambre_commands::trf!(
                "{} cell(s) lie beyond the sheet's line limit and were not written",
                "{} cellule(s) d\u{e9}passent la limite de lignes de la feuille et n'ont pas \u{e9}t\u{e9} \u{e9}crites",
                cells.get()
            )),
            Self::NotFormattedBeyondCap(cells) => f.write_str(&ambre_commands::trf!(
                "{} cell(s) lie beyond the sheet's line limit and were not formatted",
                "{} cellule(s) d\u{e9}passent la limite de lignes de la feuille et n'ont pas \u{e9}t\u{e9} mises en forme",
                cells.get()
            )),
            Self::LineRefused => {
                f.write_str(ambre_commands::tr!("the sheet refused a new row or column; the write was dropped", "la feuille a refus\u{e9} une nouvelle ligne ou colonne\u{a0}; l'\u{e9}criture a \u{e9}t\u{e9} abandonn\u{e9}e"))
            }
            Self::PastLargestNumber => {
                f.write_str(ambre_commands::tr!("the series runs past the largest number; the fill stops there", "la s\u{e9}rie d\u{e9}passe le plus grand nombre\u{a0}; le remplissage s'arr\u{ea}te l\u{e0}"))
            }
            Self::UnknownSheet(name) => {
                f.write_str(&ambre_commands::trf!(
                    "no sheet is named \"{name}\": the formula was not written",
                    "aucune feuille ne s'appelle \u{ab}\u{a0}{name}\u{a0}\u{bb}\u{a0}: la formule n'a pas \u{e9}t\u{e9} \u{e9}crite"
                ))
            }
            Self::FontSizeOutOfRange => {
                f.write_str(ambre_commands::tr!("a cell font size lies between 1 and 409 points", "la taille de police d'une cellule va de 1 \u{e0} 409 points"))
            }
            Self::FilterOffScreen => f.write_str(ambre_commands::tr!("the filter applies to the sheet on screen only", "le filtre ne s'applique qu'\u{e0} la feuille affich\u{e9}e")),
            Self::RuleOffScreen => f.write_str(ambre_commands::tr!("the rule applies to the sheet on screen only", "la r\u{e8}gle ne s'applique qu'\u{e0} la feuille affich\u{e9}e")),
            Self::RuleNotSupported => f.write_str(ambre_commands::tr!("this kind of rule is not supported yet", "ce type de r\u{e8}gle n'est pas encore pris en charge")),
            Self::RuleUnreadable => f.write_str(ambre_commands::tr!("a field of the rule cannot be read: check its values", "un champ de la r\u{e8}gle est illisible : v\u{e9}rifiez ses valeurs")),
            Self::NothingToFilter => f.write_str(ambre_commands::tr!("this column holds no data to filter", "cette colonne ne contient aucune donn\u{e9}e \u{e0} filtrer")),
            Self::TooManyFilterViews => f.write_str(ambre_commands::tr!("this sheet keeps no more filter views: delete one first", "cette feuille ne garde pas plus de vues filtr\u{e9}es : supprimez-en une d'abord")),
            Self::NoPrintableArea => {
                f.write_str(ambre_commands::tr!("the margins leave too little of the page to print on", "les marges laissent trop peu de la page pour imprimer"))
            }
        }
    }
}
