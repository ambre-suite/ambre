use super::*;
use ambre_core::id::{Document, Message, Segment};

/// One batch answers once per list: the last answer of the segment, and
/// the last of each thread, in their order.
#[test]
fn a_batch_keeps_the_last_answer_of_each_list() {
    let segment = Id::<Segment>::mint();
    let (first, second) = (Id::<Document>::mint(), Id::<Document>::mint());
    let root = Id::<Message>::mint();
    let list = || MurmureEvent::Messages {
        segment,
        messages: Vec::new(),
    };
    let replies = |thread: Id<Document>| MurmureEvent::ThreadMessages {
        root,
        thread,
        messages: Vec::new(),
        first_unread: None,
    };
    let kept = latest_answers(vec![
        list(),
        replies(first),
        replies(second),
        list(),
        replies(first),
    ]);
    assert_eq!(kept.len(), 3, "{kept:?}");
    assert!(matches!(&kept[0], MurmureEvent::ThreadMessages { thread, .. } if *thread == second));
    assert!(matches!(&kept[1], MurmureEvent::Messages { .. }));
    assert!(matches!(&kept[2], MurmureEvent::ThreadMessages { thread, .. } if *thread == first));
}

/// `MURMURE-909`, audit `W451`: a sign-out drops each join that waits on a
/// `meta`, so the next session answers none of them.
#[test]
fn a_sign_out_drops_each_join_that_waits_on_a_meta() {
    let mut runtime = Runtime::<()>::new();
    runtime
        .meta_asks
        .push((Id::<ambre_core::id::Call>::mint(), Id::<Channel>::mint()));
    runtime.logout();
    assert!(
        runtime.meta_asks.is_empty(),
        "a join of the earlier session waits on"
    );
}
