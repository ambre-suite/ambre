use super::*;
use ambre_bus::MemberStanding;
use proptest::prelude::*;

fn user(byte: u8) -> Id<User> {
    Id::from_bytes([byte; 16])
}

fn member(byte: u8, role: Role) -> MemberInfo {
    MemberInfo {
        user_id: user(byte),
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse(format!(
            "member {byte}"
        ))
        .expect("a name"),
        email: Email::new(format!("m{byte}@example.com")),
        role,
        standing: MemberStanding::Verified,
        consent: Consent::Accepted,
        avatar: None,
    }
}

const fn n(at: u64) -> Seq<Request> {
    Seq::nth(at)
}

fn space() -> Place {
    Place::Space(Id::from_bytes([9; 16]))
}

/// The dialog open on `place` for `me`, once `members` came back.
fn open(place: Place, me: u8, members: Vec<MemberInfo>) -> State {
    let mut state = State::default();
    let asked = state.update(Msg::Opened {
        place,
        me: Some(user(me)),
        request: n(1),
    });
    assert_eq!(
        asked,
        Some(Ask::List {
            document_id: place.document_id(),
            request: n(1)
        })
    );
    state.update(Msg::Listed {
        document_id: place.document_id(),
        request: Some(n(1)),
        members,
    });
    state
}

fn refused() -> ApiFailure {
    ApiFailure::refused(RefusalCode::Forbidden)
}

/// `SYNC-410`: the row shows the role asked while the answer is awaited. A
/// refusal gives back the role the log holds, and says so.
#[test]
fn a_refused_role_leaves_the_row_at_the_role_the_member_holds() {
    let mut state = open(
        space(),
        1,
        vec![member(1, Role::Owner), member(2, Role::Editor)],
    );
    let pick = |request| Msg::RolePicked {
        user: user(2),
        role: Role::Viewer,
        request,
    };
    assert_eq!(
        state.update(pick(n(2))),
        Some(Ask::ChangeRole {
            document_id: space().document_id(),
            user: user(2),
            role: Role::Viewer,
            request: n(2),
        })
    );
    assert_eq!(state.role_of(user(2)), Some(Role::Viewer));
    assert_eq!(state.update(pick(n(3))), None, "one change at a time");
    assert!(state.tells(n(2)) && !state.tells(n(3)));
    state.update(Msg::Refused {
        request: n(2),
        failure: refused(),
    });
    assert_eq!(state.role_of(user(2)), Some(Role::Editor));
    assert_eq!(state.trouble(), Some(Trouble::RoleRefused(user(2))));

    state.update(pick(n(4)));
    assert_eq!(state.trouble(), None, "a new try clears the last refusal");
    state.update(Msg::Done { request: n(4) });
    assert_eq!(state.role_of(user(2)), Some(Role::Viewer));
}

/// `SYNC-411`: a press asks first, a cancel sends nothing, and the
/// confirmation removes the member it named.
#[test]
fn a_removal_leaves_once_it_is_confirmed() {
    let mut state = open(
        space(),
        1,
        vec![member(1, Role::Owner), member(2, Role::Editor)],
    );
    assert_eq!(state.update(Msg::RemovePressed(user(2))), None);
    assert_eq!(state.removal(), Some(user(2)));
    state.update(Msg::Cancelled);
    assert_eq!(state.update(Msg::Confirmed { request: n(2) }), None);

    state.update(Msg::RemovePressed(user(2)));
    assert_eq!(
        state.update(Msg::Confirmed { request: n(3) }),
        Some(Ask::Remove {
            document_id: space().document_id(),
            user: user(2),
            request: n(3),
        })
    );
    assert!(state.waits_for(user(2)));
    state.update(Msg::Refused {
        request: n(3),
        failure: refused(),
    });
    assert_eq!(state.trouble(), Some(Trouble::RemovalRefused(user(2))));
    assert!(state.row(user(2)).is_some());

    state.update(Msg::RemovePressed(user(2)));
    state.update(Msg::Confirmed { request: n(4) });
    state.update(Msg::Done { request: n(4) });
    assert!(state.row(user(2)).is_none());
}

/// `SYNC-409`, `SYNC-412`: an owner alone manages the members of a
/// space, and the only owner keeps their role.
#[test]
fn each_row_offers_what_the_relay_lets_the_user_do() {
    use Role::{Editor, Owner, Viewer};
    let document = Place::Document(Id::from_bytes([8; 16]));
    let of = |place, me, roles: &[Role]| {
        let rows = (1_u8..).zip(roles).map(|(at, role)| member(at, *role));
        open(place, me, rows.collect())
    };
    let one = of(space(), 1, &[Owner, Editor]);
    assert_eq!(one.right_on(user(1)), RowRight::OnlyOwner);
    assert_eq!(one.right_on(user(2)), RowRight::Manage);
    assert_eq!(one.grants(), [Editor, Viewer], "an owner is never invited");

    let two = of(space(), 1, &[Owner, Owner]);
    assert_eq!(two.right_on(user(1)), RowRight::ChangeOwnRole);

    let mut waiting = vec![member(1, Owner), member(2, Owner)];
    waiting[1].consent = Consent::Pending;
    let waiting = open(space(), 1, waiting);
    assert_eq!(
        waiting.right_on(user(1)),
        RowRight::OnlyOwner,
        "an owner who never answered owns nothing yet"
    );

    for role in [Editor, Viewer] {
        let mut state = of(space(), 2, &[Owner, role]);
        assert_eq!(state.right_on(user(1)), RowRight::Read);
        assert_eq!(state.right_on(user(2)), RowRight::Read);
        assert!(state.grants().is_empty());
        state.update(Msg::Typed("bob@example.org".into()));
        let bare = BareName::Address;
        assert_eq!(
            state.update(Msg::InvitePressed {
                bare,
                request: n(2)
            }),
            None
        );
    }

    assert_eq!(of(document, 1, &[Owner]).grants(), [Editor, Viewer, Owner]);
    let editor = of(document, 2, &[Owner, Editor]);
    assert_eq!(editor.right_on(user(1)), RowRight::Read);
    assert_eq!(editor.right_on(user(2)), RowRight::Read);
    assert!(editor.leaves(user(2)) && !editor.leaves(user(1)));
    assert!(of(document, 1, &[Owner]).leaves(user(1)), "an owner too");
    assert!(
        !of(space(), 1, &[Owner]).leaves(user(1)),
        "from its own menu"
    );
    assert_eq!(editor.grants(), [Editor, Viewer]);
    assert!(of(document, 2, &[Owner, Viewer]).grants().is_empty());
}

/// `SYNC-414`: the invite grants the role picked when it was sent. The
/// address stays until the invite left, and a refusal says why.
#[test]
fn an_invite_grants_the_role_picked_and_keeps_a_refused_address() {
    let mut state = open(space(), 1, vec![member(1, Role::Owner)]);
    state.update(Msg::GrantPicked(Role::Owner));
    assert_eq!(state.grant(), Role::Editor, "a space never offers it");
    state.update(Msg::GrantPicked(Role::Viewer));
    state.update(Msg::Typed(" marta ".into()));
    let bare = BareName::DevAccount;
    let asked = state.update(Msg::InvitePressed {
        bare,
        request: n(2),
    });
    assert_eq!(
        asked,
        Some(Ask::FetchKey {
            document_id: space().document_id(),
            email: Email::from("marta@dev.local"),
            request: n(2),
        })
    );
    assert_eq!(
        state.update(Msg::InvitePressed {
            bare,
            request: n(3)
        }),
        None,
        "a second press waits for the first"
    );
    state.update(Msg::GrantPicked(Role::Editor));
    assert_eq!(state.granted(), Role::Viewer);
    assert!(state.inviting());

    state.update(Msg::Refused {
        request: n(2),
        failure: ApiFailure::refused(RefusalCode::NotFound),
    });
    assert_eq!(state.trouble(), Some(Trouble::NoAccount));
    assert_eq!(state.address(), " marta ");

    state.update(Msg::InvitePressed {
        bare,
        request: n(4),
    });
    state.update(Msg::Done { request: n(4) });
    assert_eq!(state.address(), " marta ", "the key is not confirmed yet");
    state.update(Msg::Invited {
        document_id: Id::from_bytes([7; 16]),
    });
    assert_eq!(state.address(), " marta ", "an invite to another place");
    state.update(Msg::Invited {
        document_id: space().document_id(),
    });
    assert_eq!(state.address(), "");
}

/// `SYNC-414`: a dialog that closes over the check of a key keeps the role the invite
/// grants once that key is confirmed.
#[test]
fn a_role_outlives_the_dialog_that_sent_it() {
    let mut state = open(space(), 1, vec![member(1, Role::Owner)]);
    state.update(Msg::GrantPicked(Role::Viewer));
    state.update(Msg::Typed("bob@example.org".into()));
    let bare = BareName::Address;
    state.update(Msg::InvitePressed {
        bare,
        request: n(2),
    });
    state.update(Msg::Closed);
    assert_eq!(state.granted(), Role::Viewer);
    assert_eq!(state.place(), None);
    assert!(!state.tells(n(2)), "a closed dialog tells nothing");
}

/// `SYNC-413`: a listing that failed shows nobody, and a late one never
/// replaces a later one.
#[test]
fn a_listing_that_failed_or_came_late_shows_no_older_row() {
    let mut state = State::default();
    let place = space();
    let listed = |request, members| Msg::Listed {
        document_id: place.document_id(),
        request,
        members,
    };
    state.update(Msg::Opened {
        place,
        me: Some(user(1)),
        request: n(1),
    });
    state.update(Msg::Refused {
        request: n(1),
        failure: refused(),
    });
    assert_eq!(state.listing(), Listing::Failed);
    assert!(state.rows().is_empty());
    state.update(Msg::Retried { request: n(3) });
    state.update(listed(Some(n(2)), vec![member(5, Role::Owner)]));
    assert_eq!(state.listing(), Listing::Waiting, "an older answer");
    state.update(listed(Some(n(3)), vec![member(1, Role::Owner)]));
    assert_eq!(state.rows().len(), 1);
    state.update(listed(None, vec![]));
    assert!(state.rows().is_empty(), "the word of the relay stands");
}

/// The dialog hears the answers to its own requests, and no other event.
#[test]
fn an_answer_reads_as_what_it_tells_the_dialog() {
    let of = |id, evt| Msg::of(&UiEvent::Rest { id, evt });
    let changed = || RestEvent::MemberRoleUpdated {
        document_id: space().document_id(),
        user_id: user(2),
        role: Role::Viewer,
    };
    let done = of(Some(n(2)), changed());
    assert!(matches!(done, Some(Msg::Done { request }) if request == n(2)));
    assert!(of(None, changed()).is_none(), "nobody asked it");
    let refusal = Msg::of(&UiEvent::ApiError {
        id: Some(n(3)),
        request: ambre_bus::ApiRequest::UpdateDocumentMemberRole,
        failure: refused(),
    });
    assert!(matches!(refusal, Some(Msg::Refused { request, .. }) if request == n(3)));
}

fn role() -> impl Strategy<Value = Role> {
    prop_oneof![Just(Role::Owner), Just(Role::Editor), Just(Role::Viewer)]
}

fn msg() -> impl Strategy<Value = Msg> {
    let who = || (1_u8..4).prop_map(user);
    let at = || (1_u64..12).prop_map(n);
    prop_oneof![
        (who(), role(), at()).prop_map(|(user, role, request)| Msg::RolePicked {
            user,
            role,
            request
        }),
        who().prop_map(Msg::RemovePressed),
        at().prop_map(|request| Msg::Confirmed { request }),
        Just(Msg::Cancelled),
        at().prop_map(|request| Msg::Done { request }),
        at().prop_map(|request| Msg::Refused {
            request,
            failure: refused()
        }),
        proptest::collection::vec(role(), 1..4).prop_map(|roles| Msg::Listed {
            document_id: space().document_id(),
            request: None,
            members: (1_u8..).zip(roles).map(|(at, r)| member(at, r)).collect(),
        }),
    ]
}

proptest! {
    /// `SYNC-409`, `SYNC-412`: whatever happens, the dialog asks the
    /// change of a member while its user reads as an owner alone. It never
    /// asks the demotion of the only one.
    #[test]
    fn no_order_of_events_asks_what_the_relay_refuses(
        roles in proptest::collection::vec(role(), 1..4),
        msgs in proptest::collection::vec(msg(), 0..40),
    ) {
        let rows: Vec<_> = (1_u8..).zip(roles).map(|(at, r)| member(at, r)).collect();
        let mut state = open(space(), 1, rows);
        for msg in msgs {
            let before = state.clone();
            match state.update(msg) {
                Some(Ask::ChangeRole { user, .. }) => {
                    let right = before.right_on(user);
                    prop_assert!(matches!(right, RowRight::Manage | RowRight::ChangeOwnRole));
                }
                Some(Ask::Remove { user: gone, .. }) => prop_assert!(gone != user(1)),
                _ => {}
            }
        }
    }
}
