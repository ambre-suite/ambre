use crate::message::{ElementKind, ElementStyle, ShapeKind, Viewport};
use ambre_draw::Affine;

use super::*;
use crate::message::DisplayGeom;

fn elem(id: &str, bounds: Rect, link: Option<LinkTarget>) -> DisplayNode {
    DisplayNode::Element(DisplayElement {
        id: Id::<Element>::from_text(id.to_owned()),
        kind: ElementKind::Shape(ShapeKind::Rect),
        transform: Affine::IDENTITY,
        bounds,
        locked: crate::message::LockState::Unlocked,
        style: ElementStyle::default(),
        geom: DisplayGeom::Rect(String::new().into()),
        link,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    })
}

fn viewport(nodes: Vec<DisplayNode>) -> DisplayViewport {
    DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: Px::<Board>::new(20.0),
        ground: crate::message::BoardGround::Theme,
        viewport: Viewport::default(),
        reactions: Default::default(),
        pins: Vec::new(),
        slides: Default::default(),
        nodes,
    }
}

/// A plain click with the select tool selects; a modified one follows, and
/// so does any click once editing is off (`TOILE-112`).
#[test]
fn a_plain_click_never_follows_while_editing() {
    assert!(
        !wants_follow(ModifierKeys::NONE, PresentMode::Editing),
        "a plain click selects"
    );
    assert!(
        wants_follow(ModifierKeys::PRIMARY, PresentMode::Editing),
        "a modified click follows"
    );
    assert!(
        wants_follow(ModifierKeys::NONE, PresentMode::Presenting),
        "presentation mode follows"
    );
}

/// The three targets each mean one thing, and the frame is named rather
/// than measured.
#[test]
fn each_target_means_one_navigation() {
    let f = Id::<Element>::from_text("frame".into());
    assert_eq!(
        LinkAction::of(&LinkTarget::Frame(f.clone())),
        LinkAction::GoToFrame(f)
    );
    assert_eq!(
        LinkAction::of(&LinkTarget::Url("https://example.org/".into())),
        LinkAction::OpenUrl("https://example.org/".into())
    );
    let id = Id::<Document>::mint();
    assert_eq!(
        LinkAction::of(&LinkTarget::Document {
            document_id: id,
            doc_type: DocType::Trame,
        }),
        LinkAction::OpenDocument {
            document_id: id,
            doc_type: DocType::Trame,
        }
    );
}

/// `TOILE-UI-404`: a click resolves to the top-most linked element under
/// it, and an unlinked one over a linked one hides nothing: the walk skips
/// it.
#[test]
fn the_click_finds_the_top_most_linked_element() {
    let url = LinkTarget::Url("https://example.org/".into());
    let display = viewport(vec![
        elem(
            "under",
            Rect::new(0.0, 0.0, 100.0, 100.0),
            Some(url.clone()),
        ),
        elem("over", Rect::new(0.0, 0.0, 100.0, 100.0), None),
    ]);
    let hit = link_at(
        &display,
        Point::new(50.0, 50.0),
        crate::ui::hit::pick_floor(&crate::ui::viewport::ViewportTransform::default()),
    );
    assert_eq!(
        hit,
        Some((Id::<Element>::from_text("under".into()), url)),
        "an unlinked element on top does not swallow the link below it"
    );
    assert!(
        link_at(
            &display,
            Point::new(500.0, 500.0),
            crate::ui::hit::pick_floor(&crate::ui::viewport::ViewportTransform::default())
        )
        .is_none()
    );
}

/// A jump stays on the board; the other two leave it for the shell.
#[test]
fn only_the_outbound_halves_reach_the_shell() {
    assert_eq!(
        LinkAction::GoToFrame(Id::<Element>::from_text("f".into())).shell_nav(),
        None
    );
    assert_eq!(
        LinkAction::OpenUrl("https://example.org/".into()).shell_nav(),
        Some(ShellNav::Url("https://example.org/".into()))
    );
}

/// `TOILE-UI-405`: the badge sits just outside the element's top-right
/// corner and keeps its screen size.
#[test]
fn the_badge_sits_outside_the_top_right_corner() {
    let b = badge_rect(Rect::new(10.0, 20.0, 110.0, 120.0));
    assert_eq!(b.width(), f64::from(BADGE_SIZE.get()));
    assert_eq!(b.height(), f64::from(BADGE_SIZE.get()));
    assert!(b.x0 > 110.0, "to the right of the element");
    assert!(b.y1 < 20.0, "above the element");
}
