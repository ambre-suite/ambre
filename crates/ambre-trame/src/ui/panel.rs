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

use super::chart_sections::{
    CHART_AXIS, CHART_AXIS_FORMAT, CHART_DAYS, CHART_DESCRIPTION, CHART_EMPTY, CHART_GAP,
    CHART_GRID, CHART_KIND, CHART_LABELS, CHART_LEGEND, CHART_MARKERS, CHART_ORDER, CHART_RANGE,
    CHART_SERIES, CHART_SMOOTH, CHART_STACKING, CHART_TITLE,
};
use super::picture_panel::PICTURE_DESCRIPTION;
use ambre_commands::{Property, Reach, Reading, words};
use ambre_core::Flag as _;
use ambre_core::index::{Len, Pos};
use ambre_core::{Commands, Doc, PanelSections, Properties, Px, StaticKey};

use super::commands as cmd;
use crate::{Col, Row};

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
/// The comment threads of the active cell, and a field that comments on it
/// (`TRAME-UI-222`).
pub const COMMENTS: StaticKey<PanelSections> = StaticKey::new("trame.comments");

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
/// The link of a cell (`TRAME-UI-227`).
pub const LINK: StaticKey<Properties> = StaticKey::new("trame.cell.link");
/// The name of the active sheet.
pub const SHEET_NAME: StaticKey<Properties> = StaticKey::new("trame.sheet.name");
/// The paper a sheet prints on.
pub const PAPER: StaticKey<Properties> = StaticKey::new("trame.page.paper");
/// The orientation a sheet prints in.
pub const ORIENTATION: StaticKey<Properties> = StaticKey::new("trame.page.orientation");
/// The margins a sheet prints with.
pub const MARGINS: StaticKey<Properties> = StaticKey::new("trame.page.margins");
/// One comment thread of the active cell: its reply, its state and its
/// deletion (`TRAME-UI-222`).
pub const COMMENT_THREAD: StaticKey<Properties> = StaticKey::new("trame.comment.thread");
/// The width of the columns the selection spans, in pixels before the zoom.
pub const COL_WIDTH: StaticKey<Properties> = StaticKey::new("trame.lines.col_width");
/// The height of the rows the selection spans, in pixels before the zoom.
pub const ROW_HEIGHT: StaticKey<Properties> = StaticKey::new("trame.lines.row_height");

/// The validation of the selection: its kind and its values
/// (`TRAME-UI-239`).
pub const VALIDATION_RULE: StaticKey<Properties> = StaticKey::new("trame.data.validation_rule");
/// What an invalid entry meets, and the message it shows.
pub const VALIDATION_ON_INVALID: StaticKey<Properties> =
    StaticKey::new("trame.data.validation_on_invalid");
/// The conditional formats listed, one line each (`TRAME-UI-240`).
pub const COND_FORMAT_RULES: StaticKey<Properties> = StaticKey::new("trame.data.cond_formats");
/// A new conditional format: its condition, its values and its style.
pub const COND_FORMAT_NEW: StaticKey<Properties> = StaticKey::new("trame.data.cond_format_new");
/// What the pivot table under the active cell groups and works out.
pub const PIVOT_SETTINGS: StaticKey<Properties> = StaticKey::new("trame.pivot.settings");
/// Whether a pivot table shows its subtotals and its totals.
pub const PIVOT_TOTALS: StaticKey<Properties> = StaticKey::new("trame.pivot.totals");
/// The protections of the sheet, one line each (`TRAME-UI-308`).
pub const PROTECTIONS_LISTED: StaticKey<Properties> = StaticKey::new("trame.data.protections");
/// The names of the workbook, one line each (`TRAME-UI-313`).
pub const NAMES_LISTED: StaticKey<Properties> = StaticKey::new("trame.data.names");
/// The title row and the columns the duplicate rows are compared in.
pub const DUPLICATES_COMPARED: StaticKey<Properties> = StaticKey::new("trame.data.compared");
/// What a text is split on.
pub const SPLIT_SEPARATOR: StaticKey<Properties> = StaticKey::new("trame.data.separator");
/// The filter views of the sheet, one line each (`TRAME-UI-241`).
pub const FILTER_VIEWS: StaticKey<Properties> = StaticKey::new("trame.data.filter_views");

/// Describe one property per line: its id, its title function and its label.
macro_rules! properties {
    ($($title_fn:ident: $id:expr, $title:expr;)*) => {

        /// Every property the sheet's panel edits, described once.
        pub const PROPERTIES: &[Property] = &[
            $(Property { id: $id, title: $title, icon: None },)*
        ];
    };
}

properties! {
    NUMBER_FORMAT: NUMBER_FORMAT, words!("Number format");
    DECIMALS: DECIMALS, words!("Decimals");
    FONT: FONT, words!("Font");
    SIZE: SIZE, words!("Font size");
    TEXT_COLOUR: TEXT_COLOUR, words!("Text colour");
    FILL: FILL, words!("Fill colour");
    UNDERLINE: UNDERLINE, words!("Underline");
    STRIKETHROUGH: STRIKETHROUGH, words!("Strikethrough");
    H_ALIGN: H_ALIGN, words!("Horizontal alignment");
    V_ALIGN: V_ALIGN, words!("Vertical alignment");
    BORDERS: BORDERS, words!("Borders");
    WRAP: WRAP, words!("Wrap text");
    LINK: LINK, words!("Link");
    FROZEN_ROWS: FROZEN_ROWS, words!("Frozen rows");
    FROZEN_COLS: FROZEN_COLS, words!("Frozen columns");
    SHEET_NAME: SHEET_NAME, words!("Sheet name");
    PAPER: PAPER, words!("Paper");
    ORIENTATION: ORIENTATION, words!("Orientation");
    MARGINS: MARGINS, words!("Margins");
    COMMENT_THREAD: COMMENT_THREAD, words!("Comment thread");
    COL_WIDTH: COL_WIDTH, words!("Column width");
    ROW_HEIGHT: ROW_HEIGHT, words!("Row height");
    VALIDATION_RULE: VALIDATION_RULE, words!("Validation rule");
    CHART_KIND: CHART_KIND, words!("Kind");
    CHART_STACKING: CHART_STACKING, words!("Series");
    CHART_RANGE: CHART_RANGE, words!("Cells");
    CHART_SERIES: CHART_SERIES, words!("Series of the chart");
    CHART_EMPTY: CHART_EMPTY, words!("Empty cells");
    CHART_TITLE: CHART_TITLE, words!("Title");
    CHART_LEGEND: CHART_LEGEND, words!("Legend");
    CHART_LABELS: CHART_LABELS, words!("Labels");
    CHART_GAP: CHART_GAP, words!("Bar gap");
    CHART_MARKERS: CHART_MARKERS, words!("Markers");
    CHART_SMOOTH: CHART_SMOOTH, words!("Smoothed line");
    CHART_AXIS: CHART_AXIS, words!("Axis");
    CHART_AXIS_FORMAT: CHART_AXIS_FORMAT, words!("Format of the axis");
    CHART_GRID: CHART_GRID, words!("Grid lines");
    CHART_DAYS: CHART_DAYS, words!("True intervals");
    CHART_ORDER: CHART_ORDER, words!("Bars from");
    CHART_DESCRIPTION: CHART_DESCRIPTION, words!("Description");
    PICTURE_DESCRIPTION: PICTURE_DESCRIPTION, words!("Description");
    VALIDATION_ON_INVALID: VALIDATION_ON_INVALID, words!("On an invalid entry");
    COND_FORMAT_RULES: COND_FORMAT_RULES, words!("Conditional formats");
    COND_FORMAT_NEW: COND_FORMAT_NEW, words!("New conditional format");
    PIVOT_SETTINGS: PIVOT_SETTINGS, words!("Pivot table");
    PIVOT_TOTALS: PIVOT_TOTALS, words!("Totals");
    PROTECTIONS_LISTED: PROTECTIONS_LISTED, words!("Protected cells");
    NAMES_LISTED: NAMES_LISTED, words!("Names");
    DUPLICATES_COMPARED: DUPLICATES_COMPARED, words!("Columns to compare");
    SPLIT_SEPARATOR: SPLIT_SEPARATOR, words!("Separator");
    FILTER_VIEWS: FILTER_VIEWS, words!("Filter views");
}

/// The pivot table under the active cell, or the one being made.
pub const PIVOT: StaticKey<PanelSections> = StaticKey::new("trame.pivot");

/// The validation of the selection: its range, its kind and its behaviour.
pub const VALIDATION: StaticKey<PanelSections> = StaticKey::new("trame.validation");
/// The conditional formats of the selection, or of the sheet.
pub const COND_FORMATS: StaticKey<PanelSections> = StaticKey::new("trame.cond_formats");

/// The protected ranges of the sheet (`TRAME-UI-308`).
pub const PROTECTIONS: StaticKey<PanelSections> = StaticKey::new("trame.protections");

/// The defined names of the workbook (`TRAME-UI-313`).
pub const NAMES: StaticKey<PanelSections> = StaticKey::new("trame.names");

/// The rows of a range that repeat another one (`trame-tidy`).
pub const DUPLICATES: StaticKey<PanelSections> = StaticKey::new("trame.duplicates");

/// The split of the texts of a column (`trame-tidy`).
pub const SPLIT: StaticKey<PanelSections> = StaticKey::new("trame.split");

/// The row before the sheet that opens the data sections and the comments
/// the selection does not show (`TRAME-UI-234`). It has no head
/// (`CHROME-654`).
pub const ADD_ROW: StaticKey<PanelSections> = StaticKey::new("trame.add");

/// Every section the panel may show over a lone cell and over a range, in
/// order (`CHROME-436`). The panel has no actions section: the merge is the
/// last row of the cell section (`CHROME-413`). The validation, the
/// conditional formats, the protections, the names and the comments show only over what
/// they edit, or once opened (`crate::ui::data_tools::sections`). The "+" row that opens
/// them sits before the sheet.
pub const SECTIONS: [StaticKey<PanelSections>; 14] = [
    PIVOT,
    NUMBER,
    CELL,
    ROWS_COLS,
    SORT_FILTER,
    VALIDATION,
    COND_FORMATS,
    PROTECTIONS,
    NAMES,
    DUPLICATES,
    SPLIT,
    COMMENTS,
    SHEET,
    PRINT,
];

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
    /// The centre of the edge of the selection the bar stands at.
    pub at: ambre_core::Point<ambre_core::Px<ambre_core::View>>,
    pub over: BarOver,
    /// The right side of the canvas, which the bar stays inside of. The panel
    /// begins there.
    pub right: ambre_core::Px<ambre_core::View>,
}

/// What a bar stands beside. Each bar draws itself over its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarOver {
    /// The cells of a range, whose top edge carries the bar.
    Range,
    /// The top edge of the selected chart (`TRAME-UI-376`).
    ChartTop,
    /// Its bottom edge, where the grid has no room above it.
    ChartFoot,
}

/// The reference of a selection the header of the panel names, such as
/// `B2:D5`. `Validated<RangeLabel>`: the view writes it, no rule bounds it.
pub enum RangeLabel {}

impl ambre_core::Free for RangeLabel {}

impl ambre_core::Displayed for RangeLabel {}

/// What the header of the panel names of the selection: its reference, and
/// the number of cells it spans, which the subtitle counts.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelSelection {
    /// The reference, such as `B2:D5`, which the title shows (`CHROME-227`).
    pub reference: ambre_core::Validated<RangeLabel>,
    /// The cells the selection spans, its hidden rows included.
    pub cells: ambre_core::Count<ambre_core::Cells>,
    /// The rows an insert beside the selection adds (`TRAME-374`).
    pub insert_rows: Len<Row>,
    /// The columns an insert beside the selection adds.
    pub insert_cols: Len<Col>,
    /// The active cell, whose threads the comments section shows
    /// (`TRAME-UI-222`).
    pub active: crate::message::CellPos,
    /// The width the columns of the selection read, before the zoom
    /// (`CHROME-650`).
    pub width: Reading<Px<Doc>>,
    /// The height the rows of the selection read, before the zoom.
    pub height: Reading<Px<Doc>>,
}

impl Default for PanelSelection {
    fn default() -> Self {
        Self {
            reference: ambre_core::Validated::new(""),
            cells: ambre_core::Count::new(1),
            insert_rows: Len::ONE,
            insert_cols: Len::ONE,
            active: crate::message::CellPos::default(),
            width: Reading::Uniform(crate::COL_WIDTH),
            height: Reading::Uniform(crate::ROW_HEIGHT),
        }
    }
}

/// The size the lines of `spans` read: one size when every line holds it,
/// else mixed. A line absent from `sizes` holds `default`. The walk is over
/// the sizes set, never over the lines, so a whole band costs no more.
#[must_use]
pub fn size_reading<L: ambre_core::index::Axis>(
    sizes: &ambre_core::hash::HashMap<Pos<L>, Px<Doc>>,
    spans: &[(Pos<L>, Pos<L>)],
    default: Px<Doc>,
) -> Reading<Px<Doc>> {
    let mut seen: Option<Px<Doc>> = None;
    let mut agree = |size: Px<Doc>| match seen {
        Some(s) => s == size,
        None => {
            seen = Some(size);
            true
        }
    };
    for &(first, last) in spans {
        let mut set = 0_u64;
        for (&line, &size) in sizes {
            if line >= first && line <= last {
                set += 1;
                if !agree(size) {
                    return Reading::Mixed;
                }
            }
        }
        let lines = u64::from(last.get().saturating_sub(first.get())) + 1;
        if set < lines && !agree(default) {
            return Reading::Mixed;
        }
    }
    seen.map_or(Reading::Uniform(default), Reading::Uniform)
}

impl PanelSelection {
    /// The title of an insert that counts the lines it adds, such as
    /// `Insert 3 rows above` (`TRAME-UI-271`). `None` for one line and for any
    /// other command, which keep the title the registry declares.
    #[must_use]
    pub fn counted_title(
        &self,
        id: StaticKey<Commands>,
    ) -> Option<ambre_core::Validated<ambre_commands::CommandTitle>> {
        use ambre_commands::trn;
        let (rows, cols) = (self.insert_rows.get(), self.insert_cols.get());
        let title = match id {
            cmd::INSERT_ROW_ABOVE if rows > 1 => {
                trn!(
                    "Insert {count} row above",
                    "Insert {count} rows above",
                    rows
                )
            }
            cmd::INSERT_ROW_BELOW if rows > 1 => {
                trn!(
                    "Insert {count} row below",
                    "Insert {count} rows below",
                    rows
                )
            }
            cmd::INSERT_COL_LEFT if cols > 1 => {
                trn!(
                    "Insert {count} column to the left",
                    "Insert {count} columns to the left",
                    cols
                )
            }
            cmd::INSERT_COL_RIGHT if cols > 1 => {
                trn!(
                    "Insert {count} column to the right",
                    "Insert {count} columns to the right",
                    cols
                )
            }
            _ => return None,
        };
        Some(ambre_core::Validated::new(title))
    }

    /// The title of the panel, as the mockup heads it. A lone cell reads the
    /// cell and its reference, such as `Cell B2` (`CHROME-437`). A range
    /// reads `Cells` (`CHROME-317`).
    #[must_use]
    pub fn title(&self) -> String {
        match SelectionShape::of(&self.reference) {
            SelectionShape::Cell => {
                ambre_commands::trf!("Cell {}", self.reference.as_str())
            }
            SelectionShape::Range => ambre_commands::tr!("Cells").to_owned(),
        }
    }

    /// The subtitle of the panel (`CHROME-316`, `CHROME-318`). A lone cell
    /// reads the active sheet in quotes, such as `sheet \u{201c}Expenses\u{201d}`
    /// (`CHROME-315`). A range reads its reference and the cells it spans,
    /// such as `B2:D5 \u{b7} 12 cells`.
    #[must_use]
    pub fn subtitle(&self, sheet: &str) -> String {
        match SelectionShape::of(&self.reference) {
            SelectionShape::Cell => ambre_commands::trf!("sheet \u{201c}{}\u{201d}", sheet),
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
            Axis::Row => ambre_commands::words!("Row"),
            Axis::Column => ambre_commands::words!("Column"),
        }
    }
}

/// The groups of the rows and columns section, in order: the row, then the
/// column (`CHROME-420`, `CHROME-421`).
pub const AXIS_GROUPS: [AxisGroup; 2] = [
    AxisGroup {
        axis: Axis::Row,
        inserts: [
            (cmd::INSERT_ROW_ABOVE, ambre_commands::words!("Above")),
            (cmd::INSERT_ROW_BELOW, ambre_commands::words!("Below")),
        ],
        delete: cmd::DELETE_ROWS,
    },
    AxisGroup {
        axis: Axis::Column,
        inserts: [
            (
                cmd::INSERT_COL_LEFT,
                ambre_commands::words!(ctxt = "side", "Left"),
            ),
            (
                cmd::INSERT_COL_RIGHT,
                ambre_commands::words!(ctxt = "side", "Right"),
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

/// The commands the comments section reaches: its field is where Comment
/// lands (`TRAME-UI-225`).
pub const COMMENT_COMMANDS: [StaticKey<Commands>; 1] = [cmd::COMMENT];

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
    align: crate::message::CellHAlign,
    kind: crate::message::CellValueKind,
) -> crate::message::CellHAlign {
    use crate::message::{CellHAlign, CellValueKind};
    match (align, kind) {
        (CellHAlign::Auto, CellValueKind::Number) => CellHAlign::Right,
        (CellHAlign::Auto, CellValueKind::Text) => CellHAlign::Left,
        (set, _) => set,
    }
}

/// What the link field of the panel writes for the text typed in it
/// (`TRAME-UI-227`). A blank field takes the link off. A web address, the one
/// form the host opens, sets it. Any other text is refused, and the field
/// keeps it with the reason.
///
/// # Errors
///
/// The reason the field shows for text that is no web address.
pub fn link_entry(text: &str) -> Result<Option<ambre_core::LinkUrl>, &'static str> {
    let text = text.trim();
    if text.is_empty() {
        Ok(None)
    } else if ambre_core::link::is_web_address(text) {
        Ok(Some(ambre_core::LinkUrl::from(text)))
    } else {
        Err(ambre_commands::tr!(
            "Enter a web address that starts with https:// or http://"
        ))
    }
}

/// The unit tests of the panel module.
#[cfg(test)]
#[path = "panel_tests.rs"]
mod tests;
