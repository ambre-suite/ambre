use super::*;
use crate::ui::tests::laid_out;

#[test]
fn the_run_painted_least_recently_is_the_one_dropped() {
    let (_, shaped) = laid_out(4, 5);
    let runs: Vec<(RunKey, ShapedRun)> = shaped
        .layout
        .blocks
        .iter()
        .map(|block| {
            (
                RunKey::Block(block.block_id),
                shaped.blocks[&block.block_id].clone(),
            )
        })
        .collect();
    let mut cache = RunCache::with_capacity(Count::<CachedRuns>::new(2));
    cache.draw_state(runs[0].0, &runs[0].1);
    cache.draw_state(runs[1].0, &runs[1].1);
    // Touch the first again, so the second is now the oldest.
    cache.draw_state(runs[0].0, &runs[0].1);
    cache.draw_state(runs[2].0, &runs[2].1);
    assert_eq!(cache.len(), Count::<CachedRuns>::new(2));
    assert!(cache.holds(runs[0].0, &runs[0].1));
    assert!(!cache.holds(runs[1].0, &runs[1].1));
    assert!(cache.holds(runs[2].0, &runs[2].1));
    assert_eq!(cache.built(), Count::<Builds>::new(3));
}

#[test]
fn a_run_shaped_again_is_built_again() {
    let (_, first) = laid_out(1, 5);
    let (_, second) = laid_out(1, 5);
    let key_of = |shaped: &crate::logic::layout::run::ShapedLayout| {
        let block = shaped.layout.blocks.last().expect("a block");
        (block.block_id, shaped.blocks[&block.block_id].clone())
    };
    let (id, old) = key_of(&first);
    let (_, new) = key_of(&second);
    let mut cache = RunCache::default();
    cache.draw_state(RunKey::Block(id), &old);
    cache.draw_state(RunKey::Block(id), &new);
    assert_eq!(cache.built(), Count::<Builds>::new(2));
    assert!(!cache.holds(RunKey::Block(id), &old));
}
