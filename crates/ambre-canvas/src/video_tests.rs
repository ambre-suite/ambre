use super::*;

fn size(w: u32, h: u32) -> Size<Px<Image>> {
    Size::new(Px::<Image>::new(w), Px::<Image>::new(h))
}

/// A mirrored picture swaps its left corners for its right ones, and a
/// received picture keeps its corners.
#[test]
fn a_mirrored_picture_swaps_its_left_and_right() {
    let corners = ["top left", "top right", "bottom right", "bottom left"];
    assert_eq!(Facing::AsSent.corners(corners), corners);
    assert_eq!(
        Facing::Mirrored.corners(corners),
        ["top right", "top left", "bottom left", "bottom right"]
    );
    assert_eq!(
        Facing::Mirrored.corners(Facing::Mirrored.corners(corners)),
        corners
    );
}

/// A face covers its tile. The picture fills the whole box with its aspect kept. The box
/// shows its centre part (the Murmure calls spec, the fill of a picture).
#[test]
fn a_face_covers_its_tile_and_shows_its_centre() {
    let close = |a: f32, b: f32| (a - b).abs() < 1e-6;
    let tile = Rect::new(10.0, 20.0, 170.0, 110.0);
    // A 4:3 picture in a 16:9 tile fills its width, and crops the top and the foot alike.
    let part = cover(size(640, 480), tile).expect("a part");
    assert!(
        close(part.min.x.get(), 0.0) && close(part.max.x.get(), 1.0),
        "{part:?}"
    );
    assert!(
        close(part.min.y.get(), 0.125) && close(part.max.y.get(), 0.875),
        "{part:?}"
    );
    // A tall picture fills the width of a wide tile, and crops its height.
    let tall = cover(size(90, 160), tile).expect("a part");
    assert!(close(tall.min.x.get(), 0.0) && close(tall.max.x.get(), 1.0));
    assert!(
        close(tall.min.y.get() + tall.max.y.get(), 1.0),
        "centred: {tall:?}"
    );
    // A picture of the aspect of its tile shows whole.
    assert_eq!(cover(size(1280, 720), tile), Some(UvBox::WHOLE));
    // No picture yet, or no room, fills nothing.
    assert_eq!(cover(size(0, 480), tile), None);
    assert_eq!(cover(size(640, 480), Rect::new(0.0, 0.0, 0.0, 10.0)), None);
}

/// `CALL-015`: a picture keeps its aspect inside its tile, centred on the free axis, and
/// fills the other.
#[test]
fn a_picture_keeps_its_aspect_inside_its_tile() {
    let tile = Rect::new(10.0, 20.0, 170.0, 110.0);
    // A 4:3 picture in a 16:9 tile fills its height.
    let fit = contain(size(640, 480), tile).expect("a box");
    assert!((fit.height() - 90.0).abs() < 1e-9, "{fit:?}");
    assert!((fit.width() - 120.0).abs() < 1e-9, "{fit:?}");
    assert!((fit.x0 - 30.0).abs() < 1e-9 && (fit.y0 - 20.0).abs() < 1e-9);
    // A 16:9 picture fills the whole tile.
    assert_eq!(contain(size(1280, 720), tile), Some(tile));
    // A tall picture fills the height and centres across.
    let tall = contain(size(90, 160), tile).expect("a box");
    assert!((tall.center().x - tile.center().x).abs() < 1e-9);
    assert!((tall.height() - 90.0).abs() < 1e-9);
    // No picture yet, or no room, fills nothing.
    assert_eq!(contain(size(0, 480), tile), None);
    assert_eq!(
        contain(size(640, 480), Rect::new(0.0, 0.0, 0.0, 10.0)),
        None
    );
}
