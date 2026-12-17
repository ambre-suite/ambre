use super::*;
use ambre_core::index::Delta;

/// The debug form of an entry and of the list names no member: it
/// prints a length and a count.
#[test]
fn an_offer_debugs_its_name_length_alone() {
    let name =
        ambre_core::Validated::<ambre_core::DisplayName>::parse("Secretary").expect("a name");
    let members = [(Id::<User>::mint(), name)];
    let found = offers("sec", &members, None);
    let shown = format!("{found:?}");
    assert!(!shown.contains("Secretary"), "{shown}");
    assert!(shown.contains("name: ByteCount(9)"), "{shown}");
    let list = MentionList {
        entries: found.iter().map(Offer::shown).collect(),
        chosen: Pos::<MentionEntry>::ZERO,
        at: Point::default(),
        region: Region::Channel,
    };
    let shown = format!("{list:?}");
    assert!(!shown.contains("Secretary"), "{shown}");
    assert!(shown.contains("entries: OfferCount(1)"), "{shown}");
}

/// An `@` opens a query only where it starts a word, and the query runs
/// to the caret until a space ends it (`MURMURE-551`).
#[test]
fn an_at_that_starts_a_word_opens_a_query_up_to_the_caret() {
    assert_eq!(
        query_at("@", Pos::<Byte>::new(1)),
        Some((Pos::<Byte>::new(0), ""))
    );
    assert_eq!(
        query_at("hi @bo", Pos::<Byte>::new(6)),
        Some((Pos::<Byte>::new(3), "bo"))
    );
    assert_eq!(
        query_at("hi @bo", Pos::<Byte>::new(5)),
        Some((Pos::<Byte>::new(3), "b"))
    );
    assert_eq!(
        query_at("é\n@x", Pos::<Byte>::from_usize("é\n@x".len())),
        Some((Pos::<Byte>::new(3), "x"))
    );
    assert_eq!(
        query_at("mail@bo", Pos::<Byte>::new(7)),
        None,
        "inside a word"
    );
    assert_eq!(
        query_at("@bo b", Pos::<Byte>::new(5)),
        None,
        "a space ended it"
    );
    assert_eq!(query_at("hi", Pos::<Byte>::new(2)), None);
    assert_eq!(
        query_at("é", Pos::<Byte>::new(1)),
        None,
        "off a char boundary"
    );
}

/// `@channel` leads while the query can still spell it. Members follow
/// by name, matched on the start of any word, and never the writer.
#[test]
fn the_channel_leads_and_members_follow_by_name() {
    let (alice, bob, carol) = (Id::<User>::mint(), Id::<User>::mint(), Id::<User>::mint());
    let members = vec![
        (
            carol,
            ambre_core::Validated::<ambre_core::DisplayName>::parse("carol Chen").unwrap(),
        ),
        (
            bob,
            ambre_core::Validated::<ambre_core::DisplayName>::parse("Bob").unwrap(),
        ),
        (
            alice,
            ambre_core::Validated::<ambre_core::DisplayName>::parse("Alice").unwrap(),
        ),
    ];
    let names = |query, me| -> Vec<String> {
        offers(query, &members, me)
            .into_iter()
            .map(|o| o.written())
            .collect()
    };
    assert_eq!(names("", Some(alice)), ["@channel", "@Bob", "@carol Chen"]);
    assert_eq!(names("C", None), ["@channel", "@carol Chen"]);
    assert_eq!(names("ch", None), ["@channel", "@carol Chen"]);
    assert_eq!(names("cha", None), ["@channel"]);
    assert_eq!(names("b", None), ["@Bob"]);
    assert_eq!(names("zed", None), Vec::<String>::new());
    assert_eq!(offers("", &members, None)[0].target, MentionTarget::Channel);
}

/// The arrows go round the list, and a list that shrank keeps the
/// choice on its last entry.
#[test]
fn the_choice_goes_round_the_list_and_stays_on_it() {
    let three = Len::<MentionEntry>::new(3);
    let (first, last) = (Pos::<MentionEntry>::ZERO, Pos::<MentionEntry>::new(2));
    let (down, up) = (Delta::new(1), Delta::new(-1));
    assert_eq!(
        first.wrapped(down, three),
        Some(Pos::<MentionEntry>::new(1))
    );
    assert_eq!(last.wrapped(down, three), Some(first));
    assert_eq!(first.wrapped(up, three), Some(last));
    assert_eq!(last.wrapped(up, three), Some(Pos::<MentionEntry>::new(1)));
    assert_eq!(Pos::<MentionEntry>::new(5).within(three), last);
    assert_eq!(
        Pos::<MentionEntry>::new(1).within(three),
        Pos::<MentionEntry>::new(1)
    );
}

/// `MURMURE-897`: two members of the channel hold one name, letter case
/// aside. The `@` list shows each with the handle beside it, and a third
/// name stays bare.
#[test]
fn the_list_shows_the_handle_beside_a_name_two_members_hold() {
    let name =
        |text| ambre_core::Validated::<ambre_core::DisplayName>::parse(text).expect("a name");
    let (alice, mallory, bob) = (Id::<User>::mint(), Id::<User>::mint(), Id::<User>::mint());
    let members = [
        (alice, name("Alice")),
        (mallory, name("alice")),
        (bob, name("Alicia")),
    ];
    let found = offers("ali", &members, None);
    let shown_for = |user| {
        found
            .iter()
            .find(|offer| offer.target == MentionTarget::User(user))
            .map(|offer| offer.name.as_str().to_owned())
            .expect("offered")
    };
    let label = |user, text| {
        ambre_core::attributed_label(&user, Some(&name(text)))
            .as_str()
            .to_owned()
    };
    assert_eq!(shown_for(alice), label(alice, "Alice"));
    assert_eq!(shown_for(mallory), label(mallory, "alice"));
    assert_eq!(shown_for(bob), "Alicia");
}

/// `MURMURE-900`: `@channel` leads the list as the keyword, marked so its
/// entry takes its own icon. A member named `Channel` is listed after it as a
/// member, with the handle beside the name, so the two never read alike.
#[test]
fn the_keyword_leads_apart_and_a_member_of_its_name_shows_the_handle() {
    let name =
        |text| ambre_core::Validated::<ambre_core::DisplayName>::parse(text).expect("a name");
    let posing = Id::<User>::mint();
    let members = [(posing, name("Channel"))];
    let found = offers("chan", &members, None);
    let shown: Vec<ShownEntry> = found.iter().map(Offer::shown).collect();
    assert_eq!(shown.len(), 2);
    assert_eq!(shown[0].kind, EntryKind::Keyword, "the keyword leads");
    assert_eq!(shown[0].written, "@channel");
    assert_eq!(shown[1].kind, EntryKind::Member, "a member is no keyword");
    let label = ambre_core::attributed_label(&posing, Some(&name("Channel")));
    assert_eq!(shown[1].written, format!("@{}", label.as_str()));
}
