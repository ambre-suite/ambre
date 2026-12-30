//! How long the name of a collaborator stands.

use super::*;
use crate::CellPos;
use ambre_core::Seq;
use ambre_core::id::{Id, User};
use ambre_core::index::Pos;

fn at(ms: f64) -> Instant<PageLoad> {
    Instant::<PageLoad>::new(ms)
}

fn cursor(user: u8, row: u32, step: u64) -> RemoteCursor {
    let user_id = Id::<User>::from_bytes([user; 16]);
    RemoteCursor {
        user_id,
        label: ambre_core::attributed_label(&user_id, None),
        at: CellPos::new(Pos::new(row), Pos::ZERO),
        step: Seq::nth(step),
    }
}

fn named(colleagues: &Colleagues) -> Vec<NameShown> {
    colleagues.iter().map(|one| one.name).collect()
}

/// `TRAME-UI-414`: the name stands three seconds after a move, then the frame
/// alone. A second move brings it back, and neither a move of the lines nor
/// the news of another collaborator does.
#[test]
fn a_name_stands_three_seconds_after_a_move() {
    let mut colleagues = Colleagues::default();
    colleagues.adopt(vec![cursor(1, 4, 0)], at(0.0));
    assert!(!colleagues.names_ended(at(2_999.0)));
    assert_eq!(named(&colleagues), [NameShown::Standing]);
    assert!(colleagues.names_ended(at(3_000.0)));
    assert!(!colleagues.names_ended(at(3_001.0)), "said once");
    // A line inserted above, and a second collaborator.
    colleagues.adopt(vec![cursor(1, 5, 0), cursor(2, 1, 0)], at(4_000.0));
    assert_eq!(named(&colleagues), [NameShown::Gone, NameShown::Standing]);
    colleagues.adopt(vec![cursor(1, 6, 1), cursor(2, 1, 0)], at(5_000.0));
    assert_eq!(
        named(&colleagues),
        [NameShown::Standing, NameShown::Standing]
    );
    assert!(colleagues.names_ended(at(7_000.0)), "the second one's");
    assert_eq!(named(&colleagues), [NameShown::Standing, NameShown::Gone]);
}
