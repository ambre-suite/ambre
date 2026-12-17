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

/// `CALL-178`, audit `W716`: a picture takes a texture only within the side
/// of the device and the pixel budget. A screen at 1 920 by 1 080 fits, as
/// does a camera at 1 280 by 720. A picture of no size, a side past the
/// device and an area past the budget take none.
#[test]
fn a_picture_past_the_device_or_the_budget_takes_no_texture() {
    let device = 8_192;
    assert!(fits(size(1_920, 1_080), device));
    assert!(fits(size(1_080, 1_920), device));
    assert!(fits(size(1_280, 720), device));
    assert!(!fits(size(0, 720), device));
    assert!(
        !fits(size(16_384, 2), device),
        "past the side of the device"
    );
    assert!(!fits(size(2_000, 2_000), device), "past the budget");
    assert!(!fits(size(1_920, 1_080), 1_024), "past a smaller device");
}

/// `CALL-178`: the texture of a tile grows to hold each picture within the
/// budget and never shrinks. A sender that changes its size each frame then
/// makes no texture each frame. A picture smaller than the texture covers
/// its top-left part.
#[test]
fn a_tile_texture_grows_within_the_budget_and_serves_smaller_pictures() {
    assert_eq!(texture_for(None, size(640, 360)), size(640, 360));
    let grown = texture_for(Some(size(640, 360)), size(1_280, 200));
    assert_eq!(grown, size(1_280, 360));
    let mut held = grown;
    for frame in [size(320, 180), size(1_000, 300), size(641, 361), size(2, 2)] {
        let next = texture_for(Some(held), frame);
        assert!(next.width.get() >= held.width.get() && next.height.get() >= held.height.get());
        held = next;
    }
    assert_eq!(held, size(1_280, 361), "one growth for the frames past it");
    // Past the budget the texture fits the picture alone.
    assert_eq!(
        texture_for(Some(size(1_920, 100)), size(100, 1_920)),
        size(100, 1_920)
    );
    let part = within(UvBox::WHOLE, size(320, 180), size(1_280, 360));
    assert_eq!(part.min, UvBox::WHOLE.min);
    assert_eq!((part.max.x.get(), part.max.y.get()), (0.25, 0.5));
}
