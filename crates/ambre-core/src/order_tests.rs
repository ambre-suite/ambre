use super::*;

#[test]
fn a_partial_sort_orders_numbers_and_keeps_an_unordered_value_in_place() {
    let mut values = [3.0, 1.0, 2.0];
    sort_partial(&mut values);
    assert_eq!(values, [1.0, 2.0, 3.0]);
    // A NaN is equal to every value, so the stable sort leaves it first.
    let mut with_nan = [f64::NAN, 1.0];
    sort_partial(&mut with_nan);
    assert!(with_nan[0].is_nan());
}

#[test]
fn a_sort_by_first_member_is_stable() {
    let mut pairs = [(2, 'a'), (1, 'b'), (2, 'c'), (1, 'd')];
    sort_by_first(&mut pairs);
    assert_eq!(pairs, [(1, 'b'), (1, 'd'), (2, 'a'), (2, 'c')]);
}

#[test]
fn a_sort_by_id_matches_the_stable_sort_of_the_standard_library() {
    // A small generator keeps the test free of a random source.
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
    for len in 0..40 {
        let items: Vec<(u8, usize)> = (0..len)
            .map(|place| {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                // Few distinct keys, so ties are common.
                ((seed >> 61) as u8, place)
            })
            .collect();
        let key = |item: &(u8, usize)| Id::<crate::id::Document>::from_bytes([item.0; 16]);
        let mut ours = items.clone();
        sort_by_id(&mut ours, key);
        let mut std_sort = items;
        std_sort.sort_by_key(|item| *key(item).as_bytes());
        assert_eq!(ours, std_sort, "length {len}");
    }
}

#[test]
fn a_sort_by_seq_matches_the_stable_sort_of_the_standard_library() {
    let mut seed: u64 = 0xD1B5_4A32_D192_ED03;
    for len in 0..40 {
        let items: Vec<(u64, usize)> = (0..len)
            .map(|place| {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                // Few distinct numbers, so ties are common.
                (seed >> 61, place)
            })
            .collect();
        let key = |item: &(u64, usize)| Seq::<crate::Relay>::new(item.0);
        let mut ours = items.clone();
        sort_by_seq(&mut ours, key);
        let mut std_sort = items;
        std_sort.sort_by_key(|item| item.0);
        assert_eq!(ours, std_sort, "length {len}");
    }
}

#[test]
fn a_sort_by_key_then_id_matches_the_stable_sort_of_the_standard_library() {
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    for len in 0..40 {
        let items: Vec<(u8, u8, usize)> = (0..len)
            .map(|place| {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                ((seed >> 62) as u8, (seed >> 59) as u8 & 3, place)
            })
            .collect();
        let key =
            |item: &(u8, u8, usize)| (item.0, Id::<crate::id::Document>::from_bytes([item.1; 16]));
        let mut ours = items.clone();
        sort_by_key_then_id(&mut ours, key);
        let mut std_sort = items;
        std_sort.sort_by_key(|item| (item.0, [item.1; 16]));
        assert_eq!(ours, std_sort, "length {len}");
    }
}
