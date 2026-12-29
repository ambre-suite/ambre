//! What a user does in a document, they take back by a control
//! (`PROSE-UI-575`).
//!
//! Each case acts from a press, a key or an entry of a menu. It then opens the
//! document again from its stored bytes, where no caret stands, and takes the
//! act back the same way. An undo never counts.

use ambre_commands::ModifierKeys;
use ambre_core::index::Pos;
use ambre_core::{
    Commands, Id, Instant, PageLoad, PeerId, Point, Px, StaticKey, ThreadState, View,
};
use loro::TreeID;

use crate::logic::ProseState;
use crate::logic::layout::run::RunChar;
use crate::logic::tables::tests::{cell_at, first_block_of, the_table};
use crate::message::{BlockId, BlockInit, EditMode, ListStyle, ProseCommand, TodoMark};
use crate::ui::annotate::AnnotationIntent;
use crate::ui::commands as cmd;
use crate::ui::input::{ProseInput, ProseKey};
use crate::ui::review::{Erase, ReviewAsk, ReviewMsg, ReviewState};
use crate::ui::slash::SlashCommand;
use crate::ui::state::{ProseUiState, SendResult};
use crate::ui::tests::append;

/// The view of a document and its Logic state.
struct Rig {
    logic: ProseState,
    ui: ProseUiState,
    user: Id<ambre_core::id::User>,
}

impl Rig {
    fn new() -> Self {
        let user = Id::<ambre_core::id::User>::mint();
        let mut logic = ProseState::with_peer(PeerId::new(1)).expect("a document is built");
        logic.set_user_id(user);
        append(&mut logic, BlockInit::Paragraph, "some words");
        Self::over(logic, user)
    }

    fn over(mut logic: ProseState, user: Id<ambre_core::id::User>) -> Self {
        logic.load_faces(&crate::logic::layout::fonts::shipped_faces());
        let mut ui = ProseUiState::default();
        ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
        let mut rig = Self { logic, ui, user };
        rig.lay();
        rig
    }

    /// The document as another session opens it.
    fn reopened(&self) -> Self {
        let peers: Vec<u64> = self.logic.crdt().oplog_vv().keys().copied().collect();
        let next = PeerId::new(peers.iter().max().map_or(1, |last| last + 1));
        let mut logic = ProseState::with_peer(next).expect("a document is built");
        logic.set_user_id(self.user);
        // Sync vouches for the signer of each stored write (`AUTHOR-039`).
        for peer in peers {
            logic.admit_signer(
                PeerId::new(peer),
                Some(self.user),
                ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]),
            );
        }
        logic
            .import_snapshot(&self.logic.export_snapshot())
            .expect("the document opens again");
        let mut rig = Self::over(logic, self.user);
        assert!(rig.ui.cursor.is_none(), "a document opens with no caret");
        for event in rig.logic.authored_lists() {
            rig.ui.apply_event(&event);
        }
        rig
    }

    fn lay(&mut self) {
        if let Some(event) = self.logic.layout_event() {
            self.ui.apply_event(&event);
        }
    }

    fn run(&mut self, command: ProseCommand) {
        for event in self.logic.handle_view_command(command).display {
            self.ui.apply_event(&event);
        }
        self.lay();
    }

    fn press(&mut self, block: BlockId, left: f32) {
        let line = self
            .ui
            .run_of(block)
            .expect("the block is laid out")
            .caret_box(Pos::<RunChar>::ZERO);
        let middle = Px::<ambre_core::Doc>::new((line.y0 + line.y1) as f32 / 2.0);
        let text = self
            .ui
            .run_to_screen(block, Point::new(Px::<ambre_core::Doc>::ZERO, middle))
            .expect("the block is on the canvas");
        self.input(&ProseInput::Press {
            at: Point::new(text.x - Px::<View>::new(left), text.y),
            mods: ModifierKeys::NONE,
            now: Instant::<PageLoad>::new(0.0),
        });
        self.input(&ProseInput::Release);
    }

    /// Hand the view an input, and answer each command it sends.
    fn input(&mut self, input: &ProseInput) {
        let mut sent = Vec::new();
        let _ = self.ui.handle_input(input, &mut |command| {
            sent.push(command);
            SendResult::Sent
        });
        for command in sent {
            self.run(command);
        }
    }

    /// Press the start of `block` and extend over its text.
    fn select(&mut self, block: BlockId) {
        self.press(block, -5.0);
        self.input(&ProseInput::Key {
            key: ProseKey::End,
            mods: ModifierKeys::SHIFT,
        });
        assert!(self.ui.selection().is_some(), "nothing is selected");
    }

    /// Choose the entry `id` of the menu of a cell.
    fn choose(&mut self, id: StaticKey<Commands>) {
        assert!(cmd::TABLE_CONTEXT_MENU.contains(&id), "{id:?} is no entry");
        if self.ui.pick_command(id).is_none() {
            let command = self.ui.table_edit(id);
            let caret = self.ui.cursor;
            self.run(command.unwrap_or_else(|| panic!("{id:?} finds no cell at {caret:?}")));
        }
    }

    fn table(&self) -> TreeID {
        the_table(&self.logic)
    }

    /// The first block of a cell of the one table.
    fn cell(&self, row: usize, col: usize) -> BlockId {
        let cell = cell_at(&self.logic, self.table(), row, col);
        crate::logic::outcome::block_id(first_block_of(&self.logic, cell))
    }

    /// The rows, the columns and the cells of the one table.
    fn shape(&self) -> (usize, usize, usize) {
        let table = &self.ui.shaped.tables[&self.table()];
        let rows = table.cells.iter().map(|cell| cell.rows.end.to_usize());
        let cols = table.cells.iter().map(|cell| cell.cols.end.to_usize());
        (
            rows.max().unwrap_or_default(),
            cols.max().unwrap_or_default(),
            table.cells.iter().count(),
        )
    }

    /// A document with a table the slash menu inserted, opened again.
    fn with_table() -> Self {
        let mut rig = Self::new();
        let after = rig.logic.root_blocks()[1];
        rig.run(SlashCommand::Table.resolve(after).unwrap());
        rig.reopened()
    }
}

/// `PROSE-UI-575`: a ticked box is cleared by a press, in a later session.
#[test]
fn a_ticked_box_is_cleared_after_the_document_is_opened_again() {
    let open = ListStyle::Todo(TodoMark::Open);
    let mut rig = Rig::new();
    let init = BlockInit::ListItem { style: open };
    let item = append(&mut rig.logic, init, "buy milk");
    rig.lay();
    rig.press(item, 20.0);
    let mut later = rig.reopened();
    let ticked = Some(ListStyle::Todo(TodoMark::Done));
    assert_eq!(later.logic.list_style_of(&item), ticked);
    later.press(item, 20.0);
    assert_eq!(
        later.reopened().logic.list_style_of(&item),
        Some(open),
        "the box stays ticked"
    );
}

/// `PROSE-UI-575`: an inserted table leaves by the menu of a cell, in a later
/// session, and so does an inserted row and an inserted column.
#[test]
fn a_table_and_its_lines_leave_after_the_document_is_opened_again() {
    let mut rig = Rig::with_table();
    let before = rig.shape();
    for (insert, delete) in [
        (cmd::TABLE_INSERT_BELOW, cmd::TABLE_DELETE_ROWS),
        (cmd::TABLE_INSERT_RIGHT, cmd::TABLE_DELETE_COLS),
    ] {
        rig.press(rig.cell(0, 0), -5.0);
        rig.choose(insert);
        let mut later = rig.reopened();
        assert_ne!(later.shape(), before, "{insert:?} did nothing");
        later.press(later.cell(1, 1), -5.0);
        later.choose(delete);
        rig = later.reopened();
        assert_eq!(rig.shape(), before, "{delete:?} left the line");
    }
    rig.press(rig.cell(0, 0), -5.0);
    rig.choose(cmd::TABLE_DELETE);
    assert!(rig.reopened().ui.shaped.tables.is_empty());
}

/// `PROSE-UI-575`: merged cells come apart by the menu of the merged cell, in
/// a later session, from one press in it.
#[test]
fn merged_cells_come_apart_after_the_document_is_opened_again() {
    let mut rig = Rig::with_table();
    let (.., apart) = rig.shape();
    rig.press(rig.cell(0, 0), -5.0);
    rig.choose(cmd::TABLE_SELECT_ROW);
    rig.choose(cmd::TABLE_MERGE);
    let mut later = rig.reopened();
    let (.., merged) = later.shape();
    assert!(merged < apart, "the merge did nothing");
    later.press(later.cell(0, 0), -5.0);
    later.choose(cmd::TABLE_UNMERGE);
    assert_eq!(later.reopened().shape().2, apart, "the cells stay merged");
}

/// `PROSE-UI-575`: a mark put on by its control comes off by the same one, in
/// a later session, over the text selected again.
#[test]
fn a_mark_comes_off_after_the_document_is_opened_again() {
    let mut rig = Rig::new();
    let block = rig.logic.root_blocks()[1];
    let plain = rig.logic.marks_of(&block);
    let toggle = |rig: &mut Rig| {
        rig.select(block);
        if let Some(query) = rig.ui.marks_query() {
            rig.run(query);
        }
        rig.input(&ProseInput::Format(cmd::BOLD));
    };
    toggle(&mut rig);
    let mut later = rig.reopened();
    assert_ne!(later.logic.marks_of(&block), plain);
    toggle(&mut later);
    assert_eq!(later.reopened().logic.marks_of(&block), plain);
}

/// `PROSE-UI-575`: the suggestion mode is left by the control that entered it.
/// It is the session's own, so a document opened again starts out of it.
#[test]
fn the_suggestion_mode_is_left_by_its_control() {
    let mut rig = Rig::new();
    let now = Instant::<ambre_core::Authored>::new(1);
    for mode in [EditMode::Suggesting, EditMode::Editing] {
        let toggle = rig.ui.take_intent(AnnotationIntent::ToggleSuggesting, now);
        rig.run(toggle.expect("the toggle sends a mode"));
        assert_eq!(rig.ui.edit_mode, mode);
    }
}

/// `PROSE-UI-575`, `PROSE-UI-657`: a resolved thread is reopened from the
/// review, and a comment is deleted from it, each in a later session.
#[test]
fn a_comment_is_reopened_and_deleted_after_the_document_is_opened_again() {
    let mut rig = Rig::new();
    let now = Instant::<ambre_core::Authored>::new(1);
    let block = rig.logic.root_blocks()[1];
    rig.select(block);
    let text = "why".to_owned();
    let post = rig.ui.take_intent(AnnotationIntent::Comment { text }, now);
    rig.run(post.expect("the field posts"));
    rig = rig.reopened();
    let comment_id = rig.ui.comments[0].comment_id;
    for (acts, left) in [
        (
            vec![ReviewMsg::Resolve(comment_id)],
            Some(ThreadState::Resolved),
        ),
        (vec![ReviewMsg::Reopen(comment_id)], Some(ThreadState::Open)),
        (
            vec![ReviewMsg::Ask(comment_id, Erase::Thread), ReviewMsg::Erase],
            None,
        ),
    ] {
        let mut later = rig.reopened();
        let mut review = ReviewState::default();
        for act in acts {
            for ask in review.update(act) {
                let ReviewAsk::Send(intent) = ask else {
                    panic!("the review only sends: {ask:?}");
                };
                let command = later.ui.take_intent(intent, now);
                later.run(command.expect("the button sends a command"));
            }
        }
        rig = later.reopened();
        assert_eq!(rig.ui.comments.first().map(|t| t.resolved), left);
    }
}
