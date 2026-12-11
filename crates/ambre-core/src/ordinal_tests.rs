use super::{Ordinal, OrdinalKind};

/// A test ordinal.
enum Nth {}
impl OrdinalKind for Nth {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Nth");
}

#[test]
fn an_ordinal_counts_from_one_and_has_no_zero() {
    assert_eq!(Ordinal::<Nth>::new(0), None);
    assert_eq!(Ordinal::<Nth>::FIRST.get(), 1);
    assert_eq!(Ordinal::<Nth>::from_position(0), Ordinal::FIRST);
    assert_eq!(Ordinal::<Nth>::from_position(2).to_string(), "3");
    assert_eq!(Ordinal::<Nth>::from_position(2).position(), 2);
    assert_eq!(Ordinal::<Nth>::FIRST.next().get(), 2);
    assert_eq!(Ordinal::<Nth>::from_position(usize::MAX).get(), u32::MAX);
    assert_eq!(
        Ordinal::<Nth>::from_position(usize::MAX).next().get(),
        u32::MAX
    );
    assert_eq!(format!("{:?}", Ordinal::<Nth>::FIRST), "Nth(1)");
}

/// A test axis that a reader also numbers.
#[derive(PartialEq, Eq)]
enum Shelf {}
impl OrdinalKind for Shelf {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ShelfNumber");
}
impl crate::index::Axis for Shelf {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Shelf");
}

#[test]
fn an_ordinal_maps_back_to_the_position_it_numbers() {
    let third = Ordinal::<Shelf>::from_position(2);
    assert_eq!(third.index(), crate::index::Pos::<Shelf>::new(2));
    assert_eq!(Ordinal::<Shelf>::FIRST.index(), crate::index::Pos::new(0));
}

#[test]
fn a_position_numbers_as_its_bare_count_does_and_saturates_at_the_top() {
    for raw in [0, 1, 2, 41, u32::MAX - 1, u32::MAX] {
        let pos = crate::index::Pos::<Shelf>::new(raw);
        assert_eq!(
            Ordinal::<Shelf>::of_index(pos),
            Ordinal::<Shelf>::from_position(pos.to_usize())
        );
    }
    let third = crate::index::Pos::<Shelf>::new(2);
    assert_eq!(Ordinal::<Shelf>::of_index(third).index(), third);
}
