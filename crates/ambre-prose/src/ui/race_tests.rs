//! The keys a user presses while a peer edits the same text, with every
//! message between the two threads late
//! (`features/ambre-spec-prose-text-editing.md section 3`).
//!
//! The commands of the view and the answers of the Logic thread each wait in
//! a channel, as they do between the two threads. A test says when each side
//! reads its own.

use proptest::prelude::*;

use super::*;
use crate::logic::outcome::{block_id, tree_id};
use crate::logic::tables::tests::{block_in, cell_at};

/// A user at a view, and a peer who holds the same document.
struct Race {
    rig: Rig,
    bob: ProseState,
    /// The peer's changes the Logic side has not read.
    mail: Vec<ambre_core::Payload<ambre_core::DeltaBytes>>,
    /// What the Logic side answered and the view has not read.
    answers: Vec<ProseEvent>,
    /// The commands the document refused.
    refused: Vec<ProseEvent>,
}

/// The blocks that hold text, from the top: the paragraphs after the empty
/// one a document opens on, and the first paragraph of each cell. A deletion
/// across the edge of a table can leave a cell with none.
fn text_blocks(logic: &ProseState) -> Vec<BlockId> {
    let mut blocks = Vec::new();
    for block in logic.root_blocks().into_iter().skip(1) {
        if logic.block_type_of(&block) == Some(crate::message::BlockType::Table) {
            let grid = logic.grid_of(&tree_id(block)).expect("a table");
            for (_, cell) in grid.reading_order() {
                blocks.extend(block_in(logic, cell).map(block_id));
            }
        } else {
            blocks.push(block);
        }
    }
    blocks
}

impl Race {
    /// The caret stands at `offset` of the paragraph `index`.
    fn new(paragraphs: &[&str], index: usize, offset: u32) -> Self {
        let rig = Rig::new(paragraphs);
        let block = rig.blocks()[index];
        Self::over(rig, (block, offset))
    }

    /// Two paragraphs around a table of two by two, whose cells hold `cell`.
    /// The caret stands at the start of the first cell.
    fn in_a_table() -> Self {
        let mut rig = Rig::new(&["Hello"]);
        let after = rig.blocks()[0];
        rig.logic.handle_command(ProseCommand::InsertTable {
            parent_id: None,
            after_id: Some(after),
            rows: Len::<ambre_bus::app::grid::Row>::new(2),
            cols: Len::<ambre_bus::app::grid::Col>::new(2),
        });
        append(&mut rig.logic, BlockInit::Paragraph, "two");
        let blocks = text_blocks(&rig.logic);
        for block in &blocks[1..5] {
            rig.logic.handle_command(ProseCommand::InsertText {
                block_id: *block,
                pos: Pos::<DocChar>::ZERO,
                text: "cell".to_owned(),
            });
        }
        rig.lay();
        Self::over(rig, (blocks[1], 0))
    }

    fn over(mut rig: Rig, (block, offset): (BlockId, u32)) -> Self {
        let mut bob =
            ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document is built");
        bob.import_snapshot(&rig.logic.export_snapshot())
            .expect("the snapshot is read");
        rig.ui.set_caret((block, Pos::<DocChar>::new(offset)));
        Self {
            rig,
            bob,
            mail: Vec::new(),
            answers: Vec::new(),
            refused: Vec::new(),
        }
    }

    /// One pass of the Logic side: every command that waits, then every change
    /// of the peer. The layout leaves once, at its end (`ARCH-017`).
    fn pass(&mut self) {
        for command in std::mem::take(&mut self.rig.outbox) {
            let outcome = self.rig.logic.handle_view_command(command);
            if let Some(update) = &outcome.update {
                self.bob_reads(update);
            }
            self.answer(outcome.display);
        }
        for update in std::mem::take(&mut self.mail) {
            let events = self.rig.logic.apply_remote(&update);
            self.answer(events);
            self.send_kept();
        }
        self.answers.extend(self.rig.logic.layout_event());
    }

    /// The peer takes a change in, and sends what it put back of its own.
    fn bob_reads(&mut self, update: &ambre_core::Payload<ambre_core::DeltaBytes>) {
        self.bob.apply_remote(update);
        self.mail.extend(self.bob.take_kept_text().update);
    }

    /// What an import put back leaves for the peer.
    fn send_kept(&mut self) {
        let outcome = self.rig.logic.take_kept_text();
        if let Some(update) = &outcome.update {
            self.bob_reads(update);
        }
        self.answer(outcome.display);
    }

    fn answer(&mut self, events: Vec<ProseEvent>) {
        self.refused.extend(
            events
                .iter()
                .filter(|event| matches!(event, ProseEvent::Error(_)))
                .cloned(),
        );
        self.answers.extend(events);
    }

    /// The view reads every answer, then acts on the input it held. The
    /// answers of a pass leave with its layout, so a frame reads both or
    /// neither (`ARCH-151`).
    fn hear(&mut self) {
        for event in std::mem::take(&mut self.answers) {
            self.rig.ui.apply_event(&event);
        }
        let mut sent = Vec::new();
        let _ = self.rig.ui.replay(&mut |command| {
            sent.push(command);
            SendResult::Sent
        });
        self.rig.take_sent(sent);
    }

    /// Both sides read until neither owes the other anything.
    fn settle(&mut self) {
        for _ in 0..200 {
            self.hear();
            if self.rig.outbox.is_empty() && self.mail.is_empty() {
                return;
            }
            self.pass();
        }
        panic!("the two sides never settle");
    }

    /// The peer's command leaves for the Logic side of the user.
    fn bob(&mut self, command: ProseCommand) {
        self.mail.extend(self.bob.handle_command(command).update);
    }

    fn bob_types(&mut self, block: BlockId, at: u32, text: &str) {
        self.bob(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::new(at),
            text: text.to_owned(),
        });
    }

    fn bob_deletes(&mut self, block: BlockId, start: u32, end: u32) {
        self.bob(ProseCommand::DeleteText {
            block_id: block,
            range: Span::<DocChar>::new(Pos::<DocChar>::new(start), Pos::<DocChar>::new(end)),
        });
    }

    /// The texts of the document, from the top.
    fn texts(&self) -> Vec<String> {
        text_blocks(&self.rig.logic)
            .iter()
            .map(|block| self.rig.logic.text_of(block).unwrap_or_default())
            .collect()
    }

    /// Why the three copies of the document do not agree, `None` when they do.
    fn quarrel(&self) -> Option<String> {
        for block in &text_blocks(&self.rig.logic) {
            let held = self.rig.logic.text_of(block);
            let shown = self.rig.ui.shown_text(*block);
            if shown != held || self.bob.text_of(block) != held {
                return Some(format!("shown {shown:?}, held {held:?}"));
            }
        }
        if !self.rig.ui.inflight.is_empty() || !self.rig.ui.draft.is_empty() {
            return Some("a command is still owed an answer".to_owned());
        }
        if !self.refused.is_empty() {
            return Some(format!("refused {:?}", self.refused));
        }
        let caret = self.rig.caret();
        let text = self.rig.logic.text_of(&caret.block_id);
        let stands = text.is_some_and(|text| caret.offset.to_usize() <= text.chars().count());
        (!stands).then(|| "the caret stands past the text".to_owned())
    }

    /// The user types `text`, and the view hears the peer's change before the
    /// Logic side reads the text.
    fn type_unsent(&mut self, text: &str, peer: impl Fn(&mut Self)) {
        self.rig.type_text(text);
        let mut waiting = std::mem::take(&mut self.rig.outbox);
        peer(self);
        self.pass();
        self.hear();
        // The view may answer meanwhile, and the channel keeps that too.
        waiting.append(&mut self.rig.outbox);
        self.rig.outbox = waiting;
    }

    fn select(&mut self, key: ProseKey, times: usize) {
        for _ in 0..times {
            self.rig.key(key, true, false);
        }
    }
}

/// `PROSE-UI-182`: a peer types inside the selection a letter replaces, and
/// the user types on. No letter is lost.
#[test]
fn letters_typed_over_a_selection_a_peer_types_in_are_all_kept() {
    let mut race = Race::new(&["two"], 0, 0);
    let block = race.rig.blocks()[0];
    race.select(ProseKey::End, 1);
    race.type_unsent("a", |race| race.bob_types(block, 1, "xy"));
    assert_eq!(race.rig.ui.shown_text(block).as_deref(), Some("a"));
    race.rig.key(ProseKey::Delete, false, false);
    race.rig.type_text("b");
    race.settle();
    assert_eq!(race.quarrel(), None);
    assert_eq!(race.texts(), ["ab"]);
    assert_eq!(race.rig.caret().offset, Pos::<DocChar>::new(2));
}

/// `PROSE-UI-182`: a peer deletes the whole selection a letter replaces. The
/// deletion of the user has nothing left to do, and still counts.
#[test]
fn letters_typed_over_a_selection_a_peer_deletes_are_all_kept() {
    let mut race = Race::new(&["two"], 0, 0);
    let block = race.rig.blocks()[0];
    race.select(ProseKey::End, 1);
    race.type_unsent("a", |race| race.bob_deletes(block, 0, 3));
    race.rig.type_text("b");
    assert_eq!(race.rig.ui.shown_text(block).as_deref(), Some("ab"));
    race.settle();
    assert_eq!(race.quarrel(), None);
    assert_eq!(race.texts(), ["ab"]);
}

/// `PROSE-UI-182`: a paste at the caret lands there, though a peer deleted
/// the text before it meanwhile.
#[test]
fn a_paste_crosses_a_deletion_of_a_peer_and_lands_whole() {
    let mut race = Race::new(&["Hello"], 0, 5);
    let block = race.rig.blocks()[0];
    race.run(&Step::Paste("P\nQ"));
    race.bob_deletes(block, 0, 4);
    race.settle();
    assert_eq!(race.quarrel(), None);
    assert_eq!(race.texts(), ["oP", "Q"]);
}

impl Race {
    fn bob_splits(&mut self, block: BlockId, at: u32) {
        self.bob(ProseCommand::SplitBlock {
            block_id: block,
            pos: Pos::<DocChar>::new(at),
        });
    }

    /// The peer presses Backspace at the start of the paragraph `index`.
    fn bob_joins(&mut self, index: usize) {
        let blocks = text_blocks(&self.bob);
        let (head, tail) = (blocks[index - 1], blocks[index]);
        let end = self.bob.text_of(&head).unwrap_or_default().chars().count();
        self.bob(ProseCommand::DeleteRange {
            anchor: (head, Pos::<DocChar>::from_usize(end)),
            focus: (tail, Pos::<DocChar>::ZERO),
        });
    }

    /// Each side reads the whole document of the other. The paragraph a side
    /// grew in an emptied cell travels with its next export
    /// (`PROSE-FEAT-490`).
    fn swap_documents(&mut self) {
        let theirs = self.bob.export_snapshot();
        let events = self.rig.logic.apply_remote_snapshot(&theirs);
        self.answer(events);
        self.bob
            .apply_remote_snapshot(&self.rig.logic.export_snapshot());
        self.answers.extend(self.rig.logic.layout_event());
        self.settle();
    }

    /// The peer's changes reach the Logic side as one, as they do when the
    /// user comes back on the network.
    fn catch_up_at_once(&mut self) {
        let mail = std::mem::take(&mut self.mail);
        let events = self.rig.logic.apply_remote_batch(&mail);
        self.answer(events);
        self.send_kept();
        self.answers.extend(self.rig.logic.layout_event());
        self.settle();
    }
}

/// `PROSE-UI-584`: a peer parts the paragraph before the caret, at the caret
/// or after it. The next letter lands beside the text the caret stood in,
/// sent before the change is heard or after.
#[test]
fn a_letter_typed_after_a_peer_parts_the_paragraph_stays_with_its_text() {
    let cases = [
        (2, 4, ["He", "llzo"]),
        (2, 5, ["He", "lloz"]),
        (2, 2, ["He", "zllo"]),
        (3, 1, ["Hzel", "lo"]),
        (0, 3, ["", "Helzlo"]),
    ];
    for (at, caret, expected) in cases {
        for late in [false, true] {
            let mut race = Race::new(&["Hello"], 0, caret);
            let block = race.rig.blocks()[0];
            if late {
                race.type_unsent("z", |race| race.bob_splits(block, at));
            } else {
                race.bob_splits(block, at);
                race.settle();
                race.rig.type_text("z");
            }
            race.settle();
            assert_eq!(race.quarrel(), None, "at {at}, caret {caret}, {late}");
            assert_eq!(race.texts(), expected, "at {at}, caret {caret}, {late}");
        }
    }
}

/// `PROSE-UI-584`: a peer joins the paragraph of the caret to the one before
/// it, and the letter stays beside its text. A caret at the end of the first
/// one stays at the seam.
#[test]
fn a_letter_typed_after_a_peer_joins_two_paragraphs_stays_with_its_text() {
    let cases = [
        (1, 1, "Hellotzwo"),
        (1, 0, "Helloztwo"),
        (1, 3, "Hellotwoz"),
        (0, 5, "Helloztwo"),
        (0, 1, "Hzellotwo"),
    ];
    for (index, caret, expected) in cases {
        for late in [false, true] {
            let mut race = Race::new(&["Hello", "two"], index, caret);
            if late {
                race.type_unsent("z", |race| race.bob_joins(1));
            } else {
                race.bob_joins(1);
                race.settle();
                race.rig.type_text("z");
            }
            race.settle();
            assert_eq!(race.quarrel(), None, "{index}, {caret}, {late}");
            assert_eq!(race.texts(), [expected], "{index}, {caret}, {late}");
        }
    }
}

/// `PROSE-UI-598`: a letter typed while the peer's join of its paragraph is
/// on its way lands in the joined text, where it was typed. The next one goes
/// on from it.
#[test]
fn a_letter_a_travelling_join_hides_comes_back_in_the_joined_text() {
    for (caret, expected) in [(0, "Helloabtwo"), (1, "Hellotabwo"), (3, "Hellotwoab")] {
        for at_once in [false, true] {
            let mut race = Race::new(&["Hello", "two"], 1, caret);
            race.bob_joins(1);
            let mail = std::mem::take(&mut race.mail);
            race.rig.type_text("a");
            race.pass();
            race.mail = mail;
            if at_once {
                race.catch_up_at_once();
            } else {
                race.settle();
            }
            // The peer reads the letter though the user types nothing more.
            assert_eq!(race.quarrel(), None, "{caret}, {at_once}");
            race.rig.type_text("b");
            race.settle();
            assert_eq!(race.quarrel(), None, "{caret}, {at_once}");
            assert_eq!(race.texts(), [expected], "{caret}, {at_once}");
            assert_eq!(text_blocks(&race.bob).len(), 1);
        }
    }
}

/// `PROSE-UI-598`: a letter in a paragraph the peer deleted goes where the
/// caret goes, and one the peer had read is not written twice.
#[test]
fn a_letter_a_peer_did_not_see_is_kept_once() {
    let mut race = Race::new(&["Hello", "two"], 1, 3);
    race.rig.type_text("s");
    race.settle();
    // The peer read "s", and joins before it reads "u".
    race.bob_joins(1);
    race.rig.type_text("u");
    race.settle();
    assert_eq!(race.quarrel(), None);
    assert_eq!(race.texts(), ["Hellotwosu"]);
    // An undo takes the letter away, on both sides.
    race.rig.key(ProseKey::Undo, false, true);
    race.settle();
    assert_eq!(race.quarrel(), None);
    assert!(!race.texts().concat().contains('u'), "{:?}", race.texts());

    let mut race = Race::new(&["Hello", "two"], 1, 3);
    let block = race.rig.blocks()[1];
    race.bob(ProseCommand::DeleteBlock { block_id: block });
    race.rig.type_text("u");
    race.settle();
    assert_eq!(race.quarrel(), None);
    assert_eq!(race.texts(), ["Hellou"]);
}

/// `PROSE-UI-584`: the two ends of a selection each follow their text, so
/// the letter that replaces it takes no other character.
#[test]
fn a_selection_follows_its_text_through_a_part_and_a_join() {
    // "ll" selected, and the peer parts before it, inside it and after it.
    for (at, expected) in [
        (1, vec!["H", "ezo"]),
        (3, vec!["Hezo"]),
        (4, vec!["Hez", "o"]),
    ] {
        let mut race = Race::new(&["Hello"], 0, 2);
        let block = race.rig.blocks()[0];
        race.select(ProseKey::Right, 2);
        race.bob_splits(block, at);
        race.settle();
        race.rig.type_text("z");
        race.settle();
        assert_eq!(race.quarrel(), None, "at {at}");
        assert_eq!(race.texts(), expected, "at {at}");
    }
    // "w" selected in the paragraph a peer joins to the first.
    let mut race = Race::new(&["Hello", "two"], 1, 1);
    race.select(ProseKey::Right, 1);
    race.bob_joins(1);
    race.settle();
    race.rig.type_text("z");
    race.settle();
    assert_eq!(race.quarrel(), None);
    assert_eq!(race.texts(), ["Hellotzo"]);
}

/// `PROSE-UI-584`: a peer joins the two paragraphs of a selection that holds
/// their edge alone, then parts them elsewhere. No text is left between the
/// two ends, so the next letter takes none away.
#[test]
fn a_selection_left_with_no_text_takes_none() {
    for late in [false, true] {
        let mut race = Race::new(&["Hello", "two"], 0, 5);
        let block = race.rig.blocks()[0];
        race.select(ProseKey::Right, 1);
        let peer = |race: &mut Race| {
            race.bob_joins(1);
            race.bob_splits(block, 2);
        };
        if late {
            race.type_unsent("z", peer);
        } else {
            peer(&mut race);
            race.settle();
            race.rig.type_text("z");
        }
        race.settle();
        assert_eq!(race.quarrel(), None, "{late}");
        assert_eq!(race.texts(), ["He", "lloztwo"], "{late}");
    }
}

/// `PROSE-UI-584`: a peer deletes the paragraph the user types in. The letter
/// on its way lands where the caret goes. It is the end of the paragraph
/// before it, or the start of the one after the first.
#[test]
fn a_letter_typed_in_a_paragraph_a_peer_deletes_is_kept() {
    for (index, expected) in [(1, ["onez", "end"]), (0, ["ztwo", "end"])] {
        for late in [false, true] {
            let mut race = Race::new(&["one", "two", "end"], index, 2);
            let block = race.rig.blocks()[index];
            // The empty paragraph a document opens on goes first, so that no
            // paragraph stands before "one".
            let blank = race.bob.root_blocks()[0];
            race.bob(ProseCommand::DeleteBlock { block_id: blank });
            race.settle();
            let gone = ProseCommand::DeleteBlock { block_id: block };
            if late {
                race.type_unsent("z", |race| race.bob(gone.clone()));
            } else {
                race.bob(gone);
                race.settle();
                race.rig.type_text("z");
            }
            race.settle();
            assert_eq!(race.quarrel(), None, "{index}, {late}");
            let logic = &race.rig.logic;
            let texts = logic.root_blocks().into_iter();
            let texts: Vec<_> = texts.filter_map(|block| logic.text_of(&block)).collect();
            assert_eq!(texts, expected, "{index}, {late}");
        }
    }
}

/// `PROSE-UI-584`: the undo of a peer that takes back a part or a join moves
/// the caret with its text too.
#[test]
fn the_caret_follows_its_text_through_the_undo_of_a_peer() {
    let mut race = Race::new(&["Hello"], 0, 4);
    let block = race.rig.blocks()[0];
    race.bob_splits(block, 2);
    race.settle();
    race.bob(ProseCommand::Undo);
    race.settle();
    race.rig.type_text("z");
    race.settle();
    assert_eq!(race.quarrel(), None);
    assert_eq!(race.texts(), ["Hellzo"]);

    let mut race = Race::new(&["Hello", "two"], 1, 1);
    race.bob_joins(1);
    race.settle();
    race.bob(ProseCommand::Undo);
    race.settle();
    race.rig.type_text("z");
    race.settle();
    assert_eq!(race.quarrel(), None);
    assert_eq!(race.texts(), ["Hello", "tzwo"]);
}

/// `PROSE-UI-584`: a peer parts a paragraph twice and types around it while
/// the user is away. The changes come as one, and the caret finds its text.
#[test]
fn the_caret_finds_its_text_after_many_changes_at_once() {
    let mut race = Race::new(&["Hello world", "end"], 0, 10);
    let block = race.rig.blocks()[0];
    race.bob_splits(block, 6);
    let second = text_blocks(&race.bob)[1];
    race.bob_types(second, 0, "my ");
    race.bob_splits(second, 5);
    race.bob_types(block, 0, "> ");
    assert_eq!(race.bob.text_of(&block).as_deref(), Some("> Hello "));
    race.catch_up_at_once();
    race.rig.type_text("z");
    race.settle();
    assert_eq!(race.quarrel(), None);
    assert_eq!(race.texts(), ["> Hello ", "my wo", "rlzd", "end"]);

    // Two joins at once, the last paragraph being the caret's.
    let mut race = Race::new(&["one", "two", "end"], 2, 2);
    race.bob_joins(2);
    race.bob_joins(1);
    race.catch_up_at_once();
    race.rig.type_text("z");
    race.settle();
    assert_eq!(race.quarrel(), None);
    assert_eq!(race.texts(), ["onetwoenzd"]);
}

fn held_by(logic: &ProseState, cell: loro::TreeID) -> Vec<BlockId> {
    let tree = crate::logic::document::blocks(logic.document());
    let held = crate::logic::document::children_of(&tree, Some(cell));
    held.into_iter().map(block_id).collect()
}

/// The text of each paragraph, one list per cell, row by row.
fn cells(race: &Race) -> Vec<Vec<String>> {
    let logic = &race.rig.logic;
    let table = crate::logic::tables::tests::the_table(logic);
    let places = [(0, 0), (0, 1), (1, 0), (1, 1)].into_iter();
    places
        .map(|(row, col)| {
            let held = held_by(logic, cell_at(logic, table, row, col)).into_iter();
            held.filter_map(|block| logic.text_of(&block)).collect()
        })
        .collect()
}

/// `PROSE-FEAT-490`: a deletion whose selection crosses the edge of a cell
/// takes the text selected and no more. Each cell keeps a paragraph, and the
/// text the selection left in one stays there.
#[test]
fn a_deletion_across_the_edge_of_a_cell_empties_no_cell_of_its_paragraph() {
    let one = |text: &str| vec![text.to_owned()];
    // Out of the first cell to the paragraph before the table, from its start
    // and from its end.
    for (typed, left) in [(0, "cell"), (4, "")] {
        for key in [ProseKey::Backspace, ProseKey::Delete] {
            let mut race = Race::in_a_table();
            for _ in 0..typed {
                race.rig.key(ProseKey::Right, false, false);
            }
            race.select(ProseKey::Left, typed + 1);
            race.rig.key(key, false, false);
            race.settle();
            assert_eq!(race.quarrel(), None, "{typed}, {key:?}");
            assert_eq!(
                cells(&race),
                [one(left), one("cell"), one("cell"), one("cell")]
            );
            assert_eq!(race.texts()[0], "Hello");
            // The next letter lands where the selection started.
            race.rig.type_text("z");
            race.settle();
            assert_eq!(race.quarrel(), None);
            assert_eq!(race.texts()[0], "Helloz");
        }
    }
    // From the last cell to the paragraph after the table, typed over.
    let mut race = Race::in_a_table();
    for _ in 0..3 {
        race.rig.key(ProseKey::Tab, false, false);
        race.settle();
    }
    race.rig.key(ProseKey::End, false, false);
    race.select(ProseKey::Right, 2);
    race.rig.type_text("z");
    race.settle();
    assert_eq!(race.quarrel(), None);
    assert_eq!(
        cells(&race),
        [one("cell"), one("cell"), one("cell"), one("cellz")]
    );
    assert_eq!(race.texts().last().map(String::as_str), Some("wo"));
}

/// `PROSE-UI-178`: a peer deletes the row or the column of the
/// caret. The caret and the letter on its way go to the cell that took the
/// place, else to the last one. With the table gone they go beside it.
#[test]
fn a_line_a_peer_deletes_sends_the_caret_to_the_cell_that_took_its_place() {
    use crate::message::LineAxis;
    let one = |text: &str| vec![text.to_owned()];
    // The caret in each cell of two rows and two columns, then the cell left
    // that takes the letter.
    let cases = [
        ((0, 0), LineAxis::Rows, 0),
        ((0, 1), LineAxis::Rows, 1),
        ((1, 1), LineAxis::Rows, 1),
        ((0, 0), LineAxis::Cols, 0),
        ((1, 0), LineAxis::Cols, 1),
        ((1, 1), LineAxis::Cols, 1),
    ];
    for ((row, col), axis, left) in cases {
        for unsent in [false, true] {
            let mut race = Race::in_a_table();
            for _ in 0..row * 2 + col {
                race.rig.key(ProseKey::Tab, false, false);
                race.settle();
            }
            let table = crate::logic::tables::tests::the_table(&race.rig.logic);
            let at = crate::logic::tables::tests::pos((row, col));
            let delete = ProseCommand::DeleteTableLines {
                table_id: block_id(table),
                start: at,
                end: at,
                axis,
            };
            if unsent {
                race.type_unsent("z", |race| race.bob(delete.clone()));
            } else {
                race.bob(delete);
                race.settle();
                race.rig.type_text("z");
            }
            race.settle();
            assert_eq!(race.quarrel(), None, "{row}, {col}, {axis:?}, {unsent}");
            let logic = &race.rig.logic;
            let grid = logic.grid_of(&table).expect("the table stays");
            let held: Vec<Vec<String>> = grid
                .reading_order()
                .map(|(_, cell)| {
                    let blocks = held_by(logic, cell).into_iter();
                    blocks.filter_map(|block| logic.text_of(&block)).collect()
                })
                .collect();
            let mut expected = vec![one("cell"), one("cell")];
            expected[left] = one("zcell");
            assert_eq!(held, expected, "{row}, {col}, {axis:?}, {unsent}");
        }
    }
    let mut race = Race::in_a_table();
    let table = crate::logic::tables::tests::the_table(&race.rig.logic);
    race.bob(ProseCommand::DeleteTable {
        table_id: block_id(table),
    });
    race.settle();
    race.rig.type_text("z");
    race.settle();
    assert_eq!(race.quarrel(), None);
    assert_eq!(race.texts(), ["Helloz", "two"]);
}

/// `PROSE-FEAT-490`: a document whose cell holds no paragraph takes letters
/// in that cell again once it opens. Two peers that open it at once agree.
#[test]
fn a_cell_that_lost_its_paragraph_takes_letters_again_at_the_opening() {
    let race = Race::in_a_table();
    let table = crate::logic::tables::tests::the_table(&race.rig.logic);
    let cell = cell_at(&race.rig.logic, table, 0, 0);
    let inside = held_by(&race.rig.logic, cell)[0];
    let doc = race.rig.logic.document();
    let tree = crate::logic::document::blocks(doc);
    crate::logic::document::hide_block(doc, &tree, &tree_id(inside)).expect("it is hidden");
    doc.commit();
    assert!(held_by(&race.rig.logic, cell).is_empty());
    let snapshot = race.rig.logic.export_snapshot();
    let [mut one, mut two] = [21, 22].map(|peer| {
        let mut state = ProseState::with_peer(ambre_core::PeerId::new(peer)).expect("a state");
        state
            .import_snapshot(&snapshot)
            .expect("the document opens");
        state
    });
    for state in [&one, &two] {
        assert_eq!(held_by(state, cell).len(), 1);
    }
    let (first, second) = (one.export_snapshot(), two.export_snapshot());
    one.apply_remote_snapshot(&second);
    two.apply_remote_snapshot(&first);
    let held = held_by(&one, cell);
    assert_eq!(held.len(), 1, "one paragraph, whoever grew it");
    assert_eq!(held_by(&two, cell), held);

    // The arrow enters the cell from the paragraph before the table.
    one.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let mut rig = Rig::new(&[]);
    rig.logic = one;
    rig.ui = ProseUiState::default();
    rig.ui
        .resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    rig.lay();
    let hello = rig.blocks()[0];
    let mut race = Race::over(rig, (hello, 5));
    race.rig.key(ProseKey::Right, false, false);
    race.rig.type_text("z");
    race.settle();
    assert_eq!(cells(&race)[0], ["z"]);
}

/// `PROSE-FEAT-490`: two people each delete one of the two paragraphs of a
/// cell. Both documents then hold the same single paragraph there.
#[test]
fn a_cell_two_people_empty_between_them_keeps_one_paragraph() {
    let mut race = Race::in_a_table();
    race.rig.key(ProseKey::Enter, false, false);
    race.settle();
    let table = crate::logic::tables::tests::the_table(&race.rig.logic);
    let cell = cell_at(&race.rig.logic, table, 0, 0);
    let mine = &mut race.rig.logic;
    let mut bob = ProseState::with_peer(ambre_core::PeerId::new(9)).expect("a document is built");
    bob.import_snapshot(&mine.export_snapshot())
        .expect("the snapshot is read");
    let [first, second] = held_by(mine, cell)[..] else {
        panic!("Enter parts the paragraph of the cell");
    };
    let sent = mine.handle_command(ProseCommand::DeleteBlock { block_id: first });
    let answered = bob.handle_command(ProseCommand::DeleteBlock { block_id: second });
    bob.apply_remote(&sent.update.expect("a change"));
    mine.apply_remote(&answered.update.expect("a change"));
    // Each repair travels with the next export of its author.
    let (one, two) = (mine.export_snapshot(), bob.export_snapshot());
    bob.apply_remote_snapshot(&one);
    mine.apply_remote_snapshot(&two);
    let held = held_by(mine, cell);
    assert_eq!(held.len(), 1);
    assert_eq!(held_by(&bob, cell), held);
}

/// One step of the race.
#[derive(Clone, Debug)]
enum Step {
    Type,
    Key(ProseKey, bool),
    Compose,
    ComposeEnd,
    Paste(&'static str),
    BobTypes(usize, u32),
    BobDeletes(usize, u32, u32),
    BobSplits(usize, u32),
    BobJoins(usize),
    BobNotes(usize, u32),
    Pass,
    Hear,
}

fn arrows() -> impl Strategy<Value = ProseKey> {
    prop::sample::select(vec![
        ProseKey::Left,
        ProseKey::Right,
        ProseKey::Up,
        ProseKey::Down,
        ProseKey::Home,
        ProseKey::End,
    ])
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => Just(Step::Type),
        5 => (arrows(), any::<bool>()).prop_map(|(key, shift)| Step::Key(key, shift)),
        3 => prop::sample::select(vec![ProseKey::Backspace, ProseKey::Delete, ProseKey::Enter])
            .prop_map(|key| Step::Key(key, false)),
        1 => Just(Step::Compose),
        1 => Just(Step::ComposeEnd),
        1 => prop::sample::select(vec!["P", "P\nQ"]).prop_map(Step::Paste),
        3 => (0_usize..6, 0_u32..8).prop_map(|(block, at)| Step::BobTypes(block, at)),
        3 => (0_usize..6, 0_u32..8, 1_u32..6)
            .prop_map(|(block, at, n)| Step::BobDeletes(block, at, n)),
        1 => (0_usize..6, 0_u32..8).prop_map(|(block, at)| Step::BobSplits(block, at)),
        1 => (0_usize..6).prop_map(Step::BobJoins),
        1 => (0_usize..6, 0_u32..8).prop_map(|(block, at)| Step::BobNotes(block, at)),
        4 => Just(Step::Pass),
        3 => Just(Step::Hear),
    ]
}

/// What happens around a user who only types.
fn around() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => Just(Step::Type),
        3 => (0_usize..3, 0_u32..8).prop_map(|(block, at)| Step::BobTypes(block, at)),
        3 => (0_usize..3, 0_u32..8, 1_u32..6)
            .prop_map(|(block, at, n)| Step::BobDeletes(block, at, n)),
        1 => (0_usize..3, 0_u32..8).prop_map(|(block, at)| Step::BobNotes(block, at)),
        1 => (0_usize..3, 0_u32..8).prop_map(|(block, at)| Step::BobSplits(block, at)),
        1 => (0_usize..3).prop_map(Step::BobJoins),
        2 => Just(Step::Pass),
        2 => Just(Step::Hear),
    ]
}

impl Race {
    /// The paragraph a step of the peer names, and its length there.
    fn aim(&self, index: usize) -> Option<(BlockId, u32)> {
        let blocks = text_blocks(&self.bob);
        let block = *blocks.get(index % blocks.len().max(1))?;
        let len = self.bob.text_of(&block)?.chars().count();
        Some((block, u32::try_from(len).expect("a short text")))
    }

    fn run(&mut self, step: &Step) {
        match step {
            Step::Type => {
                self.rig.type_text("z");
            }
            Step::Key(key, shift) => {
                self.rig.key(*key, *shift, false);
            }
            Step::Compose => {
                self.rig.input(ProseInput::Compose("n".to_owned()));
            }
            Step::ComposeEnd => {
                self.rig.input(ProseInput::ComposeEnd("m".to_owned()));
            }
            Step::Paste(text) => {
                self.rig.input(ProseInput::Paste {
                    text: (*text).to_owned(),
                    html: None,
                    rich: None,
                });
            }
            Step::BobTypes(index, at) => {
                if let Some((block, len)) = self.aim(*index) {
                    self.bob_types(block, (*at).min(len), "xy");
                }
            }
            Step::BobDeletes(index, at, n) => {
                if let Some((block, len)) = self.aim(*index) {
                    self.bob_deletes(block, (*at).min(len), (at + n).min(len));
                }
            }
            Step::BobSplits(index, at) => {
                if let Some((block, len)) = self.aim(*index) {
                    self.bob(ProseCommand::SplitBlock {
                        block_id: block,
                        pos: Pos::<DocChar>::new((*at).min(len)),
                    });
                }
            }
            Step::BobJoins(index) => {
                let blocks = text_blocks(&self.bob).len();
                if blocks > 1 {
                    self.bob_joins(1 + index % (blocks - 1));
                }
            }
            Step::BobNotes(index, at) => {
                if let Some((block, len)) = self.aim(*index) {
                    self.bob(ProseCommand::InsertFootnote {
                        block_id: block,
                        pos: Pos::<DocChar>::new((*at).min(len)),
                        note_text: "note".to_owned(),
                    });
                }
            }
            Step::Pass => self.pass(),
            Step::Hear => self.hear(),
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// `PROSE-UI-182`, `ARCH-151`: whatever the user presses and whatever the peer does
    /// meanwhile, the document refuses no key. The view, the document and the
    /// peer end on one text.
    #[test]
    fn the_view_the_document_and_the_peer_end_on_one_text(
        table in any::<bool>(),
        steps in prop::collection::vec(step(), 1..40)
    ) {
        let mut race = if table {
            Race::in_a_table()
        } else {
            Race::new(&["Hello", "two", ""], 0, 2)
        };
        for step in &steps {
            race.run(step);
        }
        race.settle();
        race.swap_documents();
        prop_assert_eq!(race.quarrel(), None);
    }

    /// `PROSE-UI-182`: a user replaces a selection by a word, while the peer
    /// types and deletes in the text that was there. Every letter of the word
    /// ends in the text, in the order it was typed.
    #[test]
    fn every_letter_typed_over_a_selection_is_kept(
        (caret, reach, down) in (0_u32..5, 1_usize..6, any::<bool>()),
        steps in prop::collection::vec(around(), 4..24)
    ) {
        let mut race = Race::new(&["hello", "two", "end"], 0, caret);
        if down {
            race.select(ProseKey::Down, 1);
        }
        race.select(ProseKey::Right, reach);
        let mut word = String::new();
        for step in &steps {
            match step {
                Step::Type => {
                    let next = char::from(b'A' + u8::try_from(word.len()).expect("a short word"));
                    word.push(next);
                    race.rig.type_text(&next.to_string());
                }
                // The peer deletes no letter of the user.
                Step::BobDeletes(index, at, n) => {
                    let Some((block, len)) = race.aim(*index) else {
                        continue;
                    };
                    let (start, end) = ((*at).min(len), (at + n).min(len));
                    let text = race.bob.text_of(&block).unwrap_or_default();
                    let reached = text.chars().skip(start as usize).take((end - start) as usize);
                    if !reached.into_iter().any(char::is_uppercase) {
                        race.bob_deletes(block, start, end);
                    }
                }
                other => race.run(other),
            }
        }
        race.settle();
        prop_assert_eq!(race.quarrel(), None);
        let mut kept: Vec<char> = race.texts().concat().chars().filter(|c| c.is_uppercase()).collect();
        // A letter the document took before it heard of a part stays in the
        // first paragraph, while the letters before it went to the second.
        if steps.iter().any(|step| matches!(step, Step::BobSplits(..))) {
            kept.sort_unstable();
        }
        prop_assert_eq!(String::from_iter(kept), word);
    }
}

/// `UNDO-007`: the undo key takes back what this user typed and leaves the
/// letter a peer typed since.
#[test]
fn an_undo_key_leaves_the_letters_of_a_peer() {
    let mut race = Race::new(&["Hello"], 0, 5);
    let block = race.rig.blocks()[0];
    race.rig.type_text("!");
    race.settle();
    race.bob_types(block, 0, "> ");
    race.settle();
    race.rig.key(ProseKey::Undo, false, true);
    race.settle();
    assert_eq!(race.texts(), ["> Hello"]);
    assert_eq!(race.quarrel(), None);
}
