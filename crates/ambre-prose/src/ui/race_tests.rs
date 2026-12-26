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
            for (row, col) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let cell = cell_at(logic, tree_id(block), row, col);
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
                self.bob.apply_remote(update);
            }
            self.answer(outcome.display);
        }
        for update in std::mem::take(&mut self.mail) {
            let events = self.rig.logic.apply_remote(&update);
            self.answer(events);
        }
        self.answers.extend(self.rig.logic.layout_event());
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
        let waiting = std::mem::take(&mut self.rig.outbox);
        peer(self);
        self.pass();
        self.hear();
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
        let kept: String = race.texts().concat().chars().filter(|c| c.is_uppercase()).collect();
        prop_assert_eq!(kept, word);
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
