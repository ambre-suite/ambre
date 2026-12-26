//! The Layout section as plain values (`TOILE-UI-575`).

use super::*;
use crate::message::Padding;
use ambre_core::{Board, Px};

const ROWS: [StaticKey<Properties>; 4] = [
    panel::LAYOUT,
    panel::LAYOUT_SIZE,
    panel::LAYOUT_ALONG,
    panel::LAYOUT_ACROSS,
];

fn frame(rule: Option<AutoLayout>) -> FrameLayout {
    FrameLayout {
        id: Id::from_text("f".to_owned()),
        rule,
    }
}

/// `TOILE-UI-575`: each seat of each row writes one field, and then the row
/// shows that seat alone as picked.
#[test]
fn a_row_shows_the_one_seat_the_frame_holds() {
    for id in ROWS {
        for &seat in seats(id) {
            let after = frame(seat.over(Some(AutoLayout::new(Direction::Horizontal))));
            if after.rule.is_none() {
                assert_eq!(seat, LayoutEdit::Direction(None));
                continue;
            }
            let picked: Vec<_> = seats(id).iter().filter(|&&s| after.holds(s)).collect();
            assert_eq!(picked, [&seat], "{id:?}");
        }
    }
    assert!(frame(None).holds(LayoutEdit::Direction(None)));
}

/// `TOILE-UI-575`: a direction gives a frame with no rule a gap and a padding
/// of 16. The other fields give it none.
#[test]
fn a_direction_alone_gives_a_rule() {
    let sixteen = Px::<Board>::new(16.0);
    let born = LayoutEdit::Direction(Some(Direction::Wrap)).over(None);
    let rule = born.expect("a direction gives a rule");
    assert_eq!(rule.direction, Direction::Wrap);
    assert_eq!(rule.gap, sixteen);
    assert_eq!(rule.padding, Padding::uniform(sixteen));
    assert_eq!(rule.sizing, Sizing::Fixed);
    assert_eq!(LayoutEdit::Gap(sixteen).over(None), None);
    assert_eq!(LayoutEdit::Direction(None).over(born), None);
}

/// `TOILE-UI-575`: a negative length and one that is no number read as none.
#[test]
fn a_length_out_of_range_reads_as_none() {
    let rule = AutoLayout::new(Direction::Horizontal);
    for bad in [-4.0, f64::NAN, f64::INFINITY] {
        let after = LayoutEdit::Gap(Px::<Board>::new(bad)).over(Some(rule));
        assert_eq!(after.map(|r| r.gap), Some(Px::<Board>::ZERO));
    }
}

/// `TOILE-UI-575`: the alignment along the direction waits while the size
/// leaves no room to share.
#[test]
fn the_alignment_waits_while_no_room_is_left() {
    let slack = |direction, sizing| {
        let rule = AutoLayout {
            sizing,
            ..AutoLayout::new(direction)
        };
        frame(Some(rule)).slack()
    };
    assert_eq!(slack(Direction::Horizontal, Sizing::Fixed), Slack::Shared);
    assert_eq!(slack(Direction::Horizontal, Sizing::Hug), Slack::None);
    assert_eq!(slack(Direction::Wrap, Sizing::Hug), Slack::Shared);
    assert_eq!(slack(Direction::Vertical, Sizing::Fill), Slack::None);
}
