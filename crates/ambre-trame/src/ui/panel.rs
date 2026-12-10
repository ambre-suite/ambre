// ambre-trame/src/ui/panel.rs
// ============================================================================
// What the sheet's context panel shows (`ambre-spec-shell.md` section 2).
// Pure, so the host tier reads it.
//
// A lone cell and a range show one order of sections, as the shared chrome
// mockup draws them (`CHROME-436`). Number and Cell start open. Rows and
// columns, Sort and filter, Sheet and Print start folded (`CHROME-319`,
// `CHROME-412`). The shape of the selection picks the commands of the sort
// and filter section alone, never the content of the cells (`CHROME-253`).
//
// The docked format toolbar left once the panel held its controls
// (`CHROME-159`). Find and replace has no control here: the Edit menu, its
// chord and the palette reach it.
// ============================================================================

use ambre_commands::{Property, Reach};
use ambre_core::Flag as _;
use ambre_core::{Commands, PanelSections, Properties, StaticKey};

use super::commands as cmd;

/// The sheet: its name, then the rows and the columns that stay in view.
pub const SHEET: StaticKey<PanelSections> = StaticKey::new("trame.sheet");
/// The page setup the sheet prints on, folded the first time it shows.
pub const PRINT: StaticKey<PanelSections> = StaticKey::new("trame.print");
/// The number format of the selection and its decimals.
pub const NUMBER: StaticKey<PanelSections> = StaticKey::new("trame.number");
/// The font, the style, the fill, the borders, the alignment and the merge
/// of the selection.
pub const CELL: StaticKey<PanelSections> = StaticKey::new("trame.cell");
/// The rows and the columns of the selection.
pub const ROWS_COLS: StaticKey<PanelSections> = StaticKey::new("trame.rows_cols");
/// The sort and the filter of the selection.
pub const SORT_FILTER: StaticKey<PanelSections> = StaticKey::new("trame.sort_filter");

/// The number format of a cell.
pub const NUMBER_FORMAT: StaticKey<Properties> = StaticKey::new("trame.cell.number_format");
/// The decimals a number format shows.
pub const DECIMALS: StaticKey<Properties> = StaticKey::new("trame.cell.decimals");
/// The font family of a cell.
pub const FONT: StaticKey<Properties> = StaticKey::new("trame.cell.font");
/// The font size of a cell.
pub const SIZE: StaticKey<Properties> = StaticKey::new("trame.cell.size");
/// The text colour of a cell.
pub const TEXT_COLOUR: StaticKey<Properties> = StaticKey::new("trame.cell.text_colour");
/// The fill of a cell.
pub const FILL: StaticKey<Properties> = StaticKey::new("trame.cell.fill");
/// The underline of a cell.
pub const UNDERLINE: StaticKey<Properties> = StaticKey::new("trame.cell.underline");
/// The strikethrough of a cell.
pub const STRIKETHROUGH: StaticKey<Properties> = StaticKey::new("trame.cell.strikethrough");
/// The horizontal alignment of a cell.
pub const H_ALIGN: StaticKey<Properties> = StaticKey::new("trame.cell.h_align");
/// The vertical alignment of a cell.
pub const V_ALIGN: StaticKey<Properties> = StaticKey::new("trame.cell.v_align");
/// The borders of a range.
pub const BORDERS: StaticKey<Properties> = StaticKey::new("trame.cell.borders");
/// Whether a cell wraps its text.
pub const WRAP: StaticKey<Properties> = StaticKey::new("trame.cell.wrap");
/// The rows that stay in view.
pub const FROZEN_ROWS: StaticKey<Properties> = StaticKey::new("trame.sheet.frozen_rows");
/// The columns that stay in view.
pub const FROZEN_COLS: StaticKey<Properties> = StaticKey::new("trame.sheet.frozen_cols");
/// The name of the active sheet.
pub const SHEET_NAME: StaticKey<Properties> = StaticKey::new("trame.sheet.name");
/// The paper a sheet prints on.
pub const PAPER: StaticKey<Properties> = StaticKey::new("trame.page.paper");
/// The orientation a sheet prints in.
pub const ORIENTATION: StaticKey<Properties> = StaticKey::new("trame.page.orientation");
/// The margins a sheet prints with.
pub const MARGINS: StaticKey<Properties> = StaticKey::new("trame.page.margins");

/// Describe one property per line: its id, its title function and its label.
macro_rules! properties {
    ($($title_fn:ident: $id:expr, $label:literal, $fr:literal;)*) => {

        /// Every property the sheet's panel edits, described once.
        pub const PROPERTIES: &[Property] = &[
            $(Property { id: $id, title: ambre_commands::TitleWords { en: $label, fr: $fr }, icon: None },)*
        ];
    };
}

properties! {
    NUMBER_FORMAT: NUMBER_FORMAT, "Number format", "Format de nombre";
    DECIMALS: DECIMALS, "Decimals", "D\u{e9}cimales";
    FONT: FONT, "Font", "Police";
    SIZE: SIZE, "Font size", "Taille de police";
    TEXT_COLOUR: TEXT_COLOUR, "Text colour", "Couleur du texte";
    FILL: FILL, "Fill colour", "Couleur de remplissage";
    UNDERLINE: UNDERLINE, "Underline", "Soulign\u{e9}";
    STRIKETHROUGH: STRIKETHROUGH, "Strikethrough", "Barr\u{e9}";
    H_ALIGN: H_ALIGN, "Horizontal alignment", "Alignement horizontal";
    V_ALIGN: V_ALIGN, "Vertical alignment", "Alignement vertical";
    BORDERS: BORDERS, "Borders", "Bordures";
    WRAP: WRAP, "Wrap text", "Renvoyer \u{e0} la ligne";
    FROZEN_ROWS: FROZEN_ROWS, "Frozen rows", "Lignes fig\u{e9}es";
    FROZEN_COLS: FROZEN_COLS, "Frozen columns", "Colonnes fig\u{e9}es";
    SHEET_NAME: SHEET_NAME, "Sheet name", "Nom de la feuille";
    PAPER: PAPER, "Paper", "Papier";
    ORIENTATION: ORIENTATION, "Orientation", "Orientation";
    MARGINS: MARGINS, "Margins", "Marges";
}

/// The sections the panel shows over a lone cell and over a range, in order
/// (`CHROME-436`). The panel has no actions section: the merge is the last
/// row of the cell section (`CHROME-413`).
pub const SECTIONS: [StaticKey<PanelSections>; 6] =
    [NUMBER, CELL, ROWS_COLS, SORT_FILTER, SHEET, PRINT];

/// The sections that start folded the first time they show. The number and
/// the cell stay open, over a lone cell as over a range (`CHROME-225`,
/// `CHROME-319`, `CHROME-412`).
pub const FOLDED_FIRST: [StaticKey<PanelSections>; 4] = [ROWS_COLS, SORT_FILTER, SHEET, PRINT];

/// The shape of the selection, which picks the commands of the sort and
/// filter section (`CHROME-253`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionShape {
    /// The active cell alone.
    Cell,
    /// Two cells or more.
    Range,
}

impl SelectionShape {
    /// The shape a reference names: `B2:D5` is a range, `B2` a lone cell.
    /// The view writes the reference with a colon for a range alone
    /// (`CHROME-227`).
    #[must_use]
    pub fn of(reference: &ambre_core::Validated<RangeLabel>) -> Self {
        if reference.as_str().contains(':') {
            Self::Range
        } else {
            Self::Cell
        }
    }

    /// The commands of the sort and filter section for this shape, in order.
    /// A lone cell sorts the sheet by its column (`CHROME-423`); a range
    /// sorts itself (`CHROME-424`).
    #[must_use]
    pub fn sort_commands(self) -> &'static [StaticKey<Commands>] {
        match self {
            Self::Cell => &CELL_SORT_COMMANDS,
            Self::Range => &RANGE_SORT_COMMANDS,
        }
    }
}

/// Where the range bar sits: the centre of the top edge of the selection,
/// in view pixels (`CHROME-246`). A type of its own, so the shell signal
/// that carries it holds no value a view also keeps (`UI-THREAD-059`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RangeBarAnchor {
    /// The centre of the top edge of the selection.
    pub at: ambre_core::Point<ambre_core::Px<ambre_core::View>>,
}

/// The reference of a selection the header of the panel names, such as
/// `B2:D5`. `Validated<RangeLabel>`: the view writes it, no rule bounds it.
pub enum RangeLabel {}

impl ambre_core::Free for RangeLabel {}

impl ambre_core::Displayed for RangeLabel {}

/// What the header of the panel names of the selection: its reference, and
/// the number of cells it spans, which the subtitle counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelSelection {
    /// The reference, such as `B2:D5`, which the title shows (`CHROME-227`).
    pub reference: ambre_core::Validated<RangeLabel>,
    /// The cells the selection spans, its hidden rows included.
    pub cells: ambre_core::Count<ambre_core::Cells>,
}

impl Default for PanelSelection {
    fn default() -> Self {
        Self {
            reference: ambre_core::Validated::new(""),
            cells: ambre_core::Count::new(1),
        }
    }
}

impl PanelSelection {
    /// The title of the panel, as the mockup heads it. A lone cell reads the
    /// cell and its reference, such as `Cell B2` (`CHROME-437`). A range
    /// reads `Cells` (`CHROME-317`).
    #[must_use]
    pub fn title(&self) -> String {
        match SelectionShape::of(&self.reference) {
            SelectionShape::Cell => {
                ambre_commands::trf!("Cell {}", "Cellule {}", self.reference.as_str())
            }
            SelectionShape::Range => ambre_commands::tr!("Cells", "Cellules").to_owned(),
        }
    }

    /// The subtitle of the panel (`CHROME-316`, `CHROME-318`). A lone cell
    /// reads the active sheet in quotes, such as `sheet \u{201c}Expenses\u{201d}`
    /// (`CHROME-315`). A range reads its reference and the cells it spans,
    /// such as `B2:D5 \u{b7} 12 cells`.
    #[must_use]
    pub fn subtitle(&self, sheet: &str) -> String {
        match SelectionShape::of(&self.reference) {
            SelectionShape::Cell => ambre_commands::trf!(
                "sheet \u{201c}{}\u{201d}",
                "feuille \u{ab}\u{a0}{}\u{a0}\u{bb}",
                sheet
            ),
            SelectionShape::Range => {
                let n = self.cells.get();
                format!(
                    "{} \u{b7} {n} {}",
                    self.reference.as_str(),
                    if n == 1 { "cell" } else { "cells" }
                )
            }
        }
    }
}

/// What the context panel shows of the active sheet: its page setup and its
/// frozen pane. The view publishes it from the sheet list (`UI-THREAD-003`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActiveSheet {
    /// The paper, the orientation and the margins it prints on.
    pub page: crate::message::PageSetup,
    /// The rows and the columns that stay in view.
    pub frozen: crate::message::FrozenPane,
}

/// The choices of the rows list of the freeze section, in order: no pane,
/// then the rows through the active cell. The one unfreeze command clears
/// both axes, as the context menu's does (`CHROME-320`).
pub const FROZEN_ROWS_COMMANDS: [StaticKey<Commands>; 2] = [cmd::UNFREEZE, cmd::FREEZE_ROWS];

/// The choices of the columns list of the freeze section, in order: no
/// pane, then the columns through the active cell.
pub const FROZEN_COLS_COMMANDS: [StaticKey<Commands>; 2] = [cmd::UNFREEZE, cmd::FREEZE_COLS];

/// The choices of the paper list of the print section, in order.
pub const PAPER_COMMANDS: [StaticKey<Commands>; 4] = [
    cmd::PAPER_A4,
    cmd::PAPER_A3,
    cmd::PAPER_LETTER,
    cmd::PAPER_LEGAL,
];

/// The segments of the orientation bar of the print section, in order.
pub const ORIENTATION_COMMANDS: [StaticKey<Commands>; 2] =
    [cmd::PAGE_PORTRAIT, cmd::PAGE_LANDSCAPE];

/// The choices of the margins list of the print section, in order.
pub const MARGIN_COMMANDS: [StaticKey<Commands>; 3] =
    [cmd::MARGINS_NORMAL, cmd::MARGINS_NARROW, cmd::MARGINS_WIDE];

/// The commands the number section reaches: the grouping toggle, beside the
/// two decimal steps (`TRAME-333`).
pub const NUMBER_COMMANDS: [StaticKey<Commands>; 1] = [cmd::GROUPING];

/// The commands the sheet and print sections reach, one choice each.
pub const SHEET_COMMANDS: [StaticKey<Commands>; 12] = [
    cmd::UNFREEZE,
    cmd::FREEZE_ROWS,
    cmd::FREEZE_COLS,
    cmd::PAPER_A4,
    cmd::PAPER_A3,
    cmd::PAPER_LETTER,
    cmd::PAPER_LEGAL,
    cmd::PAGE_PORTRAIT,
    cmd::PAGE_LANDSCAPE,
    cmd::MARGINS_NORMAL,
    cmd::MARGINS_NARROW,
    cmd::MARGINS_WIDE,
];

/// The choice of the rows list that `pane` reads: none, or the rows.
#[must_use]
pub fn frozen_rows_choice(pane: crate::message::FrozenPane) -> StaticKey<Commands> {
    if pane.rows.is_zero() {
        cmd::UNFREEZE
    } else {
        cmd::FREEZE_ROWS
    }
}

/// The choice of the columns list that `pane` reads: none, or the columns.
#[must_use]
pub fn frozen_cols_choice(pane: crate::message::FrozenPane) -> StaticKey<Commands> {
    if pane.cols.is_zero() {
        cmd::UNFREEZE
    } else {
        cmd::FREEZE_COLS
    }
}

/// The choice of the paper list that `paper` reads.
#[must_use]
pub fn paper_choice(paper: crate::message::PaperSize) -> StaticKey<Commands> {
    use crate::message::PaperSize;
    match paper {
        PaperSize::A4 => cmd::PAPER_A4,
        PaperSize::A3 => cmd::PAPER_A3,
        PaperSize::Letter => cmd::PAPER_LETTER,
        PaperSize::Legal => cmd::PAPER_LEGAL,
    }
}

/// The segment of the orientation bar that `orientation` reads.
#[must_use]
pub fn orientation_choice(orientation: crate::message::PageOrientation) -> StaticKey<Commands> {
    match orientation {
        crate::message::PageOrientation::Portrait => cmd::PAGE_PORTRAIT,
        crate::message::PageOrientation::Landscape => cmd::PAGE_LANDSCAPE,
    }
}

/// The choice of the margins list that `margins` reads, or `None` for
/// margins no preset names, set by an import.
#[must_use]
pub fn margin_choice(margins: crate::message::PageMargins) -> Option<StaticKey<Commands>> {
    use crate::message::PageMargins;
    [
        (PageMargins::NORMAL, cmd::MARGINS_NORMAL),
        (PageMargins::NARROW, cmd::MARGINS_NARROW),
        (PageMargins::WIDE, cmd::MARGINS_WIDE),
    ]
    .into_iter()
    .find_map(|(m, id)| (m == margins).then_some(id))
}

/// The axis a group of the rows and columns section edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// The row of the active cell.
    Row,
    /// The column of the active cell.
    Column,
}

/// One group of the rows and columns section: its caption above its buttons
/// (`CHROME-420`). The two inserts show their icon and the direction alone,
/// as the caption names the object (`CHROME-404`). The delete shows its
/// trash alone (`CHROME-402`, `CHROME-572`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AxisGroup {
    /// The axis the group edits, which its caption names.
    pub axis: Axis,
    /// The two inserts, each with the direction its label reads.
    pub inserts: [(StaticKey<Commands>, ambre_commands::TitleWords); 2],
    /// The delete, a trash whose tooltip names the axis (`CHROME-422`).
    pub delete: StaticKey<Commands>,
}

impl AxisGroup {
    /// The caption above the buttons of the group.
    #[must_use]
    pub fn caption(self) -> ambre_commands::TitleWords {
        match self.axis {
            Axis::Row => ambre_commands::words!("Row", "Ligne"),
            Axis::Column => ambre_commands::words!("Column", "Colonne"),
        }
    }
}

/// The groups of the rows and columns section, in order: the row, then the
/// column (`CHROME-420`, `CHROME-421`).
pub const AXIS_GROUPS: [AxisGroup; 2] = [
    AxisGroup {
        axis: Axis::Row,
        inserts: [
            (
                cmd::INSERT_ROW_ABOVE,
                ambre_commands::words!("Above", "Au-dessus"),
            ),
            (
                cmd::INSERT_ROW_BELOW,
                ambre_commands::words!("Below", "En dessous"),
            ),
        ],
        delete: cmd::DELETE_ROWS,
    },
    AxisGroup {
        axis: Axis::Column,
        inserts: [
            (
                cmd::INSERT_COL_LEFT,
                ambre_commands::words!("Left", "\u{c0} gauche"),
            ),
            (
                cmd::INSERT_COL_RIGHT,
                ambre_commands::words!("Right", "\u{c0} droite"),
            ),
        ],
        delete: cmd::DELETE_COLS,
    },
];

/// The commands the rows and columns section shows.
pub const ROW_COL_COMMANDS: [StaticKey<Commands>; 6] = [
    cmd::INSERT_ROW_ABOVE,
    cmd::INSERT_ROW_BELOW,
    cmd::DELETE_ROWS,
    cmd::INSERT_COL_LEFT,
    cmd::INSERT_COL_RIGHT,
    cmd::DELETE_COLS,
];

/// The sort and filter of a lone cell: the sheet sorted by the column of
/// the cell, then the filter and its clearing (`CHROME-423`).
pub const CELL_SORT_COMMANDS: [StaticKey<Commands>; 4] = [
    cmd::SORT_SHEET_ASC,
    cmd::SORT_SHEET_DESC,
    cmd::FILTER_COLUMN,
    cmd::CLEAR_FILTER,
];

/// The sort and filter of a range: its two sorts, the sort of several
/// columns, then the filter and its clearing (`CHROME-424`).
pub const RANGE_SORT_COMMANDS: [StaticKey<Commands>; 5] = [
    cmd::SORT_RANGE_ASC,
    cmd::SORT_RANGE_DESC,
    cmd::SORT_RANGE_MULTI,
    cmd::FILTER_COLUMN,
    cmd::CLEAR_FILTER,
];

/// The entries of the cell menu that the panel of a lone cell has no control
/// for: the sorts of a range. The context menu and the palette reach them
/// over a lone cell (`CHROME-209`).
pub const LONE_CELL_MENU_ONLY: [StaticKey<Commands>; 2] =
    [cmd::SORT_RANGE_ASC, cmd::SORT_RANGE_DESC];

/// The entries of the column, row and corner menus that the panel of a range
/// has no control for: the sorts of the sheet. Those menus and the palette
/// reach them (`CHROME-209`).
pub const HEADER_MENU_ONLY: [StaticKey<Commands>; 2] = [cmd::SORT_SHEET_ASC, cmd::SORT_SHEET_DESC];

/// Every command the sort and filter section shows, for either shape.
pub const SORT_FILTER_COMMANDS: [StaticKey<Commands>; 7] = [
    cmd::SORT_RANGE_ASC,
    cmd::SORT_RANGE_DESC,
    cmd::SORT_RANGE_MULTI,
    cmd::SORT_SHEET_ASC,
    cmd::SORT_SHEET_DESC,
    cmd::FILTER_COLUMN,
    cmd::CLEAR_FILTER,
];

/// The presets of the grid of borders, in order: all, inner, outer, clear,
/// top, bottom, left and right (`CHROME-416`).
pub const BORDER_GRID: [crate::message::BorderPreset; 8] = {
    use crate::message::BorderPreset;
    [
        BorderPreset::All,
        BorderPreset::Inner,
        BorderPreset::Outline,
        BorderPreset::None,
        BorderPreset::Top,
        BorderPreset::Bottom,
        BorderPreset::Left,
        BorderPreset::Right,
    ]
};

/// The choices of the wrap list of the cell section, in order: overflow,
/// wrap, then clip (`CHROME-399`, `CHROME-418`).
pub const WRAPS: [ambre_core::Wrapping; 3] = [
    ambre_core::Wrapping::Overflow,
    ambre_core::Wrapping::Wrap,
    ambre_core::Wrapping::Clip,
];

/// The variants the arrow of the merge button opens, in order: merge
/// horizontally, merge vertically, then unmerge (`CHROME-419`).
pub const MERGE_VARIANTS: [StaticKey<Commands>; 3] =
    [cmd::MERGE_ACROSS, cmd::MERGE_DOWN, cmd::UNMERGE];

/// The number formats the format row of the number section sets with one
/// icon each, in order: currency, then percent (`CHROME-414`). The two steps
/// of the decimals follow them.
pub const FORMAT_ICONS: [crate::message::CellFormat; 2] = [
    crate::message::CellFormat::Currency,
    crate::message::CellFormat::Percent,
];

/// Whether the two decimal steps are offered. A family that renders
/// decimals offers them. A number in General takes them too, and a step
/// turns it to Number (`TRAME-104`, `TRAME-332`).
#[must_use]
pub fn decimals_offered(
    format: &crate::message::CellFormat,
    kind: crate::message::CellValueKind,
) -> ambre_core::Availability {
    offered(
        ambre_core::Availability::from_bool(format.has_decimals()),
        format,
        kind,
    )
}

/// Whether the grouping toggle is offered: on a family that groups, or on a
/// number in General, which the toggle turns to Number (`TRAME-333`).
#[must_use]
pub fn grouping_offered(
    format: &crate::message::CellFormat,
    kind: crate::message::CellValueKind,
) -> ambre_core::Availability {
    offered(
        ambre_core::Availability::from_bool(format.has_grouping()),
        format,
        kind,
    )
}

/// A control is offered as its family offers it, and always on a number
/// in General.
fn offered(
    family: ambre_core::Availability,
    format: &crate::message::CellFormat,
    kind: crate::message::CellValueKind,
) -> ambre_core::Availability {
    use crate::message::{CellFormat, CellValueKind};
    if *format == CellFormat::General && kind == CellValueKind::Number {
        ambre_core::Availability::Enabled
    } else {
        family
    }
}

/// The grouping a press of the toggle sets: the opposite of the one the
/// active cell shows. A number in General shows none, and groups
/// (`TRAME-331`).
#[must_use]
pub fn grouping_press(shown: Option<crate::message::Grouping>) -> crate::message::Grouping {
    use crate::message::Grouping;
    match shown {
        Some(Grouping::Grouped) => Grouping::Ungrouped,
        Some(Grouping::Ungrouped) | None => Grouping::Grouped,
    }
}

/// The entries of the range bar over a selection of two cells or more, in
/// order: those of the mockup's range bar (`CHROME-246`). Each one is a
/// control of the context panel (`CHROME-208`). The bar shows unmerge in
/// place of merge on a merged cell.
pub const BAR: [Reach; 6] = [
    Reach::Command(cmd::BOLD),
    Reach::Property(FILL),
    Reach::Property(NUMBER_FORMAT),
    Reach::Command(cmd::MERGE),
    Reach::Command(cmd::UNMERGE),
    Reach::Command(cmd::SORT_RANGE_ASC),
];

/// The horizontal alignment the alignment row shows as pressed: the one the
/// cell draws with (`CHROME-494`). `Auto` draws a number right and text left
/// (`TRAME-UI-093`), so it shows that side and never an empty row.
#[must_use]
pub fn shown_h_align(
    align: crate::message::HAlign,
    kind: crate::message::CellValueKind,
) -> crate::message::HAlign {
    use crate::message::{CellValueKind, HAlign};
    match (align, kind) {
        (HAlign::Auto, CellValueKind::Number) => HAlign::Right,
        (HAlign::Auto, CellValueKind::Text) => HAlign::Left,
        (set, _) => set,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An `Auto` cell shows the side it draws on, a number right and text
    /// left, and a set alignment shows itself (`CHROME-494`).
    #[test]
    fn an_auto_cell_shows_the_side_it_draws_on() {
        use crate::message::{CellValueKind, HAlign};
        assert_eq!(
            shown_h_align(HAlign::Auto, CellValueKind::Number),
            HAlign::Right
        );
        assert_eq!(
            shown_h_align(HAlign::Auto, CellValueKind::Text),
            HAlign::Left
        );
        for set in [HAlign::Left, HAlign::Center, HAlign::Right] {
            assert_eq!(shown_h_align(set, CellValueKind::Number), set);
            assert_eq!(shown_h_align(set, CellValueKind::Text), set);
        }
    }

    #[test]
    fn each_list_reads_the_setup_it_writes() {
        use crate::message::{FrozenPane, PageMargins, PageOrientation, PaperSize};
        use ambre_core::index::Len;
        assert_eq!(frozen_rows_choice(FrozenPane::NONE), cmd::UNFREEZE);
        assert_eq!(frozen_cols_choice(FrozenPane::NONE), cmd::UNFREEZE);
        let rows = FrozenPane {
            rows: Len::new(2),
            ..FrozenPane::NONE
        };
        assert_eq!(frozen_rows_choice(rows), cmd::FREEZE_ROWS);
        assert_eq!(frozen_cols_choice(rows), cmd::UNFREEZE);
        let both = FrozenPane {
            cols: Len::new(1),
            ..rows
        };
        assert_eq!(
            (frozen_rows_choice(both), frozen_cols_choice(both)),
            (cmd::FREEZE_ROWS, cmd::FREEZE_COLS),
            "each list reads its axis"
        );
        assert_eq!(paper_choice(PaperSize::Letter), cmd::PAPER_LETTER);
        assert_eq!(
            orientation_choice(PageOrientation::Landscape),
            cmd::PAGE_LANDSCAPE
        );
        assert_eq!(margin_choice(PageMargins::WIDE), Some(cmd::MARGINS_WIDE));
        assert_eq!(
            margin_choice(PageMargins::even(ambre_core::PrintLength::new(3.0))),
            None
        );
    }

    /// `CHROME-436`, `CHROME-319`, `CHROME-412`, `CHROME-413`: a lone cell
    /// and a range show one order of sections and no actions section. The
    /// number and the cell start open, the four others folded.
    #[test]
    fn a_lone_cell_and_a_range_show_one_order_of_sections() {
        assert_eq!(
            SECTIONS,
            [NUMBER, CELL, ROWS_COLS, SORT_FILTER, SHEET, PRINT]
        );
        assert!(
            !SECTIONS.iter().any(|k| k.as_str() == "trame.actions"),
            "no actions section"
        );
        assert!(!FOLDED_FIRST.contains(&NUMBER) && !FOLDED_FIRST.contains(&CELL));
        assert_eq!(FOLDED_FIRST, [ROWS_COLS, SORT_FILTER, SHEET, PRINT]);
    }

    /// `CHROME-253`, `CHROME-423`, `CHROME-424`: the shape of the selection
    /// picks the commands of the sort and filter section. A lone cell sorts
    /// the sheet by its column; a range sorts itself. Both filter and clear.
    #[test]
    fn the_shape_of_the_selection_picks_the_sort_commands() {
        let cell = SelectionShape::of(&ambre_core::Validated::new("B2"));
        assert_eq!(cell, SelectionShape::Cell);
        assert_eq!(
            cell.sort_commands(),
            [
                cmd::SORT_SHEET_ASC,
                cmd::SORT_SHEET_DESC,
                cmd::FILTER_COLUMN,
                cmd::CLEAR_FILTER
            ]
        );
        let range = SelectionShape::of(&ambre_core::Validated::new("B2:D5"));
        assert_eq!(range, SelectionShape::Range);
        assert_eq!(
            range.sort_commands(),
            [
                cmd::SORT_RANGE_ASC,
                cmd::SORT_RANGE_DESC,
                cmd::SORT_RANGE_MULTI,
                cmd::FILTER_COLUMN,
                cmd::CLEAR_FILTER
            ]
        );
        for id in cell.sort_commands().iter().chain(range.sort_commands()) {
            assert!(SORT_FILTER_COMMANDS.contains(id), "{id:?}");
        }
    }

    /// `CHROME-420`, `CHROME-421`: a Row group, then a Column group. The row
    /// inserts above and below, the column left and right, and each ends on
    /// its delete.
    #[test]
    fn the_rows_and_columns_hold_a_row_group_then_a_column_group() {
        let [row, column] = AXIS_GROUPS;
        assert_eq!((row.axis, column.axis), (Axis::Row, Axis::Column));
        assert_eq!((row.caption().en, column.caption().en), ("Row", "Column"));
        let labels = |g: AxisGroup| g.inserts.map(|(_, w)| w.en);
        assert_eq!(labels(row), ["Above", "Below"]);
        assert_eq!(labels(column), ["Left", "Right"]);
        assert_eq!(
            row.inserts.map(|(id, _)| id),
            [cmd::INSERT_ROW_ABOVE, cmd::INSERT_ROW_BELOW]
        );
        assert_eq!(
            column.inserts.map(|(id, _)| id),
            [cmd::INSERT_COL_LEFT, cmd::INSERT_COL_RIGHT]
        );
        assert_eq!(
            (row.delete, column.delete),
            (cmd::DELETE_ROWS, cmd::DELETE_COLS)
        );
    }

    /// `CHROME-422`: the trash of each group names its axis in its tooltip,
    /// which reads the title the registry declares.
    #[test]
    fn the_trash_of_each_group_reads_delete_row_or_delete_column() {
        let tip = |id| {
            ambre_commands::find(cmd::COMMANDS, id)
                .map(|c| c.title.en)
                .expect("declared")
        };
        assert_eq!(tip(cmd::DELETE_ROWS), "Delete row");
        assert_eq!(tip(cmd::DELETE_COLS), "Delete column");
    }

    /// `CHROME-416`: the grid of borders holds eight presets, in the order
    /// of the mockup.
    #[test]
    fn the_grid_of_borders_holds_eight_presets_in_order() {
        use crate::message::BorderPreset as B;
        assert_eq!(
            BORDER_GRID,
            [
                B::All,
                B::Inner,
                B::Outline,
                B::None,
                B::Top,
                B::Bottom,
                B::Left,
                B::Right
            ]
        );
    }

    /// `CHROME-399`, `CHROME-418`: the wrap list offers overflow, wrap,
    /// then clip, and each wrapping a cell holds is one of its choices.
    #[test]
    fn the_wrap_list_offers_overflow_wrap_then_clip() {
        use ambre_core::Wrapping;
        assert_eq!(WRAPS, [Wrapping::Overflow, Wrapping::Wrap, Wrapping::Clip]);
        for held in [Wrapping::Overflow, Wrapping::Wrap, Wrapping::Clip] {
            assert!(WRAPS.contains(&held), "{held:?}");
        }
    }

    /// `CHROME-419`: the arrow of the merge opens merge horizontally, merge
    /// vertically and unmerge, each a command the panel homes that reaches
    /// the Logic thread.
    #[test]
    fn the_merge_arrow_offers_across_down_then_unmerge() {
        use crate::message::{MergeLines, TrameCommand};
        use crate::ui::commands::command_to_app;
        assert_eq!(
            MERGE_VARIANTS,
            [cmd::MERGE_ACROSS, cmd::MERGE_DOWN, cmd::UNMERGE]
        );
        assert!(matches!(
            command_to_app(cmd::MERGE_ACROSS),
            Some(TrameCommand::MergeSelectionLines {
                lines: MergeLines::Rows
            })
        ));
        assert!(matches!(
            command_to_app(cmd::MERGE_DOWN),
            Some(TrameCommand::MergeSelectionLines {
                lines: MergeLines::Cols
            })
        ));
        for id in MERGE_VARIANTS {
            let command = ambre_commands::find(cmd::COMMANDS, id).expect("declared");
            assert_eq!(command.home, ambre_commands::Home::ContextPanel, "{id:?}");
        }
    }

    /// `CHROME-414`: the format row sets the currency, then the percent.
    #[test]
    fn the_format_row_sets_the_currency_then_the_percent() {
        use crate::message::CellFormat;
        assert!(matches!(
            FORMAT_ICONS,
            [CellFormat::Currency, CellFormat::Percent]
        ));
    }

    /// `TRAME-104`, `TRAME-333`: a family that renders decimals takes the
    /// steps, and a family that groups takes the grouping. A number in
    /// General takes both, and a word in General takes neither.
    #[test]
    fn the_steps_and_the_grouping_take_a_number_in_general() {
        use crate::message::{CellFormat, CellValueKind, Grouping};
        use ambre_core::Availability::{Disabled, Enabled};
        let families = [
            (CellFormat::General, [Disabled, Disabled]),
            (CellFormat::Number, [Enabled, Enabled]),
            (CellFormat::Currency, [Enabled, Enabled]),
            (CellFormat::Percent, [Enabled, Enabled]),
            (CellFormat::Scientific, [Enabled, Disabled]),
            (CellFormat::Fraction, [Disabled, Disabled]),
            (CellFormat::Date, [Disabled, Disabled]),
            (CellFormat::Time, [Disabled, Disabled]),
            (CellFormat::Text, [Disabled, Disabled]),
            (CellFormat::Custom("0".to_owned()), [Disabled, Disabled]),
        ];
        for (format, [steps, grouping]) in families {
            for kind in [CellValueKind::Text, CellValueKind::Number] {
                let general_number = format == CellFormat::General && kind == CellValueKind::Number;
                let or_general = |a| if general_number { Enabled } else { a };
                assert_eq!(
                    decimals_offered(&format, kind),
                    or_general(steps),
                    "{format:?}"
                );
                assert_eq!(
                    grouping_offered(&format, kind),
                    or_general(grouping),
                    "{format:?}"
                );
            }
        }
        // A press flips the grouping shown; a number in General groups.
        assert_eq!(grouping_press(None), Grouping::Grouped);
        assert_eq!(grouping_press(Some(Grouping::Ungrouped)), Grouping::Grouped);
        assert_eq!(grouping_press(Some(Grouping::Grouped)), Grouping::Ungrouped);
        // The toggle is a command of the table, homed in the panel, with
        // its icon: the palette lists it from there.
        let grouping = ambre_commands::find(cmd::COMMANDS, cmd::GROUPING).expect("declared");
        assert_eq!(grouping.home, ambre_commands::Home::ContextPanel);
        assert!(grouping.icon.is_some());
        assert!(
            cmd::command_to_app(cmd::GROUPING).is_none(),
            "the handler toggles it"
        );
    }

    /// `CHROME-437`, `CHROME-316`, `CHROME-315`, `CHROME-317`, `CHROME-318`:
    /// over a lone cell, the head reads the cell, then the sheet in quotes.
    /// Over a range, it reads `Cells`, and its reference and its count under
    /// it.
    #[test]
    fn the_head_reads_the_cell_or_the_cells_as_the_mockup_does() {
        let cell = PanelSelection {
            reference: ambre_core::Validated::new("B2"),
            cells: ambre_core::Count::new(1),
        };
        assert_eq!(cell.title(), "Cell B2");
        assert_eq!(cell.subtitle("Expenses"), "sheet \u{201c}Expenses\u{201d}");
        let range = PanelSelection {
            reference: ambre_core::Validated::new("B2:D5"),
            cells: ambre_core::Count::new(12),
        };
        assert_eq!(range.title(), "Cells");
        assert_eq!(range.subtitle("Expenses"), "B2:D5 \u{b7} 12 cells");
    }

    /// Find and replace has no control in the panel: the Edit menu, its chord
    /// and the palette reach it.
    #[test]
    fn find_leaves_the_panel_and_keeps_its_chord() {
        assert!(!SHEET_COMMANDS.contains(&cmd::FIND));
        let find = ambre_commands::find(cmd::COMMANDS, cmd::FIND).expect("declared");
        assert!(!find.keybindings.is_empty(), "Ctrl+F reaches it");
    }

    #[test]
    fn every_command_the_panel_shows_is_homed_in_the_panel() {
        let shown = SHEET_COMMANDS
            .iter()
            .chain(NUMBER_COMMANDS.iter())
            .chain(ROW_COL_COMMANDS.iter())
            .chain(SORT_FILTER_COMMANDS.iter())
            .map(|&id| Reach::Command(id))
            .collect::<Vec<_>>();
        assert_eq!(
            ambre_commands::bar_defects(&shown, cmd::COMMANDS, PROPERTIES),
            vec![]
        );
    }

    /// Every scope of the sheet's context menu lists its clipboard entries
    /// first, in the order cut, copy, paste. Then it lists commands the panel
    /// shows (`CHROME-179`, `CHROME-182`, `CHROME-209`). The cell menu is
    /// read against the panel of each shape, and a header menu against the
    /// panel of a range. The range sorts over a lone cell and the sheet sorts
    /// of a header menu have no control, and the palette still lists them.
    #[test]
    fn the_sheet_menu_opens_on_the_clipboard_then_reaches_the_panel() {
        use crate::ui::commands::{MenuRow, SheetFilter, context_layout};
        use crate::ui::grid::CtxScope;
        let base = || {
            SHEET_COMMANDS
                .iter()
                .chain(ROW_COL_COMMANDS.iter())
                .copied()
                .chain([cmd::BOLD, cmd::ITALIC, cmd::MERGE, cmd::UNMERGE])
        };
        let of_shape = |shape: SelectionShape| -> Vec<StaticKey<Commands>> {
            base()
                .chain(shape.sort_commands().iter().copied())
                .collect()
        };
        let cell = of_shape(SelectionShape::Cell);
        let range = of_shape(SelectionShape::Range);
        // Each case: the scope of the menu, the controls of the panel of its
        // shape, and the entries that menu alone reaches.
        /// The commands of a list: the controls of a panel, or the entries
        /// one menu alone reaches.
        type Ids<'a> = &'a [StaticKey<Commands>];
        let cases: [(CtxScope, Ids, Ids); 5] = [
            (CtxScope::Cell, &cell, &LONE_CELL_MENU_ONLY),
            (CtxScope::Cell, &range, &[]),
            (CtxScope::Column, &range, &HEADER_MENU_ONLY),
            (CtxScope::Row, &range, &HEADER_MENU_ONLY),
            (CtxScope::Corner, &range, &HEADER_MENU_ONLY),
        ];
        for (scope, shown, menu_only) in cases {
            for filter in [SheetFilter::Unfiltered, SheetFilter::Filtered] {
                let menu: Vec<Reach> = context_layout(scope, filter)
                    .into_iter()
                    .filter_map(|row| match row {
                        MenuRow::Command(id) => Some(Reach::Command(id)),
                        MenuRow::Separator => None,
                    })
                    .collect();
                assert_eq!(
                    ambre_commands::menu_defects(&menu, cmd::COMMANDS, PROPERTIES),
                    vec![],
                    "{scope:?}"
                );
                for entry in menu {
                    let Reach::Command(id) = entry else {
                        continue;
                    };
                    if ambre_commands::shared::BROWSER_SERVICED.contains(&id) || shown.contains(&id)
                    {
                        continue;
                    }
                    assert!(
                        menu_only.contains(&id),
                        "{scope:?}: {id:?} is a control of the panel"
                    );
                }
            }
        }
        // The panel of a lone cell has no control for the range sorts, nor the
        // panel of a range for the sheet sorts. The palette lists every
        // command the table declares, so it reaches them.
        let cell_menu = context_layout(CtxScope::Cell, SheetFilter::Unfiltered);
        for id in LONE_CELL_MENU_ONLY {
            assert!(
                cell_menu.contains(&MenuRow::Command(id)),
                "{id:?} is in the menu"
            );
            assert!(
                !SelectionShape::Cell.sort_commands().contains(&id),
                "{id:?}"
            );
            assert!(ambre_commands::find(cmd::COMMANDS, id).is_some(), "{id:?}");
        }
        let column_menu = context_layout(CtxScope::Column, SheetFilter::Unfiltered);
        for id in HEADER_MENU_ONLY {
            assert!(
                column_menu.contains(&MenuRow::Command(id)),
                "{id:?} is in the menu"
            );
            assert!(
                !SelectionShape::Range.sort_commands().contains(&id),
                "{id:?}"
            );
            assert!(ambre_commands::find(cmd::COMMANDS, id).is_some(), "{id:?}");
        }
    }

    /// Cut, copy and paste live in the context menu (`CHROME-178`). Every
    /// formatting command of the sheet reaches the panel (`CHROME-166`).
    /// Bold, italic and the grouping are commands, the rest properties. The
    /// range bar holds no clipboard entry (`CHROME-151`).
    #[test]
    fn the_clipboard_homes_in_the_menu_and_the_panel_holds_every_formatting_command() {
        use ambre_commands::{Home, shared};
        for id in [shared::CUT, shared::COPY, shared::PASTE] {
            let command = ambre_commands::find(cmd::COMMANDS, id).expect("declared");
            assert_eq!(command.home, Home::ContextMenu, "{id:?}");
        }
        let format: Vec<_> = cmd::COMMANDS
            .iter()
            .filter(|c| c.category.as_str() == "format")
            .map(|c| c.id)
            .collect();
        assert_eq!(format, vec![cmd::BOLD, cmd::ITALIC, cmd::GROUPING]);
        assert_eq!(
            ambre_commands::bar_defects(&BAR, cmd::COMMANDS, PROPERTIES),
            vec![]
        );
    }
}
