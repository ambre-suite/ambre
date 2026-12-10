use super::{Rank, RankKind};

/// A test order that starts at zero.
enum Shelf {}
impl RankKind for Shelf {
    type Repr = u32;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ShelfRank");
}

/// A test order where a negative rank comes first.
enum Queue {}
impl RankKind for Queue {
    type Repr = i64;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("QueueRank");
}

#[test]
fn a_rank_orders_by_its_number_and_zero_is_one() {
    assert_eq!(Rank::<Shelf>::FIRST, Rank::new(0));
    assert!(Rank::<Shelf>::FIRST < Rank::new(1));
    assert_eq!(Rank::<Shelf>::FIRST.next(), Rank::new(1));
    assert_eq!(Rank::<Shelf>::new(u32::MAX).next(), Rank::new(u32::MAX));
    assert!(Rank::<Queue>::new(-1) < Rank::new(0));
    assert_eq!(Rank::<Queue>::new(-7).get(), -7);
    assert_eq!(format!("{:?}", Rank::<Queue>::new(-2)), "QueueRank(-2)");
    assert_eq!(Rank::<Queue>::new(-2).to_string(), "-2");
}

#[test]
fn a_rank_from_zero_reads_back_what_a_document_stored() {
    assert_eq!(Rank::<Shelf>::new(3).to_stored(), 3);
    assert_eq!(Rank::<Shelf>::from_stored(3), Rank::new(3));
    assert_eq!(Rank::<Shelf>::from_stored(u64::MAX), Rank::new(u32::MAX));
}
