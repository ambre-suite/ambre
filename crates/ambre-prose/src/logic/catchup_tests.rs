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
