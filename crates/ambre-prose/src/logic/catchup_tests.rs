use super::*;
use crate::message::BlockId;

const A: BlockId = BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0));

fn run(at: u32, delta: i64) -> TextEdit {
    TextEdit {
        block_id: A,
        at: Pos::<DocChar>::new(at),
        delta: Delta::<DocChar>::new(delta),
    }
}

#[test]
fn a_change_the_view_did_not_draw_is_numbered_and_queued() {
    let mut sync = CatchUp::default();
    let (origin, seq, _, _) = sync.stamp(ChangeSource::Import, vec![run(0, 3)]);
    assert_eq!(origin, crate::message::ChangeOrigin::Remote);
    assert_eq!(seq, ambre_core::Seq::nth(1));
    assert_eq!(sync.rebase(run(2, 1)), Some(run(5, 1)));
}

#[test]
fn a_change_the_view_has_seen_moves_nothing() {
    let mut sync = CatchUp::default();
    sync.stamp(ChangeSource::Import, vec![run(0, 3)]);
    sync.seen = ambre_core::Seq::nth(1);
    assert_eq!(sync.rebase(run(2, 1)), Some(run(2, 1)));
}

#[test]
fn a_drawing_the_document_did_not_follow_is_taken_back() {
    let mut sync = CatchUp {
        predicting: Prediction::Text(vec![run(4, 2)]),
        ..CatchUp::default()
    };
    let (origin, seq, _, edits) = sync.stamp(ChangeSource::Command, Vec::new());
    assert_eq!(origin, crate::message::ChangeOrigin::Remote);
    assert_eq!(seq, ambre_core::Seq::nth(1));
    assert_eq!(edits, vec![run(4, -2)]);
}

/// Several people wrote the text one deletion takes, so the document reports
/// it in several runs. The view drew it all the same.
#[test]
fn a_deletion_reported_in_several_runs_is_the_one_the_view_drew() {
    let mut sync = CatchUp {
        predicting: Prediction::Text(vec![run(0, -5)]),
        ..CatchUp::default()
    };
    let runs = vec![run(0, -1), run(0, -2), run(0, -2)];
    let (origin, _, _, edits) = sync.stamp(ChangeSource::Command, runs);
    assert_eq!(origin, crate::message::ChangeOrigin::Local);
    assert_eq!(edits, vec![run(0, -5)]);
}
