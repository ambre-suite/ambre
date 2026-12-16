// ambre-murmure/src/ui/sidebar/calls_tests.rs
// The faces a live call shows on the sidebar entry of the channel shown.

use super::LiveCall;
use ambre_core::id::{Id, User};

/// A call of `n` members, in their order of arrival.
fn call_of(n: usize) -> LiveCall {
    LiveCall {
        members: (0..n).map(|_| Id::<User>::mint()).collect(),
    }
}

/// A call shows the first four faces to arrive, then the count of the others. The faces and the
/// others always add up to the call (`MURMURE-690`).
#[test]
fn a_call_shows_four_faces_then_counts_the_others() {
    let crowd = call_of(10);
    let (faces, others) = crowd.faces();
    assert_eq!(faces, &crowd.members[..4]);
    assert_eq!(others.get(), 6);
    for n in 1..=4 {
        let call = call_of(n);
        let (faces, others) = call.faces();
        assert_eq!(faces.len(), n);
        assert!(others.is_zero(), "{n} in the call shows every face");
    }
}
