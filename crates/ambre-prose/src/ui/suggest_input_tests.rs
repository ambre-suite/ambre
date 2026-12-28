//! The keys that delete while the user suggests changes
//! (`features/ambre-spec-prose-track-changes.md section 3`).

use super::*;
use crate::ui::annotate::AnnotationIntent;

impl Rig {
    /// A document that reads "Hello", with suggestion mode on.
    fn suggesting() -> Self {
        let mut rig = Self::new(&["Hello"]);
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

    /// The range marked as a deletion, and where the caret stands.
    fn marked(&self) -> (Vec<(u32, u32)>, u32) {
        let spans = self.logic.suggestions().into_iter().flat_map(|s| s.spans);
        let ranges = spans.map(|span| (span.start.get(), span.end.get()));
        (ranges.collect(), self.caret().offset.get())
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
    let mut rig = Rig::suggesting();
    let block = rig.logic.root_blocks()[1];
    caret_at(&mut rig, block, 0);
    for _ in 0..3 {
        rig.key(ProseKey::Delete, false, false);
        rig.settle();
    }
    assert_eq!(rig.marked(), (vec![(0, 3)], 3));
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
