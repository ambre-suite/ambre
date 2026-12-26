use super::*;
use crate::message::{DisplayElement, ElementKind, ElementStyle, LockState};
use ambre_core::id::{Element, Id};
use kurbo::Rect;

/// The address that repeats the hex `digit` sixty-four times.
fn address(digit: char) -> Validated<ContentHash> {
    Validated::<ContentHash>::parse(digit.to_string().repeat(64)).expect("a hex digit")
}

/// A picture of address `digit`, drawn in a box of `w` by `h` board units.
fn picture(digit: char, w: f64, h: f64) -> DisplayNode {
    DisplayNode::Element(DisplayElement {
        id: Id::<Element>::from_text(format!("el-{digit}-{w}")),
        kind: ElementKind::Image,
        transform: Affine::IDENTITY,
        bounds: Rect::new(0.0, 0.0, w, h),
        locked: LockState::Unlocked,
        style: ElementStyle::default(),
        geom: DisplayGeom::Image(Some(address(digit))),
        link: None,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    })
}

/// Decoded pixels of `w` by `h`.
fn decoded(w: u32, h: u32) -> DecodedImage {
    DecodedImage {
        pixels: vec![0u8; (w * h * 4) as usize].into(),
        size: Size::new(Px::new(w), Px::new(h)),
    }
}

/// A store holding a thumbnail at the thumbnail edge for each digit.
fn thumbnails(digits: &str) -> Store {
    digits
        .chars()
        .map(|d| (address(d), decoded(256, 256)))
        .collect()
}

const ONE: Scale<Board, View> = Scale::<Board, View>::ONE;

/// `TOILE-IO-207`: a box on screen larger than half its thumbnail wants the
/// stored file, and a zoom that grows the box makes it so.
#[test]
fn a_picture_drawn_larger_than_its_thumbnail_is_wanted_sharp() {
    let images = thumbnails("1");
    let nodes = vec![picture('1', 300.0, 300.0)];
    assert_eq!(
        choose(&nodes, ONE, &images, &Store::default()),
        vec![address('1')]
    );
    let small = vec![picture('1', 100.0, 100.0)];
    assert_eq!(
        choose(
            &small,
            Scale::<Board, View>::positive(2.0),
            &images,
            &Store::default()
        ),
        vec![address('1')]
    );
}

/// `TOILE-IO-207`: a box no larger than half its thumbnail paints the
/// thumbnail, which already fills it on a dense screen.
#[test]
fn a_picture_drawn_at_its_thumbnail_size_is_not_wanted_sharp() {
    let images = thumbnails("1");
    let nodes = vec![picture('1', 128.0, 128.0)];
    assert!(choose(&nodes, ONE, &images, &Store::default()).is_empty());
}

/// `TOILE-IO-207`: a thumbnail under the thumbnail edge is the whole picture,
/// and a picture with no thumbnail has nothing to measure.
#[test]
fn a_picture_no_larger_than_its_thumbnail_is_never_wanted_sharp() {
    let mut images = Store::default();
    images.insert(address('1'), decoded(200, 100));
    let nodes = vec![picture('1', 2000.0, 1000.0), picture('2', 2000.0, 1000.0)];
    assert!(choose(&nodes, ONE, &images, &Store::default()).is_empty());
}

/// `TOILE-IO-209`: the full pictures of one frame fit the sharp frame budget,
/// the largest boxes first. A square at the sharp edge costs 5.3 MiB, so
/// three fit in 16 MiB and the fourth paints its thumbnail.
#[test]
fn the_sharp_pictures_of_one_frame_fit_the_budget_largest_first() {
    let images = thumbnails("1234");
    let nodes = vec![
        picture('1', 300.0, 300.0),
        picture('2', 600.0, 600.0),
        picture('3', 500.0, 500.0),
        picture('4', 400.0, 400.0),
        // The same picture twice is counted once, at its largest box.
        picture('1', 350.0, 350.0),
    ];
    let chosen = choose(&nodes, ONE, &images, &Store::default());
    assert_eq!(chosen, vec![address('2'), address('3'), address('4')]);
    let cost = chosen
        .iter()
        .filter_map(|a| images.get(a))
        .fold(Count::<Octets>::new(0), |spent, thumb| {
            spent.plus(texture_cost(thumb.size))
        });
    assert!(cost <= SHARP_FRAME_BUDGET);
}

/// `TOILE-IO-035`: the thumbnail paints until the full picture arrives, then
/// the full picture paints in its place.
#[test]
fn the_thumbnail_paints_until_the_full_picture_arrives() {
    let mut sharp = SharpPictures::default();
    let mut images = Store::default();
    sharp.thumbnail_arrived(address('1'), decoded(256, 256), &mut images);
    let nodes = vec![picture('1', 600.0, 600.0)];
    let settled = sharp.settle(&nodes, ONE, &mut images);
    assert_eq!(settled.ask, vec![address('1')]);
    sharp.asked(&settled.ask);
    assert_eq!(
        images[&address('1')].size,
        Size::new(Px::new(256), Px::new(256))
    );
    assert!(sharp.full_arrived(address('1'), decoded(1024, 1024), &mut images));
    assert_eq!(
        images[&address('1')].size,
        Size::new(Px::new(1024), Px::new(1024))
    );
}

/// `TOILE-IO-210`: a full picture the frame no longer wants gives its place
/// back to the thumbnail, and the frame paints again. Wanted once more, it is
/// asked again, and the board answers it from its cache.
#[test]
fn a_full_picture_gives_way_to_its_thumbnail_when_no_longer_wanted() {
    let mut sharp = SharpPictures::default();
    let mut images = thumbnails("1");
    let near = vec![picture('1', 600.0, 600.0)];
    let settled = sharp.settle(&near, ONE, &mut images);
    sharp.asked(&settled.ask);
    sharp.full_arrived(address('1'), decoded(1024, 1024), &mut images);
    let far = vec![picture('1', 50.0, 50.0)];
    let settled = sharp.settle(&far, ONE, &mut images);
    assert_eq!(settled.repaint, Repaint::Due);
    assert!(settled.ask.is_empty());
    assert_eq!(
        images[&address('1')].size,
        Size::new(Px::new(256), Px::new(256))
    );
    let settled = sharp.settle(&near, ONE, &mut images);
    assert_eq!(settled.ask, vec![address('1')]);
}

/// `TOILE-IO-211`: an address asked at full resolution is not asked again
/// while its answer is pending. One the board never answers stays pending,
/// so a picture it cannot serve is not asked on every frame.
#[test]
fn a_full_request_is_not_repeated_while_pending() {
    let mut sharp = SharpPictures::default();
    let mut images = thumbnails("1");
    let nodes = vec![picture('1', 600.0, 600.0)];
    let settled = sharp.settle(&nodes, ONE, &mut images);
    assert_eq!(settled.ask, vec![address('1')]);
    sharp.asked(&settled.ask);
    for _ in 0..3 {
        assert!(sharp.settle(&nodes, ONE, &mut images).ask.is_empty());
    }
}

/// A full picture that arrives after the frame stopped wanting it is
/// dropped, and the thumbnail keeps painting.
#[test]
fn a_full_picture_no_longer_wanted_on_arrival_is_dropped() {
    let mut sharp = SharpPictures::default();
    let mut images = thumbnails("1");
    let settled = sharp.settle(&[picture('1', 600.0, 600.0)], ONE, &mut images);
    sharp.asked(&settled.ask);
    sharp.settle(&[picture('1', 50.0, 50.0)], ONE, &mut images);
    assert!(!sharp.full_arrived(address('1'), decoded(1024, 1024), &mut images));
    assert_eq!(
        images[&address('1')].size,
        Size::new(Px::new(256), Px::new(256))
    );
}
