//! The layout rule of a frame, one key per field.

use loro::{LoroDoc, LoroMap, LoroValue};

use ambre_core::crdt::CrdtName as _;
use ambre_core::{Board, Px};
use ambre_crdt::Fields;

use super::{LayoutKey, Limits, read, write};
use crate::message::{Align, AutoLayout, CrossAlign, Direction, ElementKey, Padding, Sizing};

/// The map of a frame.
fn frame() -> Fields<ElementKey> {
    let doc = LoroDoc::new();
    let map = doc.get_map("elements");
    Fields::new(map.insert_container("f", LoroMap::new()).expect("a map"))
}

/// The keys of the rule that `map` holds.
fn keys_of(map: &Fields<ElementKey>) -> Vec<LayoutKey> {
    let held = |key: &LayoutKey| map.map().get(key.as_str()).is_some();
    LayoutKey::ALL.iter().copied().filter(held).collect()
}

/// A rule at the default of each field but its direction.
fn bare(direction: Direction) -> AutoLayout {
    AutoLayout {
        direction,
        gap: Px::<Board>::ZERO,
        padding: Padding::ZERO,
        align: Align::Start,
        sizing: Sizing::Fixed,
        cross: CrossAlign::Start,
    }
}

/// `TOILE-FEAT-050`: each value of each field reads back as it was
/// written, and a field at its default holds no key.
#[test]
fn each_value_reads_back_and_a_default_holds_no_key() {
    let mut rules: Vec<AutoLayout> = [Direction::Horizontal, Direction::Vertical, Direction::Wrap]
        .map(bare)
        .to_vec();
    let base = bare(Direction::Vertical);
    for align in [Align::Center, Align::End, Align::SpaceBetween] {
        rules.push(AutoLayout { align, ..base });
    }
    for cross in [CrossAlign::Center, CrossAlign::End] {
        rules.push(AutoLayout { cross, ..base });
    }
    for sizing in [Sizing::Hug, Sizing::Fill] {
        rules.push(AutoLayout { sizing, ..base });
    }
    rules.push(AutoLayout {
        gap: Px::new(1.5),
        padding: Padding {
            left: Px::new(4.5),
            ..Padding::ZERO
        },
        ..base
    });
    for rule in rules {
        let map = frame();
        write(&map, Some(&rule)).expect("a write");
        assert_eq!(read(&map), Some(rule));
        write(&map, Some(&bare(rule.direction))).expect("a write");
        assert_eq!(keys_of(&map), [LayoutKey::Direction]);
    }
}

/// `TOILE-FEAT-132`: a stored value this build does not read shows as its
/// default, and an edit of another field leaves it as it was. A direction it
/// does not read is no rule.
#[test]
fn a_value_of_a_later_build_shows_as_the_default_and_stays() {
    let unread = [
        (LayoutKey::Gap, LoroValue::Double(f64::NAN)),
        (LayoutKey::Gap, LoroValue::Double(-4.0)),
        (LayoutKey::Padding, LoroValue::Binary(vec![1, 2].into())),
        (LayoutKey::Align, LoroValue::I64(9)),
        (LayoutKey::Cross, LoroValue::I64(-1)),
        (LayoutKey::Sizing, LoroValue::Bool(true)),
    ];
    for (key, value) in unread {
        let map = frame();
        write(&map, Some(&bare(Direction::Horizontal))).expect("a write");
        map.map()
            .insert(key.as_str(), value)
            .expect("a later build");
        assert_eq!(read(&map), Some(bare(Direction::Horizontal)), "{key:?}");
        write(&map, Some(&bare(Direction::Vertical))).expect("a write");
        assert_eq!(keys_of(&map), [LayoutKey::Direction, key]);
    }
    let map = frame();
    let direction = LayoutKey::Direction.as_str();
    map.map().insert(direction, 7).expect("a later build");
    assert_eq!(read(&map), None);
}

/// `TOILE-384`: a gap and a padding wider than the board read as wide as the
/// board. So a peer cannot push a solved box off it.
#[test]
fn a_length_wider_than_the_board_reads_as_wide_as_the_board() {
    let widest = Limits::default().clamp_coord(Px::new(f64::MAX));
    let map = frame();
    let far = AutoLayout {
        gap: Px::new(1e300),
        padding: Padding::uniform(Px::new(1e300)),
        ..bare(Direction::Horizontal)
    };
    write(&map, Some(&far)).expect("a write");
    let held = AutoLayout {
        gap: widest,
        padding: Padding::uniform(widest),
        ..far
    };
    assert_eq!(read(&map), Some(held));
}
