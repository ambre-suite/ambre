use super::{Flags, FlagsKind};

#[derive(PartialEq, Eq)]
enum Keys {}
impl FlagsKind for Keys {
    type Repr = u32;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Modifiers");
    const ALL: u32 = 0b11;
}

const A: Flags<Keys> = Flags::of::<1>();
const B: Flags<Keys> = Flags::of::<{ 1 << 1 }>();
const AB: Flags<Keys> = A.with(B);

#[test]
fn the_run_time_door_refuses_a_bit_outside_all() {
    assert_eq!(Flags::<Keys>::new(0b11), Some(AB));
    assert_eq!(Flags::<Keys>::new(0b100), None);
    assert_eq!(Flags::<Keys>::ALL, AB);
    assert_eq!(Flags::<Keys>::ALL.without(A), B);
}

#[test]
fn the_set_operations_hold_in_a_const_table() {
    assert_eq!(AB.get(), 3);
    assert!(AB.contains(A) && AB.contains(B) && AB.contains(Flags::EMPTY));
    assert!(!A.contains(AB));
    assert_eq!(AB.without(A), B);
    assert!(Flags::<Keys>::EMPTY.is_empty() && !A.is_empty());
    assert_eq!(Flags::<Keys>::default(), Flags::EMPTY);
    let mut set = A;
    set.insert(B);
    assert_eq!(set, AB);
    assert!(A < B);
}

#[test]
fn a_member_constant_stands_in_a_pattern() {
    assert!(matches!(A.with(B), AB));
    assert!(!matches!(A, Flags::<Keys>::EMPTY | B));
}

#[derive(PartialEq, Eq)]
enum Wide {}
impl FlagsKind for Wide {
    type Repr = u32;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Wide");
    const ALL: u32 = (1 << 28) | 1;
}

#[test]
fn a_set_holds_a_bit_past_the_sixteenth() {
    const LOW: Flags<Wide> = Flags::of::<1>();
    const HIGH: Flags<Wide> = Flags::of::<{ 1 << 28 }>();
    let both = LOW.with(HIGH);
    assert!(both.contains(HIGH) && !LOW.contains(HIGH));
    assert_eq!(both.without(LOW), HIGH);
    assert_eq!(Flags::<Wide>::new(0b10), None);
}

#[test]
fn debug_prints_the_name_and_the_bits() {
    assert_eq!(format!("{AB:?}"), "Modifiers(3)");
}
