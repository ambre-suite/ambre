//! The caret as the view tells it: to the Logic thread, which puts a picture
//! after it, and to the peers, which draw it
//! (`1-Foundations/ambre-spec-presence.md section 4`).

use proptest::prelude::*;

use super::*;

/// The user whose caret the tests follow.
fn alice() -> ambre_core::id::Id<ambre_core::id::User> {
    ambre_core::id::Id::from_bytes([1; 16])
}

/// Alice at her view, and a peer who holds the same document.
struct Pair {
    rig: Rig,
    bob: ProseState,
    /// The presence samples Alice's session sent.
    samples: usize,
}

impl Pair {
    fn new(paragraphs: &[&str]) -> Self {
        let rig = Rig::new(paragraphs);
        let mut bob =
            ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document is built");
        bob.import_snapshot(&rig.logic.export_snapshot())
            .expect("the snapshot is read");
        Self {
            rig,
            bob,
            samples: 0,
        }
    }

    /// One frame of Alice's host: the caret is told, the commands reach her
    /// Logic side, and what it broadcasts reaches Bob.
    fn frame(&mut self) {
        loop {
            let mut sent = Vec::new();
            let _ = self.rig.ui.replay(&mut |command| {
                sent.push(command);
                SendResult::Sent
            });
            self.rig.ui.tell_caret(&mut |command| {
                sent.push(command);
                SendResult::Sent
            });
            self.rig.take_sent(sent);
            if self.rig.outbox.is_empty() {
                break;
            }
            for command in std::mem::take(&mut self.rig.outbox) {
                let outcome = self.rig.logic.handle_view_command(command);
                for event in &outcome.display {
                    self.rig.ui.apply_event(event);
                }
                // The layout leaves before the next command is taken.
                if let Some(update) = &outcome.update {
                    self.bob.apply_remote(update);
                    self.rig.lay();
                }
                if let Some(sample) = &outcome.ephemeral {
                    self.samples += 1;
                    self.bob.apply_ephemeral(alice(), sample);
                }
            }
        }
        self.rig.lay();
    }

    /// Bob types `text` at `at` of `block`, and Alice's session takes it in.
    fn bob_types(&mut self, block: BlockId, at: u32, text: &str) {
        let outcome = self.bob.handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::new(at),
            text: text.to_owned(),
        });
        let update = outcome.update.expect("an edit travels");
        for event in self.rig.logic.apply_remote(&update) {
            self.rig.ui.apply_event(&event);
        }
        self.rig.lay();
    }

    fn seen_by_bob(&self) -> Option<CursorPosition> {
        self.bob.presence_of(alice())
    }
}

/// `PROSE-174`, `PROSE-177`: a press and an arrow key each move the caret a
/// peer holds. Typed keys and Backspace move it too, and send no sample.
#[test]
fn a_moved_caret_is_told_and_a_typed_key_sends_no_sample() {
    let mut pair = Pair::new(&["Hello", "world"]);
    let [_, second] = pair.rig.blocks()[..] else {
        panic!("two paragraphs");
    };
    let at = pair.rig.point_of(second, 2);
    pair.rig.press(at, false, Instant::<PageLoad>::new(1_000.0));
    pair.rig.input(ProseInput::Release);
    pair.frame();
    assert_eq!(pair.seen_by_bob(), Some(pair.rig.caret()));
    assert_eq!(pair.rig.caret().block_id, second);
    pair.rig.key(ProseKey::Right, false, false);
    pair.frame();
    assert_eq!(pair.seen_by_bob(), Some(pair.rig.caret()));
    assert_eq!(pair.samples, 2);

    for _ in 0..5 {
        pair.rig.type_text("a");
        pair.frame();
        assert_eq!(pair.seen_by_bob(), Some(pair.rig.caret()));
    }
    pair.rig.key(ProseKey::Backspace, false, false);
    pair.frame();
    assert_eq!(pair.seen_by_bob(), Some(pair.rig.caret()));
    assert_eq!(pair.samples, 2, "the text says where the caret went");

    pair.frame();
    assert_eq!(pair.samples, 2, "a caret at rest sends nothing");
}

/// `PROSE-UI-586`: the caret of an opening reaches no peer while it stands
/// there, a peer's own typing before it included. The first letter, a key
/// that moves it, or a press on the very same place shows it.
#[test]
fn the_caret_of_an_opening_reaches_no_peer_before_the_user_takes_it_up() {
    type Act = fn(&mut Rig);
    let acts: [Act; 3] = [
        |rig| {
            rig.type_text("a");
        },
        |rig| {
            rig.key(ProseKey::Right, false, false);
        },
        |rig| {
            let first = rig.logic.root_blocks()[0];
            let at = rig.point_of(first, rig.caret().offset.get());
            rig.press(at, false, Instant::<PageLoad>::new(1_000.0));
        },
    ];
    for act in acts {
        let mut pair = Pair::new(&["Hello"]);
        let empty = pair.rig.logic.root_blocks()[0];
        let gone = pair
            .rig
            .logic
            .handle_command(ProseCommand::DeleteBlock { block_id: empty });
        pair.bob.apply_remote(&gone.update.expect("a change"));
        pair.rig.lay();
        let first = pair.rig.logic.root_blocks()[0];
        pair.rig.ui.start_caret();
        assert_eq!(pair.rig.caret().block_id, first);
        pair.frame();
        pair.frame();
        pair.bob_types(first, 0, "Oh. ");
        pair.frame();
        assert_eq!(pair.samples, 0);
        assert_eq!(pair.seen_by_bob(), None);

        act(&mut pair.rig);
        pair.frame();
        assert_eq!(pair.samples, 1);
        assert_eq!(pair.seen_by_bob(), Some(pair.rig.caret()));
    }
}

/// `PROSE-UI-566`: a page may open before the last text of the document
/// arrives. The caret of the opening stays at the start under that text, so
/// the first letters land before it. A caret the user placed there moves with
/// the text, as any other does.
#[test]
fn text_that_arrives_after_the_opening_leaves_the_caret_at_the_start() {
    let mut pair = Pair::new(&["kept"]);
    let first = pair.rig.blocks()[0];
    pair.rig.ui.cursor = None;
    pair.rig.ui.start_caret();
    let opened = pair.rig.caret();
    pair.frame();
    pair.bob_types(opened.block_id, 0, "one ");
    pair.frame();
    assert_eq!(pair.rig.caret(), opened);
    assert_eq!(pair.samples, 0, "no peer hears of it");
    pair.rig.type_text("two ");
    pair.frame();
    let text = pair
        .rig
        .logic
        .text_of(&opened.block_id)
        .expect("a paragraph");
    assert!(text.starts_with("two one "), "{text}");

    let at = pair.rig.point_of(first, 0);
    pair.rig.press(at, false, Instant::<PageLoad>::new(1_000.0));
    pair.frame();
    let placed = pair.rig.caret();
    pair.bob_types(placed.block_id, placed.offset.get(), "Oh. ");
    assert_ne!(pair.rig.caret(), placed);
}

/// `PROSE-FEAT-485`: the Logic thread knows the caret of the opening, so a
/// picture chosen from a file lands after the first paragraph.
#[test]
fn a_picture_file_lands_after_the_paragraph_of_the_opening() {
    let mut pair = Pair::new(&["Hello", "world"]);
    pair.rig.ui.start_caret();
    pair.frame();
    let first = pair.rig.logic.root_blocks()[0];
    a_picture_lands_after(&mut pair, first);
}

/// `PROSE-174`: several moves between two frames send one sample.
#[test]
fn the_moves_of_one_frame_send_one_sample() {
    let mut pair = Pair::new(&["Hello world"]);
    let first = pair.rig.blocks()[0];
    let at = pair.rig.point_of(first, 0);
    pair.rig.press(at, false, Instant::<PageLoad>::new(1_000.0));
    for _ in 0..8 {
        pair.rig.key(ProseKey::Right, false, false);
    }
    pair.frame();
    assert_eq!(pair.samples, 1);
    assert_eq!(pair.seen_by_bob(), Some(pair.rig.caret()));
}

/// `PROSE-175`: text a peer types before a caret moves the caret it draws,
/// though no sample arrives.
#[test]
fn a_peers_own_text_moves_the_caret_it_draws() {
    let mut pair = Pair::new(&["Hello"]);
    let first = pair.rig.blocks()[0];
    let at = pair.rig.point_of(first, 3);
    pair.rig.press(at, false, Instant::<PageLoad>::new(1_000.0));
    pair.frame();
    pair.bob_types(first, 0, "Oh. ");
    let seen = pair.seen_by_bob().expect("a caret");
    assert_eq!(seen.offset, Pos::<DocChar>::new(7));
    pair.frame();
    assert_eq!(pair.seen_by_bob(), Some(pair.rig.caret()));
    assert_eq!(pair.samples, 1);
}

/// `PROSE-FEAT-485`: a picture chosen from a file lands after the paragraph
/// the user pressed in.
#[test]
fn a_picture_file_lands_after_the_paragraph_pressed() {
    let mut pair = Pair::new(&["one", "two", "three"]);
    let blocks = pair.rig.blocks();
    let at = pair.rig.point_of(blocks[1], 1);
    pair.rig.press(at, false, Instant::<PageLoad>::new(1_000.0));
    pair.frame();
    a_picture_lands_after(&mut pair, blocks[1]);
}

/// Insert a picture from a file, and assert it stands after `block`.
fn a_picture_lands_after(pair: &mut Pair, block: BlockId) {
    // What the "Insert a picture" command sends: it names no place.
    pair.rig
        .logic
        .handle_command(ProseCommand::InsertImageFile {
            parent_id: None,
            after_id: None,
            data: ambre_core::Payload::new(crate::logic::tests::png(4, 4)),
            alt: ambre_core::Validated::default(),
        });
    let Some(crate::message::MediaRequest::Upload { id, .. }) =
        pair.rig.logic.take_media_requests().pop()
    else {
        panic!("one upload");
    };
    pair.rig
        .logic
        .handle_media_event(
            id,
            ambre_bus::RestEvent::MediaUploaded {
                document_id: ambre_core::id::Id::from_bytes([1; 16]),
                content_hash: crate::logic::tests::hash_of('c'),
            },
        )
        .expect("the answer is this document's");
    let roots = pair.rig.logic.root_blocks();
    let place = roots.iter().position(|root| *root == block);
    let after = place
        .and_then(|place| roots.get(place + 1))
        .and_then(|block| pair.rig.logic.block_type_of(block));
    assert_eq!(after, Some(crate::message::BlockType::Image));
}

/// One gesture of the user, or an edit of the peer.
#[derive(Clone, Debug)]
enum Step {
    Type(&'static str),
    Key(ProseKey, bool),
    Bob(u32),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        4 => prop::sample::select(vec!["a", "bc", " "]).prop_map(Step::Type),
        6 => (
            prop::sample::select(vec![
                ProseKey::Left,
                ProseKey::Right,
                ProseKey::Up,
                ProseKey::Down,
                ProseKey::Home,
                ProseKey::End,
            ]),
            any::<bool>(),
        )
            .prop_map(|(key, shift)| Step::Key(key, shift)),
        4 => prop::sample::select(vec![
            ProseKey::Backspace,
            ProseKey::Delete,
            ProseKey::Enter,
        ])
        .prop_map(|key| Step::Key(key, false)),
        2 => (0_u32..4).prop_map(Step::Bob),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// `PROSE-174`, `PROSE-175`: whatever the user does and whatever the peer
    /// types meanwhile, the peer holds the caret where the user has it.
    #[test]
    fn a_peer_holds_the_caret_where_the_user_has_it(
        steps in prop::collection::vec((step(), any::<bool>()), 1..40)
    ) {
        let mut pair = Pair::new(&["Hello world", "two", ""]);
        let first = pair.rig.blocks()[0];
        let at = pair.rig.point_of(first, 5);
        pair.rig.press(at, false, Instant::<PageLoad>::new(1_000.0));
        pair.rig.input(ProseInput::Release);
        pair.frame();
        for (step, frame) in steps {
            match step {
                Step::Type(text) => {
                    pair.rig.type_text(text);
                }
                Step::Key(key, shift) => {
                    pair.rig.key(key, shift, false);
                }
                Step::Bob(at) => {
                    let Some(block) = pair.bob.root_blocks().into_iter().next_back() else {
                        continue;
                    };
                    let len = pair.bob.text_of(&block).map_or(0, |text| text.chars().count());
                    pair.bob_types(block, at.min(len as u32), "xy");
                }
            }
            if frame {
                pair.frame();
                prop_assert_eq!(pair.seen_by_bob(), Some(pair.rig.caret()));
            }
        }
        pair.frame();
        prop_assert_eq!(pair.seen_by_bob(), Some(pair.rig.caret()));
    }
}
