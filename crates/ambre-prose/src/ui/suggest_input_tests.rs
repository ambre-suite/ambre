//! The keys that delete while the user suggests changes
//! (`features/ambre-spec-prose-track-changes.md section 3`).

use super::*;
use crate::ui::annotate::AnnotationIntent;

impl Rig {
    /// A document that reads "Hello", with suggestion mode on.
    fn suggesting() -> Self {
        Self::suggesting_in("Hello")
    }

    /// A document that reads `text`, with suggestion mode on.
    fn suggesting_in(text: &str) -> Self {
        let mut rig = Self::new(&[text]);
        rig.logic
            .set_user_id(ambre_core::id::Id::<ambre_core::id::User>::mint());
        let command = rig
            .ui
            .take_intent(AnnotationIntent::ToggleSuggesting, Instant::new(0))
            .expect("the toggle asks for a mode");
        rig.take_sent(vec![command]);
        rig.deliver();
        rig
    }

    /// Hand the page what Bob, another member, does in the document he holds.
    fn bob(&mut self, suggests: bool, command: ProseCommand) {
        let peer = ambre_core::PeerId::new(2);
        let user = ambre_core::id::Id::<ambre_core::id::User>::mint();
        let nonce = ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]);
        let mut bob = ProseState::with_peer(peer).expect("a document is built");
        bob.import_snapshot(&self.logic.export_snapshot())
            .expect("the snapshot is read");
        bob.set_user_id(user);
        if suggests {
            let mode = crate::message::EditMode::Suggesting;
            bob.handle_command(ProseCommand::EnableTrackChanges { mode });
        }
        self.logic.admit_signer(peer, Some(user), nonce);
        let update = bob.handle_command(command).update.expect("a delta");
        for event in &self.logic.apply_remote(&update) {
            self.ui.apply_event(event);
        }
    }

    /// The range marked as a deletion, and where the caret stands.
    fn marked(&self) -> (Vec<(u32, u32)>, u32) {
        let spans = self.logic.suggestions().into_iter().flat_map(|s| s.spans);
        let ranges = spans.map(|span| (span.start.get(), span.end.get()));
        let mut ranges: Vec<_> = ranges.collect();
        ranges.sort_unstable();
        (ranges, self.caret().offset.get())
    }
}

/// `PROSE-UI-730`: Backspace marks one letter after the other, whether the
/// document answers each press or all of them at once. The caret stands
/// before the letters it marked.
#[test]
fn backspace_goes_on_through_the_text_it_marks() {
    for answered in [true, false] {
        let mut rig = Rig::suggesting();
        let block = rig.logic.root_blocks()[1];
        caret_at(&mut rig, block, 5);
        for _ in 0..3 {
            rig.key(ProseKey::Backspace, false, false);
            if answered {
                rig.settle();
            }
        }
        rig.settle();
        assert_eq!(rig.marked(), (vec![(2, 5)], 2), "answered: {answered}");
    }
}

/// `PROSE-UI-730`: Delete goes past the letter it marks, so the next press
/// marks the letter after it.
#[test]
fn delete_goes_on_through_the_text_it_marks() {
    for answered in [true, false] {
        let mut rig = Rig::suggesting();
        let block = rig.logic.root_blocks()[1];
        caret_at(&mut rig, block, 0);
        for _ in 0..3 {
            rig.key(ProseKey::Delete, false, false);
            if answered {
                rig.settle();
            }
        }
        rig.settle();
        assert_eq!(rig.marked(), (vec![(0, 3)], 3), "answered: {answered}");
    }
}

/// `PROSE-UI-730`: Backspace over a selection leaves the caret before it.
#[test]
fn backspace_over_a_selection_stops_before_it() {
    let mut rig = Rig::suggesting();
    let block = rig.logic.root_blocks()[1];
    caret_at(&mut rig, block, 2);
    for _ in 0..2 {
        rig.key(ProseKey::Right, true, false);
    }
    rig.key(ProseKey::Backspace, false, false);
    rig.settle();
    assert_eq!(rig.marked(), (vec![(2, 4)], 2));
    rig.key(ProseKey::Backspace, false, false);
    rig.settle();
    assert_eq!(rig.marked().1, 1);
}

/// `PROSE-UI-730`, `PROSE-FEAT-087`: Backspace takes the user's own letters
/// out, then marks the ones that were there before.
#[test]
fn backspace_goes_from_its_own_letters_to_the_old_ones() {
    for answered in [true, false] {
        let mut rig = Rig::suggesting();
        let block = rig.logic.root_blocks()[1];
        caret_at(&mut rig, block, 5);
        rig.type_text("ab");
        for _ in 0..4 {
            rig.key(ProseKey::Backspace, false, false);
            if answered {
                rig.settle();
            }
        }
        rig.settle();
        assert_eq!(rig.logic.text_of(&block).as_deref(), Some("Hello"));
        assert_eq!(rig.marked(), (vec![(3, 5)], 3), "answered: {answered}");
    }
}

/// `PROSE-UI-730`, `PROSE-FEAT-268`: Backspace goes over the letters another
/// member marked, and marks none of them again.
#[test]
fn backspace_goes_over_the_letters_another_member_marked() {
    for answered in [true, false] {
        let mut rig = Rig::suggesting();
        let block = rig.logic.root_blocks()[1];
        let delete = ProseCommand::DeleteText {
            block_id: block,
            range: Span::<DocChar>::new(Pos::new(3), Pos::new(5)),
        };
        rig.bob(true, delete);
        caret_at(&mut rig, block, 5);
        for _ in 0..3 {
            rig.key(ProseKey::Backspace, false, false);
            if answered {
                rig.settle();
            }
        }
        rig.settle();
        assert_eq!(rig.marked(), (vec![(2, 3), (3, 5)], 2), "{answered}");
    }
}

/// `PROSE-UI-730`, `PROSE-UI-028`: the side follows the origin of a change,
/// not its place. What a peer types at the caret goes before it, even while
/// a Backspace waits for its answer.
#[test]
fn text_a_peer_types_at_the_caret_goes_before_it() {
    for pressed in [false, true] {
        let mut rig = Rig::suggesting();
        let block = rig.logic.root_blocks()[1];
        caret_at(&mut rig, block, 5);
        let at = if pressed {
            rig.key(ProseKey::Backspace, false, false);
            4
        } else {
            5
        };
        let insert = ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::new(at),
            text: "XY".to_owned(),
        };
        rig.bob(false, insert);
        rig.settle();
        let caret = rig.caret().offset.get();
        let marks = if pressed { vec![(6, 7)] } else { vec![] };
        assert_eq!((rig.marked().0, caret), (marks, at + 2), "{pressed}");
    }
}

/// `PROSE-UI-730`: a key held down marks a word whose letters stand on both
/// sides of a page boundary.
#[test]
fn backspace_goes_on_from_one_page_to_the_page_before() {
    let mut rig = Rig::suggesting_in(&words(4000));
    let block = rig.logic.root_blocks()[1];
    let mut page_of = |offset: u32| {
        rig.ui.set_caret((block, Pos::<DocChar>::new(offset)));
        let (top, _) = rig.ui.caret_span().expect("the caret is laid out");
        rig.ui.column.doc_y_to_page(top).expect("a page").0
    };
    let first = page_of(0);
    let next = (0..4000 * 5).find(|&at| page_of(at) != first);
    let next = next.expect("the text fills a page");
    caret_at(&mut rig, block, next + 3);
    for _ in 0..8 {
        rig.key(ProseKey::Backspace, false, false);
    }
    rig.settle();
    assert_eq!(rig.marked(), (vec![(next - 5, next + 3)], next - 5));
}

/// `PROSE-UI-742`: with Ctrl, each press marks one word more, whether or not
/// the document answers between two. The caret stands past what is marked.
#[test]
fn ctrl_marks_one_word_after_the_other() {
    for answered in [true, false] {
        for (key, from, marked, caret) in [
            (ProseKey::Backspace, 13, (4, 13), 4),
            (ProseKey::Delete, 0, (0, 7), 7),
        ] {
            let mut rig = Rig::suggesting_in("one two three");
            let block = rig.logic.root_blocks()[1];
            caret_at(&mut rig, block, from);
            for _ in 0..2 {
                rig.key(key, false, true);
                if answered {
                    rig.settle();
                }
            }
            rig.settle();
            assert_eq!(rig.logic.text_of(&block).as_deref(), Some("one two three"));
            let found = rig.marked();
            let start = found.0.first().map(|range| range.0);
            let end = found.0.last().map(|range| range.1);
            assert_eq!((start, end), (Some(marked.0), Some(marked.1)));
            assert!(found.0.windows(2).all(|pair| pair[0].1 == pair[1].0));
            assert_eq!(found.1, caret, "{key:?}, answered: {answered}");
        }
    }
}

/// `PROSE-UI-742`: a word that holds letters the user
/// suggested loses them, and the letters that were there before are marked.
#[test]
fn ctrl_takes_out_its_own_letters_and_marks_the_old_ones() {
    let mut rig = Rig::suggesting();
    let block = rig.logic.root_blocks()[1];
    caret_at(&mut rig, block, 5);
    rig.type_text("ab");
    rig.settle();
    rig.key(ProseKey::Backspace, false, true);
    rig.settle();
    assert_eq!(rig.logic.text_of(&block).as_deref(), Some("Hello"));
    assert_eq!(rig.marked(), (vec![(0, 5)], 0));
}

/// `PROSE-UI-742`: a word another member marked in part is
/// marked in the rest alone, and the caret goes past the whole of it.
#[test]
fn ctrl_goes_over_the_letters_another_member_marked() {
    let mut rig = Rig::suggesting();
    let block = rig.logic.root_blocks()[1];
    let delete = ProseCommand::DeleteText {
        block_id: block,
        range: Span::<DocChar>::new(Pos::new(3), Pos::new(5)),
    };
    rig.bob(true, delete);
    caret_at(&mut rig, block, 5);
    rig.key(ProseKey::Backspace, false, true);
    rig.settle();
    assert_eq!(rig.marked(), (vec![(0, 3), (3, 5)], 0));
}

/// `PROSE-UI-742`: what a peer types at the caret goes before
/// it, while a press with Ctrl waits for its answer.
#[test]
fn text_a_peer_types_while_a_word_is_marked_goes_before_the_caret() {
    let mut rig = Rig::suggesting_in("one two");
    let block = rig.logic.root_blocks()[1];
    caret_at(&mut rig, block, 7);
    rig.key(ProseKey::Backspace, false, true);
    let insert = ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::new(4),
        text: "XY".to_owned(),
    };
    rig.bob(false, insert);
    rig.settle();
    assert_eq!(rig.marked(), (vec![(6, 9)], 6));
}
