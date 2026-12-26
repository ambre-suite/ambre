use super::*;
use crate::message::{
    DisplayElement, DisplayGeom, ElementKind, ElementStyle, Reactions, ShapeKind, Viewport,
    VoteTotal,
};
use ambre_canvas::theme::LIGHT;
use ambre_core::id::{Element, Id};
use ambre_core::{Board, Px};
use ambre_draw::testing::{DrawOp, RecordingSurface};
use std::collections::BTreeMap;

fn elem(id: &str, bounds: Rect) -> DisplayNode {
    DisplayNode::Element(DisplayElement {
        id: Id::<Element>::from_text(id.to_owned()),
        kind: ElementKind::Shape(ShapeKind::Rect),
        transform: Affine::IDENTITY,
        bounds,
        locked: crate::message::LockState::Unlocked,
        style: ElementStyle::default(),
        geom: DisplayGeom::Rect(String::new().into()),
        link: None,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    })
}

fn vp_with(
    nodes: Vec<DisplayNode>,
    reactions: BTreeMap<Id<Element>, ReactionCounts>,
) -> DisplayViewport {
    DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: Px::<Board>::new(20.0),
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions,
        viewport: Viewport::default(),
        nodes,
    }
}

/// What the badges of `vp` draw through `cam`.
fn drawn(vp: &DisplayViewport, cam: &ViewportTransform) -> Vec<DrawOp> {
    let mut font_cx = FontContext::new();
    let mut text_cache = TextCache::new();
    let mut surface = RecordingSurface::new();
    paint_reactions(&mut surface, vp, cam, &mut font_cx, &mut text_cache, &LIGHT);
    surface.ops().to_vec()
}

/// Paint `vp` through `cam` and return the screen box of every pill, in
/// paint order. A pill is the one path stroked in the header border.
fn pills(vp: &DisplayViewport, cam: &ViewportTransform) -> Vec<Rect> {
    drawn(vp, cam)
        .iter()
        .filter_map(|op| match op {
            DrawOp::StrokePath { color, bounds, .. } if *color == Some(LIGHT.header_border) => {
                Some(*bounds)
            }
            _ => None,
        })
        .collect()
}

fn counts(emoji: &[(&str, u32)], vote_total: i64, vote_count: u32) -> ReactionCounts {
    ReactionCounts {
        emoji: emoji
            .iter()
            .map(|(e, n)| (ambre_bus::Emoji::from(*e), Count::<Reactions>::new(*n)))
            .collect(),
        vote_total: VoteTotal::new(vote_total),
        vote_count: Count::<Votes>::new(vote_count),
        own_vote: Voted::No,
    }
}

/// `TOILE-UI-302`: of a counted and an uncounted element, only the counted
/// one paints a chip. Exactly one pill is painted, and it sits under the
/// counted element.
#[test]
fn chip_row_paints_only_counted_elements() {
    let a = Rect::new(0.0, 0.0, 40.0, 40.0);
    let mut reactions = BTreeMap::new();
    reactions.insert(
        Id::<Element>::from_text("a".into()),
        counts(&[("x", 2)], 0, 0),
    );
    let vp = vp_with(
        vec![elem("a", a), elem("b", Rect::new(80.0, 0.0, 120.0, 40.0))],
        reactions,
    );
    let cam = ViewportTransform::new(ambre_draw::Size::new(200.0, 200.0));

    let pills = pills(&vp, &cam);
    let a_on_screen = rect_to_screen(a, &cam.world_to_screen());
    assert_eq!(pills.len(), 1, "one chip, for the counted element");
    assert!(
        (pills[0].x0 - a_on_screen.x0).abs() < 1.0 && pills[0].y0 > a_on_screen.y1,
        "the chip sits under the counted element: {pills:?}"
    );
}

/// `TOILE-UI-080`: the same count paints the same pills at 1x and at 4x.
/// Only where the row starts follows the zoom.
#[test]
fn a_badge_keeps_one_screen_size_through_the_zoom() {
    let mut reactions = BTreeMap::new();
    reactions.insert(
        Id::<Element>::from_text("a".into()),
        counts(&[("x", 2)], 1, 1),
    );
    let vp = vp_with(vec![elem("a", Rect::new(0.0, 0.0, 40.0, 40.0))], reactions);
    let near = ViewportTransform::new(ambre_draw::Size::new(800.0, 800.0));
    let far = ViewportTransform {
        zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(4.0),
        ..near
    };

    let (at_1x, at_4x) = (pills(&vp, &near), pills(&vp, &far));
    assert_eq!(at_1x.len(), 2);
    assert_eq!(at_4x.len(), 2);
    for (one, four) in at_1x.iter().zip(&at_4x) {
        assert!(
            (one.width() - four.width()).abs() < 1e-6
                && (one.height() - four.height()).abs() < 1e-6,
            "one size at both zooms: {one:?} against {four:?}"
        );
    }
    assert_ne!(at_1x[0].y0, at_4x[0].y0, "the row follows the element");
}

/// `TOILE-UI-304`: votes collapse into one trailing chip after the emoji
/// chips. It shows the number of voters, whatever weight an entry claims, and
/// takes the accent when the vote of the user is in it.
#[test]
fn votes_collapse_into_one_trailing_chip() {
    let mut reactions = BTreeMap::new();
    reactions.insert(
        Id::<Element>::from_text("a".into()),
        counts(&[("x", 1), ("y", 2)], -2, 3),
    );
    let vp = vp_with(vec![elem("a", Rect::new(0.0, 0.0, 40.0, 40.0))], reactions);
    let pills = pills(
        &vp,
        &ViewportTransform::new(ambre_draw::Size::new(400.0, 400.0)),
    );

    assert_eq!(pills.len(), 3, "two emoji chips and one vote chip");
    assert!(
        pills.windows(2).all(|w| w[0].x1 < w[1].x0),
        "left to right, the vote chip last: {pills:?}"
    );
    let edges = |voted| {
        let mut votes = counts(&[], 900, 3);
        votes.own_vote = voted;
        let of = BTreeMap::from([(Id::<Element>::from_text("a".into()), votes)]);
        let vp = vp_with(vec![elem("a", Rect::new(0.0, 0.0, 40.0, 40.0))], of);
        let cam = ViewportTransform::new(ambre_draw::Size::new(400.0, 400.0));
        let ops = drawn(&vp, &cam);
        let edge = ops.iter().find_map(|op| match op {
            DrawOp::StrokePath { color, .. } => *color,
            _ => None,
        });
        assert_eq!(
            ops.iter()
                .filter(|op| matches!(op, DrawOp::FillPath { .. }))
                .count(),
            2,
            "the pill and the arrow"
        );
        edge
    };
    assert_eq!(edges(Voted::No), Some(LIGHT.header_border));
    assert_eq!(edges(Voted::Yes), Some(LIGHT.selection));
}

/// No reactions -> no draw ops at all (cheap early out).
#[test]
fn empty_reactions_paint_nothing() {
    let mut font_cx = FontContext::new();
    let mut text_cache = TextCache::new();
    let mut surface = RecordingSurface::new();
    let vp = vp_with(
        vec![elem("a", Rect::new(0.0, 0.0, 40.0, 40.0))],
        BTreeMap::new(),
    );
    let cam = ViewportTransform::new(ambre_draw::Size::new(200.0, 200.0));
    paint_reactions(
        &mut surface,
        &vp,
        &cam,
        &mut font_cx,
        &mut text_cache,
        &LIGHT,
    );
    assert!(surface.ops().is_empty());
}
