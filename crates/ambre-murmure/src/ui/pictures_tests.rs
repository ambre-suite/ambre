use super::*;
use crate::message::PictureFrame;
use ambre_bus::{Instant, PageLoad};
use ambre_core::Px;
use ambre_core::{Ms, TimeSpan};

fn file(c: char) -> Validated<ContentHash> {
    Validated::<ContentHash>::parse(format!("{c}{}", "0".repeat(63))).expect("a content hash")
}

fn picture(delays: &[u32], bytes: usize) -> Picture {
    Picture {
        size: ambre_core::Size::new(Px::new(1), Px::new(1)),
        frames: delays
            .iter()
            .map(|&delay| PictureFrame {
                pixels: vec![0; bytes].into(),
                delay: TimeSpan::<Ms>::new(u64::from(delay)),
            })
            .collect(),
    }
}

/// `MURMURE-136`: a paint picks the frame its clock reaches, and names
/// when the next is due. It decodes nothing: the frames are held.
#[test]
fn the_clock_picks_the_frame_and_names_the_next() {
    let gif = picture(&[100, 50, 50], 4);
    assert_eq!(
        frame_at(&gif, Instant::<PageLoad>::new(0.0), Motion::Full),
        (
            Pos::<AnimationFrame>::new(0),
            Some(Instant::<PageLoad>::new(100.0))
        )
    );
    assert_eq!(
        frame_at(&gif, Instant::<PageLoad>::new(120.0), Motion::Full),
        (
            Pos::<AnimationFrame>::new(1),
            Some(Instant::<PageLoad>::new(150.0))
        )
    );
    assert_eq!(
        frame_at(&gif, Instant::<PageLoad>::new(199.0), Motion::Full),
        (
            Pos::<AnimationFrame>::new(2),
            Some(Instant::<PageLoad>::new(200.0))
        )
    );
    assert_eq!(
        frame_at(&gif, Instant::<PageLoad>::new(230.0), Motion::Full),
        (
            Pos::<AnimationFrame>::new(0),
            Some(Instant::<PageLoad>::new(300.0))
        ),
        "it loops"
    );
}

/// `MURMURE-130`: under reduced motion an animation shows its first
/// frame, and no frame is ever due. A still image is never due either.
#[test]
fn reduced_motion_holds_the_first_frame() {
    let gif = picture(&[100, 50], 4);
    assert_eq!(
        frame_at(&gif, Instant::<PageLoad>::new(120.0), Motion::Reduced),
        (Pos::<AnimationFrame>::ZERO, None)
    );
    assert_eq!(
        frame_at(
            &picture(&[0], 4),
            Instant::<PageLoad>::new(120.0),
            Motion::Full
        ),
        (Pos::<AnimationFrame>::ZERO, None)
    );
}

/// Each frame has its own key, and each file its own.
#[test]
fn each_frame_has_its_own_key() {
    let (a, b) = (file('a'), file('b'));
    let (first, second) = (Pos::<AnimationFrame>::new(0), Pos::<AnimationFrame>::new(1));
    assert_ne!(frame_key(&a, first), frame_key(&a, second));
    assert_ne!(frame_key(&a, first), frame_key(&b, first));
    assert_eq!(frame_key(&a, second), frame_key(&a, second));
}

/// A picture is asked once, and lands only if it was asked. A failure
/// is held, so it is not asked again.
#[test]
fn a_picture_is_asked_once_and_lands_once() {
    let mut shelf = Pictures::new(Count::<Octets>::new(1024));
    shelf.begin_paint(Region::Channel);
    let (a, b) = (file('a'), file('b'));
    assert!(shelf.want(&a));
    assert!(!shelf.want(&a), "asked already");
    assert!(
        !shelf.land(b.clone(), Some(picture(&[0], 4))),
        "never asked"
    );
    assert!(shelf.land(a.clone(), Some(picture(&[0], 4))));
    assert!(shelf.get(&a).is_some());
    assert!(shelf.want(&b));
    assert!(shelf.land(b.clone(), None));
    assert!(shelf.failed(&b));
    assert!(!shelf.want(&b), "a failure is not asked again");
}

/// Past its cap the shelf drops the picture painted longest ago, never
/// one the last paint of a screen drew.
#[test]
fn past_the_cap_the_coldest_picture_goes_and_none_on_screen() {
    let mut shelf = Pictures::new(Count::<Octets>::new(10));
    let (a, b, c, d) = (file('a'), file('b'), file('c'), file('d'));
    shelf.begin_paint(Region::Channel);
    shelf.want(&a);
    shelf.land(a.clone(), Some(picture(&[0], 6)));
    shelf.begin_paint(Region::Channel);
    shelf.want(&b);
    shelf.land(b.clone(), Some(picture(&[0], 6)));
    assert!(shelf.get(&a).is_none(), "the coldest went");
    assert_eq!(shelf.bytes(), Count::<Octets>::new(6));
    shelf.want(&c);
    shelf.land(c.clone(), Some(picture(&[0], 6)));
    assert!(
        shelf.get(&b).is_some() && shelf.get(&c).is_some(),
        "both on screen"
    );
    assert!(shelf.want(&a), "a dropped picture is asked again");

    shelf.begin_paint(Region::Thread);
    shelf.want(&d);
    shelf.land(d.clone(), Some(picture(&[0], 6)));
    assert!(shelf.get(&b).is_some(), "the channel still shows it");
    assert!(shelf.get(&d).is_some());
}

/// Only the types the Logic thread decodes preview.
#[test]
fn only_a_decoded_type_previews() {
    let typed = |t: &str| previews(&MediaType::new(t.to_owned()));
    assert!(typed("image/gif") && typed(" IMAGE/PNG ") && typed("image/jpeg"));
    assert!(!typed("image/webp") && !typed("image/svg+xml") && !typed("text/html"));
}
