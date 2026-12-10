use super::*;

fn pin() -> FixedBytes<InviterPin> {
    FixedBytes::<InviterPin>::from_hex(&"7a".repeat(32)).expect("a pin")
}

/// `MURMURE-765`: the initials follow the name until the user types their own, and a single
/// word gives its first two letters.
#[test]
fn the_initials_follow_the_name_until_the_user_types_their_own() {
    let mut draft = SpaceDraft {
        name: "North Studio".to_owned(),
        ..SpaceDraft::default()
    };
    assert_eq!(
        draft
            .shown_initials()
            .map(|i| i.as_str().to_owned())
            .as_deref(),
        Some("NS")
    );
    draft.name = "Family".to_owned();
    assert_eq!(
        draft
            .shown_initials()
            .map(|i| i.as_str().to_owned())
            .as_deref(),
        Some("FA")
    );
    draft.initials = Some("fy".to_owned());
    draft.name = "Family and friends".to_owned();
    assert_eq!(
        draft
            .shown_initials()
            .map(|i| i.as_str().to_owned())
            .as_deref(),
        Some("FY")
    );
    draft.name = String::new();
    draft.initials = None;
    assert_eq!(
        draft.shown_initials(),
        None,
        "a blank name gives a blank mark"
    );
}

/// `MURMURE-766`: a blank name creates nothing, and a name creates with the initials and
/// the colour shown. A blank link keeps the join off.
#[test]
fn a_blank_name_or_link_keeps_its_button_off() {
    let mut draft = SpaceDraft::default();
    assert!(draft.creation().is_none());
    draft.name = "   ".to_owned();
    assert!(draft.creation().is_none());
    assert!(!draft.can_join());
    draft.name = "Open Collective".to_owned();
    draft.colour = SpaceColour::Blue;
    let (name, mark) = draft.creation().expect("a creation");
    assert_eq!(name.as_str(), "Open Collective");
    assert_eq!(mark.initials.as_str(), "OC");
    assert_eq!(mark.colour, SpaceColour::Blue);
    draft.set_link("x".to_owned());
    assert!(draft.can_join());
}

/// `MURMURE-768`, `MURMURE-769`: a link with no pin reads as such, and a pin cut short
/// reads cut. A whole pin reads whole, and shows its start in groups of four.
#[test]
fn a_link_reads_no_pin_cut_or_whole() {
    assert_eq!(read_link(""), LinkReading::NoPin);
    assert_eq!(
        read_link("https://ambre.example/murmure"),
        LinkReading::NoPin
    );
    let whole = format!("https://ambre.example/murmure{}", invite_fragment(&pin()));
    assert_eq!(read_link(&whole), LinkReading::Whole(pin()));
    assert_eq!(read_link(&whole[..whole.len() - 5]), LinkReading::Cut);
    assert_eq!(
        read_link("https://ambre.example/murmure#inviter=zz"),
        LinkReading::Cut
    );
    assert_eq!(shown_pin(&pin()), "7A7A-7A7A-7A7A-7A7A");
}

/// `MURMURE-772`: a listing with no new space says the invite no longer opens one. A new
/// space that opens shows, and a new space whose open fails ends the same way.
#[test]
fn a_join_after_which_no_new_space_opens_says_so() {
    let (old, new) = (Id::<Space>::mint(), Id::<Space>::mint());
    let fragment = join_fragment(&pin(), &PendingJoin::new([old]));
    assert!(
        read_link(&format!("https://a.example/murmure{fragment}")) == LinkReading::Whole(pin())
    );
    let mut join = held_in(&fragment).expect("a join");
    assert_eq!(
        held_in(&invite_fragment(&pin())),
        None,
        "a plain link carries no join"
    );
    assert_eq!(join.held, HashSet::from([old]));
    assert_eq!(join.clone().listed(&[old]), JoinOutcome::NoLongerOpens);
    assert_eq!(join.listed(&[old, new]), JoinOutcome::Waiting);
    assert_eq!(join.opened(old), JoinOutcome::Waiting);
    assert_eq!(join.clone().opened(new), JoinOutcome::Opened(new));
    assert_eq!(join.failed(new), JoinOutcome::NoLongerOpens);
}
