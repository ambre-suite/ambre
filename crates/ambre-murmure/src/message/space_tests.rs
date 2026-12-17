use super::*;
use crate::message::Presence;
use ambre_core::id::Space;
use std::collections::HashMap;

fn member(user: Id<User>, name: &str) -> MemberView {
    MemberView {
        user_id: user,
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse(name)
            .expect("a name"),
        presence: Presence::Online,
    }
}

/// `MURMURE-888`: two spaces list one user under two names. The space of
/// the shown channel names them. With no such space, the space of the
/// lowest identifier does, whatever order the map keeps.
#[test]
fn a_name_is_read_in_the_space_of_the_channel_first() {
    let user = Id::<User>::mint();
    let (one, two) = (Id::<Space>::mint(), Id::<Space>::mint());
    let (low, high) = if one.as_bytes() < two.as_bytes() {
        (one, two)
    } else {
        (two, one)
    };
    let spaces = HashMap::from([
        (low, vec![member(user, "Low")]),
        (high, vec![member(user, "High")]),
    ]);
    let named = |first| name_in(&spaces, first, user).map(|n| n.as_str().to_owned());
    assert_eq!(named(Some(high)).as_deref(), Some("High"));
    assert_eq!(named(Some(low)).as_deref(), Some("Low"));
    assert_eq!(named(None).as_deref(), Some("Low"));
    assert_eq!(named(Some(Id::<Space>::mint())).as_deref(), Some("Low"));
    assert_eq!(name_in(&spaces, None, Id::<User>::mint()), None);
}

/// `MURMURE-896`: Mallory takes the name of Alice in one space, and with
/// another letter case in a second. Each shows the handle beside the name,
/// so neither passes for the other. A name no other member holds stays bare.
#[test]
fn a_name_another_member_holds_shows_the_handle_beside_it() {
    let (alice, mallory, bob) = (Id::<User>::mint(), Id::<User>::mint(), Id::<User>::mint());
    let (one, two) = (Id::<Space>::mint(), Id::<Space>::mint());
    let spaces = HashMap::from([
        (one, vec![member(alice, "Alice"), member(bob, "Bob")]),
        (two, vec![member(mallory, "aLICE")]),
    ]);
    let shown = |user| {
        shown_name_in(&spaces, Some(one), user)
            .map(|n| n.as_str().to_owned())
            .expect("a member")
    };
    let labelled = |user, name| {
        ambre_core::attributed_label(
            &user,
            Some(&ambre_core::Validated::<ambre_core::DisplayName>::parse(name).expect("a name")),
        )
        .as_str()
        .to_owned()
    };
    assert_eq!(shown(alice), labelled(alice, "Alice"));
    assert_eq!(shown(mallory), labelled(mallory, "aLICE"));
    assert_ne!(shown(alice), shown(mallory));
    assert_eq!(shown(bob), "Bob");
    assert_eq!(shown_name_in(&spaces, None, Id::<User>::mint()), None);
}

/// `MURMURE-900`: a member may take the name of the keyword, in any letter
/// case. The name then shows the handle beside it, as a shared name does.
#[test]
fn a_member_named_as_the_keyword_shows_the_handle() {
    let posing = Id::<User>::mint();
    let space = Id::<Space>::mint();
    let spaces = HashMap::from([(space, vec![member(posing, "CHANNEL")])]);
    let shown = shown_name_in(&spaces, Some(space), posing).expect("a member");
    let label = ambre_core::attributed_label(
        &posing,
        Some(&ambre_core::Validated::<ambre_core::DisplayName>::parse("CHANNEL").expect("a name")),
    );
    assert_eq!(shown, label);
}
