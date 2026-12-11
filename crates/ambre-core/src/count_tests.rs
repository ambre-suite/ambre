use super::{Cells, Count, NarrowCount, Recounts};

/// A test count.
enum Seen {}
impl NarrowCount for Seen {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Seen");
}

/// A test count recounted from [`Seen`].
enum Kept {}
impl NarrowCount for Kept {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Kept");
}
impl Recounts<Seen> for Kept {}

#[test]
fn a_recount_keeps_the_number_and_zero_reads_as_zero() {
    assert_eq!(Count::<Kept>::recount(Count::<Seen>::new(9)).get(), 9);
    assert!(Count::<Kept>::ZERO.is_zero());
    assert!(!Count::<Kept>::new(1).is_zero());
}

#[test]
fn a_count_holds_at_the_top_and_crosses_the_wire_bare() {
    assert_eq!(Count::<Seen>::ZERO.incremented().get(), 1);
    assert_eq!(Count::<Seen>::new(u32::MAX).incremented().get(), u32::MAX);
    assert_eq!(
        Count::<Seen>::new(2)
            .plus(Count::<Seen>::new(3))
            .to_string(),
        "5"
    );
    assert_eq!(
        Count::<Seen>::new(5).minus(Count::<Seen>::new(3)),
        Count::<Seen>::new(2)
    );
    assert_eq!(
        Count::<Seen>::new(3).minus(Count::<Seen>::new(5)),
        Count::<Seen>::ZERO
    );
    assert_eq!(Count::<Seen>::of(usize::MAX).get(), u32::MAX);
    assert_eq!(format!("{:?}", Count::<Seen>::new(4)), "Seen(4)");
    let bytes = postcard::to_allocvec(&Count::<Seen>::new(7)).expect("a count encodes");
    assert_eq!(
        bytes,
        postcard::to_allocvec(&7_u32).expect("a number encodes")
    );
}

/// The hand-written `CellCount` a `Count<Cells>` replaced: a
/// transparent `u64`, as it derived its serde.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
struct CellCount(u64);

/// The width of `Cells` is the one of the type it replaced: postcard and
/// JSON write the bytes `CellCount` wrote, and read them back.
#[test]
fn a_wide_count_writes_the_bytes_of_the_type_it_replaced() {
    for n in [0, 300, u64::from(u32::MAX) + 1, u64::MAX] {
        let count = Count::<Cells>::new(n);
        let old = CellCount(n);
        let bytes = postcard::to_allocvec(&count).expect("a count encodes");
        assert_eq!(bytes, postcard::to_allocvec(&old).expect("encodes"));
        let back: Count<Cells> = postcard::from_bytes(&bytes).expect("decodes");
        assert_eq!(back, count);
        let json = serde_json::to_string(&count).expect("a count encodes");
        assert_eq!(json, serde_json::to_string(&old).expect("encodes"));
        let back: Count<Cells> = serde_json::from_str(&json).expect("decodes");
        assert_eq!(back, count);
    }
    assert_eq!(format!("{:?}", Count::<Cells>::new(4)), "CellCount(4)");
}

#[test]
fn a_wide_count_holds_at_its_own_top_and_divides_a_sum() {
    let top = Count::<Cells>::new(u64::MAX);
    assert_eq!(top.incremented(), top);
    assert_eq!(top.plus(Count::<Cells>::new(1)), top);
    assert_eq!(Count::<Cells>::ZERO.minus(top), Count::<Cells>::ZERO);
    assert!(Count::<Cells>::ZERO.is_zero());
    assert_eq!(Count::<Cells>::of(7).get(), 7);
    assert_eq!(Count::<Cells>::saturating_from_u64(u64::MAX), top);
    assert_eq!(Count::<Seen>::saturating_from_u64(u64::MAX).get(), u32::MAX);
    assert!((Count::<Cells>::new(4).as_f64() - 4.0).abs() < f64::EPSILON);
}

#[test]
fn a_sum_of_counts_holds_at_the_top_of_its_width() {
    let seen = [3, 4].map(Count::<Seen>::new);
    assert_eq!(seen.into_iter().sum::<Count<Seen>>().get(), 7);
    let full = [u32::MAX, 1].map(Count::<Seen>::new);
    assert_eq!(full.into_iter().sum::<Count<Seen>>().get(), u32::MAX);
    let wide = [u64::MAX, 1].map(Count::<Cells>::new);
    assert_eq!(wide.into_iter().sum::<Count<Cells>>().get(), u64::MAX);
    assert_eq!(std::iter::empty().sum::<Count<Cells>>(), Count::ZERO);
}
