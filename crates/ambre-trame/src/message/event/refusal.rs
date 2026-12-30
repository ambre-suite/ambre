//! The refusals the Logic thread answers a command with, and the sentence
//! each one shows.

use crate::logic::document::columns::col_to_alpha;
use crate::message::{CellPos, CellRect, PivotOrigin, SheetName};
use ambre_core::Count;

/// Why the workbook refused a command, as the bus carries it to the chrome.
/// Each variant names a kind; a sheet name or a count rides typed, and the
/// chrome makes the words (`BUS-046`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrameRefusal {
    /// A name no formula would read, such as `A1` or `TRUE` (`TRAME-155`).
    NameUnreadable,
    /// Another range already holds the name a rename asks for (`TRAME-400`).
    NameTaken,
    /// The cells of the name are gone, so there is nowhere to go.
    NameBroken,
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
    /// An insert of more lines than one write adds, or than the grid has
    /// room for (`TRAME-376`).
    TooManyLines,
    /// A fill series runs past the largest number and stops there.
    PastLargestNumber,
    /// A formula names a sheet the workbook does not hold, so it was not
    /// written.
    UnknownSheet(SheetName),
    /// A cell font size lies outside its range.
    FontSizeOutOfRange,
    /// A number pattern does not read (`TRAME-425`).
    PatternUnreadable,
    /// The clipboard holds no cells, so a paste of formats has none to bring
    /// (`TRAME-UI-396`).
    NoCellsCopied,
    /// A filter applies to the sheet on screen only.
    FilterOffScreen,
    /// The column holds no data to filter.
    NothingToFilter,
    /// A sort finds fewer than two rows with content (`TRAME-435`).
    NothingToSort,
    /// The selection holds no merged cell to split (`TRAME-435`).
    NothingToSplit,
    /// The sheet holds as many filter views as it keeps.
    TooManyFilterViews,
    /// The sheet holds as many charts and pictures as a sheet reads.
    TooManyFloating,
    /// A file that is not a picture this build reads, or one past its bounds.
    PictureUnreadable,
    /// A picture the media flow did not store.
    PictureNotStored,
    /// A pasted picture past what a paste carries.
    PictureTooLarge,
    /// A pasted page that holds no picture.
    NoPictureCopied,
    /// The sheet holds as many pivot tables as a sheet reads.
    TooManyPivots,
    /// A column of the source of a pivot table has no title (`PIVOT-020`).
    PivotNeedsTitle(CellPos),
    /// The source of a pivot table holds no row under its titles.
    PivotNeedsRows,
    /// The cell holds a figure of a pivot table, which its source gives
    /// (`PIVOT-025`). `None` once the source is gone.
    PivotFigure(Option<PivotOrigin>),
    /// A data rule applies to the sheet on screen only.
    RuleOffScreen,
    /// The data rule is of a kind this build does not store yet.
    RuleNotSupported,
    /// A field of the validation form reads as no value of its kind: no
    /// list, no reference, no number or no date (`TRAME-FEAT-100`).
    RuleUnreadable,
    /// Whole lines hold fewer than two cells in use, so a merge joins
    /// nothing (`TRAME-UI-339`).
    NothingToMerge,
    /// The margins leave less than the smallest printable area on the
    /// paper (`TRAME-IO-085`).
    NoPrintableArea,
    /// A typed size lies outside the range of its axis (`TRAME-UI-231`).
    Size(crate::message::SizeRefusal),
    /// The cell changed before the edit opened on it, so the edit was not
    /// written (`TRAME-UI-252`).
    CellChanged,
    /// A cut or its paste takes a part of a merged block, so the block did
    /// not move (`TRAME-387`).
    MoveSplitsMerge,
    /// The cells of `trame-tidy` hold a merged block, so nothing was written.
    TidyMeetsMerge,
    /// The cells changed after the sheet showed what a tool of `trame-tidy`
    /// would do. It shows the new answer, and nothing was written.
    TidyChanged,
    /// The sheet of an edit was deleted before the edit reached it, so
    /// nothing was written (`AUTHOR-056`).
    SheetGone,
    /// A peer moved or deleted a line the command names before it arrived, so
    /// nothing was written (`TRAME-UI-283`).
    LinesMoved,
}

impl std::fmt::Display for TrameRefusal {
    /// The words the chrome shows for the refusal.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NameUnreadable => f.write_str(ambre_commands::tr!(
                "that name cannot be used: a formula would not read it"
            )),
            Self::NameTaken => {
                f.write_str(ambre_commands::tr!("another range already has that name"))
            }
            Self::NameBroken => f.write_str(ambre_commands::tr!("the cells of this name are gone")),
            Self::NotAReference => f.write_str(ambre_commands::tr!(
                "the definition is not a cell or range reference"
            )),
            Self::SheetNameTaken(name) => f.write_str(&ambre_commands::trf!(
                "a sheet named \"{name}\" already exists",
                name = name
            )),
            Self::CellChanged => f.write_str(ambre_commands::tr!(
                "the cell changed while its editor opened: your edit was not written"
            )),
            Self::MoveSplitsMerge => f.write_str(ambre_commands::tr!(
                "the move would split a merged block: nothing was moved"
            )),
            Self::TidyMeetsMerge => f.write_str(ambre_commands::tr!(
                "these cells hold a merged block: unmerge it first"
            )),
            Self::TidyChanged => f.write_str(ambre_commands::tr!(
                "the cells changed meanwhile: look at the new result, then press again"
            )),
            Self::SheetGone => f.write_str(ambre_commands::tr!(
                "the sheet was deleted first: nothing was written"
            )),
            Self::LinesMoved => f.write_str(ambre_commands::tr!(
                "a collaborator changed those rows or columns first: nothing was written"
            )),
            Self::NothingToSort => f.write_str(ambre_commands::tr!(
                "there is nothing to sort: select two rows or more that hold data"
            )),
            Self::NothingToSplit => f.write_str(ambre_commands::tr!("no selected cell is merged")),
            Self::NothingToMerge => f.write_str(ambre_commands::tr!(
                "these rows or columns hold no two cells in use: nothing was merged"
            )),
            Self::LastSheet => f.write_str(ambre_commands::tr!(
                "a workbook must keep at least one sheet"
            )),
            Self::LastShownSheet => f.write_str(ambre_commands::tr!(
                "a workbook must keep at least one sheet shown"
            )),
            Self::SheetIdsExhausted => f.write_str(ambre_commands::tr!(
                "this session has no fresh sheet id; reopen the document to add a sheet"
            )),
            Self::LineIdsExhausted => f.write_str(ambre_commands::tr!(
                "this session has no fresh row or column id; reopen the sheet to add more"
            )),
            Self::BeyondCap(cells) => f.write_str(&ambre_commands::trf!(
                "{} cell(s) lie beyond the sheet's line limit and were not written",
                cells.get()
            )),
            Self::NotFormattedBeyondCap(cells) => f.write_str(&ambre_commands::trf!(
                "{} cell(s) lie beyond the sheet's line limit and were not formatted",
                cells.get()
            )),
            Self::LineRefused => f.write_str(ambre_commands::tr!(
                "the sheet refused a new row or column; the write was dropped"
            )),
            Self::TooManyLines => f.write_str(ambre_commands::tr!(
                "the sheet has no room for that many new rows or columns; nothing was inserted"
            )),
            Self::PastLargestNumber => f.write_str(ambre_commands::tr!(
                "the series runs past the largest number; the fill stops there"
            )),
            Self::UnknownSheet(name) => f.write_str(&ambre_commands::trf!(
                "no sheet is named \"{name}\": the formula was not written",
                name = name
            )),
            Self::FontSizeOutOfRange => f.write_str(ambre_commands::tr!(
                "a cell font size lies between 1 and 409 points"
            )),
            Self::PatternUnreadable => f.write_str(ambre_commands::tr!(
                "the pattern of the number format cannot be read"
            )),
            Self::NoCellsCopied => f.write_str(ambre_commands::tr!(
                "the clipboard holds no cells of a sheet; copy cells first"
            )),
            Self::FilterOffScreen => f.write_str(ambre_commands::tr!(
                "the filter applies to the sheet on screen only"
            )),
            Self::RuleOffScreen => f.write_str(ambre_commands::tr!(
                "the rule applies to the sheet on screen only"
            )),
            Self::RuleNotSupported => f.write_str(ambre_commands::tr!(
                "this kind of rule is not supported yet"
            )),
            Self::RuleUnreadable => f.write_str(ambre_commands::tr!(
                "a field of the rule cannot be read: check its values"
            )),
            Self::TooManyFloating => f.write_str(ambre_commands::tr!(
                "this sheet holds no more charts and pictures: delete one first"
            )),
            Self::PictureUnreadable => f.write_str(ambre_commands::tr!(
                "the file is not a picture this application reads, or it is too large"
            )),
            Self::PictureNotStored => {
                f.write_str(ambre_commands::tr!("the picture could not be stored"))
            }
            Self::PictureTooLarge => f.write_str(ambre_commands::tr!(
                "the copied picture is too large to paste here: insert it from its file"
            )),
            Self::NoPictureCopied => f.write_str(ambre_commands::tr!(
                "the clipboard holds no picture to paste"
            )),
            Self::TooManyPivots => f.write_str(ambre_commands::tr!(
                "this sheet holds no more pivot tables: delete one first"
            )),
            Self::PivotNeedsTitle(at) => f.write_str(&ambre_commands::trf!(
                "{cell} holds no title: a pivot table names each column by its first row",
                cell = a1(CellRect::cell(*at))
            )),
            Self::PivotNeedsRows => f.write_str(ambre_commands::tr!(
                "a pivot table needs a row of titles and rows under it"
            )),
            Self::PivotFigure(Some(origin)) => f.write_str(&ambre_commands::trf!(
                "this figure comes from {sheet}!{range}: change it there",
                sheet = origin.sheet,
                range = a1(origin.range)
            )),
            Self::PivotFigure(None) => {
                f.write_str(ambre_commands::tr!("this cell belongs to a pivot table"))
            }
            Self::TooManyFilterViews => f.write_str(ambre_commands::tr!(
                "this sheet keeps no more filter views: delete one first"
            )),
            Self::NothingToFilter => {
                f.write_str(ambre_commands::tr!("this column holds no data to filter"))
            }
            Self::NoPrintableArea => f.write_str(ambre_commands::tr!(
                "the margins leave too little of the page to print on"
            )),
            Self::Size(refusal) => refusal.fmt(f),
        }
    }
}

/// `rect` as a formula names it.
fn a1(rect: CellRect) -> String {
    let cell = |at: CellPos| format!("{}{}", col_to_alpha(at.col), at.row.next().get());
    if rect.top_left == rect.bottom_right {
        cell(rect.top_left)
    } else {
        format!("{}:{}", cell(rect.top_left), cell(rect.bottom_right))
    }
}
