//! A press on a header selects whole lines, and every reader of the selection
//! takes them whole (`TRAME-UI-336`). What a rule or a name covers reaches the
//! lines past the used range too.

use super::*;
use crate::message::{
    MergeLines, ProtectionTerms, ProtectionWrite, RuleKind, ValidationForm, ValidationOnInvalid,
};

/// The press of a header, with what the next click holds.
impl Table {
    fn press(&mut self, at: (f64, f64), mods: Flags<ModifierKeys>) {
        let _ = self.rig.view.handle_input(&InputEvent::PointerDown {
            at: pointer(at.0, at.1),
            button: PointerButton::Primary,
            mods,
        });
        let _ = self.rig.view.handle_input(&InputEvent::PointerUp {
            at: pointer(at.0, at.1),
            button: PointerButton::Primary,
            mods,
        });
        self.settle();
    }

    fn press_col(&mut self, c: u32) {
        let at = self.rig.col_header_mid(c);
        self.press(at, ModifierKeys::NONE);
    }

    fn press_row(&mut self, r: u32) {
        let at = self.rig.row_header_mid(r);
        self.press(at, ModifierKeys::NONE);
    }

    /// Column C holds `11` to `15` on rows 2 to 6, under its label.
    fn numbered() -> Self {
        let mut table = Self::new();
        let cells = (1..ROWS)
            .map(|r| (at(r, 2), format!("{}", 10 + r)))
            .collect();
        table.view_sends(TrameCommand::SetCellsBatch { cells });
        table.settle();
        table
    }

    fn reference(&self) -> String {
        let shown = self.rig.view.selection_ref();
        shown.reference.as_str().to_owned()
    }

    /// The cells the panels of the rules, of the names and of the
    /// protections open on.
    fn offered(&self) -> CellRect {
        match self.state.data_rules_shown() {
            TrameEvent::DataRules { selection, .. } => selection,
            other => panic!("{other:?}"),
        }
    }

    /// The texts column `c` holds on the labelled rows.
    fn column(&mut self, c: u32) -> BTreeSet<String> {
        let texts = self.texts();
        let head = format!("c{c}");
        let held = texts
            .iter()
            .filter(|(_, places)| places.iter().any(|(_, col)| *col == head));
        held.map(|(text, _)| text.clone()).collect()
    }
}

const WHOLE_C: CellRect = CellRect {
    top_left: CellPos::new(Pos::<Row>::ZERO, Pos::<Col>::new(2)),
    bottom_right: CellPos::new(crate::LAST_ROW, Pos::<Col>::new(2)),
};

/// `TRAME-UI-336`: the name box, the count and the panels name every line.
#[test]
fn a_header_names_its_whole_line() {
    let mut table = Table::numbered();
    table.press_col(2);
    assert_eq!(table.reference(), "C:C");
    assert_eq!(table.rig.view.selection_ref().cells.get(), 100_000);
    assert_eq!(table.offered(), WHOLE_C);
    table.press_row(1);
    assert_eq!(table.reference(), "2:2");
    assert_eq!(table.rig.view.selection_ref().cells.get(), 1_000);
    let corner = table.rig.corner_mid();
    table.press(corner, ModifierKeys::NONE);
    assert_eq!(table.reference(), "A:ALL");
    assert_eq!(table.offered().bottom_right.row, crate::LAST_ROW);
}

/// `TRAME-UI-336`: one column asks for its totals, as two do.
#[test]
fn a_header_asks_for_the_totals_of_its_line() {
    let mut table = Table::numbered();
    let at = table.rig.col_header_mid(2);
    table.rig.sent();
    table.rig.click(at.0, at.1);
    table.rig.frame();
    let sent = table.rig.sent();
    assert!(
        sent.iter()
            .any(|c| matches!(c, TrameCommand::RequestSelectionStats)),
        "{sent:?}"
    );
}

/// `TRAME-UI-337`: a protection and a validation put on a column hold on the
/// rows added later too.
#[test]
fn a_rule_on_a_column_covers_the_rows_to_come() {
    let mut table = Table::numbered();
    let me = Id::from_bytes([7; 16]);
    table.state.set_user_id(me);
    table.press_col(2);
    let sheet_id = table.state.shown_sheet().clone();
    let range = table.offered();
    table.view_sends(TrameCommand::Protection(ProtectionWrite::Add {
        sheet_id,
        range,
        terms: ProtectionTerms {
            allowed: Vec::new(),
            description: String::new(),
        },
    }));
    table.view_sends(TrameCommand::WriteValidation {
        form: ValidationForm {
            kind: RuleKind::Number,
            first: "1".to_owned(),
            second: "9".to_owned(),
            on_invalid: ValidationOnInvalid::Reject,
            message: String::new(),
        },
    });
    table.settle();
    // Rows past the used range, and a row inserted above it all.
    table.view_sends(gestures::write(row(40), col(0), "far"));
    table.settle();
    match table.state.data_rules_shown() {
        TrameEvent::DataRules {
            validation: Some(validation),
            protections,
            ..
        } => {
            assert_eq!(validation.range, WHOLE_C);
            assert_eq!(protections.entries[0].range, WHOLE_C);
        }
        other => panic!("{other:?}"),
    }
}

/// `TRAME-UI-338`: Delete empties every cell of the column, in one undo item.
#[test]
fn delete_empties_the_whole_column() {
    let mut table = Table::numbered();
    let before = table.column(2);
    assert!(before.len() == 6 && before.contains("15"), "{before:?}");
    table.press_col(2);
    table.rig.key(Key::Delete);
    table.settle();
    assert!(
        table.state_labels().is_disjoint(&before),
        "{:?}",
        table.state_labels()
    );
    table.view_sends(TrameCommand::Undo);
    table.settle();
    assert_eq!(table.column(2), before);
}

/// `TRAME-UI-338`: Ctrl+Enter writes the used rows of the column.
#[test]
fn a_fill_writes_the_used_rows_of_the_column() {
    let mut table = Table::numbered();
    table.press_col(3);
    table.rig.type_text("7");
    assert!(table.rig.chord(Key::Enter, ModifierKeys::PRIMARY));
    table.settle();
    let places = table.texts().remove("7").unwrap_or_default();
    assert_eq!(places.len(), ROWS as usize, "{places:?}");
}

/// `TRAME-UI-338`: a column whose first cell is empty copies its others.
#[test]
fn a_column_with_an_empty_head_is_copied() {
    let mut table = Table::numbered();
    table.view_sends(gestures::write(row(0), col(2), ""));
    table.settle();
    table.press_col(2);
    let _ = table.rig.view.clipboard_write(ClipboardWrite::Copy);
    table.settle();
    let blob = table.rig.view.poll_clipboard().expect("the copy answered");
    assert!(blob.text.contains("11") && blob.text.contains("15"));
}

/// `TRAME-UI-339`: a merge of a column joins its used rows, and one that
/// joins nothing says so.
#[test]
fn a_merge_of_a_column_joins_its_used_rows() {
    let mut table = Table::numbered();
    table.press_col(3);
    table.view_sends(gestures::write(row(0), col(3), ""));
    table.settle();
    let out = table.state.handle_command(TrameCommand::MergeSelection);
    assert!(out.update.is_some(), "{:?}", out.display);
    let mut empty = TrameState::new();
    empty.handle_command(Selection::axis(AxisPos::Col(col(3)), AxisPos::Col(col(3))).report());
    for cmd in [
        TrameCommand::MergeSelection,
        TrameCommand::MergeSelectionLines {
            lines: MergeLines::Cols,
        },
    ] {
        let out = empty.handle_command(cmd);
        assert!(
            matches!(out.display.as_slice(), [TrameEvent::Error { .. }]),
            "{:?}",
            out.display
        );
    }
}

/// `TRAME-UI-336`: Ctrl and a press on a cell keeps the column and adds that
/// cell alone.
#[test]
fn a_cell_joins_a_column_and_stays_a_cell() {
    let mut table = Table::numbered();
    table.press_col(2);
    let cell = table.rig.cell_mid(1, 4);
    table.press(cell, ModifierKeys::PRIMARY);
    table.rig.key(Key::Delete);
    table.settle();
    let left = table.state_labels();
    assert!(!left.contains("15"), "the column is emptied: {left:?}");
    assert!(left.contains("c4"), "the head of column E stays: {left:?}");
}

/// `TRAME-UI-336`: a merged block under the head of a column does not turn
/// the column into the block.
#[test]
fn a_merged_head_leaves_the_column_selected() {
    let mut table = Table::numbered();
    table.peer_runs(gestures::merge(rect(7, 2, 8, 3)));
    table.settle();
    table.view_sends(gestures::write(row(0), col(3), ""));
    table.peer_runs(gestures::merge(rect(0, 2, 0, 3)));
    table.settle();
    table.press_col(2);
    table.settle();
    assert_eq!(table.reference(), "C:C");
}

/// `TRAME-UI-337`: a member the protection of a column leaves out writes in
/// none of its rows, one past the used range included.
#[test]
fn a_protected_column_is_closed_on_every_row() {
    let mut table = Table::numbered();
    table.state.set_user_id(Id::from_bytes([7; 16]));
    table.press_col(2);
    let sheet_id = table.state.shown_sheet().clone();
    let range = table.offered();
    table.view_sends(TrameCommand::Protection(ProtectionWrite::Add {
        sheet_id,
        range,
        terms: ProtectionTerms {
            allowed: Vec::new(),
            description: String::new(),
        },
    }));
    table.settle();
    table.state.set_user_id(Id::from_bytes([8; 16]));
    drop(table.state.set_own_role(ambre_core::Role::Editor));
    for r in [0, 3, 60] {
        let out = table
            .state
            .handle_command(gestures::write(row(r), col(2), "taken"));
        assert!(
            out.display
                .iter()
                .any(|e| matches!(e, TrameEvent::ProtectionDenied { .. })),
            "row {r}: {:?}",
            out.display
        );
    }
    assert!(!table.state_labels().contains("taken"));
}

/// `TRAME-UI-336`: a name given to a column holds the whole column, and the
/// box that goes to it selects the column again.
#[test]
fn a_name_of_a_column_holds_the_column() {
    let mut table = Table::numbered();
    table.press_col(2);
    let reference = table.reference();
    let out = table.state.handle_command(TrameCommand::DefineName {
        name: crate::logic::test_support::name("Prices"),
        reference,
    });
    assert!(out.update.is_some(), "{:?}", out.display);
    table.settle();
    // A row added later counts in the name.
    table.view_sends(gestures::write(row(30), col(2), "100"));
    table.view_sends(gestures::write(row(0), col(7), "=SUM(Prices)"));
    table.settle();
    assert_eq!(table.rig.view.state.cell_cache[&at(0, 7)].text, "165");
    table.press_row(1);
    table.view_sends(TrameCommand::GoTo(crate::message::GoTo::Name(
        crate::logic::test_support::name("Prices"),
    )));
    table.settle();
    assert_eq!(table.reference(), "C:C");
    assert_eq!(table.rig.view.state.selection.kind, SelKind::Cols);
}

/// `TRAME-331`: the toggle groups a merged number and ungroups it, whatever
/// corner the block was swept from.
#[test]
fn a_merged_number_takes_the_grouping() {
    for (from, to) in [((1, 1), (2, 2)), ((2, 2), (1, 1)), ((1, 2), (2, 1))] {
        let mut table = Table::new();
        table.view_sends(TrameCommand::SetDocumentLocale {
            locale: ambre_client_core::DocumentLocale::parse("en").expect("a language"),
        });
        table.view_sends(gestures::write(row(1), col(1), "1234567"));
        table.settle();
        table.rig.select_range(from, to);
        table.settle();
        let applied = |table: &mut Table, cmd| {
            let out = table.state.handle_command(cmd);
            let shown = out.display.iter().rev().find_map(|event| match event {
                TrameEvent::StyleApplied { style, .. } => Some(style.shown_grouping()),
                _ => None,
            });
            table
                .to_view
                .extend(out.display.into_iter().map(Note::Says));
            table.settle();
            shown.expect("the panel hears the style of the cell")
        };
        let mut shown = applied(&mut table, TrameCommand::MergeSelection);
        for text in ["1,234,567", "1234567", "1,234,567"] {
            let patch = crate::message::StylePatch {
                grouping: Some(crate::ui::panel::grouping_press(shown)),
                ..Default::default()
            };
            shown = applied(&mut table, TrameCommand::SetCellStyle { patch });
            let held = &table.rig.view.state.cell_cache[&at(1, 1)];
            assert_eq!(held.text, text, "swept from {from:?}");
        }
    }
}

/// `TRAME-UI-338`: a sort and the borders of a column take its used rows, and
/// its filter lists every value.
#[test]
fn a_column_sorts_filters_and_takes_borders_over_its_used_rows() {
    let mut table = Table::numbered();
    table.press_col(2);
    let out = table
        .state
        .handle_command(TrameCommand::RequestActiveColumnValues);
    assert!(
        out.display.iter().any(|e| matches!(
            e,
            TrameEvent::ColumnValues { col: listed, values }
                if *listed == col(2) && values.contains(&"15".to_owned())
        )),
        "{:?}",
        out.display
    );
    table.view_sends(TrameCommand::SetCellStyle {
        patch: crate::message::StylePatch {
            border: Some(crate::message::BorderEdit {
                preset: crate::BorderPreset::Outline,
                pen: crate::message::BorderPen::default(),
            }),
            ..Default::default()
        },
    });
    table.settle();
    let drawn = |r: u32, c: u32| table.rig.view.state.cell_cache[&at(r, c)].borders;
    for r in 0..ROWS {
        let borders = drawn(r, 2);
        assert!(borders.left.is_some() && borders.right.is_some(), "row {r}");
        assert_eq!(borders.top.is_some(), r == 0, "row {r}");
        assert_eq!(borders.bottom.is_some(), r == ROWS - 1, "row {r}");
        assert!(drawn(r, 3).right.is_none(), "row {r}");
    }
    table.view_sends(TrameCommand::SortSelectionDesc);
    table.settle();
    let shown: Vec<String> = (0..ROWS)
        .map(|r| table.rig.view.cell_seed(at(r, 2)))
        .collect();
    assert_eq!(shown, ["c2", "15", "14", "13", "12", "11"]);
}

/// `TRAME-UI-336`: a chart of a column reads the whole column, and an insert
/// beside two columns adds two.
#[test]
fn a_chart_and_an_insert_read_the_columns() {
    let mut table = Table::numbered();
    table.press_col(2);
    table.rig.view.insert_chart();
    table.collect();
    let asked = table.to_logic.iter().find_map(|note| match note {
        Note::Says(TrameCommand::Floating {
            write: crate::message::FloatingWrite::AddChart { range, .. },
            ..
        }) => Some(*range),
        _ => None,
    });
    assert_eq!(asked, Some(WHOLE_C));
    let mut table = Table::numbered();
    table.press_col(2);
    let next = table.rig.col_header_mid(3);
    table.press(next, ModifierKeys::SHIFT);
    assert_eq!(table.reference(), "C:D");
    table.view_sends(TrameCommand::InsertColLeft);
    table.settle();
    assert_eq!(table.rig.view.cell_seed(at(1, 4)), "11");
}
