use super::*;

fn fed(nums: &[f64]) -> f64 {
    let mut sum = ExactSum::default();
    for x in nums {
        sum.add(*x);
    }
    sum.total()
}

/// `PIVOT-002`: a group of a pivot table sums as `SUM` does.
#[test]
fn a_sum_fed_one_by_one_is_the_sum_of_all() {
    for nums in [
        &[][..],
        &[0.1; 10],
        &[1e16, 1.0, -1e16],
        &[1.0, 1e100, 1.0, -1e100],
        &[f64::MAX, f64::MAX, -f64::MAX],
        &[3.0, f64::MAX, f64::MAX],
    ] {
        assert_eq!(
            fed(nums).to_bits(),
            exact_sum(nums.iter().copied()).to_bits()
        );
    }
    assert_eq!(fed(&[1.0, f64::INFINITY]), f64::INFINITY);
    assert!(fed(&[f64::NEG_INFINITY, f64::INFINITY]).is_nan());
}

// `proptest` does not build for wasm.
#[cfg(not(target_arch = "wasm32"))]
proptest::proptest! {
    #[test]
    fn no_order_of_the_terms_changes_the_sum(
        mut nums in proptest::collection::vec(-1e300..1e300_f64, 0..50)
    ) {
        let one = fed(&nums);
        proptest::prop_assert_eq!(one.to_bits(), exact_sum(nums.iter().copied()).to_bits());
        nums.reverse();
        proptest::prop_assert_eq!(one.to_bits(), fed(&nums).to_bits());
    }
}
