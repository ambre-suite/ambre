use super::*;

/// Two members who send one name read two labels, each ending on the
/// handle of its sender. A label always fits the rule, a name at the cap
/// included, and a sample with no name reads the handle alone.
#[test]
fn two_members_under_one_name_read_two_labels() {
    let (alice, mallory) = (crate::Id::<crate::id::User>::mint(), crate::Id::mint());
    let name = Validated::<DisplayName>::parse("Alice").unwrap();
    let (a, m) = (
        attributed_label(&alice, Some(&name)),
        attributed_label(&mallory, Some(&name)),
    );
    assert_ne!(a, m);
    assert_eq!(
        a.as_str(),
        format!("Alice ({})", display_handle(&alice).as_str())
    );
    assert_eq!(attributed_label(&alice, None), display_handle(&alice));
    let longest = Validated::<DisplayName>::parse("\u{1F600}".repeat(NAME_MAX_CHARS)).unwrap();
    let label = attributed_label(&alice, Some(&longest));
    assert_eq!(
        Validated::<DisplayName>::parse(label.as_str()),
        Ok(label.clone())
    );
    assert!(
        label
            .as_str()
            .ends_with(&format!("({})", display_handle(&alice).as_str()))
    );
}

/// A name's `Debug` form holds none of its text, so a log carries none.
#[test]
fn a_name_prints_its_length_and_none_of_its_text() {
    let name = Validated::<Name>::parse("Ada's plan").unwrap();
    assert_eq!(format!("{name:?}"), "10 chars");
    assert_eq!(format!("{:?}", Some(&name)), "Some(10 chars)");
}

/// A display name's `Debug` form holds none of its text either.
#[test]
fn a_display_name_prints_its_length_and_none_of_its_text() {
    let name = Validated::<DisplayName>::parse(" Ada Lovelace ").unwrap();
    assert_eq!(format!("{name:?}"), "12 chars");
}

#[test]
fn a_name_past_the_cap_is_cut_to_it() {
    let long = format!("  {}b  ", "\u{1F600}".repeat(NAME_MAX_CHARS));
    let cut = cut_display_name_to_fit(&long).unwrap();
    assert_eq!(cut.as_str(), "\u{1F600}".repeat(NAME_MAX_CHARS));
    assert_eq!(cut_display_name_to_fit(" ada ").unwrap().as_str(), "ada");
    assert_eq!(cut_display_name_to_fit("   "), None);
}

#[test]
fn a_name_fits_up_to_its_cap_in_characters() {
    assert!(name_fits(&"\u{1F600}".repeat(NAME_MAX_CHARS)));
    assert!(!name_fits(&"a".repeat(NAME_MAX_CHARS + 1)));
    assert!(NAME_TOO_LONG.contains(&NAME_MAX_CHARS.to_string()));
}

#[test]
fn a_name_is_built_and_read_only_up_to_its_cap() {
    let longest = "\u{1F600}".repeat(NAME_MAX_CHARS);
    let name = Validated::<Name>::parse(longest.clone()).unwrap();
    assert_eq!(
        serde_json::to_string(&name).unwrap(),
        format!("\"{longest}\"")
    );
    assert_eq!(
        Validated::<Name>::parse("a".repeat(NAME_MAX_CHARS + 1)),
        Err(NameTooLong)
    );
    let past = format!("\"{}\"", "a".repeat(NAME_MAX_CHARS + 1));
    assert!(serde_json::from_str::<Validated<Name>>(&past).is_err());
}

#[test]
fn a_display_name_is_trimmed_and_never_blank() {
    assert_eq!(
        Validated::<DisplayName>::parse("  Ada ").unwrap().as_str(),
        "Ada"
    );
    assert_eq!(
        Validated::<DisplayName>::parse("   "),
        Err(InvalidDisplayName)
    );
    assert!(Validated::<DisplayName>::parse("a".repeat(NAME_MAX_CHARS + 1)).is_err());
    assert!(serde_json::from_str::<Validated<DisplayName>>("\"\"").is_err());
}

/// A total door builds only a text the rule admits: the empty name, a
/// cut, a trim and a handle each parse again to themselves.
#[test]
fn a_total_door_builds_only_what_the_rule_admits() {
    let long = "a".repeat(NAME_MAX_CHARS + 9);
    for name in [
        Validated::<Name>::default(),
        cut_name_to_fit(&long),
        trimmed_name(&Validated::<Name>::parse("  plan ").unwrap()),
    ] {
        assert_eq!(Validated::<Name>::parse(name.as_str()), Ok(name.clone()));
    }
    let handle = display_handle(&crate::Id::<crate::id::User>::from_bytes([0xab; 16]));
    assert_eq!(handle.as_str(), "abababab");
    assert_eq!(
        Validated::<DisplayName>::parse(handle.as_str()),
        Ok(handle.clone())
    );
}

/// Both names travel as the bare string, in postcard and JSON alike.
#[test]
fn a_name_travels_as_its_bare_text() {
    let name = Validated::<Name>::parse("plan").unwrap();
    let shown = Validated::<DisplayName>::parse(" Ada ").unwrap();
    assert_eq!(serde_json::to_string(&name).unwrap(), "\"plan\"");
    assert_eq!(serde_json::to_string(&shown).unwrap(), "\"Ada\"");
    assert_eq!(
        postcard::to_allocvec(&name).unwrap(),
        postcard::to_allocvec("plan").unwrap()
    );
    assert_eq!(
        postcard::to_allocvec(&shown).unwrap(),
        postcard::to_allocvec("Ada").unwrap()
    );
}

/// `SRV-416`: a display name with a hidden character is refused, so no
/// member passes for another or for a message. A line break, a mark of
/// writing direction and a character of no width each count. A name in
/// another script stays (audit `W473`).
#[test]
fn a_display_name_with_a_hidden_character_is_refused() {
    for hidden in [
        "Alice\nApproved by the owner",
        "Ali\u{202E}ec",
        "Ali\u{200B}ce",
        "Alice\u{2066}",
        "\u{FEFF}Alice",
        "Al\tice",
    ] {
        assert!(
            Validated::<DisplayName>::parse(hidden).is_err(),
            "{hidden:?} passed"
        );
    }
    for shown in [
        "Alice",
        "Zo\u{eb} M\u{fc}ller",
        "\u{5D3}\u{5E0}\u{5D4}",
        "\u{674e}\u{96f7}",
    ] {
        assert!(
            Validated::<DisplayName>::parse(shown).is_ok(),
            "{shown:?} refused"
        );
    }
}
