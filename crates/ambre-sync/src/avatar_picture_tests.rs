use super::*;

/// `PROFILE-012`: the crop keeps the centred square of the picture, whichever
/// side is the longer.
#[test]
fn a_picture_is_cropped_to_its_centred_square() {
    let px = Px::<Image>::new;
    let crop = |w, h| centred_square(px(w), px(h));
    let square = |left, top, side| Crop {
        left: px(left),
        top: px(top),
        side: px(side),
    };
    assert_eq!(crop(900, 500), square(200, 0, 500));
    assert_eq!(crop(500, 901), square(0, 200, 500));
    assert_eq!(crop(256, 256), square(0, 0, 256));
}
