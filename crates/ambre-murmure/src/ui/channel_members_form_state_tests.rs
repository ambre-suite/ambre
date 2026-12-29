use super::*;
use ambre_bus::Role;
use ambre_core::id::User;
use proptest::prelude::*;

fn row(name: &str, role: Role, standing: MemberStanding) -> MemberInfo {
    MemberInfo {
        user_id: Id::<User>::mint(),
        display_name: ambre_core::Validated::parse(name.to_owned()).expect("a name"),
        email: ambre_core::Email::from("someone@dev.local"),
        role,
        standing,
        consent: ambre_bus::Consent::Accepted,
        avatar: None,
    }
}

fn request(n: u64) -> Seq<Request> {
    Seq::new(n)
}

/// `MURMURE-975`: a row no signed entry vouches for is apart, whatever its
/// role, and the sentence names it in place of who holds the key.
#[test]
fn a_row_the_log_does_not_vouch_for_never_counts_as_a_reader() {
    use MemberStanding::{Revoked, Unverified, Verified};
    let sam = row("Sam", Role::Owner, Unverified);
    let rows = [
        row("Tom", Role::Viewer, Verified),
        sam.clone(),
        row("Zoe", Role::Owner, Verified),
        row("ann", Role::Editor, Verified),
        row("Bob", Role::Editor, Verified),
    ];
    let readers = Readers::of(&rows);
    let names = |rows: &[&MemberInfo]| -> Vec<String> {
        rows.iter()
            .map(|m| m.display_name.as_str().to_owned())
            .collect()
    };
    assert_eq!(names(&readers.signed), ["Zoe", "ann", "Bob", "Tom"]);
    assert_eq!(names(&readers.unproven), ["Sam"]);
    for place in [Place::Public, Place::Private, Place::Direct] {
        assert_eq!(readers.claim(place), Claim::Unproven(sam.clone()));
    }
    let two = [sam, row("Old", Role::Editor, Revoked)];
    assert_eq!(
        Readers::of(&two).claim(Place::Private),
        Claim::SomeUnproven(Count::new(2))
    );
}

/// `MURMURE-976`: the sentence follows the kind of the channel and how many
/// hold its key.
#[test]
fn the_sentence_says_who_reads() {
    let rows: Vec<MemberInfo> = (0..3)
        .map(|_| row("Ann", Role::Editor, MemberStanding::Verified))
        .collect();
    let claim = |n: usize, place| Readers::of(&rows[..n]).claim(place);
    assert_eq!(claim(1, Place::Private), Claim::OnlyYou);
    assert_eq!(claim(1, Place::Direct), Claim::OnlyYou);
    assert_eq!(claim(2, Place::Direct), Claim::TwoOfYou);
    assert_eq!(claim(2, Place::Private), Claim::OnlyThese(Count::new(2)));
    assert_eq!(claim(3, Place::Direct), Claim::OnlyThese(Count::new(3)));
    assert_eq!(
        claim(1, Place::Public),
        Claim::EveryoneInSpace(Count::new(1))
    );
}

/// `MURMURE-977`: a failed listing shows no older row, and asking again
/// waits for its own answer.
#[test]
fn a_failed_listing_hides_the_older_rows_until_an_answer() {
    let channel = Id::mint();
    let held = [row("Ann", Role::Owner, MemberStanding::Verified)];
    let mut state = State::default();
    assert_eq!(state.shown(None), Shown::Nothing);
    let ask = state.update(Msg::Opened {
        channel,
        request: request(1),
    });
    assert_eq!(
        ask,
        Some(Ask::List {
            channel,
            request: request(1)
        })
    );
    assert_eq!(state.shown(None), Shown::Nothing, "it claims nothing yet");
    assert_eq!(state.shown(Some(&held)), Shown::Rows);
    state.update(Msg::Failed(request(9)));
    assert_eq!(state.shown(Some(&held)), Shown::Rows, "another's failure");
    state.update(Msg::Failed(request(1)));
    assert_eq!(state.shown(Some(&held)), Shown::Failure);
    assert!(
        state
            .update(Msg::Retried {
                request: request(2)
            })
            .is_some()
    );
    state.update(Msg::Failed(request(1)));
    assert_ne!(state.shown(Some(&held)), Shown::Failure, "an old failure");
    state.update(Msg::Listed(channel));
    assert_eq!(state.shown(Some(&held)), Shown::Rows);
    assert_eq!(
        state.update(Msg::Retried {
            request: request(3)
        }),
        None
    );
}

proptest! {
    /// `MURMURE-977`: whatever comes, in any order, a failure shows only
    /// while the last request failed and nothing answered since.
    #[test]
    fn a_failure_shows_for_the_last_request_alone(
        steps in proptest::collection::vec((0_u8..5, 0_u64..4), 0..40)
    ) {
        let (ours, other) = (Id::mint(), Id::mint());
        let mut state = State::default();
        let mut next = 10_u64;
        let mut live: Option<u64> = None;
        let mut failed = false;
        for (kind, n) in steps {
            match kind {
                0 => {
                    next += 1;
                    live = Some(next);
                    failed = false;
                    state.update(Msg::Opened { channel: ours, request: request(next) });
                }
                1 => {
                    next += 1;
                    let asked = state.update(Msg::Retried { request: request(next) });
                    prop_assert_eq!(asked.is_some(), failed);
                    if failed {
                        live = Some(next);
                        failed = false;
                    }
                }
                2 => {
                    state.update(Msg::Listed(ours));
                    if next > 10 {
                        live = None;
                        failed = false;
                    }
                }
                3 => {
                    state.update(Msg::Listed(other));
                }
                _ => {
                    let named = next.saturating_sub(n);
                    state.update(Msg::Failed(request(named)));
                    if live == Some(named) {
                        live = None;
                        failed = true;
                    }
                }
            }
            prop_assert_eq!(state.shown(Some(&[])) == Shown::Failure, failed);
        }
    }
}
