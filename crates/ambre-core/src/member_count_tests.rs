use super::*;

#[test]
fn a_count_reads_from_the_store_checked_and_crosses_the_wire_bare() {
    assert_eq!(Count::<Members>::try_from(3), Ok(Count::<Members>::new(3)));
    assert_eq!(Count::<Members>::try_from(-1), Err(Refused::new(-1)));
    let past = i64::from(u32::MAX) + 1;
    let refused = Count::<Members>::try_from(past).expect_err("past 32 bits");
    assert_eq!(refused.get(), past);
    assert_eq!(
        refused.to_string(),
        "a member count of 4294967296 does not fit 32 bits"
    );
    assert_eq!(format!("{refused:?}"), "MemberCountError(4294967296)");
    assert!(Count::<Members>::new(2).is_shared());
    assert!(!Count::<Members>::ONE.is_shared());
    assert_eq!(
        serde_json::to_string(&Count::<Members>::new(7)).unwrap(),
        "7"
    );
    assert_eq!(format!("{:?}", Count::<Members>::new(7)), "MemberCount(7)");
}
