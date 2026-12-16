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
