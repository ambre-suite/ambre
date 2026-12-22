//! The commands of a table: the inserts and deletes of its lines, the
//! merge, the selects, the sizes and the delete of the table
//! (`features/ambre-spec-prose-table-configuration.md section 4`). The
//! panel holds each one; the context bar and the context menu reach it
//! (`CHROME-208`).

use ambre_commands::{Command, Home, TitleWords};
use ambre_core::{Categories, Commands, Icons, StaticKey};

/// The structure and the look of a table.
pub(super) const TABLE: StaticKey<Categories> = StaticKey::<Categories>::new("table");

/// Insert one row above each row of the selection.
pub const TABLE_INSERT_ABOVE: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.table.insert_above");
/// Insert one row below each row of the selection.
pub const TABLE_INSERT_BELOW: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.table.insert_below");
/// Insert one column to the left of each column of the selection.
pub const TABLE_INSERT_LEFT: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.table.insert_left");
/// Insert one column to the right of each column of the selection.
pub const TABLE_INSERT_RIGHT: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.table.insert_right");
/// Delete the rows of the selection.
pub const TABLE_DELETE_ROWS: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.table.delete_rows");
/// Delete the columns of the selection.
pub const TABLE_DELETE_COLS: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.table.delete_cols");
/// Merge the selection into one cell.
pub const TABLE_MERGE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.table.merge");
/// Merge each row of the selection into one cell.
pub const TABLE_MERGE_ACROSS: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.table.merge_across");
/// Merge each column of the selection into one cell.
pub const TABLE_MERGE_DOWN: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.table.merge_down");
/// Split the merged cell of the selection.
pub const TABLE_UNMERGE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.table.unmerge");
/// Select every cell of the rows of the selection.
pub const TABLE_SELECT_ROW: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.table.select_row");
/// Select every cell of the columns of the selection.
pub const TABLE_SELECT_COL: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.table.select_col");
/// Select every cell of the table.
pub const TABLE_SELECT_TABLE: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.table.select_table");
/// Give the columns of the selection one width.
pub const TABLE_DISTRIBUTE: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.table.distribute");
/// Repeat the rows through the selection at the top of each page.
pub const TABLE_REPEAT_HEADER: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.table.repeat_header");
/// Delete the table.
pub const TABLE_DELETE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.table.delete");

/// A command of the panel of a table, with its title and its icon.
const fn entry(id: StaticKey<Commands>, title: TitleWords, icon: StaticKey<Icons>) -> Command {
    Command {
        id,
        title,
        icon: Some(icon),
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: TABLE,
        home: Home::ContextPanel,
        description: None,
    }
}

/// The entry of [`TABLE_INSERT_ABOVE`].
pub(super) const INSERT_ABOVE_ENTRY: Command = entry(
    TABLE_INSERT_ABOVE,
    ambre_commands::words!("Insert a row above", "Ins\u{e9}rer une ligne au-dessus"),
    StaticKey::<Icons>::new("table-row-plus-before"),
);
/// The entry of [`TABLE_INSERT_BELOW`].
pub(super) const INSERT_BELOW_ENTRY: Command = entry(
    TABLE_INSERT_BELOW,
    ambre_commands::words!("Insert a row below", "Ins\u{e9}rer une ligne en dessous"),
    StaticKey::<Icons>::new("table-row-plus-after"),
);
/// The entry of [`TABLE_INSERT_LEFT`].
pub(super) const INSERT_LEFT_ENTRY: Command = entry(
    TABLE_INSERT_LEFT,
    ambre_commands::words!(
        "Insert a column to the left",
        "Ins\u{e9}rer une colonne \u{e0} gauche"
    ),
    StaticKey::<Icons>::new("table-column-plus-before"),
);
/// The entry of [`TABLE_INSERT_RIGHT`].
pub(super) const INSERT_RIGHT_ENTRY: Command = entry(
    TABLE_INSERT_RIGHT,
    ambre_commands::words!(
        "Insert a column to the right",
        "Ins\u{e9}rer une colonne \u{e0} droite"
    ),
    StaticKey::<Icons>::new("table-column-plus-after"),
);
/// The entry of [`TABLE_DELETE_ROWS`].
pub(super) const DELETE_ROWS_ENTRY: Command = entry(
    TABLE_DELETE_ROWS,
    ambre_commands::words!("Delete row", "Supprimer la ligne"),
    StaticKey::<Icons>::new("table-row-remove"),
);
/// The entry of [`TABLE_DELETE_COLS`].
pub(super) const DELETE_COLS_ENTRY: Command = entry(
    TABLE_DELETE_COLS,
    ambre_commands::words!("Delete column", "Supprimer la colonne"),
    StaticKey::<Icons>::new("table-column-remove"),
);
/// The entry of [`TABLE_MERGE`].
pub(super) const MERGE_ENTRY: Command = entry(
    TABLE_MERGE,
    ambre_commands::words!("Merge cells", "Fusionner les cellules"),
    StaticKey::<Icons>::new("table-merge-all"),
);
/// The entry of [`TABLE_MERGE_ACROSS`].
pub(super) const MERGE_ACROSS_ENTRY: Command = entry(
    TABLE_MERGE_ACROSS,
    ambre_commands::words!("Merge horizontally", "Fusionner horizontalement"),
    StaticKey::<Icons>::new("table-merge-cells"),
);
/// The entry of [`TABLE_MERGE_DOWN`].
pub(super) const MERGE_DOWN_ENTRY: Command = entry(
    TABLE_MERGE_DOWN,
    ambre_commands::words!("Merge vertically", "Fusionner verticalement"),
    StaticKey::<Icons>::new("arrow-collapse-vertical"),
);
/// The entry of [`TABLE_UNMERGE`].
pub(super) const UNMERGE_ENTRY: Command = entry(
    TABLE_UNMERGE,
    ambre_commands::words!("Unmerge", "D\u{e9}fusionner"),
    StaticKey::<Icons>::new("table-split-cell"),
);
/// The entry of [`TABLE_SELECT_ROW`].
pub(super) const SELECT_ROW_ENTRY: Command = entry(
    TABLE_SELECT_ROW,
    ambre_commands::words!("Select row", "S\u{e9}lectionner la ligne"),
    StaticKey::<Icons>::new("table-select-row"),
);
/// The entry of [`TABLE_SELECT_COL`].
pub(super) const SELECT_COL_ENTRY: Command = entry(
    TABLE_SELECT_COL,
    ambre_commands::words!("Select column", "S\u{e9}lectionner la colonne"),
    StaticKey::<Icons>::new("table-select-col"),
);
/// The entry of [`TABLE_SELECT_TABLE`].
pub(super) const SELECT_TABLE_ENTRY: Command = entry(
    TABLE_SELECT_TABLE,
    ambre_commands::words!("Select table", "S\u{e9}lectionner le tableau"),
    StaticKey::<Icons>::new("table-select"),
);
/// The entry of [`TABLE_DISTRIBUTE`].
pub(super) const DISTRIBUTE_ENTRY: Command = entry(
    TABLE_DISTRIBUTE,
    ambre_commands::words!("Distribute columns", "Uniformiser les colonnes"),
    StaticKey::<Icons>::new("table-distribute"),
);
/// The entry of [`TABLE_REPEAT_HEADER`].
pub(super) const REPEAT_HEADER_ENTRY: Command = entry(
    TABLE_REPEAT_HEADER,
    ambre_commands::words!(
        "Repeat header rows",
        "R\u{e9}p\u{e9}ter les lignes d'en-t\u{ea}te"
    ),
    StaticKey::<Icons>::new("table-header"),
);
/// The entry of [`TABLE_DELETE`].
pub(super) const DELETE_ENTRY: Command = entry(
    TABLE_DELETE,
    ambre_commands::words!("Delete table", "Supprimer le tableau"),
    StaticKey::<Icons>::new("table-remove"),
);

/// Every command of a table, in the order of the context menu
/// (`PROSE-UI-431`).
pub const TABLE_MENU: [StaticKey<Commands>; 16] = [
    TABLE_INSERT_ABOVE,
    TABLE_INSERT_BELOW,
    TABLE_INSERT_LEFT,
    TABLE_INSERT_RIGHT,
    TABLE_DELETE_ROWS,
    TABLE_DELETE_COLS,
    TABLE_MERGE,
    TABLE_MERGE_ACROSS,
    TABLE_MERGE_DOWN,
    TABLE_UNMERGE,
    TABLE_SELECT_ROW,
    TABLE_SELECT_COL,
    TABLE_SELECT_TABLE,
    TABLE_DISTRIBUTE,
    TABLE_REPEAT_HEADER,
    TABLE_DELETE,
];

/// The entries of a table the context menu lists after the clipboard
/// (`PROSE-UI-431`). The inserts and the deletes come first, then merge and
/// unmerge, the three selects and the delete of the table.
pub const TABLE_CONTEXT_MENU: [StaticKey<Commands>; 12] = [
    TABLE_INSERT_ABOVE,
    TABLE_INSERT_BELOW,
    TABLE_INSERT_LEFT,
    TABLE_INSERT_RIGHT,
    TABLE_DELETE_ROWS,
    TABLE_DELETE_COLS,
    TABLE_MERGE,
    TABLE_UNMERGE,
    TABLE_SELECT_ROW,
    TABLE_SELECT_COL,
    TABLE_SELECT_TABLE,
    TABLE_DELETE,
];
