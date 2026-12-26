//! An editor that opens on a text the cell no longer holds (`TRAME-UI-252`).
//!
//! The view is wired to a real Logic state. A change reaches the state first,
//! and its answer stays on the way while the user opens the editor.

use super::*;
use crate::TrameState;
use crate::message::SheetName;

/// A view, its Logic state, and the answers still on their way.
struct Desk {
    rig: Rig,
    state: TrameState,
    late: Vec<TrameEvent>,
}

/// How the user opens the editor on the active cell.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Opens {
    F2,
    DoubleClick,
    Bar,
}

/// What changes the cell under the view.
#[derive(Clone, Copy, Debug)]
enum Change {
    Undo,
    DeleteRow,
    Sort,
    SwitchSheet,
    PeerWritesCell,
}

const CHANGES: [Change; 5] = [
    Change::Undo,
    Change::DeleteRow,
    Change::Sort,
    Change::SwitchSheet,
    Change::PeerWritesCell,
];

const HERE: CellPos = CellPos::new(ROW_1, COL_0);

impl Desk {
    /// Column A holds `a1` to `a4`, then `A2` is written again. The active cell
    /// is `A2`, and the view has heard everything.
    fn new() -> Self {
        let mut desk = Self {
            rig: Rig::new(),
            state: TrameState::new(),
            late: Vec::new(),
        };
        let cells = |texts: &[&str]| {
            let rows = 0u32..;
            rows.zip(texts)
                .map(|(row, text)| (at(row, 0), (*text).to_owned()))
                .collect()
        };
        desk.state.handle_command(TrameCommand::CreateSheet {
            name: SheetName::new("Other").expect("a sheet name"),
        });
        let sheets = desk.sheets();
        for (sheet, texts) in [
            (1, &["s1", "s2", "s3"][..]),
            (0, &["a1", "a2", "a3", "a4"][..]),
        ] {
            desk.state.handle_command(TrameCommand::ActivateSheet {
                sheet_id: sheets[sheet].clone(),
            });
            desk.state.handle_command(TrameCommand::SetCellsBatch {
                cells: cells(texts),
            });
        }
        desk.state.handle_command(TrameCommand::SetCellsBatch {
            cells: vec![(HERE, "new".to_owned())],
        });
        desk.late = desk.state.whole_state();
        desk.hear();
        desk.rig.key(Key::ArrowDown);
        desk.pump();
        assert_eq!(desk.rig.view.cell_seed(HERE), "new");
        desk
    }

    fn sheets(&self) -> Vec<Id<ambre_core::id::Sheet>> {
        let tabs = self.state.whole_state().into_iter().find_map(|e| match e {
            TrameEvent::SheetList { sheets, .. } => Some(sheets),
            _ => None,
        });
        let tabs = tabs.expect("the whole state lists the sheets");
        tabs.into_iter().map(|tab| tab.id).collect()
    }

    /// Let the Logic state take what the view sent. Its answers wait.
    fn logic_runs(&mut self) {
        for cmd in self.rig.sent() {
            let out = self.state.handle_command(cmd);
            self.late.extend(out.display);
        }
    }

    /// The view hears the answers on their way.
    fn hear(&mut self) {
        for event in std::mem::take(&mut self.late) {
            self.rig.answer(event);
        }
    }

    /// Run both sides until neither owes the other anything.
    fn pump(&mut self) {
        for _ in 0..12 {
            self.rig.frame();
            self.logic_runs();
            if self.late.is_empty() {
                return;
            }
            self.hear();
        }
        panic!("the two sides never settle");
    }

    /// Run `change` in the state. The view has not heard of it.
    fn change(&mut self, change: Change) {
        let cmd = match change {
            Change::Undo => TrameCommand::Undo,
            Change::DeleteRow => TrameCommand::DeleteSelectedRows,
            Change::Sort => TrameCommand::SortSheetDesc,
            Change::SwitchSheet => TrameCommand::ActivateSheet {
                sheet_id: self.sheets().remove(1),
            },
            Change::PeerWritesCell => {
                let mut peer = TrameState::new();
                peer.import_snapshot(&self.state.export_snapshot())
                    .expect("a fresh snapshot reads");
                let out = peer.handle_command(TrameCommand::SetCellsBatch {
                    cells: vec![(HERE, "theirs".to_owned())],
                });
                let delta = out.update.expect("the write made a delta");
                self.late.extend(self.state.apply_remote(&delta));
                return;
            }
        };
        let out = self.state.handle_command(cmd);
        self.late.extend(out.display);
    }

    fn open(&mut self, opens: Opens) {
        match opens {
            Opens::F2 => {
                self.rig.key(Key::F(FunctionKey::F2));
            }
            Opens::DoubleClick => {
                let cell = self.rig.view.state.cell_pixel_rect(HERE);
                let at = cell.expect("the cell is in view").center();
                let _ = self.rig.view.handle_input(&InputEvent::DoubleClick {
                    at: pointer(at.x, at.y),
                });
            }
            Opens::Bar => {
                self.rig.view.formula.focused = BarFocus::Focused;
                self.rig.view.formula.text.push('9');
                self.rig.frame();
            }
        }
        assert!(self.rig.view.is_editing(), "{opens:?} opens the editor");
    }

    fn enter(&mut self, opens: Opens) {
        if opens == Opens::Bar {
            self.rig.view.formula.action = Some(FormulaAction::Commit(CommitDirection::Down));
        } else {
            self.rig.key(Key::Enter);
        }
        self.rig.frame();
        self.rig.view.formula.focused = BarFocus::Blurred;
    }

    /// Column A of the sheet on screen, as the document holds it.
    fn column(&mut self) -> Vec<String> {
        let out = self.state.handle_command(TrameCommand::ScrollViewport {
            version: ambre_core::Seq::nth(9),
            row_start: ROW_0,
            row_end: ROW_5,
            col_start: COL_0,
            col_end: COL_0,
        });
        let cells = out.display.into_iter().find_map(|e| match e {
            TrameEvent::ViewportData { cells, .. } => Some(cells),
            _ => None,
        });
        let cells = cells.expect("the window is answered");
        cells.into_iter().map(|cell| cell.raw).collect()
    }

    /// Column A as the view shows it.
    fn shown(&self) -> Vec<String> {
        (0..6)
            .map(|row| self.rig.view.cell_seed(at(row, 0)))
            .collect()
    }
}

/// `TRAME-UI-252`: the editor opens on the old text and the commit leaves
/// before the view hears of the change. Nothing is written, and the grid then
/// shows what the document holds.
#[test]
fn a_commit_from_an_editor_opened_on_an_old_text_writes_nothing() {
    let mut wrong = Vec::new();
    for change in CHANGES {
        for opens in [Opens::F2, Opens::DoubleClick, Opens::Bar] {
            let mut desk = Desk::new();
            desk.change(change);
            let held = desk.column();
            assert_ne!(held[1], "new", "{change:?} changes the cell");
            desk.open(opens);
            desk.enter(opens);
            desk.logic_runs();
            desk.hear();
            desk.pump();
            if desk.column() != held {
                wrong.push(format!("{change:?}, {opens:?}: {:?}", desk.column()));
            } else if desk.shown() != held {
                wrong.push(format!("{change:?}, {opens:?} shows {:?}", desk.shown()));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// `TRAME-UI-252`: the editor takes the text the cell holds once the view
/// hears it, and keeps what was typed after the old one.
#[test]
fn an_editor_opened_on_an_old_text_takes_the_text_the_cell_holds() {
    let mut wrong = Vec::new();
    for change in CHANGES {
        for opens in [Opens::F2, Opens::DoubleClick, Opens::Bar] {
            let mut desk = Desk::new();
            desk.change(change);
            let mut wanted = desk.column();
            desk.open(opens);
            if opens != Opens::Bar {
                desk.rig.type_text("9");
            }
            desk.logic_runs();
            desk.hear();
            desk.pump();
            wanted[1].push('9');
            let buffer = desk.rig.view.editor.as_ref().map(|e| e.text());
            if buffer.as_deref() != Some(&wanted[1]) {
                wrong.push(format!("{change:?}, {opens:?} edits {buffer:?}"));
            }
            desk.enter(opens);
            desk.pump();
            if desk.column() != wanted {
                wrong.push(format!("{change:?}, {opens:?}: {:?}", desk.column()));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// `TRAME-UI-252`: the user reads why a changed text was not written. A text
/// left as it opened loses nothing, and says nothing.
#[test]
fn a_refused_edit_says_so_when_it_loses_a_text() {
    for (typed, told) in [("9", 1), ("", 0)] {
        let mut desk = Desk::new();
        desk.change(Change::DeleteRow);
        let held = desk.column();
        desk.open(Opens::F2);
        desk.rig.type_text(typed);
        desk.enter(Opens::F2);
        desk.logic_runs();
        let refusals = desk
            .late
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    TrameEvent::Error {
                        refusal: crate::message::TrameRefusal::CellChanged
                    }
                )
            })
            .count();
        assert_eq!(refusals, told, "typed {typed:?}");
        desk.pump();
        assert_eq!(desk.column(), held, "typed {typed:?}");
    }
}

/// `TRAME-UI-252`: the text the cell holds arrives while a commit waits for its
/// frame. The user never saw that text, so what they typed joins no cell.
#[test]
fn a_waiting_commit_never_joins_a_text_the_user_did_not_see() {
    let mut desk = Desk::new();
    desk.change(Change::Sort);
    let held = desk.column();
    desk.open(Opens::F2);
    desk.logic_runs();
    desk.rig.type_text("9");
    desk.rig.key(Key::Enter);
    desk.hear();
    desk.pump();
    assert_eq!(desk.column(), held);
    assert_eq!(desk.shown(), held);
}

/// `TRAME-UI-252`: a text typed on the grid replaces the cell whatever it
/// holds, so nothing is checked and nothing is refused.
#[test]
fn a_typed_text_replaces_a_cell_the_view_shows_late() {
    let mut desk = Desk::new();
    desk.change(Change::Undo);
    let mut wanted = desk.column();
    desk.rig.type_text("7");
    desk.enter(Opens::F2);
    desk.pump();
    wanted[1] = "7".to_owned();
    assert_eq!(desk.column(), wanted);
}

/// `TRAME-UI-252`: a fill of the selection from an old text writes no cell.
#[test]
fn a_fill_from_an_old_text_writes_nothing() {
    for change in CHANGES {
        let mut desk = Desk::new();
        desk.rig.view.state.select_rect(rect(1, 0, 2, 0));
        desk.change(change);
        let held = desk.column();
        desk.open(Opens::F2);
        desk.rig.chord(Key::Enter, ModifierKeys::PRIMARY);
        desk.rig.frame();
        desk.pump();
        assert_eq!(desk.column(), held, "{change:?}");
        assert_eq!(desk.shown(), held, "{change:?}");
    }
}

/// `TRAME-UI-254`: a function put on an old text stays in front of the text the
/// cell holds.
#[test]
fn a_function_on_an_old_text_leads_the_text_the_cell_holds() {
    let mut desk = Desk::new();
    desk.change(Change::Undo);
    let mut wanted = desk.column();
    desk.open(Opens::F2);
    desk.rig
        .view
        .run_view_command(crate::ui::commands::INSERT_FUNCTION);
    desk.rig.type_text("9");
    desk.pump();
    wanted[1] = format!("={}9", wanted[1]);
    let buffer = desk.rig.view.editor.as_ref().map(|e| e.text());
    assert_eq!(buffer.as_deref(), Some(wanted[1].as_str()));
}

/// `TRAME-UI-281`: a fill waits for its frame, and a tab press leaves first.
/// The fill still lands on the sheet its editor opened on.
#[test]
fn a_fill_lands_on_its_sheet_after_a_tab_switch() {
    let mut desk = Desk::new();
    let other = {
        let mut twin = Desk::new();
        twin.change(Change::SwitchSheet);
        twin.column()
    };
    desk.rig.view.state.select_rect(rect(1, 0, 2, 0));
    let mut wanted = desk.column();
    wanted[1] = "7".to_owned();
    wanted[2] = "7".to_owned();
    desk.rig.type_text("7");
    desk.logic_runs();
    desk.rig.chord(Key::Enter, ModifierKeys::PRIMARY);
    desk.change(Change::SwitchSheet);
    desk.pump();
    assert_eq!(desk.column(), other, "the sheet of the tab");
    assert_eq!(desk.shown(), other, "what the view shows");
    let first = desk.sheets().remove(0);
    let back = desk
        .state
        .handle_command(TrameCommand::ActivateSheet { sheet_id: first });
    desk.late.extend(back.display);
    desk.pump();
    assert_eq!(desk.column(), wanted, "the sheet of the editor");
    // The fill is one step of the history.
    desk.state.handle_command(TrameCommand::Undo);
    wanted[1] = "new".to_owned();
    wanted[2] = "a3".to_owned();
    assert_eq!(desk.column(), wanted, "one undo takes the whole fill");
}
