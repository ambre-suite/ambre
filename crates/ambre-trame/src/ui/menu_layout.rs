//! The context menus of a sheet, as lists of commands.
//!
//! The label and the icon of an entry come from the registry
//! (`UI-THREAD-019`). A layout declares an order and a grouping, never a word
//! the user reads. `chrome::commands` turns a row into the entry the menu
//! draws.

use ambre_core::{Commands, StaticKey};

use super::commands::*;
use crate::ui::grid::{CtxScope, MenuLink};

/// One row of a context-menu layout: a command, or a group separator.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuRow {
    /// A selectable command, shown with the label and icon it declares.
    Command(StaticKey<Commands>),
    /// A divider between two groups.
    Separator,
}

/// The rows and columns of the cell menu, as the mockup lists them: no
/// column to the right (`CHROME-215`).
const CELL_STRUCTURAL_GROUP: &[StaticKey<Commands>] = &[
    INSERT_ROW_ABOVE,
    INSERT_ROW_BELOW,
    INSERT_COL_LEFT,
    DELETE_ROWS,
    DELETE_COLS,
];

/// The sort of the cell menu: the range, from A to Z and from Z to A
/// (`CHROME-215`).
const CELL_SORT_GROUP: &[StaticKey<Commands>] = &[SORT_RANGE_ASC, SORT_RANGE_DESC];

/// Column-only structural ops, for the column-header menu.
const COLUMN_STRUCTURAL_GROUP: &[StaticKey<Commands>] =
    &[INSERT_COL_LEFT, INSERT_COL_RIGHT, DELETE_COLS];

/// Row-only structural ops, for the row-header menu.
const ROW_STRUCTURAL_GROUP: &[StaticKey<Commands>] =
    &[INSERT_ROW_ABOVE, INSERT_ROW_BELOW, DELETE_ROWS];

/// Sort group, shared by the cell and the header menus (`trame-sort`).
///
/// Single-column shared sort over the selection: the reference column is the
/// selection's first column, and the Logic thread no-ops an empty/single-row
/// range. Also the whole-sheet sort by the active column: a whole-column
/// selection sorts the full used range so rows stay aligned.
const SORT_GROUP: &[StaticKey<Commands>] = &[
    SORT_RANGE_ASC,
    SORT_RANGE_DESC,
    SORT_SHEET_ASC,
    SORT_SHEET_DESC,
    SORT_RANGE_MULTI,
];

/// Clipboard group (`trame-clipboard`): cell-only, driven by the launcher.
/// The plain paste closes it, so a grid copy can land as literal text
/// (`TRAME-UI-174`).
const CLIPBOARD_GROUP: &[StaticKey<Commands>] = &[CUT, COPY, PASTE, PASTE_PLAIN];

/// The pastes of one part of the copied cells, right under the paste
/// (`TRAME-UI-390`).
pub(crate) const PASTE_PARTS: &[StaticKey<Commands>] =
    &[PASTE_VALUES, PASTE_FORMULAS, PASTE_FORMATS, PASTE_TURNED];

/// The data tools of the cell menu (`TRAME-UI-234`).
const DATA_GROUP: &[StaticKey<Commands>] = &[
    DATA_VALIDATION,
    COND_FORMAT,
    PROTECT,
    NAME_CELLS,
    REMOVE_DUPLICATES,
    SPLIT_TEXT,
];

/// Whole-sheet sort, for the corner menu.
const CORNER_SORT_GROUP: &[StaticKey<Commands>] = &[SORT_SHEET_ASC, SORT_SHEET_DESC];

/// Whether the active sheet is filtered (`trame-shared-filter`). The context
/// menu offers "Clear filter" only on a filtered sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SheetFilter {
    #[default]
    Unfiltered,
    Filtered,
}

impl SheetFilter {
    pub fn is_filtered(self) -> bool {
        self == Self::Filtered
    }
}

/// The shared-filter entry (`trame-shared-filter`).
///
/// Truly contextual: a single entry that toggles meaning with the active
/// sheet's filter state. With no filter it offers "Filter by column" (opens the
/// popover); with a filter active it offers "Remove filter" (drops it). Never
/// both -- the user complained the old menu always listed a clear-filter that
/// did nothing.
pub fn filter_command(filter: SheetFilter) -> StaticKey<Commands> {
    match filter {
        SheetFilter::Filtered => CLEAR_FILTER,
        SheetFilter::Unfiltered => FILTER_COLUMN,
    }
}

/// The merge entry of the range bar and of the cell menu: unmerge in place of
/// merge while the active cell is merged (`TRAME-UI-293`).
pub fn merge_command(merged: crate::message::Merge) -> StaticKey<Commands> {
    match merged {
        crate::message::Merge::Single => MERGE,
        crate::message::Merge::Merged => UNMERGE,
    }
}

/// The right-click context-menu layout Trame contributes, grouped and
/// separated (`trame-context-menu`). `scope` selects it. The cell menu carries
/// clipboard + full structural + sort/filter + merge + comment. The column- or
/// row-header menu carries axis-scoped structural + sort/filter, with no
/// clipboard or merge. The corner menu carries whole-sheet sort + filter.
/// `filter` drives the dynamic [`filter_command`] (Filter by column XOR
/// Remove filter).
///
/// `link` adds the link entries of a cell that has one. `merged` offers to
/// split the merged cell in place of the merge (`TRAME-UI-293`).
pub fn context_layout(
    scope: CtxScope,
    filter: SheetFilter,
    link: MenuLink,
    merged: crate::message::Merge,
) -> Vec<MenuRow> {
    /// Append one group of commands to a layout under construction.
    fn group(rows: &mut Vec<MenuRow>, ids: &[StaticKey<Commands>]) {
        rows.extend(ids.iter().map(|&id| MenuRow::Command(id)));
    }

    let mut rows = Vec::new();
    match scope {
        // The cell menu of the mockup: the clipboard, the rows and columns,
        // then the sort, the filter and the merge (`CHROME-215`).
        CtxScope::Cell => {
            group(&mut rows, CLIPBOARD_GROUP);
            group(&mut rows, PASTE_PARTS);
            rows.push(MenuRow::Separator);
            // The link of the cell, when it has one (`TRAME-UI-228`).
            if link.opens() {
                group(&mut rows, &[OPEN_LINK]);
            }
            if link.removes() {
                group(&mut rows, &[REMOVE_LINK]);
            }
            if link != MenuLink::None {
                rows.push(MenuRow::Separator);
            }
            group(&mut rows, CELL_STRUCTURAL_GROUP);
            rows.push(MenuRow::Separator);
            group(&mut rows, CELL_SORT_GROUP);
            group(&mut rows, &[filter_command(filter), merge_command(merged)]);
            // The data tools, after the merge, as the mockup draws them. The
            // chart of the selection opens them (`TRAME-UI-378`).
            rows.push(MenuRow::Separator);
            group(&mut rows, &[INSERT_CHART, INSERT_PICTURE]);
            group(&mut rows, DATA_GROUP);
            // The comment closes the menu, under its own rule (`TRAME-UI-225`).
            rows.push(MenuRow::Separator);
            group(&mut rows, &[COMMENT]);
        }
        CtxScope::Column => {
            group(&mut rows, COLUMN_STRUCTURAL_GROUP);
            rows.push(MenuRow::Separator);
            group(&mut rows, SORT_GROUP);
            group(&mut rows, &[filter_command(filter)]);
            rows.push(MenuRow::Separator);
            group(&mut rows, &[FREEZE_COLS, UNFREEZE]);
        }
        CtxScope::Row => {
            group(&mut rows, ROW_STRUCTURAL_GROUP);
            rows.push(MenuRow::Separator);
            group(&mut rows, SORT_GROUP);
            // Filtering is column-oriented, so a row menu only ever offers to
            // drop an active filter (never to create one from a row).
            if filter.is_filtered() {
                group(&mut rows, &[CLEAR_FILTER]);
            }
            rows.push(MenuRow::Separator);
            group(&mut rows, &[FREEZE_ROWS, UNFREEZE]);
        }
        CtxScope::Chart => {
            group(&mut rows, &[CUT, COPY, PASTE]);
            rows.push(MenuRow::Separator);
            group(&mut rows, super::chart_commands::CHART_MENU);
        }
        CtxScope::Picture => {
            group(&mut rows, &[CUT, COPY, PASTE]);
            rows.push(MenuRow::Separator);
            group(&mut rows, super::picture_panel::PICTURE_MENU);
        }
        CtxScope::Corner => {
            // The corner selects the whole sheet: only whole-sheet ops apply.
            group(&mut rows, CORNER_SORT_GROUP);
            if filter.is_filtered() {
                rows.push(MenuRow::Separator);
                group(&mut rows, &[CLEAR_FILTER]);
            }
        }
    }
    rows
}
