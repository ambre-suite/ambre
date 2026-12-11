use super::*;
use std::hash::{BuildHasher, Hasher};

/// The hash of `value` under a hasher of table seed 0 and key `key`.
fn hash_under(key: &'static SharedSeed, value: u64) -> u64 {
    let mut h = FoldHasher::with_seed(0, key);
    h.write_u64(value);
    h.finish()
}

#[test]
fn the_key_is_the_bytes_the_entropy_source_gives() {
    let a = draw_key(|b: &mut [u8]| {
        b.fill(1);
        Ok::<(), ()>(())
    });
    let b = draw_key(|b: &mut [u8]| {
        b.fill(2);
        Ok::<(), ()>(())
    });
    let a: &'static SharedSeed = Box::leak(Box::new(a));
    let b: &'static SharedSeed = Box::leak(Box::new(b));
    assert_ne!(
        hash_under(a, 42),
        hash_under(b, 42),
        "two draws of the entropy source give two keys"
    );
}

/// A test build never turns on `fixed-hash-key` (`ARCH-089`), so this
/// also fails the day one does.
#[test]
fn the_key_of_the_process_is_not_the_fixed_key() {
    assert_ne!(
        hash_under(process_key(), 42),
        hash_under(SharedSeed::global_fixed(), 42),
        "a peer knows the fixed key from the foldhash source"
    );
}

#[test]
fn a_failed_entropy_source_falls_back_without_a_panic() {
    let key = draw_key(|_: &mut [u8]| Err(()));
    let key: &'static SharedSeed = Box::leak(Box::new(key));
    assert_eq!(
        hash_under(key, 42),
        hash_under(SharedSeed::global_random(), 42),
        "the fallback is foldhash's own random key"
    );
}

#[test]
fn two_tables_iterate_in_two_orders() {
    let a = TableHasher::default();
    let b = TableHasher::default();
    assert_ne!(
        a.hash_one(42_u64),
        b.hash_one(42_u64),
        "each table takes a seed of its own"
    );
}

#[test]
fn one_table_hashes_a_key_the_same_way_twice() {
    let t = TableHasher::default();
    assert_eq!(t.hash_one(42_u64), t.hash_one(42_u64));
}
