use super::*;

#[test]
fn a_well_formed_tag_parses_as_written() {
    for text in [
        "en",
        "fr-CA",
        "zh-Hant-TW",
        "de-CH-1996",
        "x-private",
        "EN-us",
    ] {
        assert_eq!(
            Validated::<LangTag>::parse(text).map(Validated::into_string),
            Ok(text.to_owned())
        );
    }
}

#[test]
fn a_malformed_text_is_no_tag() {
    for text in [
        "",
        "e",
        "fr_CA",
        "fr-",
        "-fr",
        "en--us",
        "x",
        "123",
        "en-toolongsubtag",
        "fr CA",
    ] {
        assert_eq!(
            Validated::<LangTag>::parse(text),
            Err(NotALangTag),
            "{text:?}"
        );
    }
}

#[test]
fn the_primary_subtag_is_read_lowercased() {
    assert_eq!(
        Validated::<LangTag>::parse("FR-ca").map(|tag| primary_subtag(&tag)),
        Ok("fr".to_owned())
    );
}

/// `Debug` prints the tag as the hand-written type did, and
/// the serde form is the bare string.
#[test]
fn a_tag_prints_and_travels_as_its_text() {
    let tag = Validated::<LangTag>::parse("fr-CA").unwrap();
    assert_eq!(format!("{tag:?}"), "LangTag(\"fr-CA\")");
    assert_eq!(serde_json::to_string(&tag).unwrap(), "\"fr-CA\"");
    assert!(serde_json::from_str::<Validated<LangTag>>("\"fr_CA\"").is_err());
}
