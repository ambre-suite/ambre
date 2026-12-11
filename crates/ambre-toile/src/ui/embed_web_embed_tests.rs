use crate::message::{DisplayGeom, DisplayNode};
use ambre_core::id::{Document, Id};
use ambre_draw::{Rect, Size};

use super::tests::{doc_embed, viewport};
use super::{DisplayElement, ViewportTransform, visible_web_embeds};

/// A web `embed` element: the doc-embed helper with its geometry swapped, so
/// one helper covers both kinds.
fn web(id: &str, bounds: Rect, url: &str) -> DisplayElement {
    let mut e = doc_embed(id, Id::<Document>::mint(), bounds, 0.0);
    e.geom = DisplayGeom::Embed(ambre_core::Validated::<super::WebAddress>::parse(url).ok());
    e
}

fn cam() -> ViewportTransform {
    ViewportTransform {
        size: Size::new(800.0, 600.0),
        ..Default::default()
    }
}

/// `TOILE-UI-337`: the view hands the shell the web embeds and nothing
/// else. A nested document is a child view, not a frame, and the two lists
/// must not cross.
#[test]
fn only_web_embeds_are_published_for_the_shell() {
    let page = web("w", Rect::new(0.0, 0.0, 100.0, 50.0), "https://example.com");
    let nested = doc_embed(
        "s",
        Id::<Document>::mint(),
        Rect::new(0.0, 0.0, 10.0, 10.0),
        0.0,
    );
    let dv = viewport(vec![
        DisplayNode::Element(page),
        DisplayNode::Element(nested),
    ]);

    let got = visible_web_embeds(&dv, &cam(), None);
    assert_eq!(got.len(), 1, "one frame, for the one web embed");
    assert_eq!(got[0].url.as_str(), "https://example.com");
    assert_eq!(got[0].element.as_str(), "w");
}

/// `TOILE-UI-337`: a board with no web embed asks the shell for no frame at
/// all.
#[test]
fn a_board_with_no_web_embed_publishes_nothing() {
    let dv = viewport(vec![DisplayNode::Element(doc_embed(
        "s",
        Id::<Document>::mint(),
        Rect::new(0.0, 0.0, 10.0, 10.0),
        0.0,
    ))]);
    assert!(visible_web_embeds(&dv, &cam(), None).is_empty());
}

/// `TOILE-UI-413`: the browser lays the page out once, at the element's
/// world size, and the transform moves it from there. Zooming the board
/// must not reflow the page inside the frame.
#[test]
fn the_frames_layout_size_does_not_move_with_the_zoom() {
    let dv = viewport(vec![DisplayNode::Element(web(
        "w",
        Rect::new(0.0, 0.0, 100.0, 50.0),
        "https://example.com",
    ))]);
    let mut zoomed = cam();
    zoomed.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(3.0);
    let one = visible_web_embeds(&dv, &cam(), None)[0].layout_size;
    let two = visible_web_embeds(&dv, &zoomed, None)[0].layout_size;
    assert_eq!(
        one, two,
        "the page's layout size is the element's, not the camera's"
    );
    assert_eq!(one, ambre_draw::Size::new(100.0, 50.0));
    // The zoom lives in the transform instead.
    let at = visible_web_embeds(&dv, &zoomed, None)[0].to_screen;
    let far = at * ambre_draw::Point::new(100.0, 0.0);
    let near = at * ambre_draw::Point::new(0.0, 0.0);
    assert!(((far - near).hypot() - 300.0).abs() < 1e-9);
}

/// `TOILE-UI-414`: the frame goes where the element is, through the
/// camera: a rotated embed yields the box containing its quad, like a
/// nested document's.
#[test]
fn the_frame_follows_the_element_through_the_camera() {
    let dv = viewport(vec![DisplayNode::Element(web(
        "w",
        Rect::new(0.0, 0.0, 100.0, 50.0),
        "https://example.com",
    ))]);

    let mut zoomed = cam();
    zoomed.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(2.0);
    let one = visible_web_embeds(&dv, &cam(), None)[0].screen_rect;
    let two = visible_web_embeds(&dv, &zoomed, None)[0].screen_rect;
    assert!(
        (two.width() - 2.0 * one.width()).abs() < 1e-9,
        "the frame scales with the camera"
    );
}
