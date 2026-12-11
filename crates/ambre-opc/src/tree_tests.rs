use super::*;

#[test]
fn the_node_past_the_bound_is_refused() {
    let mut budget = TreeBudget::default();
    for _ in 0..MAX_TREE_NODES.get() {
        assert_eq!(budget.node(), Ok(()));
    }
    assert_eq!(budget.node(), Err(TreeTooLarge));
}

#[test]
fn short_attributes_meet_the_bound_by_their_records() {
    let mut budget = TreeBudget::default();
    let records = MAX_ATTR_BYTES.get() / ATTR_RECORD.get();
    for _ in 0..records {
        assert_eq!(budget.attr(Count::ZERO), Ok(()));
    }
    assert_eq!(budget.attr(Count::ZERO), Err(TreeTooLarge));
}

#[test]
fn one_long_value_counts_its_bytes() {
    let mut budget = TreeBudget::default();
    assert_eq!(budget.attr(MAX_ATTR_BYTES), Err(TreeTooLarge));
    assert_eq!(budget.attr(Count::new(1024)), Ok(()));
}
