//! Shared sorts, so that the callers of one element type share one copy of
//! the sort.
//!
//! The standard sort links one copy per element type and per comparator, and
//! each closure is a comparator of its own. A copy weighs about 3.5 KB of
//! wasm, and the download of the Main instance is a budget
//! (`ambre-spec-budgets.md section 5`). A caller that sorts by one of the
//! orders below calls the function here instead of writing its own closure.

use std::cmp::Ordering;

use crate::{Entity, Id, Seq, Uuid, Wire};

/// Sorts `items` by their partial order, stable. A pair with no order, such
/// as a NaN and a number, counts as equal, so the sort keeps their order.
pub fn sort_partial<T: PartialOrd>(items: &mut [T]) {
    items.sort_by(partial_order);
}

/// The partial order of `a` and `b`, a pair with no order as equal.
fn partial_order<T: PartialOrd>(a: &T, b: &T) -> Ordering {
    a.partial_cmp(b).unwrap_or(Ordering::Equal)
}

/// Sorts `pairs` by their first member alone, stable: two pairs with an equal
/// first member keep their order.
pub fn sort_by_first<K: Ord, V>(pairs: &mut [(K, V)]) {
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
}

/// Sorts `items` by the identifier `key` gives each one, in the order of its
/// bytes, stable: two items with an equal key keep their order. The byte
/// order is the order of the hyphenated text too.
///
/// Every caller shares one copy of the sort, whatever its element type and its
/// entity: the sort runs over the bytes of the keys.
pub fn sort_by_id<T, E: Entity<Repr = Uuid>>(items: &mut [T], key: impl Fn(&T) -> Id<E>) {
    sort_keyed(items, |item| *key(item).as_bytes());
}

/// Sorts `items` by the pair `key` gives each one: a first key, then the bytes
/// of an identifier, stable. The callers of one first-key type share one copy
/// of the sort, whatever their element type and their entity.
pub fn sort_by_key_then_id<T, K: Ord, E: Entity<Repr = Uuid>>(
    items: &mut [T],
    key: impl Fn(&T) -> (K, Id<E>),
) {
    sort_keyed(items, |item| {
        let (first, id) = key(item);
        (first, *id.as_bytes())
    });
}

/// Sorts `items` by the sequence number `key` gives each one, stable: two
/// items with an equal number keep their order.
///
/// Every caller shares one copy of the sort, whatever its element type and
/// its sequence family: the sort runs over the numbers.
pub fn sort_by_seq<T, K: Wire>(items: &mut [T], key: impl Fn(&T) -> Seq<K>) {
    sort_keyed(items, |item| key(item).get());
}

/// Sorts `items` by the key `key` gives each one, stable. The callers of one
/// key type share one copy of the sort, whatever their element type.
///
/// The sort runs over the keys and their places, and the items then move to
/// their places. The keys take one allocation per call.
fn sort_keyed<T, K: Ord>(items: &mut [T], key: impl Fn(&T) -> K) {
    let mut keyed: Vec<(K, usize)> = items
        .iter()
        .enumerate()
        .map(|(place, item)| (key(item), place))
        .collect();
    // The place breaks a tie, so the unstable sort orders as a stable one.
    keyed.sort_unstable();
    let from: Vec<usize> = keyed.into_iter().map(|(_, place)| place).collect();
    // Place `i` takes the item that stood at `from[i]`. Each place before `i`
    // already holds its item. The item `from[i]` names left its place when a
    // swap filled that place, and the walk follows it to where it went.
    for (i, &first) in from.iter().enumerate() {
        let mut source = first;
        while source < i {
            // `from` is a permutation of the places, so every place is in it.
            match from.get(source) {
                Some(&next) => source = next,
                None => break,
            }
        }
        items.swap(i, source);
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "order_tests.rs"]
mod tests;
