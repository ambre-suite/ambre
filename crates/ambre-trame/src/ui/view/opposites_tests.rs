//! What a user does in a workbook, they take back by a control
//! (`TRAME-UI-295`).
//!
//! Each case acts from the keys and the entry of a menu, a tab or a section
//! of the panel. It then opens the workbook again from its stored bytes, where
//! nothing is selected, and takes the act back the same way. An undo never
//! counts.

use super::*;
use crate::TrameState;
use crate::message::{FilterKind, RuleKind, SheetVisibility, ValidationForm, ValidationOnInvalid};
use crate::ui::commands::{self as cmd, SheetFilter};
use crate::ui::comments::CommentIntent;
use crate::ui::data_forms::ViewList;
use crate::ui::data_tools::{Condition, SelectionRules};
use crate::ui::grid::{CtxScope, MenuLink};
use ambre_core::{Commands, StaticKey, ThreadState};

/// A view, its Logic state, and what the chrome keeps of its answers.
struct Desk {
    rig: Rig,
    state: TrameState,
    user: Id<ambre_core::id::User>,
    rules: SelectionRules,
    views: ViewList,
    threads: Vec<crate::message::CellThread>,
    shown: Vec<crate::message::SheetTab>,
    hidden: Vec<crate::message::SheetTab>,
}

impl Desk {
    /// Column A holds three texts, and the active cell is `A1`.
    fn new() -> Self {
        let mut state = TrameState::new();
        let user = Id::<ambre_core::id::User>::mint();
        state.set_user_id(user);
        let rows = 0u32..;
        let cells = rows
            .zip(["a1", "a2", "a3"])
            .map(|(row, text)| (at(row, 0), text.to_owned()))
            .collect();
        state.handle_command(TrameCommand::SetCellsBatch { cells });
        Self::over(state, user)
    }

    fn over(state: TrameState, user: Id<ambre_core::id::User>) -> Self {
        let mut desk = Self {
            rig: Rig::new(),
            state,
            user,
            rules: SelectionRules::default(),
            views: ViewList::default(),
            threads: Vec::new(),
            shown: Vec::new(),
            hidden: Vec::new(),
        };
        let whole = desk.state.whole_state();
        desk.hear(whole);
        desk.pump();
        desk
    }

    /// The workbook as another session opens it.
    fn reopened(&self) -> Self {
        let mut state = TrameState::new();
        state.set_user_id(self.user);
        // Sync vouches for the signer of each stored write (`AUTHOR-039`).
        for peer in self.state.crdt().oplog_vv().keys() {
            state.admit_signer(
                ambre_core::PeerId::new(*peer),
                Some(self.user),
                ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]),
            );
        }
        state
            .import_snapshot(&self.state.export_snapshot())
            .expect("the workbook opens again");
        Self::over(state, self.user)
    }

    /// The view and the chrome hear the answers.
    fn hear(&mut self, events: Vec<TrameEvent>) {
        for event in events {
            let _ = self.rules.absorb(&event) || self.views.absorb(&event);
            match &event {
                TrameEvent::SheetComments(threads) => self.threads.clone_from(threads),
                TrameEvent::SheetList { sheets, hidden, .. } => {
                    self.shown.clone_from(sheets);
                    self.hidden.clone_from(hidden);
                }
                _ => {}
            }
            self.rig.answer(event);
        }
    }

    /// Run both sides until neither owes the other anything.
    fn pump(&mut self) {
        for _ in 0..12 {
            self.rig.frame();
            let sent = self.rig.sent();
            if sent.is_empty() {
                return;
            }
            for command in sent {
                self.run(command);
            }
        }
        panic!("the two sides never settle");
    }

    /// The Logic state takes a command of the view or of the chrome.
    fn run(&mut self, command: TrameCommand) {
        let out = self.state.handle_command(command);
        self.hear(out.display);
    }

    fn key(&mut self, key: Key, mods: Flags<ModifierKeys>) {
        assert!(self.rig.chord(key, mods), "the grid takes the key");
        self.pump();
    }

    /// Choose the entry `id` of the menu of `scope`.
    fn choose(&mut self, scope: CtxScope, id: StaticKey<Commands>) {
        assert!(self.offers(scope, id), "{id:?} is not in the menu");
        self.run(cmd::command_to_app(id).expect("the entry sends a command"));
        self.pump();
    }

    fn offers(&self, scope: CtxScope, id: StaticKey<Commands>) -> bool {
        let filter = match self.rig.view.state.filtered_col {
            Some(_) => SheetFilter::Filtered,
            None => SheetFilter::Unfiltered,
        };
        let merged = self.rig.view.active_merge();
        cmd::context_layout(scope, filter, MenuLink::None, merged)
            .contains(&cmd::MenuRow::Command(id))
    }

    /// Send what a panel or a tab asks of the sheet. The browser tests of the
    /// chrome press the button behind each (`TRAME-UI-215`).
    fn ask(&mut self, command: TrameCommand) {
        self.run(command);
        self.pump();
    }

    fn show_or_hide(&mut self, sheet_id: Id<ambre_core::id::Sheet>, visibility: SheetVisibility) {
        self.ask(TrameCommand::SetSheetVisibility {
            sheet_id,
            visibility,
        });
    }

    fn comment(&mut self, intent: CommentIntent) {
        let now = ambre_core::Instant::<ambre_core::Authored>::new(1);
        self.run(intent.command(now).expect("the press sends a command"));
        self.pump();
    }

    /// How many entries the containers of `family` hold, over every sheet.
    fn stored(&self, family: &str) -> usize {
        let loro::LoroValue::Map(roots) = self.state.crdt().get_deep_value() else {
            panic!("a document is a map");
        };
        roots
            .iter()
            .filter(|(name, _)| name.starts_with(&format!("{family}_")))
            .map(|(_, held)| match held {
                loro::LoroValue::Map(map) => map.len(),
                loro::LoroValue::List(list) => list.len(),
                _ => 0,
            })
            .sum()
    }

    /// The text of the cells of column A, from the top.
    fn column(&self) -> Vec<String> {
        (0..4)
            .map(|row| self.rig.view.cell_seed(at(row, 0)))
            .collect()
    }
}

/// `TRAME-UI-295`: a frozen row and a filter each come off by the entry of
/// the menu that set them, in a later session.
#[test]
fn a_freeze_and_a_filter_come_off_after_the_workbook_is_opened_again() {
    let frozen = |desk: &Desk| desk.rig.view.state.frozen_h().get() > 0.0;
    let mut desk = Desk::new();
    assert!(!frozen(&desk));
    desk.choose(CtxScope::Row, cmd::FREEZE_ROWS);
    let mut later = desk.reopened();
    assert!(frozen(&later), "the freeze was not stored");
    later.choose(CtxScope::Row, cmd::UNFREEZE);
    assert!(!frozen(&later.reopened()), "the freeze stays");

    let mut desk = Desk::new();
    assert!(desk.offers(CtxScope::Cell, cmd::FILTER_COLUMN));
    desk.ask(TrameCommand::ApplyFilterToActiveColumn {
        kind: FilterKind::Values(vec!["a1".to_owned()]),
    });
    let mut later = desk.reopened();
    assert_eq!(later.stored("filters"), 1);
    later.choose(CtxScope::Cell, cmd::CLEAR_FILTER);
    assert_eq!(later.reopened().stored("filters"), 0);
}

/// `TRAME-UI-295`: an inserted row and an inserted column leave in a later
/// session. The user reaches the cell by the arrows, then runs the delete.
#[test]
fn an_inserted_line_is_deleted_after_the_workbook_is_opened_again() {
    let mut desk = Desk::new();
    let before = desk.column();
    desk.choose(CtxScope::Cell, cmd::INSERT_ROW_BELOW);
    let mut later = desk.reopened();
    assert_eq!(later.column(), ["a1", "", "a2", "a3"]);
    later.key(Key::ArrowDown, ModifierKeys::NONE);
    later.choose(CtxScope::Cell, cmd::DELETE_ROWS);
    assert_eq!(later.reopened().column(), before);

    let mut desk = Desk::new();
    desk.choose(CtxScope::Cell, cmd::INSERT_COL_LEFT);
    let mut later = desk.reopened();
    assert_eq!(later.column(), ["", "", "", ""]);
    later.choose(CtxScope::Cell, cmd::DELETE_COLS);
    assert_eq!(later.reopened().column(), before);
}

/// `TRAME-UI-295`: merged cells come apart by the entry of the menu, in a
/// later session. The user stands on the merged cell, and has selected nothing.
#[test]
fn merged_cells_come_apart_after_the_workbook_is_opened_again() {
    let mut desk = Desk::new();
    desk.key(Key::ArrowRight, ModifierKeys::SHIFT);
    desk.choose(CtxScope::Cell, cmd::MERGE);
    let mut later = desk.reopened();
    assert_eq!(later.stored("merges"), 1);
    assert!(!later.offers(CtxScope::Cell, cmd::MERGE));
    later.choose(CtxScope::Cell, cmd::UNMERGE);
    let last = later.reopened();
    assert_eq!(last.stored("merges"), 0);
    assert!(last.offers(CtxScope::Cell, cmd::MERGE));
}

/// `TRAME-UI-295`: a hidden sheet is shown again and an added sheet is
/// deleted, each from the tab strip of a later session.
#[test]
fn a_sheet_is_shown_and_deleted_after_the_workbook_is_opened_again() {
    let mut desk = Desk::new();
    desk.ask(cmd::add_sheet_command(&desk.shown));
    assert_eq!(desk.shown.len(), 2);
    let added = desk.shown[1].id.clone();
    desk.show_or_hide(added.clone(), SheetVisibility::Hidden);

    let mut later = desk.reopened();
    assert_eq!((later.shown.len(), later.hidden.len()), (1, 1));
    let hidden = later.hidden[0].id.clone();
    later.show_or_hide(hidden, SheetVisibility::Shown);

    let mut later = later.reopened();
    assert_eq!((later.shown.len(), later.hidden.len()), (2, 0));
    later.ask(TrameCommand::DeleteSheet { sheet_id: added });
    assert_eq!(later.reopened().shown.len(), 1);
}

/// `TRAME-UI-295`: a validation, a conditional format and a filter view leave
/// by the button of their section, in a later session.
#[test]
fn a_data_rule_is_removed_after_the_workbook_is_opened_again() {
    let mut desk = Desk::new();
    desk.run(TrameCommand::WriteValidation {
        form: ValidationForm {
            kind: RuleKind::List,
            first: "a1, b1".to_owned(),
            second: String::new(),
            on_invalid: ValidationOnInvalid::Reject,
            message: String::new(),
        },
    });
    let mut later = desk.reopened();
    later.run(TrameCommand::RequestDataRules {
        scope: later.rules.scope,
    });
    let remove = later.rules.remove_validation();
    later.run(remove.expect("the section shows the rule"));
    assert_eq!(later.reopened().stored("validations"), 0);

    let mut desk = Desk::new();
    desk.run(TrameCommand::RequestDataRules {
        scope: desk.rules.scope,
    });
    let style = crate::message::CondStyle {
        fg: None,
        bg: None,
        bold: crate::message::Weight::Bold,
    };
    let add = desk
        .rules
        .add_format(Condition::GreaterThan, &["3".to_owned()], style);
    desk.run(add.expect("the form is whole"));
    let mut later = desk.reopened();
    later.run(TrameCommand::RequestDataRules {
        scope: later.rules.scope,
    });
    let id = later.rules.cond_formats[0].id.clone();
    let remove = later.rules.remove_format(id);
    later.run(remove.expect("the section shows the format"));
    assert_eq!(later.reopened().stored("cond_formats"), 0);

    let mut desk = Desk::new();
    desk.run(TrameCommand::ApplyFilterToActiveColumn {
        kind: FilterKind::Values(vec!["a1".to_owned()]),
    });
    let save = desk.views.save("Mine");
    desk.run(save.expect("the sheet lists its views"));
    let mut later = desk.reopened();
    let view = later.views.views[0].id.clone();
    let open = later.views.toggle(&view);
    later.run(open.expect("the section lists the view"));
    let delete = later
        .views
        .bar_command(crate::ui::data_forms::BarAction::Delete);
    later.run(delete.expect("the bar names the view"));
    assert_eq!(later.reopened().stored("filter_views"), 0);
}

/// `TRAME-UI-295`: a resolved comment opens again and leaves by the buttons
/// of its section, in a later session.
#[test]
fn a_comment_opens_again_and_leaves_after_the_workbook_is_opened_again() {
    let mut desk = Desk::new();
    desk.comment(CommentIntent::Add {
        text: "why".to_owned(),
    });
    let thread = desk.threads[0].id.clone();
    for state in [ThreadState::Resolved, ThreadState::Open] {
        desk = desk.reopened();
        desk.comment(CommentIntent::SetState {
            thread: thread.clone(),
            state,
        });
        desk = desk.reopened();
        assert_eq!(desk.threads[0].state, state);
    }
    desk.comment(CommentIntent::Delete { thread });
    assert!(desk.reopened().threads.is_empty());
}

/// The pair this workbook still owes. The menu of a merged
/// cell offers no unmerge, which the story "Bold, italic and unmerge answer
/// where a user asks" adds. That story turns this case into one of the above.
#[test]
fn the_menu_of_a_merged_cell_still_owes_its_unmerge() {
    let mut desk = Desk::new();
    desk.key(Key::ArrowRight, ModifierKeys::NONE);
    desk.key(Key::ArrowRight, ModifierKeys::SHIFT);
    desk.choose(CtxScope::Cell, cmd::MERGE);
    let later = desk.reopened();
    assert_eq!(later.stored("merges"), 1);
    assert!(!later.offers(CtxScope::Cell, cmd::UNMERGE));
}
