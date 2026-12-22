use super::*;
use ambre_bus::{Consent, MemberStanding, Role};
use ambre_murmure::message::{MurmureEvent, SpaceEvent};

fn member(user: Id<User>, avatar: Option<Id<Avatar>>) -> MemberInfo {
    MemberInfo {
        user_id: user,
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").unwrap(),
        email: "ada@test.local".into(),
        role: Role::Editor,
        standing: MemberStanding::Verified,
        consent: Consent::Accepted,
        avatar,
    }
}

fn rest(evt: RestEvent) -> UiEvent {
    UiEvent::Rest { id: None, evt }
}

fn members(list: Vec<MemberInfo>) -> UiEvent {
    rest(RestEvent::DocumentMembers {
        document_id: Id::mint(),
        members: list,
    })
}

fn fetched(user: Id<User>, avatar: Id<Avatar>) -> UiEvent {
    rest(RestEvent::AvatarFetched {
        user_id: user,
        picture: Some(FetchedAvatar {
            avatar,
            bytes: ambre_core::Payload::new(vec![0xff, 0xd8]),
        }),
    })
}

/// One ledger serves every list of the page. A user listed in a document and
/// in a channel is fetched once and held once. Every application then draws
/// the same picture.
#[test]
fn a_user_listed_twice_is_fetched_once_and_held_once() {
    let (mut ledger, ada, picture) = (AvatarLedger::default(), Id::mint(), Id::mint());
    let listed = members(vec![member(ada, Some(picture))]);
    assert_eq!(ledger.absorb(&listed), [AvatarStep::Fetch(ada)]);
    let in_channel = UiEvent::Channel {
        channel_id: Id::mint(),
        event: MurmureEvent::Members {
            members: vec![member(ada, Some(picture))],
        },
    };
    assert_eq!(ledger.absorb(&in_channel), []);
    let answer = fetched(ada, picture);
    assert!(matches!(ledger.absorb(&answer)[..], [AvatarStep::Hold(user, _)] if user == ada));
    assert_eq!(ledger.absorb(&listed), []);
    assert_eq!(ledger.absorb(&in_channel), []);
}

/// The user's own picture is fetched once the session holds,
/// and fetched again once they set a new one. A peer's new id in a list is
/// fetched too.
#[test]
fn a_new_picture_is_fetched_for_the_user_and_for_a_peer() {
    let (mut ledger, me, peer) = (AvatarLedger::default(), Id::mint(), Id::mint());
    let ready = rest(RestEvent::SessionReady {
        user_id: me,
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Me").unwrap(),
        email: "me@test.local".into(),
    });
    assert_eq!(ledger.absorb(&ready), [AvatarStep::Fetch(me)]);
    let first = Id::mint();
    ledger.absorb(&fetched(me, first));
    let set = rest(RestEvent::AvatarSet {
        avatar: Some(Id::mint()),
    });
    assert_eq!(ledger.absorb(&set), [AvatarStep::Fetch(me)]);

    let old = Id::mint();
    ledger.absorb(&members(vec![member(peer, Some(old))]));
    ledger.absorb(&fetched(peer, old));
    let renewed = members(vec![member(peer, Some(Id::mint()))]);
    assert_eq!(ledger.absorb(&renewed), [AvatarStep::Fetch(peer)]);
}

/// `PROFILE-006`: a removal drops the user's own picture at once, and a list
/// that names a peer with no picture drops theirs. A user never held needs
/// no drop.
#[test]
fn a_removed_picture_shows_the_initials_again() {
    let (mut ledger, me, peer) = (AvatarLedger::default(), Id::mint(), Id::mint());
    ledger.absorb(&rest(RestEvent::SessionReady {
        user_id: me,
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Me").unwrap(),
        email: "me@test.local".into(),
    }));
    ledger.absorb(&fetched(me, Id::mint()));
    let removed = rest(RestEvent::AvatarSet { avatar: None });
    assert_eq!(ledger.absorb(&removed), [AvatarStep::Drop(me)]);

    let held = Id::mint();
    ledger.absorb(&members(vec![member(peer, Some(held))]));
    ledger.absorb(&fetched(peer, held));
    assert_eq!(
        ledger.absorb(&members(vec![member(peer, None)])),
        [AvatarStep::Drop(peer)]
    );
    assert_eq!(ledger.absorb(&members(vec![member(Id::mint(), None)])), []);
    let hidden = rest(RestEvent::AvatarFetched {
        user_id: peer,
        picture: None,
    });
    assert_eq!(ledger.absorb(&hidden), []);
}

/// A space lists its members with no id: each one never seen is fetched
/// once. A sign-out drops every held picture.
#[test]
fn a_space_member_is_fetched_once_and_a_sign_out_drops_every_picture() {
    let (mut ledger, ada) = (AvatarLedger::default(), Id::mint());
    let space = UiEvent::Space {
        space_id: Id::mint(),
        event: SpaceEvent::Members {
            members: vec![ambre_murmure::message::MemberView {
                user_id: ada,
                display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada")
                    .unwrap(),
                presence: ambre_murmure::message::Presence::Online,
            }],
        },
    };
    assert_eq!(ledger.absorb(&space), [AvatarStep::Fetch(ada)]);
    assert_eq!(ledger.absorb(&space), []);
    ledger.absorb(&fetched(ada, Id::mint()));
    assert_eq!(
        ledger.absorb(&rest(RestEvent::LoggedOut)),
        [AvatarStep::Drop(ada)]
    );
}

/// `PROFILE-006`: the face of the picture the page holds reaches the view.
/// One that lands after its picture was dropped, or after a newer one, is
/// stale and stops at the page.
#[test]
fn a_face_of_a_picture_no_longer_held_stops_at_the_page() {
    let (mut ledger, ada, first, second) =
        (AvatarLedger::default(), Id::mint(), Id::mint(), Id::mint());
    let face = |avatar: Id<Avatar>| UiEvent::Face {
        user_id: ada,
        face: Some(ambre_bus::AvatarFace {
            avatar,
            size: ambre_core::Size::new(ambre_core::Px::new(1), ambre_core::Px::new(1)),
            pixels: ambre_core::Payload::new(vec![0; 4]),
        }),
    };
    ledger.absorb(&members(vec![member(ada, Some(first))]));
    assert!(!ledger.current(&face(first)), "not held yet");
    ledger.absorb(&fetched(ada, first));
    assert!(ledger.current(&face(first)));
    ledger.absorb(&members(vec![member(ada, Some(second))]));
    ledger.absorb(&fetched(ada, second));
    assert!(!ledger.current(&face(first)), "a newer picture holds");
    assert!(ledger.current(&face(second)));
    ledger.absorb(&members(vec![member(ada, None)]));
    assert!(!ledger.current(&face(second)), "the picture was dropped");
    let dropped = UiEvent::Face {
        user_id: ada,
        face: None,
    };
    assert!(ledger.current(&dropped));
}
