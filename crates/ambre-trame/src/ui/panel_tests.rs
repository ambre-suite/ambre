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

/// `CHROME-315` to `CHROME-318`: over a lone cell, the head reads the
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
