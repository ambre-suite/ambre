use super::*;
use ambre_core::ApiFailure;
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
        email: ambre_core::Email::new(format!("m{byte}@example.com")),
        role,
        standing: MemberStanding::Verified,
        consent: Consent::Accepted,
        avatar: None,
    }
}

const fn n(at: u64) -> Seq<Request> {
    Seq::nth(at)
}

fn space() -> Subject {
    Subject::Space(Id::from_bytes([9; 16]))
}

fn channel_id() -> Id<Channel> {
    Id::from_bytes([7; 16])
}

fn channel(visibility: Visibility) -> Subject {
    Subject::Channel {
        channel: channel_id(),
        space: Id::from_bytes([9; 16]),
        visibility,
    }
}

/// The document whose log lists the members, the `meta` of a channel.
fn log() -> Id<Document> {
    Id::from_bytes([8; 16])
}

/// The dialog of member 1 leaving `subject`, once `members` came back.
fn asked(subject: Subject, members: Vec<MemberInfo>) -> State {
    let mut state = State::default();
    let request = n(1);
    assert_eq!(
        state.update(press(subject, request)),
        Some(Ask::List { subject, request })
    );
    assert_eq!(state.question(), None);
    assert!(!state.confirmable(), "the members decide the question");
    state.update(Msg::Listed {
        document_id: log(),
        request,
        members,
    });
    state
}

fn press(subject: Subject, request: Seq<Request>) -> Msg {
    Msg::LeavePressed {
        subject,
        name: "launch".to_owned(),
        me: Some(user(1)),
        request,
    }
}

/// `SYNC-418`: the only owner names the next one, who owns the place before
/// the departure leaves. A second owner, or a user who owns nothing, is asked
/// alone.
#[test]
fn the_only_owner_names_the_next_one_before_leaving() {
    for subject in [space(), channel(Visibility::Private)] {
        let mut pending = member(2, Role::Editor);
        pending.consent = Consent::Pending;
        let mut state = asked(
            subject,
            vec![
                member(1, Role::Owner),
                pending,
                member(3, Role::Viewer),
                member(4, Role::Editor),
            ],
        );
        assert_eq!(state.question(), Some(Question::NameOwner));
        let heirs: Vec<_> = state.heirs().iter().map(|m| m.user_id).collect();
        assert_eq!(heirs, [user(4), user(3)], "the editors first");
        assert_eq!(state.heir().map(|m| m.user_id), Some(user(4)));
        state.update(Msg::HeirPicked(user(2)));
        assert_eq!(state.heir().map(|m| m.user_id), Some(user(4)), "no member");
        state.update(Msg::HeirPicked(user(3)));

        assert_eq!(
            state.update(Msg::Confirmed { request: n(2) }),
            Some(Ask::HandOn {
                document_id: log(),
                heir: user(3),
                request: n(2)
            })
        );
        assert!(!state.confirmable(), "once is enough");
        let early = Msg::HandedOn {
            request: n(1),
            next: n(9),
        };
        assert_eq!(state.update(early), None, "another answer");
        assert_eq!(
            state.update(Msg::HandedOn {
                request: n(2),
                next: n(3)
            }),
            Some(Ask::Leave {
                subject,
                request: n(3)
            })
        );
    }
    let two = vec![member(1, Role::Owner), member(2, Role::Owner)];
    assert_eq!(asked(space(), two).question(), Some(Question::Leave));
    let editor = vec![member(1, Role::Editor), member(2, Role::Owner)];
    assert_eq!(asked(space(), editor).question(), Some(Question::Leave));
}

/// `SYNC-418`: a refusal at any step keeps the user in, and the dialog says
/// which one failed. A heir who owns the place already is not named twice.
#[test]
fn a_refused_step_keeps_the_dialog_and_says_which() {
    let rows = vec![member(1, Role::Owner), member(2, Role::Editor)];
    let mut state = asked(space(), rows);
    state.update(Msg::Confirmed { request: n(2) });
    assert!(state.tells(n(2)) && !state.tells(n(1)));
    state.update(Msg::Cancelled);
    assert!(state.shown().is_some(), "what left is not taken back");
    state.update(Msg::Refused { request: n(2) });
    assert_eq!(state.trouble(), Some(Trouble::NotHandedOn));
    assert_eq!(state.question(), Some(Question::NameOwner));

    state.update(Msg::Confirmed { request: n(3) });
    state.update(Msg::HandedOn {
        request: n(3),
        next: n(4),
    });
    state.update(Msg::Refused { request: n(4) });
    assert_eq!(state.trouble(), Some(Trouble::NotLeft));
    assert_eq!(state.question(), Some(Question::Leave), "an owner stays");
    let leave = state.update(Msg::Confirmed { request: n(5) });
    assert!(matches!(leave, Some(Ask::Leave { .. })));
    assert_eq!(state.trouble(), None);
    state.update(Msg::DocumentLeft { request: n(5) });
    assert_eq!(state, State::default());
}

/// `SYNC-419`: the last member of a private channel erases it. A user alone
/// in a space or a document deletes it, and a restore takes that back.
#[test]
fn a_user_who_is_alone_is_told_what_goes() {
    let alone = || vec![member(1, Role::Owner)];
    let mut state = asked(channel(Visibility::Private), alone());
    assert_eq!(state.question(), Some(Question::Erase));
    let leave = state.update(Msg::Confirmed { request: n(2) });
    assert!(matches!(leave, Some(Ask::Leave { .. })));
    state.update(Msg::ChannelLeft(Id::from_bytes([6; 16])));
    assert!(state.shown().is_some(), "another channel");
    state.update(Msg::ChannelLeft(channel_id()));
    assert_eq!(state, State::default());

    for subject in [space(), Subject::Document(log())] {
        let mut state = asked(subject, alone());
        assert_eq!(state.question(), Some(Question::Delete));
        assert_eq!(state.name(), "launch");
        assert_eq!(
            state.update(Msg::Confirmed { request: n(2) }),
            Some(Ask::DeleteDocument {
                document_id: log(),
                name: "launch".to_owned()
            })
        );
        assert_eq!(state, State::default());
    }
}

/// `SYNC-420`: the departure from a public channel leaves at once, with no
/// dialog. A notice of Murmure tells a refusal.
#[test]
fn a_public_channel_is_left_with_no_question() {
    let mut state = State::default();
    let subject = channel(Visibility::Public);
    let leave = state.update(press(subject, n(1)));
    assert_eq!(
        leave,
        Some(Ask::Leave {
            subject,
            request: n(1)
        })
    );
    assert_eq!(state.shown(), None);
    assert_eq!(state.update(Msg::ChannelFailed(channel_id())), None);
    assert_eq!(state, State::default());
}

/// `SYNC-141`: a list that did not load asks nothing, and offers a retry. An
/// answer to an older request changes nothing.
#[test]
fn members_that_did_not_load_ask_nothing() {
    let mut state = State::default();
    state.update(press(space(), n(1)));
    state.update(Msg::Refused { request: n(1) });
    assert_eq!(state.trouble(), Some(Trouble::Unread));
    assert!(!state.confirmable());
    assert_eq!(state.update(Msg::Confirmed { request: n(2) }), None);
    let list = state.update(Msg::Retried { request: n(3) });
    assert!(matches!(list, Some(Ask::List { .. })));
    state.update(Msg::Listed {
        document_id: log(),
        request: n(1),
        members: vec![member(1, Role::Owner)],
    });
    assert_eq!(state.question(), None);
    assert_eq!(state.update(Msg::Retried { request: n(4) }), None);
}

/// `SYNC-421`: a deleted channel offers its undo once the relay holds it in
/// the trash. A second press asks nothing.
#[test]
fn a_deleted_channel_offers_its_undo() {
    let pressed = || Msg::DeletePressed {
        channel: channel_id(),
        space: Id::from_bytes([9; 16]),
        name: "design".to_owned(),
    };
    let gone = || Msg::ChannelDeleted {
        channel: channel_id(),
        meta: Some(Id::from_document(log())),
    };
    let mut state = State::default();
    assert_eq!(state.update(gone()), None, "another member deleted it");
    assert!(matches!(
        state.update(pressed()),
        Some(Ask::DeleteChannel { .. })
    ));
    assert_eq!(state.update(pressed()), None);
    assert_eq!(state.shown(), None, "no question");
    let name = "design".to_owned();
    assert_eq!(
        state.update(gone()),
        Some(Ask::TellDeleted {
            name,
            meta: Some(Id::from_document(log()))
        })
    );
    state.update(pressed());
    assert_eq!(state.update(Msg::ChannelFailed(channel_id())), None);
    assert_eq!(state, State::default());
}

/// The dialog hears the answers to its own requests, and no other event.
#[test]
fn an_answer_reads_as_what_it_tells_the_departure() {
    let rest = |id, evt| Msg::of(&UiEvent::Rest { id, evt });
    let left = || RestEvent::DocumentLeft { document_id: log() };
    assert!(matches!(
        rest(Some(n(4)), left()),
        Some(Msg::DocumentLeft { request }) if request == n(4)
    ));
    assert!(rest(None, left()).is_none());
    let refusal = Msg::of(&UiEvent::ApiError {
        id: Some(n(3)),
        request: ambre_bus::ApiRequest::LeaveDocument,
        failure: ApiFailure::NoAnswer,
    });
    assert!(matches!(refusal, Some(Msg::Refused { request }) if request == n(3)));
}

fn role() -> impl Strategy<Value = Role> {
    prop_oneof![Just(Role::Owner), Just(Role::Editor), Just(Role::Viewer)]
}

/// `MURMURE-989`: nobody owns a direct message, so its departure names no heir.
/// It leaves on a yes, and a departure the relay did not make keeps the
/// question with its reason. The dialog closes once the user is out.
#[test]
fn a_direct_message_is_left_with_no_heir() {
    let subject = Subject::Direct(channel_id());
    let rows = vec![member(1, Role::Editor), member(2, Role::Editor)];
    let mut state = asked(subject, rows);
    assert_eq!(state.question(), Some(Question::Leave));
    assert_eq!(state.only_other().map(|m| m.user_id), Some(user(2)));
    let request = n(2);
    assert_eq!(
        state.update(Msg::Confirmed { request }),
        Some(Ask::Leave { subject, request })
    );
    assert_eq!(state.update(Msg::HideChosen), None, "the leave is out");
    state.update(Msg::ChannelFailed(channel_id()));
    assert_eq!(state.trouble(), Some(Trouble::NotLeft));
    assert!(state.confirmable(), "the user can try again");
    state.update(Msg::Confirmed { request: n(3) });
    state.update(Msg::ChannelLeft(channel_id()));
    assert_eq!(state.shown(), None);
}

/// A hide in place of the departure closes the dialog and leaves nothing. No
/// other subject offers it.
#[test]
fn a_hide_in_place_of_a_departure_leaves_nothing() {
    let rows = || vec![member(1, Role::Editor), member(2, Role::Editor)];
    let mut state = asked(Subject::Direct(channel_id()), rows());
    assert_eq!(state.update(Msg::HideChosen), Some(Ask::Hide(channel_id())));
    assert_eq!(state.shown(), None);
    let mut state = asked(channel(Visibility::Private), rows());
    assert_eq!(state.update(Msg::HideChosen), None);
    assert!(state.shown().is_some());
}

/// The last one in a direct message erases it.
#[test]
fn the_last_one_in_a_direct_message_erases_it() {
    let state = asked(Subject::Direct(channel_id()), vec![member(1, Role::Editor)]);
    assert_eq!(state.question(), Some(Question::Erase));
    assert_eq!(state.only_other(), None);
}

proptest! {
    /// `SYNC-418`: whatever the members are, the departure of an only owner
    /// never leaves while somebody who can own the place stays.
    #[test]
    fn no_place_is_left_with_no_owner(
        mine in role(),
        others in proptest::collection::vec((role(), any::<bool>()), 0..5),
        private in any::<bool>(),
    ) {
        let subject = if private { channel(Visibility::Private) } else { space() };
        let mut rows = vec![member(1, mine)];
        for (byte, (role, accepted)) in (2u8..).zip(others) {
            let mut row = member(byte, role);
            row.consent = if accepted { Consent::Accepted } else { Consent::Pending };
            rows.push(row);
        }
        let heirs: Vec<Role> = rows
            .iter()
            .skip(1)
            .filter(|m| m.consent == Consent::Accepted)
            .map(|m| m.role)
            .collect();
        let last = !heirs.is_empty() && !heirs.contains(&Role::Owner);
        let mut state = asked(subject, rows);
        let first = state.update(Msg::Confirmed { request: n(2) });
        if mine == Role::Owner && last {
            let left = matches!(first, Some(Ask::Leave { .. }));
            prop_assert!(!left);
        }
    }
}
