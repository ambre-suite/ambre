use super::*;
use ambre_core::{Image, Payload, Px, Size};

fn face(avatar: Id<Avatar>) -> AvatarFace {
    AvatarFace {
        avatar,
        size: Size::new(Px::<Image>::new(2), Px::<Image>::new(2)),
        pixels: Payload::new(vec![255; 16]),
    }
}

/// A face lands for its user and leaves for `None`: the user shows the
/// picture, then the initials again (`PROFILE-001`, `PROFILE-006`).
#[test]
fn a_face_lands_for_its_user_and_leaves_for_none() {
    let mut faces = Faces::default();
    let (user, other) = (Id::<User>::mint(), Id::<User>::mint());
    assert!(faces.image_of(user).is_none());
    assert!(faces.land(user, Some(face(Id::mint()))));
    assert!(faces.image_of(user).is_some());
    assert!(faces.image_of(other).is_none());
    assert!(faces.land(user, None));
    assert!(faces.image_of(user).is_none());
    assert!(!faces.land(user, None));
}

/// A new picture of the same user draws under a key of its own. The surface
/// never shows the texture of the old one for it.
#[test]
fn a_new_picture_draws_under_a_new_key() {
    let mut faces = Faces::default();
    let user = Id::<User>::mint();
    faces.land(user, Some(face(Id::mint())));
    let first = faces.image_of(user).map(|image| image.key);
    faces.land(user, Some(face(Id::mint())));
    let second = faces.image_of(user).map(|image| image.key);
    assert!(first.is_some() && second.is_some());
    assert_ne!(first, second);
}
