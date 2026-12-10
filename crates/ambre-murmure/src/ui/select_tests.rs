use ambre_core::id::Segment;

use super::*;
use crate::ui::list::tests::message;
use ambre_bus::{Authored, Instant};

fn list(bodies: &[&str]) -> MessageList {
    let ada = Id::<User>::mint();
    let mut list = MessageList::default();
    let messages = bodies
        .iter()
        .enumerate()
        .map(|(i, body)| message(ada, Instant::<Authored>::new(i as u64 * 60_000), body))
        .collect();
    list.absorb(Id::<Segment>::mint(), messages);
    list
}

fn spot(list: &MessageList, row: u32, byte: usize) -> Spot {
    Spot {
        row: list.keys()[Pos::<ListRow>::new(row)],
        byte: Pos::<Byte>::from_usize(byte),
    }
}

fn copy(list: &MessageList, selection: TextSelection) -> Option<String> {
    selection.copied(
        list,
        &|_| ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").ok(),
        &|ts| format!("t{}", ts.get()),
    )
}

/// A selection reads the same whichever way the drag went, and each
/// row gives the part of its body between the two ends.
#[test]
fn a_selection_reads_the_same_either_way_it_was_dragged() {
    let list = list(&["hello", "brave", "world"]);
    let keys = list.keys();
    let down = TextSelection {
        anchor: spot(&list, 0, 2),
        focus: spot(&list, 2, 3),
    };
    let up = TextSelection {
        anchor: down.focus,
        focus: down.anchor,
    };
    for selection in [down, up] {
        assert_eq!(
            selection.range_in(&keys, keys[Pos::<ListRow>::new(0)], Len::<Byte>::new(5)),
            Some(Span::<Byte>::from_usize_range(2..5))
        );
        assert_eq!(
            selection.range_in(&keys, keys[Pos::<ListRow>::new(1)], Len::<Byte>::new(5)),
            Some(Span::<Byte>::from_usize_range(0..5))
        );
        assert_eq!(
            selection.range_in(&keys, keys[Pos::<ListRow>::new(2)], Len::<Byte>::new(5)),
            Some(Span::<Byte>::from_usize_range(0..3))
        );
    }
    let none = TextSelection {
        anchor: spot(&list, 1, 2),
        focus: spot(&list, 1, 2),
    };
    assert_eq!(
        none.range_in(&keys, keys[Pos::<ListRow>::new(1)], Len::<Byte>::new(5)),
        None,
        "a collapsed one"
    );
    assert_eq!(
        none.range_in(&keys, keys[Pos::<ListRow>::new(0)], Len::<Byte>::new(5)),
        None
    );
}

/// `MURMURE-426`: a copy puts each message under its author and its
/// time, from one character to several messages.
#[test]
fn a_copy_puts_each_message_under_its_author_and_time() {
    let list = list(&["hello", "brave", "world"]);
    let one = TextSelection {
        anchor: spot(&list, 0, 1),
        focus: spot(&list, 0, 2),
    };
    assert_eq!(copy(&list, one).as_deref(), Some("Ada, t0\ne"));
    let three = TextSelection {
        anchor: spot(&list, 2, 3),
        focus: spot(&list, 0, 2),
    };
    let copied = copy(&list, three);
    assert_eq!(
        copied.as_deref(),
        Some("Ada, t0\nllo\n\nAda, t60000\nbrave\n\nAda, t120000\nwor")
    );
}

/// A deleted message, a notice and the edited mark add no text, and a
/// selection whose row left the list copies nothing.
#[test]
fn a_copy_holds_only_text_a_member_wrote() {
    let mut list = list(&["hello", "", "again"]);
    let mut edited = message(
        Id::<User>::mint(),
        Instant::<Authored>::new(200_000),
        "again",
    );
    edited.edited = crate::message::Revision::Edited;
    let mut gone = message(Id::<User>::mint(), Instant::<Authored>::new(100_000), "");
    gone.deleted = crate::message::Deletion::Deleted;
    let segment = Id::<Segment>::mint();
    list.absorb(segment, vec![gone, edited]);
    let rows = list.keys().len().get();
    let all = TextSelection {
        anchor: spot(&list, 0, 0),
        focus: spot(&list, rows - 1, 999),
    };
    let copied = copy(&list, all).unwrap_or_default();
    assert!(!copied.contains("deleted"), "{copied}");
    assert!(!copied.contains("edited"), "{copied}");
    assert!(copied.ends_with("\nagain"), "{copied}");
    let stale = TextSelection {
        anchor: Spot {
            row: RowKey::Band(Id::<Segment>::mint()),
            byte: Pos::<Byte>::ZERO,
        },
        focus: all.focus,
    };
    assert_eq!(copy(&list, stale), None);
}
