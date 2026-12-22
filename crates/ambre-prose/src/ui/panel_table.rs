//! What the context panel shows of a table: its three sections, what of it
//! holds the focus, and the head that names it
//! (`features/ambre-spec-prose-table-configuration.md section 4`).

use ambre_commands::Property;
use ambre_core::{Count, PanelSections, Properties, StaticKey};

/// The cells of a table: fill, borders, alignments, merge and padding
/// (`1-Foundations/ambre-spec-cell-controls.md`).
pub const CELL: StaticKey<PanelSections> = StaticKey::new("prose.table.cell");
/// The rows and the columns of a table: inserts, deletes and sizes.
pub const ROWS_COLS: StaticKey<PanelSections> = StaticKey::new("prose.table.rows_cols");
/// The table as a whole: width, place, header rows and delete.
pub const TABLE: StaticKey<PanelSections> = StaticKey::new("prose.table.table");

/// The fill of the cells.
pub const CELL_FILL: StaticKey<Properties> = StaticKey::new("prose.table.fill");
/// The borders of the cells, drawn with the pen the row shows.
pub const CELL_BORDERS: StaticKey<Properties> = StaticKey::new("prose.table.borders");
/// The alignment of the paragraphs of the cells.
pub const CELL_H_ALIGN: StaticKey<Properties> = StaticKey::new("prose.table.h_align");
/// The vertical alignment of the cells.
pub const CELL_V_ALIGN: StaticKey<Properties> = StaticKey::new("prose.table.v_align");
/// The padding of the cells.
pub const CELL_PADDING: StaticKey<Properties> = StaticKey::new("prose.table.padding");
/// The width of the columns of the selection.
pub const COL_WIDTH: StaticKey<Properties> = StaticKey::new("prose.table.col_width");
/// The height of the rows of the selection.
pub const ROW_HEIGHT: StaticKey<Properties> = StaticKey::new("prose.table.row_height");
/// The width of the table.
pub const TABLE_WIDTH: StaticKey<Properties> = StaticKey::new("prose.table.width");
/// Where the table sits in the text column.
pub const TABLE_PLACE: StaticKey<Properties> = StaticKey::new("prose.table.place");

/// One property of a table section, with its title.
const fn table_property(id: StaticKey<Properties>, title: ambre_commands::TitleWords) -> Property {
    Property {
        id,
        title,
        icon: None,
    }
}

/// Every property the table sections edit, described once.
pub const TABLE_PROPERTIES: &[Property] = &[
    table_property(CELL_FILL, ambre_commands::words!("Fill", "Remplissage")),
    table_property(CELL_BORDERS, ambre_commands::words!("Borders", "Bordures")),
    table_property(
        CELL_H_ALIGN,
        ambre_commands::words!("Alignment", "Alignement"),
    ),
    table_property(
        CELL_V_ALIGN,
        ambre_commands::words!("Vertical alignment", "Alignement vertical"),
    ),
    table_property(
        CELL_PADDING,
        ambre_commands::words!("Padding", "Marge int\u{e9}rieure"),
    ),
    table_property(
        COL_WIDTH,
        ambre_commands::words!("Column width", "Largeur de colonne"),
    ),
    table_property(
        ROW_HEIGHT,
        ambre_commands::words!("Row height", "Hauteur de ligne"),
    ),
    table_property(
        TABLE_WIDTH,
        ambre_commands::words!("Table width", "Largeur du tableau"),
    ),
    table_property(TABLE_PLACE, ambre_commands::words!("Place", "Position")),
];

/// What of a table holds the focus, as the view publishes it to the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TableFocus {
    /// No table: the caret or the selection sits outside one.
    #[default]
    Outside,
    /// A caret in a cell, with no selection of cells.
    Caret,
    /// A selection of cells: its count of cells, rows and columns.
    Cells {
        cells: Count<GridCount>,
        rows: Count<GridCount>,
        cols: Count<GridCount>,
    },
    /// The whole table: its rows and columns.
    Table {
        rows: Count<GridCount>,
        cols: Count<GridCount>,
    },
}

/// The unit a [`TableFocus`] counts in: cells, rows or columns of a table.
pub enum GridCount {}

impl ambre_core::NarrowCount for GridCount {
    const NAME: StaticKey<ambre_core::DebugNames> = StaticKey::new("GridCount");
}

/// The head of the panel over a selection of cells or a whole table. A
/// selection of cells reads its cells, its rows and its columns, and a table
/// its rows and its columns (`PROSE-UI-428`). `None` elsewhere.
#[must_use]
pub fn table_subtitle(table: TableFocus) -> Option<String> {
    Some(match table {
        TableFocus::Cells { cells, rows, cols } => format!(
            "{} \u{b7} {}, {}",
            counted(cells, GridNoun::Cell),
            counted(rows, GridNoun::Row),
            counted(cols, GridNoun::Column)
        ),
        TableFocus::Table { rows, cols } => format!(
            "{}, {}",
            counted(rows, GridNoun::Row),
            counted(cols, GridNoun::Column)
        ),
        TableFocus::Outside | TableFocus::Caret => return None,
    })
}

/// What a count of a table counts, for the head of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GridNoun {
    Cell,
    Row,
    Column,
}

/// `count` and its noun, singular for one.
fn counted(count: Count<GridCount>, noun: GridNoun) -> String {
    let n = count.get();
    let word = match (noun, n == 1) {
        (GridNoun::Cell, true) => "cell",
        (GridNoun::Cell, false) => "cells",
        (GridNoun::Row, true) => "row",
        (GridNoun::Row, false) => "rows",
        (GridNoun::Column, true) => "column",
        (GridNoun::Column, false) => "columns",
    };
    format!("{n} {word}")
}
