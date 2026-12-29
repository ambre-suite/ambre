//! The space two blocks leave between each other.

use super::*;
use crate::logic::layout::place::tests::text;

fn styled(style: &str, gap: SameStyleGap) -> Spaces {
    let mut block = text(1, 1);
    block.space_before = Px::<Doc>::new(4.0);
    block.space_after = Px::<Doc>::new(9.0);
    block.same_style = SameStyle::of(&StyleId::new(style.to_owned()));
    block.same_style_gap = gap;
    Spaces::of(&block)
}

/// `PROSE-UI-752`: a paragraph that asks for no space toward its style adds
/// none on that side. The neighbour keeps what it asks for, and a paragraph
/// of another style, or of no style, keeps the wider space.
#[test]
fn a_closed_gap_stands_between_neighbours_of_one_style_alone() {
    let closed = styled("list", SameStyleGap::Closed);
    let kept = styled("list", SameStyleGap::Kept);
    let body = styled("body", SameStyleGap::Closed);
    let bare = Spaces::of(&text(1, 1));
    let px = Px::<Doc>::new;
    assert_eq!(closed.gap(closed), px(0.0));
    assert_eq!(closed.gap(kept), px(4.0), "the next one keeps its own");
    assert_eq!(kept.gap(closed), px(9.0), "the one before keeps its own");
    assert_eq!(closed.gap(body), px(9.0));
    assert_eq!(body.gap(closed), px(9.0));
    assert_eq!(bare.gap(bare), px(0.0));
    assert_eq!(closed.toward(body), (px(9.0), px(4.0)));
}
