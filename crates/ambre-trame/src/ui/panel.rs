// ambre-trame/src/ui/panel.rs
// ============================================================================
// What the sheet's context panel shows (`ambre-spec-shell.md` section 2).
// Pure, so the host tier reads it.
//
// The shape of the selection picks the sections, never its content
// (`CHROME-253`). The sections and the titles are those of the shared chrome
// mockup (`CHROME-530` to `CHROME-533`). A lone cell reads as nothing selected:
// the sheet, its frozen panes, then the cells and the print setup, both
// folded first. A range of two cells or more shows no sheet. It shows the
// number, the cell, the rows and columns, the sort and filter and the
// actions, then the print setup folded.
//
// The docked format toolbar left once the panel held its controls
// (`CHROME-159`). Find and replace has no control here: the Edit menu, its
// chord and the palette reach it.
// ============================================================================

use ambre_commands::{Property, Reach};
use ambre_core::{Commands, PanelSections, Properties, StaticKey};

use super::commands as cmd;

/// The sheet: its name.
pub const SHEET: StaticKey<PanelSections> = StaticKey::new("trame.sheet");
/// The rows and the columns of the sheet that stay in view.
pub const FREEZE_PANES: StaticKey<PanelSections> = StaticKey::new("trame.freeze");
/// The page setup the sheet prints on, folded the first time it shows.
pub const PRINT: StaticKey<PanelSections> = StaticKey::new("trame.print");
/// Every style and format control of the active cell, folded the first time
/// it shows: a lone cell stays formattable.
pub const CELLS: StaticKey<PanelSections> = StaticKey::new("trame.cells");
/// The number format of a range and its decimals.
pub const NUMBER: StaticKey<PanelSections> = StaticKey::new("trame.number");
/// The font, the style, the fill, the borders and the alignment of a range.
pub const CELL: StaticKey<PanelSections> = StaticKey::new("trame.cell");
/// The merge of a range.
pub const ACTIONS: StaticKey<PanelSections> = StaticKey::new("trame.actions");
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

/// The sections the panel shows over a lone cell, in order (`CHROME-253`).
pub const SECTIONS: [StaticKey<PanelSections>; 4] = [SHEET, FREEZE_PANES, CELLS, PRINT];

/// The sections the panel shows over a range of two cells or more, in order.
pub const RANGE_SECTIONS: [StaticKey<PanelSections>; 6] =
    [NUMBER, CELL, ROWS_COLS, SORT_FILTER, ACTIONS, PRINT];

/// The sections that start folded the first time they show: the mockup
/// draws neither, and each keeps a control no other home holds
/// (`CHROME-225`, `CHROME-534`).
pub const FOLDED_FIRST: [StaticKey<PanelSections>; 2] = [CELLS, PRINT];

/// The shape of the selection, which picks the sections (`CHROME-253`).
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

    /// The sections the panel shows for this shape, in order.
    #[must_use]
    pub fn sections(self) -> &'static [StaticKey<PanelSections>] {
        match self {
            Self::Cell => &SECTIONS,
            Self::Range => &RANGE_SECTIONS,
        }
    }

    /// The title of the panel: the sheet named in quotes over a lone cell,
    /// `Cells` over a range, as the mockup heads them (`CHROME-530`,
    /// `CHROME-532`).
    #[must_use]
    pub fn title(self, sheet: &str) -> String {
        match self {
            Self::Cell => ambre_commands::trf!(
                "Sheet \u{201c}{}\u{201d}",
                "Feuille \u{ab}\u{a0}{}\u{a0}\u{bb}",
                sheet
            ),
            Self::Range => ambre_commands::tr!("Cells", "Cellules").to_owned(),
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
    /// The subtitle of the panel (`CHROME-531`, `CHROME-533`). A lone cell
    /// reads as nothing selected, as the mockup's cursor does. A range reads
    /// its reference and the cells it spans, such as `B2:D5 \u{b7} 12 cells`.
    #[must_use]
    pub fn subtitle(&self) -> String {
        match SelectionShape::of(&self.reference) {
            SelectionShape::Cell => ambre_commands::NOTHING_SELECTED.to_owned(),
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
/// both axes, as the context menu's does (`CHROME-535`).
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

/// The commands the rows and columns section shows.
pub const ROW_COL_COMMANDS: [StaticKey<Commands>; 6] = [
    cmd::INSERT_ROW_ABOVE,
    cmd::INSERT_ROW_BELOW,
    cmd::INSERT_COL_LEFT,
    cmd::INSERT_COL_RIGHT,
    cmd::DELETE_ROWS,
    cmd::DELETE_COLS,
];

/// The commands the sort and filter section shows.
pub const SORT_FILTER_COMMANDS: [StaticKey<Commands>; 7] = [
    cmd::SORT_RANGE_ASC,
    cmd::SORT_RANGE_DESC,
    cmd::SORT_RANGE_MULTI,
    cmd::SORT_SHEET_ASC,
    cmd::SORT_SHEET_DESC,
    cmd::FILTER_COLUMN,
    cmd::CLEAR_FILTER,
];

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

#[cfg(test)]
mod tests {
    use super::*;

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

    /// `CHROME-253`: a lone cell shows the sheet and its frozen panes, then
    /// the cells and the print folded. A range shows the sections of the
    /// mockup's cells and no sheet. The content never decides.
    #[test]
    fn the_shape_of_the_selection_picks_the_sections() {
        let cell = SelectionShape::of(&ambre_core::Validated::new("B2"));
        assert_eq!(cell, SelectionShape::Cell);
        assert_eq!(cell.sections(), [SHEET, FREEZE_PANES, CELLS, PRINT]);
        assert!(
            FOLDED_FIRST.contains(&CELLS),
            "a lone cell stays formattable, folded"
        );
        let range = SelectionShape::of(&ambre_core::Validated::new("B2:D5"));
        assert_eq!(range, SelectionShape::Range);
        assert_eq!(
            range.sections(),
            [NUMBER, CELL, ROWS_COLS, SORT_FILTER, ACTIONS, PRINT]
        );
        assert!(!range.sections().contains(&SHEET));
    }

    /// `CHROME-530` to `CHROME-533`: over a lone cell, the head reads the
    /// sheet in quotes and nothing selected. Over a range, it reads `Cells`,
    /// and its reference and its count under it.
    #[test]
    fn the_head_reads_the_sheet_or_the_cells_as_the_mockup_does() {
        let cell = PanelSelection {
            reference: ambre_core::Validated::new("B2"),
            cells: ambre_core::Count::new(1),
        };
        assert_eq!(
            SelectionShape::of(&cell.reference).title("Expenses"),
            "Sheet \u{201c}Expenses\u{201d}"
        );
        assert_eq!(cell.subtitle(), "nothing selected");
        let range = PanelSelection {
            reference: ambre_core::Validated::new("B2:D5"),
            cells: ambre_core::Count::new(12),
        };
        assert_eq!(
            SelectionShape::of(&range.reference).title("Expenses"),
            "Cells"
        );
        assert_eq!(range.subtitle(), "B2:D5 \u{b7} 12 cells");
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
    /// shows (`CHROME-179`, `CHROME-182`, `CHROME-209`).
    #[test]
    fn the_sheet_menu_opens_on_the_clipboard_then_reaches_the_panel() {
        use crate::ui::commands::{MenuRow, SheetFilter, context_layout};
        use crate::ui::grid::CtxScope;
        let shown: Vec<StaticKey<Commands>> = SHEET_COMMANDS
            .iter()
            .chain(ROW_COL_COMMANDS.iter())
            .chain(SORT_FILTER_COMMANDS.iter())
            .copied()
            .chain([cmd::BOLD, cmd::ITALIC, cmd::MERGE, cmd::UNMERGE])
            .collect();
        for scope in [
            CtxScope::Cell,
            CtxScope::Column,
            CtxScope::Row,
            CtxScope::Corner,
        ] {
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
                    if let Reach::Command(id) = entry
                        && !ambre_commands::shared::BROWSER_SERVICED.contains(&id)
                    {
                        assert!(shown.contains(&id), "{id:?} is a control of the panel");
                    }
                }
            }
        }
    }

    /// Cut, copy and paste live in the context menu (`CHROME-178`). Every
    /// formatting command of the sheet reaches the cells section
    /// (`CHROME-166`): bold and italic are commands, the rest properties. The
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
        assert_eq!(format, vec![cmd::BOLD, cmd::ITALIC]);
        assert_eq!(
            ambre_commands::bar_defects(&BAR, cmd::COMMANDS, PROPERTIES),
            vec![]
        );
    }
}
