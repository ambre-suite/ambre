use super::*;

/// An `Auto` cell shows the side it draws on, a number right and text
/// left, and a set alignment shows itself (`CHROME-494`).
#[test]
fn an_auto_cell_shows_the_side_it_draws_on() {
    use crate::message::{CellHAlign, CellValueKind};
    assert_eq!(
        shown_h_align(CellHAlign::Auto, CellValueKind::Number),
        CellHAlign::Right
    );
    assert_eq!(
        shown_h_align(CellHAlign::Auto, CellValueKind::Text),
        CellHAlign::Left
    );
    for set in [CellHAlign::Left, CellHAlign::Centre, CellHAlign::Right] {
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

/// `CHROME-436`, `CHROME-319`, `CHROME-412`, `CHROME-413`, `TRAME-UI-222`:
/// a lone cell and a range show one order of sections and no actions
/// section. The number, the cell, the data sections and the comments start
/// open, the four others folded.
#[test]
fn a_lone_cell_and_a_range_show_one_order_of_sections() {
    assert_eq!(
        SECTIONS,
        [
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
            PRINT
        ]
    );
    assert!(
        !SECTIONS.iter().any(|k| k.as_str() == "trame.actions"),
        "no actions section"
    );
    assert!(!FOLDED_FIRST.contains(&NUMBER) && !FOLDED_FIRST.contains(&CELL));
    assert!(!FOLDED_FIRST.contains(&COMMENTS));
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
    use crate::message::{CellFormat, CellValueKind};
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
    // The toggle is a command of the table, homed in the panel, with
    // its icon: the palette lists it from there.
    let grouping = ambre_commands::find(cmd::COMMANDS, cmd::GROUPING).expect("declared");
    assert_eq!(grouping.home, ambre_commands::Home::ContextPanel);
    assert!(grouping.icon.is_some());
    assert!(cmd::command_to_app(cmd::GROUPING).is_some());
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
        ..Default::default()
    };
    assert_eq!(cell.title(), "Cell B2");
    assert_eq!(cell.subtitle("Expenses"), "sheet \u{201c}Expenses\u{201d}");
    let range = PanelSelection {
        reference: ambre_core::Validated::new("B2:D5"),
        cells: ambre_core::Count::new(12),
        ..Default::default()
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
    use crate::ui::grid::MenuLink;
    let base = || {
        SHEET_COMMANDS
            .iter()
            .chain(ROW_COL_COMMANDS.iter())
            .copied()
            .chain([cmd::BOLD, cmd::ITALIC, cmd::MERGE, cmd::UNMERGE])
            .chain(COMMENT_COMMANDS)
            // The "+" row, or the section it opens (`TRAME-UI-234`).
            .chain([
                cmd::INSERT_CHART,
                cmd::INSERT_PICTURE,
                cmd::DATA_VALIDATION,
                cmd::COND_FORMAT,
                cmd::PROTECT,
                cmd::NAME_CELLS,
                cmd::REMOVE_DUPLICATES,
                cmd::SPLIT_TEXT,
            ])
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
            let menu: Vec<Reach> =
                context_layout(scope, filter, MenuLink::None, crate::message::Merge::Single)
                    .into_iter()
                    .filter_map(|row| match row {
                        MenuRow::Command(id) => Some(Reach::Command(id)),
                        MenuRow::Separator => None,
                    })
                    .collect();
            // The four special pastes belong to the clipboard group, which no
            // panel holds (`TRAME-UI-390`).
            let menu: Vec<Reach> = menu
                .into_iter()
                .filter(|entry| !matches!(entry, Reach::Command(id) if crate::ui::menu_layout::PASTE_PARTS.contains(id)))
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
                if ambre_commands::shared::BROWSER_SERVICED.contains(&id) || shown.contains(&id) {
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
    let cell_menu = context_layout(
        CtxScope::Cell,
        SheetFilter::Unfiltered,
        MenuLink::None,
        crate::message::Merge::Single,
    );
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
    let column_menu = context_layout(
        CtxScope::Column,
        SheetFilter::Unfiltered,
        MenuLink::None,
        crate::message::Merge::Single,
    );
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
    let chart = crate::ui::chart_commands::CHART_BAR;
    assert_eq!(
        ambre_commands::bar_defects(&chart, cmd::COMMANDS, PROPERTIES),
        vec![]
    );
}

/// `TRAME-UI-227`: the link field writes a web address, takes the link off
/// when blank, and refuses any other text with a reason.
#[test]
fn the_link_field_writes_a_web_address_or_a_blank_alone() {
    assert_eq!(
        link_entry("  https://ambre.dev/report "),
        Ok(Some(ambre_core::LinkUrl::from("https://ambre.dev/report")))
    );
    assert_eq!(link_entry("   "), Ok(None));
    for refused in [
        "ambre.dev",
        "javascript:alert(1)",
        "mailto:a@b.c",
        "https://a b",
    ] {
        assert!(link_entry(refused).is_err(), "{refused}");
    }
    assert!(
        PROPERTIES.iter().any(|p| p.id == LINK),
        "the field is a property of the panel"
    );
}

/// `CHROME-650`: the Size group reads one size when every line of the
/// selection holds it. An untouched line holds the default. Two lines that
/// disagree read mixed.
#[test]
fn the_size_group_reads_one_size_or_mixed() {
    use crate::Col;
    use ambre_core::index::Pos;
    use ambre_core::{Doc, Px};
    let px = Px::<Doc>::new;
    let col = Pos::<Col>::new;
    let d = px(92.0);
    let mut sizes = ambre_core::hash::HashMap::default();
    assert_eq!(
        size_reading(&sizes, &[(col(0), col(9))], d),
        Reading::Uniform(d)
    );
    sizes.insert(col(2), px(150.0));
    sizes.insert(col(3), px(150.0));
    assert_eq!(
        size_reading(&sizes, &[(col(2), col(3))], d),
        Reading::Uniform(px(150.0))
    );
    assert_eq!(size_reading(&sizes, &[(col(1), col(3))], d), Reading::Mixed);
    assert_eq!(
        size_reading(&sizes, &[(col(2), col(2)), (col(5), col(5))], d),
        Reading::Mixed,
        "a disjoint rectangle reads too"
    );
    // A band over every column walks the sizes set, not the columns.
    let all = (col(0), col(crate::LAST_COL.get()));
    assert_eq!(size_reading(&sizes, &[all], d), Reading::Mixed);
}
